//! The flash, shared between Matter (which saves its data in it) and the
//! updates (which write the new program in it, ADR-0021).
//!
//! There is a single flash chip, and Rust wants a single owner for it. Here
//! the owner is a mutex, and each user gets a [`Part`]: a view of its own
//! partition only. Matter cannot touch the programs, nor an update Matter's
//! data.

use core::cell::RefCell;

use embassy_embedded_hal::flash::partition::BlockingPartition;
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::NoopRawMutex;
use esp_bootloader_esp_idf::ota::{Ota, OtaImageState};
use esp_bootloader_esp_idf::ota_updater::OtaUpdater;
use esp_bootloader_esp_idf::partitions::{
    self, AppPartitionSubType, DataPartitionSubType, PARTITION_TABLE_MAX_LEN, PartitionEntry,
    PartitionType,
};
use esp_hal::peripherals::FLASH;
use esp_storage::FlashStorage;
use log::{info, warn};
use ota::Mark;

/// `NoopRawMutex`: a mutex that locks nothing, for things used by a single
/// Embassy task (the compiler refuses to share it with another one). Each
/// access is blocking, so two can never overlap.
type SharedFlash = Mutex<NoopRawMutex, RefCell<FlashStorage<'static>>>;

/// One partition of the flash. Offsets start at 0, and going past its end is
/// an error.
pub type Part<'a> = BlockingPartition<'a, NoopRawMutex, FlashStorage<'static>>;

pub struct Flash {
    shared: SharedFlash,
    nvs: Range,
    /// The program slot the lamp runs from, when it is one of the two.
    running: Option<AppPartitionSubType>,
    /// The program slot the lamp does not run from.
    free_slot: Option<(AppPartitionSubType, Range)>,
}

/// Where a partition is in the flash, in bytes.
#[derive(Clone, Copy)]
struct Range {
    offset: u32,
    len: u32,
}

impl Flash {
    /// Reads the partition table (written by `espflash` next to the program,
    /// from `partitions.csv`): reading it instead of hard-coding the
    /// addresses keeps working if the table changes.
    #[allow(
        clippy::large_stack_frames,
        reason = "called once at startup, on main's stack (same exemption); the 3 KB table \
        buffer is freed as soon as the partitions are found"
    )]
    pub fn new(flash: FLASH<'static>) -> Self {
        let mut flash = FlashStorage::new(flash);
        let mut table = [0u8; PARTITION_TABLE_MAX_LEN];
        let partitions =
            partitions::read_partition_table(&mut flash, &mut table).expect("partition table");

        let nvs = partitions
            .find_partition(PartitionType::Data(DataPartitionSubType::Nvs))
            .expect("partition table")
            .expect("no NVS partition in the partition table");
        let nvs = Range::of(&nvs);

        // `if let` with two patterns inside each other: only when there is no
        // error (`Ok`) *and* a partition was found (`Some`).
        let mut running_slot = None;
        let mut free_slot = None;
        if let Ok(Some(running)) = partitions.booted_partition() {
            info!(
                "Running from {} ({:#x})",
                running.label_as_str(),
                running.offset()
            );
            if let PartitionType::App(slot) = running.partition_type() {
                running_slot = Some(slot);
            }
            let other = match running_slot {
                Some(AppPartitionSubType::Ota0) => Some(AppPartitionSubType::Ota1),
                Some(AppPartitionSubType::Ota1) => Some(AppPartitionSubType::Ota0),
                _ => None,
            };
            if let Some(other) = other
                && let Ok(Some(slot)) = partitions.find_partition(PartitionType::App(other))
            {
                free_slot = Some((other, Range::of(&slot)));
            }
        }
        if free_slot.is_none() {
            // Not worth stopping the lamp.
            warn!("No free program slot: no updates over Wi-Fi");
        }

        Self {
            shared: Mutex::new(RefCell::new(flash)),
            nvs,
            running: running_slot,
            free_slot,
        }
    }

    /// Where Matter saves its data.
    pub fn nvs(&self) -> Part<'_> {
        self.part(self.nvs)
    }

    /// Where an update can be written.
    pub fn free_slot(&self) -> Option<Part<'_>> {
        self.free_slot.map(|(_, range)| self.part(range))
    }

    /// Makes the lamp start on the free slot from the next restart on, for a
    /// trial (see `trial.rs`).
    pub fn start_on_free_slot(&self) -> Result<(), partitions::Error> {
        let (slot, _) = self.free_slot.ok_or(partitions::Error::Invalid)?;
        self.with_otadata(|otadata| {
            otadata.set_current_app_partition(slot)?;
            otadata.set_current_ota_state(OtaImageState::New)
        })
    }

    /// How the running program is marked.
    pub fn mark(&self) -> Mark {
        let state = self.with_otadata(|otadata| {
            // The program chosen may not be the one running: after going
            // back, or if it was damaged. Its mark is then not ours.
            if Some(otadata.current_app_partition()?) != self.running {
                return Ok(OtaImageState::Undefined);
            }
            otadata.current_ota_state()
        });
        match state {
            Ok(OtaImageState::New) => Mark::New,
            Ok(OtaImageState::PendingVerify) => Mark::OnTrial,
            // Errors too: nothing was ever chosen, for example.
            _ => Mark::None,
        }
    }

    pub fn mark_on_trial(&self) -> Result<(), partitions::Error> {
        self.with_otadata(|otadata| otadata.set_current_ota_state(OtaImageState::PendingVerify))
    }

    /// The running program works: keep it.
    pub fn keep(&self) -> Result<(), partitions::Error> {
        self.with_otadata(|otadata| otadata.set_current_ota_state(OtaImageState::Valid))
    }

    /// The running program does not work: from the next restart on, the
    /// bootloader ignores it and starts the previous one.
    pub fn reject(&self) -> Result<(), partitions::Error> {
        self.with_otadata(|otadata| otadata.set_current_ota_state(OtaImageState::Invalid))
    }

    /// Gives `otadata` to `action`: the small partition that tells the
    /// bootloader which program to start.
    #[allow(
        clippy::large_stack_frames,
        reason = "a few calls per update, on main's stack (same exemption)"
    )]
    fn with_otadata<T>(
        &self,
        action: impl FnOnce(&mut Ota<'_, 'static>) -> Result<T, partitions::Error>,
    ) -> Result<T, partitions::Error> {
        self.shared.lock(|flash| {
            let mut flash = flash.borrow_mut();
            let mut table = [0u8; PARTITION_TABLE_MAX_LEN];
            let mut updater = OtaUpdater::new(&mut flash, &mut table)?;
            action(&mut updater.ota_data()?)
        })
    }

    fn part(&self, range: Range) -> Part<'_> {
        BlockingPartition::new(&self.shared, range.offset, range.len)
    }
}

impl Range {
    fn of(partition: &PartitionEntry) -> Self {
        Self {
            offset: partition.offset(),
            len: partition.len(),
        }
    }
}
