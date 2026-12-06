//! Turning pixels into what goes on the wire: bytes, then bits, then pulses.
//!
//! Every step is an *iterator*: values are produced one at a time, when the
//! sender asks for them. Nothing is stored in a big buffer, which matters on a
//! chip with little memory (30 pixels × 40 bits = 1200 pulses).
//!
//! Typical use, for a whole strip:
//! ```
//! use led_core::Rgbcct;
//! use ws2805::{PixelOrder, Timing, pulses, strip_bytes};
//!
//! let pixels = [Rgbcct::new(255, 0, 0, 0, 0); 3];
//! let wire = pulses(strip_bytes(pixels, PixelOrder::DATASHEET), Timing::WS2805);
//! assert_eq!(wire.count(), 3 * 40);
//! ```

use led_core::{Rgb, Rgbcct};

use crate::timing::{Pulse, Timing};

/// Which white channel the strip expects first.
///
/// The WS2805 chip receives R, G, B, W1, W2, but which of W1 and W2 is wired
/// to the warm white LED depends on the strip maker: to check on the real strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WhiteOrder {
    /// W1 = warm, W2 = cold.
    #[default]
    WarmFirst,
    /// W1 = cold, W2 = warm.
    ColdFirst,
}

/// The order in which a LED chip expects its 3 color bytes.
///
/// Datasheets don't settle it: the WS2812 says green, red, blue, but the
/// clone on the Waveshare ESP32-C6 board wants red, green, blue; the WS2805
/// says red, green, blue, but our SEZO strip wants green, red, blue (seen
/// with the channel test, 2026-12-06).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorOrder {
    /// Green, red, blue: the genuine WS2812.
    #[default]
    Grb,
    /// Red, green, blue.
    Rgb,
}

/// The order of the 5 bytes of a WS2805 pixel: the 3 colors, then the 2
/// whites. Both depend on the strip maker: check them with the channel test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelOrder {
    pub colors: ColorOrder,
    pub whites: WhiteOrder,
}

impl PixelOrder {
    /// The WS2805 datasheet's order: red, green, blue, W1, W2 (W1 assumed
    /// warm).
    pub const DATASHEET: Self = Self {
        colors: ColorOrder::Rgb,
        whites: WhiteOrder::WarmFirst,
    };
}

/// Red, green and blue, in `order`.
const fn color_bytes(r: u8, g: u8, b: u8, order: ColorOrder) -> [u8; 3] {
    match order {
        ColorOrder::Grb => [g, r, b],
        ColorOrder::Rgb => [r, g, b],
    }
}

/// The 5 bytes of one WS2805 pixel, in the order they are sent.
pub const fn ws2805_bytes(pixel: Rgbcct, order: PixelOrder) -> [u8; 5] {
    let [c1, c2, c3] = color_bytes(pixel.r, pixel.g, pixel.b, order.colors);
    let (w1, w2) = match order.whites {
        WhiteOrder::WarmFirst => (pixel.warm, pixel.cold),
        WhiteOrder::ColdFirst => (pixel.cold, pixel.warm),
    };
    [c1, c2, c3, w1, w2]
}

/// The 3 bytes of one WS2812-style pixel (the dev board LED), in `order`.
pub const fn ws2812_bytes(color: Rgb, order: ColorOrder) -> [u8; 3] {
    color_bytes(color.r, color.g, color.b, order)
}

/// All the bytes of a WS2805 strip, first pixel first.
///
/// `pixels` can be anything that yields pixels: an array, `slice.iter().copied()`,
/// or `core::iter::repeat_n(pixel, count)` to light the whole strip with one
/// color without storing it once per pixel.
pub fn strip_bytes(
    pixels: impl IntoIterator<Item = Rgbcct>,
    order: PixelOrder,
) -> impl Iterator<Item = u8> {
    pixels
        .into_iter()
        .flat_map(move |pixel| ws2805_bytes(pixel, order))
}

/// The bits of `bytes`, most significant bit first (`true` = 1).
pub fn bits(bytes: impl IntoIterator<Item = u8>) -> impl Iterator<Item = bool> {
    bytes
        .into_iter()
        .flat_map(|byte| (0..8).rev().map(move |shift| byte & (1 << shift) != 0))
}

/// The pulses that send `bytes` with the given chip timing.
pub fn pulses(bytes: impl IntoIterator<Item = u8>, timing: Timing) -> impl Iterator<Item = Pulse> {
    bits(bytes).map(move |bit| timing.pulse(bit))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIXEL: Rgbcct = Rgbcct::new(1, 2, 3, 4, 5);

    /// Red, green, blue, warm, cold: the datasheet's order.
    const RGB_WARM: PixelOrder = PixelOrder::DATASHEET;

    #[test]
    fn ws2805_bytes_are_colors_then_whites() {
        assert_eq!(ws2805_bytes(PIXEL, RGB_WARM), [1, 2, 3, 4, 5]);
    }

    #[test]
    fn ws2805_bytes_follow_the_white_order() {
        let cold_first = PixelOrder {
            whites: WhiteOrder::ColdFirst,
            ..RGB_WARM
        };
        assert_eq!(ws2805_bytes(PIXEL, cold_first), [1, 2, 3, 5, 4]);
    }

    #[test]
    fn ws2805_bytes_follow_the_color_order() {
        let grb = PixelOrder {
            colors: ColorOrder::Grb,
            ..RGB_WARM
        };
        assert_eq!(ws2805_bytes(PIXEL, grb), [2, 1, 3, 4, 5], "green first");
    }

    #[test]
    fn ws2812_bytes_follow_the_color_order() {
        let color = Rgb::new(10, 20, 30);
        assert_eq!(
            ws2812_bytes(color, ColorOrder::Grb),
            [20, 10, 30],
            "green first"
        );
        assert_eq!(ws2812_bytes(color, ColorOrder::Rgb), [10, 20, 30]);
    }

    #[test]
    fn strip_bytes_follow_the_pixels() {
        let pixels = [PIXEL, Rgbcct::OFF];
        let bytes: Vec<u8> = strip_bytes(pixels, RGB_WARM).collect();
        assert_eq!(bytes, [1, 2, 3, 4, 5, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn strip_bytes_accepts_any_iterator() {
        let uniform = core::iter::repeat_n(PIXEL, 3);
        assert_eq!(strip_bytes(uniform, RGB_WARM).count(), 15);
    }

    #[test]
    fn bits_are_most_significant_first() {
        let bits: Vec<bool> = bits([0b1010_0001]).collect();
        assert_eq!(bits, [true, false, true, false, false, false, false, true]);
    }

    #[test]
    fn one_pixel_is_40_bits() {
        assert_eq!(bits(ws2805_bytes(PIXEL, RGB_WARM)).count(), 40);
        assert_eq!(bits(ws2812_bytes(Rgb::WHITE, ColorOrder::Grb)).count(), 24);
    }

    #[test]
    fn pulses_follow_the_bits() {
        let t = Timing::WS2805;
        let wire: Vec<Pulse> = pulses([0b1000_0001], t).collect();
        assert_eq!(wire.len(), 8);
        assert_eq!(wire[0], t.one);
        assert!(wire[1..7].iter().all(|&pulse| pulse == t.zero));
        assert_eq!(wire[7], t.one);
    }

    #[test]
    fn black_pixel_is_only_zeros() {
        let t = Timing::WS2805;
        let all_zero = pulses(ws2805_bytes(Rgbcct::OFF, RGB_WARM), t).all(|pulse| pulse == t.zero);
        assert!(all_zero);
    }
}
