//! Where Matter saves what it must remember: the flash's NVS partition
//! (step 4c, ADR-0011).

use embassy_embedded_hal::adapter::BlockingAsync;
use embedded_storage::nor_flash::NorFlash;
use log::{info, warn};
use rs_matter_embassy::persist::SeqMapKvBlobStore;

use crate::flash::Part;

/// Opens the flash's NVS partition as a key-value store for Matter.
///
/// With `erase`, the partition is wiped first: the lamp forgets its pairing
/// and its last state, as on its very first start.
pub(super) fn flash_store(
    mut nvs: Part<'_>,
    erase: bool,
) -> SeqMapKvBlobStore<BlockingAsync<Part<'_>>> {
    info!(
        "Matter: saving to the NVS partition ({:#x}, {} bytes)",
        nvs.offset(),
        nvs.size()
    );
    let size = nvs.size();

    if erase {
        warn!("Matter: erasing the NVS partition (pairing forgotten)");
        nvs.erase(0, size).expect("erasing the NVS partition");
    }

    // The store is written for async flash; ours is blocking (each write
    // waits for the chip), `BlockingAsync` adapts one to the other.
    SeqMapKvBlobStore::new(BlockingAsync::new(nvs), 0..size)
}
