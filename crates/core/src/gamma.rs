//! Gamma correction: makes brightness changes look even to the human eye.
//!
//! LEDs are linear (half the PWM duty = half the light), but our eyes are
//! much more sensitive to changes in dim light than in bright light. Without
//! correction, a brightness slider seems to do everything in its lower part.
//!
//! The correction is `output = 255 * (input / 255) ^ 2.2`, precomputed in a
//! table because the ESP32-C6 has no floating-point unit.
//!
//! It must be applied **last**, right before sending pixels to the strip:
//! color → brightness (`scale`) → gamma → strip.
//!
//! [`gamma8`] corrects one light on its own. A whole color goes through
//! [`Rgb::gamma_corrected`](crate::Rgb::gamma_corrected) or
//! [`Rgbcct::gamma_corrected`](crate::Rgbcct::gamma_corrected), which also
//! look after very dim colors and the mix of the two whites.

/// Gamma 2.2 lookup table, `GAMMA_TABLE[input] = output`.
///
/// The lowest inputs (1 to 14) round to 0: [`gamma_channels`] keeps dim
/// colors lit. The `table_matches_formula` test checks every entry.
#[rustfmt::skip]
const GAMMA_TABLE: [u8; 256] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1,
    1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2,
    3, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 6, 6, 6,
    6, 7, 7, 7, 8, 8, 8, 9, 9, 9, 10, 10, 11, 11, 11, 12,
    12, 13, 13, 13, 14, 14, 15, 15, 16, 16, 17, 17, 18, 18, 19, 19,
    20, 20, 21, 22, 22, 23, 23, 24, 25, 25, 26, 26, 27, 28, 28, 29,
    30, 30, 31, 32, 33, 33, 34, 35, 35, 36, 37, 38, 39, 39, 40, 41,
    42, 43, 43, 44, 45, 46, 47, 48, 49, 49, 50, 51, 52, 53, 54, 55,
    56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71,
    73, 74, 75, 76, 77, 78, 79, 81, 82, 83, 84, 85, 87, 88, 89, 90,
    91, 93, 94, 95, 97, 98, 99, 100, 102, 103, 105, 106, 107, 109, 110, 111,
    113, 114, 116, 117, 119, 120, 121, 123, 124, 126, 127, 129, 130, 132, 133, 135,
    137, 138, 140, 141, 143, 145, 146, 148, 149, 151, 153, 154, 156, 158, 159, 161,
    163, 165, 166, 168, 170, 172, 173, 175, 177, 179, 181, 182, 184, 186, 188, 190,
    192, 194, 196, 197, 199, 201, 203, 205, 207, 209, 211, 213, 215, 217, 219, 221,
    223, 225, 227, 229, 231, 234, 236, 238, 240, 242, 244, 246, 248, 251, 253, 255,
];

/// Applies gamma correction to one channel value.
pub const fn gamma8(value: u8) -> u8 {
    GAMMA_TABLE[value as usize]
}

/// Applies gamma correction to the channels of one color.
///
/// Very dim colors need care: the strip can't show less than 1, so the
/// result has only 0s and 1s to choose from. Raising every channel to 1
/// would turn an orange gray; rounding them all to 0 would switch the lamp
/// off. So the brightest channel gets 1, and the others too only if they
/// are close to it (at least 3/4): the nearest color still possible.
///
/// `<const N: usize>`: works for any number of channels (3 or 4 here).
pub(crate) fn gamma_channels<const N: usize>(channels: [u8; N]) -> [u8; N] {
    let brightest = channels.into_iter().max().unwrap_or(0);
    if brightest == 0 || gamma8(brightest) > 1 {
        return channels.map(gamma8);
    }
    // `u16`: 4 × 255 doesn't fit in a `u8`. `u8::from(bool)`: true is 1.
    channels.map(|channel| u8::from(channel as u16 * 4 >= brightest as u16 * 3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_matches_formula() {
        for input in 0..=255u8 {
            let exact = (255.0 * (input as f64 / 255.0).powf(2.2)).round() as u8;
            assert_eq!(gamma8(input), exact, "input {input}");
        }
    }

    #[test]
    fn extremes_are_kept() {
        assert_eq!(gamma8(0), 0);
        assert_eq!(gamma8(255), 255);
    }

    #[test]
    fn dimmest_channels_keep_the_nearest_color() {
        assert_eq!(gamma_channels([0, 0, 0]), [0, 0, 0], "off stays off");
        assert_eq!(gamma_channels([1, 0, 0]), [1, 0, 0], "stays lit");
        assert_eq!(gamma_channels([12, 6, 2]), [1, 0, 0], "orange: red");
        assert_eq!(gamma_channels([12, 11, 2]), [1, 1, 0], "yellow");
    }

    #[test]
    fn never_decreases() {
        for input in 1..=255u8 {
            assert!(gamma8(input) >= gamma8(input - 1), "input {input}");
        }
    }

    #[test]
    fn half_input_is_much_dimmer() {
        // Half the slider ≈ 22 % of the LED power, which *looks* like half.
        assert_eq!(gamma8(128), 56);
    }
}
