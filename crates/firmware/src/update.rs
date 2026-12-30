//! Updates over Wi-Fi (ADR-0021): the lamp's side. The `ota` crate decides
//! what to answer; this module connects it to the network and to the flash.
//!
//! The computer's side is the `updater` crate.

use embassy_futures::select::{Either, select};
use embassy_time::{Duration, Instant, Timer};
use embedded_storage::nor_flash::NorFlash;
use esp_hal::efuse;
use esp_hal::system::software_reset;
use log::{error, info, warn};
use ota::{BLOCK_SIZE, LampInfo, MAX_DATAGRAM, PORT, Receiver, Slot, Version};
use rs_matter_embassy::enet::net::Stack;
use rs_matter_embassy::enet::net::udp::{PacketMetadata, UdpSocket};

use crate::flash::{Flash, Part};

/// The owner's public key, included in the program when it is compiled. The
/// `updater` crate writes this file; empty, the lamp takes no updates.
const OWNER: &str = include_str!("../update-key.pub");

/// Once the program is there, how long the lamp keeps answering before it
/// restarts: the computer may have missed the last answer.
const RESTART_DELAY: Duration = Duration::from_secs(2);

/// The longest thing the lamp answers is far shorter than this.
const ANSWER_BUFFER: usize = 128;

/// The network buffers: two packets waiting to be read, a few answers.
pub struct Buffers {
    rx_meta: [PacketMetadata; 2],
    rx: [u8; 2 * MAX_DATAGRAM],
    tx_meta: [PacketMetadata; 2],
    tx: [u8; ANSWER_BUFFER],
    packet: [u8; MAX_DATAGRAM],
    answer: [u8; MAX_DATAGRAM],
}

impl Buffers {
    /// A constant rather than a `new()` function: it goes straight into its
    /// `static`, never through the stack.
    pub const EMPTY: Self = Self {
        rx_meta: [PacketMetadata::EMPTY; 2],
        rx: [0; 2 * MAX_DATAGRAM],
        tx_meta: [PacketMetadata::EMPTY; 2],
        tx: [0; ANSWER_BUFFER],
        packet: [0; MAX_DATAGRAM],
        answer: [0; MAX_DATAGRAM],
    };
}

/// Receives updates. Outlives a Wi-Fi cut, so that an update can go on
/// afterwards.
pub struct Updates<'a> {
    /// `None`: this lamp takes no updates.
    receiver: Option<Receiver<FreeSlot<'a>>>,
}

impl<'a> Updates<'a> {
    #[allow(
        clippy::large_stack_frames,
        reason = "runs on main's stack (same exemption), like the Matter stack"
    )]
    pub fn new(flash: &'a Flash) -> Self {
        let receiver = flash.free_slot().and_then(|part| {
            let Some(owner) = ota::parse_public_key(OWNER) else {
                warn!("Updates: off, no key in update-key.pub");
                return None;
            };
            let version = Version::parse(env!("CARGO_PKG_VERSION")).expect("version x.y.z");
            info!("Updates: running version {version}");
            let lamp = LampInfo {
                id: efuse::base_mac_address()
                    .as_bytes()
                    .try_into()
                    .expect("6 bytes"),
                version: version.number(),
            };
            Some(Receiver::new(FreeSlot { flash, part }, owner, lamp))
        });
        Self { receiver }
    }

    /// Waits for updates on the network, and restarts the lamp on the new
    /// program once it has one. Never returns.
    #[allow(
        clippy::large_stack_frames,
        reason = "runs on main's stack (same exemption), like the Matter stack"
    )]
    pub async fn run(&mut self, network: Stack<'_>, buffers: &mut Buffers) -> ! {
        let Some(receiver) = &mut self.receiver else {
            // Nothing to do, forever.
            core::future::pending::<()>().await;
            unreachable!("`pending` never ends");
        };
        let mut socket = UdpSocket::new(
            network,
            &mut buffers.rx_meta,
            &mut buffers.rx,
            &mut buffers.tx_meta,
            &mut buffers.tx,
        );
        socket.bind(PORT).expect("port of the updates");

        let mut restart_at = None;
        loop {
            let received = select(
                socket.recv_from(&mut buffers.packet),
                Timer::at(restart_at.unwrap_or(Instant::MAX)),
            )
            .await;
            let (len, from) = match received {
                Either::First(Ok((len, meta))) => (len, meta.endpoint),
                // Longer than any of our messages: not for us.
                Either::First(Err(_)) => continue,
                Either::Second(()) => {
                    info!("Updates: restarting on the new program");
                    software_reset()
                }
            };

            if let Some(answer) = receiver.receive(&buffers.packet[..len]) {
                if let ota::message::Message::Refused { reason, .. } = answer {
                    warn!("Updates: refused ({reason:?})");
                }
                let answer = answer.encode(&mut buffers.answer);
                // Lost answers are fine: the computer asks again.
                if let Err(err) = socket.send_to(answer, from).await {
                    warn!("Updates: cannot answer ({err:?})");
                }
            }
            if receiver.is_done() && restart_at.is_none() {
                info!("Updates: new program received and checked");
                restart_at = Some(Instant::now() + RESTART_DELAY);
            }
        }
    }
}

/// The program slot the lamp does not run from.
struct FreeSlot<'a> {
    flash: &'a Flash,
    part: Part<'a>,
}

/// The flash said no; the details are in the logs.
struct FlashError;

/// What the flash can erase at once: 4 KB, so 4 blocks.
const SECTOR_SIZE: u32 = Part::ERASE_SIZE as u32;
/// The flash is written 4 bytes at a time.
const WRITE_SIZE: usize = Part::WRITE_SIZE;
// Checked while compiling: a sector always starts with a block, and a full
// block can be written as it is.
const _: () = assert!(SECTOR_SIZE.is_multiple_of(BLOCK_SIZE as u32));
const _: () = assert!(BLOCK_SIZE.is_multiple_of(WRITE_SIZE));

impl Slot for FreeSlot<'_> {
    type Error = FlashError;

    fn capacity(&self) -> u32 {
        self.part.size()
    }

    fn write(&mut self, offset: u32, data: &[u8]) -> Result<(), FlashError> {
        if offset == 0 {
            info!("Updates: receiving a new program");
        }
        // Flash must be erased before it is written. Sector by sector, as we
        // go: the lamp stops for some 50 ms each time, instead of many
        // seconds for the whole slot at once.
        if offset.is_multiple_of(SECTOR_SIZE) {
            self.part
                .erase(offset, offset + SECTOR_SIZE)
                .map_err(flash_error)?;
        }

        // The last block may not end on a multiple of 4 bytes: fill it up
        // with 0xFF, what erased flash contains.
        let (words, rest) = data.as_chunks::<WRITE_SIZE>();
        let words = words.as_flattened();
        self.part.write(offset, words).map_err(flash_error)?;
        if !rest.is_empty() {
            let mut last = [0xFF; WRITE_SIZE];
            last[..rest.len()].copy_from_slice(rest);
            let end = offset + words.len() as u32;
            self.part.write(end, &last).map_err(flash_error)?;
        }
        Ok(())
    }

    fn activate(&mut self) -> Result<(), FlashError> {
        self.flash.start_on_free_slot().map_err(flash_error)
    }
}

fn flash_error(err: impl core::fmt::Debug) -> FlashError {
    error!("Updates: flash error {err:?}");
    FlashError
}
