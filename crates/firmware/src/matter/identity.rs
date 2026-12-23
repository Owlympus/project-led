//! What sets this lamp apart from another one running the same firmware:
//! its serial number and its Bluetooth pairing number (*discriminator*).
//!
//! Both come from the chip's MAC address, written in it at the factory: the
//! same program gives each lamp its own identity, which never changes.
//!
//! The pairing **passcode** stays Matter's public test one, the same on
//! every lamp: fine at home, not for a product.

use esp_hal::efuse;
use log::info;
use rs_matter_embassy::matter::basic_info::BasicInfoConfig;
use rs_matter_embassy::matter::dm::devices::test::TEST_BASIC_COMM;
use rs_matter_embassy::matter::{BasicCommData, DevCommData};
use static_cell::StaticCell;

/// 6 bytes of MAC address, 2 hexadecimal digits each.
const SERIAL_LEN: usize = 12;

static SERIAL: StaticCell<[u8; SERIAL_LEN]> = StaticCell::new();
static DEVICE_INFO: StaticCell<BasicInfoConfig<'static>> = StaticCell::new();

/// `base` with this lamp's own serial number (its MAC address). Call it only
/// once: it fills a `static`, since Matter keeps the result for good.
pub(super) fn device_info(base: BasicInfoConfig<'static>) -> &'static BasicInfoConfig<'static> {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    let mac = efuse::base_mac_address();
    let mut serial = [0u8; SERIAL_LEN];
    // `as_chunks_mut::<2>().0`: the serial two digits at a time, one pair
    // per byte of the address (`.1` would be what is left over: nothing).
    for (pair, byte) in serial.as_chunks_mut::<2>().0.iter_mut().zip(mac.as_bytes()) {
        pair[0] = DIGITS[(byte >> 4) as usize];
        pair[1] = DIGITS[(byte & 0x0F) as usize];
    }
    let serial: &'static [u8] = SERIAL.init(serial);
    let serial_no = core::str::from_utf8(serial).expect("hexadecimal digits");
    info!("Matter: serial number {serial_no}");
    DEVICE_INFO.init(BasicInfoConfig { serial_no, ..base })
}

/// The pairing data: the test passcode, with this lamp's own discriminator,
/// which is in the QR code. The iPhone then finds the right lamp when two
/// are waiting to be paired.
///
/// 12 bits: the first 4 stay those of the test value, because the manual
/// code contains them (so it stays 3497-011-2332); the other 8 are the end
/// of the MAC address.
pub(super) fn pairing_data() -> DevCommData<'static> {
    let last_byte = efuse::base_mac_address().as_bytes()[5];
    DevCommData::Passcode(BasicCommData {
        discriminator: (TEST_BASIC_COMM.discriminator & 0xF00) | last_byte as u16,
        ..TEST_BASIC_COMM
    })
}
