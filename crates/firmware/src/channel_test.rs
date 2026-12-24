//! The channel test: lights the whole strip one channel at a time, to check
//! the wiring and the order of the colors on a new strip.
//!
//! Only compiled with the `channel-test` feature, so a finished lamp doesn't
//! run through it after every power cut:
//! `cargo run --release --features channel-test`.

use embassy_time::{Duration, Instant, Timer};
use led_core::Rgbcct;
use log::info;

use crate::board_led::BoardLed;
use crate::strip::Strip;
use crate::{STRIP_PIXELS, show_frame, show_on_board_led};

/// ~25 % per channel: safe for any bench power supply.
const LEVEL: u8 = 64;

/// Lights each channel for 1 second, and logs which one *should* be on. If
/// the strip shows something else, its channel order differs from
/// `STRIP_ORDER` (see `HARDWARE.md`).
#[allow(
    clippy::large_stack_frames,
    reason = "a test-only function, just over the limit: it keeps one 150-byte frame"
)]
pub async fn run(strip: &mut Strip<'static>, led: &mut BoardLed<'static>) {
    const STEPS: [(&str, Rgbcct); 6] = [
        ("red", Rgbcct::new(LEVEL, 0, 0, 0, 0)),
        ("green", Rgbcct::new(0, LEVEL, 0, 0, 0)),
        ("blue", Rgbcct::new(0, 0, LEVEL, 0, 0)),
        ("warm white", Rgbcct::new(0, 0, 0, LEVEL, 0)),
        ("cold white", Rgbcct::new(0, 0, 0, 0, LEVEL)),
        ("off", Rgbcct::OFF),
    ];
    for (index, (name, pixel)) in STEPS.into_iter().enumerate() {
        let start = Instant::now();
        show_frame(strip, &[pixel; STRIP_PIXELS]).await;
        if index == 0 {
            // Once, to check the strip is fed fast enough (~2.6 ms expected
            // with the SPI + DMA, ADR-0017).
            info!(
                "strip: one frame sent in {} µs",
                start.elapsed().as_micros()
            );
        }
        show_on_board_led(led, pixel).await;
        info!("strip test: {name}");
        Timer::after(Duration::from_secs(1)).await;
    }
}
