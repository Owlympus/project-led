//! Ambiances: ready-made scenes drawn pixel by pixel along the bar (the
//! "pixels and ambiances" idea box in the ROADMAP).
//!
//! Each ambiance fills a frame at full brightness, from the time elapsed
//! since it started. The caller then applies the lamp's brightness (the Home
//! app's slider) and, last, gamma correction.

use crate::color::Rgb;
use crate::color::Rgbcct;
use crate::effect::{Scanner, gradient_at, ping_pong, pixel_position, smooth_noise};
use crate::hsv::Hsv;

/// The ambiances the lamp knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ambiance {
    /// A still gradient: orange at one end, through pink, to violet.
    Sunset,
    /// Green, cyan and violet, slowly drifting along the bar.
    Aurora,
    /// Warm oranges and whites, flickering gently like flames.
    Campfire,
    /// A light that sweeps back and forth along the bar, in a new color
    /// after each round trip.
    Bounce,
    /// One pixel at a time goes through every color, then the two whites,
    /// before handing over to the next one: to look at the strip up close.
    PixelCheck,
}

/// Orange (with some warm white for depth) → pink → violet.
const SUNSET: [Rgbcct; 3] = [
    Rgbcct::new(255, 90, 0, 80, 0),
    Rgbcct::new(255, 30, 90, 0, 0),
    Rgbcct::new(110, 0, 170, 0, 0),
];

/// Green → cyan → violet.
const AURORA: [Rgbcct; 3] = [
    Rgbcct::new(0, 255, 60, 0, 0),
    Rgbcct::new(0, 180, 200, 0, 0),
    Rgbcct::new(120, 0, 255, 0, 0),
];
/// The aurora drifts by one full bar length every 20 s (one way), then back.
const AURORA_DRIFT_MS: u32 = 20_000;

/// Deep orange → amber → warm white: the colors of a flame, from the
/// embers to the brightest part.
const CAMPFIRE: [Rgbcct; 3] = [
    Rgbcct::new(255, 50, 0, 0, 0),
    Rgbcct::new(255, 110, 0, 120, 0),
    Rgbcct::new(60, 20, 0, 255, 0),
];
/// How often each flame picks a new target (color and brightness).
const FLICKER_STEP_MS: u32 = 140;
/// The flames never go below this brightness (~60 %), so the bar never
/// looks like it is going out.
const FLICKER_MIN: u8 = 150;

/// One round trip of the bounce (first pixel → last → first). 10 s:
/// 3 s, then 6 s, looked too fast on the real strip.
const BOUNCE_ROUND_TRIP_MS: u32 = 10_000;
/// The bounce's light fades over this many pixels on each side of its head.
const BOUNCE_TAIL: u8 = 4;
/// The hue moves on by this much at each round trip: 6 colors (red, yellow,
/// green, cyan, blue, magenta), then the cycle starts again.
const BOUNCE_HUE_STEP_DEGREES: u32 = 60;

/// What each pixel goes through in turn: lights up, around the color wheel,
/// warm white, cold white, and goes out.
const PIXEL_CHECK: [Rgbcct; 10] = [
    Rgbcct::OFF,
    Rgbcct::new(255, 0, 0, 0, 0),   // red
    Rgbcct::new(255, 255, 0, 0, 0), // yellow
    Rgbcct::new(0, 255, 0, 0, 0),   // green
    Rgbcct::new(0, 255, 255, 0, 0), // cyan
    Rgbcct::new(0, 0, 255, 0, 0),   // blue
    Rgbcct::new(255, 0, 255, 0, 0), // magenta
    Rgbcct::new(0, 0, 0, 255, 0),   // warm white
    Rgbcct::new(0, 0, 0, 0, 255),   // cold white
    Rgbcct::OFF,
];
/// How long each pixel takes to go through [`PIXEL_CHECK`].
const PIXEL_CHECK_MS: u32 = 4_000;

impl Ambiance {
    /// Every ambiance, in a fixed order (to list them in Matter).
    pub const ALL: [Ambiance; 5] = [
        Ambiance::Sunset,
        Ambiance::Aurora,
        Ambiance::Campfire,
        Ambiance::Bounce,
        Ambiance::PixelCheck,
    ];

    /// How many ambiances there are. A `const`: it can size arrays.
    pub const COUNT: usize = Self::ALL.len();

    /// Its position in [`Ambiance::ALL`] (to find its switch in Matter).
    pub const fn index(self) -> usize {
        // `as usize` gives the variant's number (0, 1, 2…, in the order of
        // the declaration), which is the order of `ALL` (checked by a test).
        self as usize
    }

    /// The name shown to the user (logs, Home app).
    pub const fn name(self) -> &'static str {
        match self {
            Ambiance::Sunset => "Coucher de soleil",
            Ambiance::Aurora => "Aurore boréale",
            Ambiance::Campfire => "Feu de camp",
            Ambiance::Bounce => "Va-et-vient",
            Ambiance::PixelCheck => "Test des pixels",
        }
    }

    /// Whether the picture changes over time (otherwise one frame is enough).
    pub const fn is_animated(self) -> bool {
        match self {
            Ambiance::Sunset => false,
            Ambiance::Aurora | Ambiance::Campfire | Ambiance::Bounce | Ambiance::PixelCheck => true,
        }
    }

    /// Fills `pixels` with the frame at `elapsed_ms`, at full brightness.
    pub fn render(self, elapsed_ms: u32, pixels: &mut [Rgbcct]) {
        // The bounce draws the whole bar at once (the scanner knows where its
        // head is); the others pick each pixel's color on its own, below.
        if self == Ambiance::Bounce {
            let scanner = Scanner::new(bounce_color(elapsed_ms), BOUNCE_ROUND_TRIP_MS, BOUNCE_TAIL);
            scanner.render(elapsed_ms, pixels);
            return;
        }

        let len = pixels.len();
        // The pixel check's turn: which pixel is lit, and its color. `max(1)`:
        // no division by zero on an empty strip.
        let lit = (elapsed_ms / PIXEL_CHECK_MS) as usize % len.max(1);
        let progress = (elapsed_ms % PIXEL_CHECK_MS) * u16::MAX as u32 / PIXEL_CHECK_MS;

        for (index, pixel) in pixels.iter_mut().enumerate() {
            let position = pixel_position(index, len);
            *pixel = match self {
                Ambiance::Sunset => gradient_at(&SUNSET, position),
                Ambiance::Aurora => {
                    // Shift the gradient over time; `ping_pong` folds the
                    // shifted position back into the bar without a jump.
                    let drift =
                        (elapsed_ms as u64 * u16::MAX as u64 / AURORA_DRIFT_MS as u64) as u32;
                    gradient_at(&AURORA, ping_pong(position as u32 + drift))
                }
                Ambiance::Campfire => {
                    // Two independent drifts per pixel: one picks the color
                    // in the flame's palette, the other its brightness.
                    let seed = index as u32 * 2;
                    let heat = smooth_noise(seed, elapsed_ms, FLICKER_STEP_MS);
                    let flicker = smooth_noise(seed + 1, elapsed_ms, FLICKER_STEP_MS);
                    let level =
                        FLICKER_MIN as u32 + flicker as u32 * (255 - FLICKER_MIN as u32) / 255;
                    gradient_at(&CAMPFIRE, heat as u16 * 257).scale(level as u8)
                }
                Ambiance::PixelCheck if index == lit => gradient_at(&PIXEL_CHECK, progress as u16),
                Ambiance::PixelCheck => Rgbcct::OFF,
                // Drawn above, before the loop.
                Ambiance::Bounce => unreachable!(),
            };
        }
    }
}

/// The bounce's color during the round trip under way at `elapsed_ms`: a
/// fully saturated hue that moves on at each round trip.
fn bounce_color(elapsed_ms: u32) -> Rgbcct {
    let round_trip = elapsed_ms / BOUNCE_ROUND_TRIP_MS;
    let degrees = (round_trip * BOUNCE_HUE_STEP_DEGREES) % 360;
    // `as u16`: below 360 after the `%`, so it fits.
    let rgb: Rgb = Hsv::from_degrees(degrees as u16, 255, 255).into();
    Rgbcct::from_rgb(rgb)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ambiance: Ambiance, elapsed_ms: u32) -> [Rgbcct; 30] {
        let mut pixels = [Rgbcct::OFF; 30];
        ambiance.render(elapsed_ms, &mut pixels);
        pixels
    }

    #[test]
    fn index_is_the_position_in_all() {
        for (position, ambiance) in Ambiance::ALL.into_iter().enumerate() {
            assert_eq!(ambiance.index(), position, "{ambiance:?}");
        }
    }

    #[test]
    fn sunset_goes_from_orange_to_violet_and_stays_still() {
        let pixels = frame(Ambiance::Sunset, 0);
        assert_eq!(pixels[0], SUNSET[0]);
        assert_eq!(pixels[29], SUNSET[2]);
        assert_eq!(frame(Ambiance::Sunset, 12_345), pixels, "no animation");
    }

    #[test]
    fn aurora_drifts_and_comes_back() {
        let start = frame(Ambiance::Aurora, 0);
        assert_eq!(start[0], AURORA[0], "starts as the plain gradient");
        assert_ne!(frame(Ambiance::Aurora, 5_000), start, "it moves");
        // There and back: the same picture after two drifts.
        assert_eq!(frame(Ambiance::Aurora, 2 * AURORA_DRIFT_MS), start);
    }

    #[test]
    fn campfire_flickers_but_never_goes_out() {
        let a = frame(Ambiance::Campfire, 0);
        let b = frame(Ambiance::Campfire, 1_000);
        assert_ne!(a, b, "it flickers");
        for elapsed_ms in (0..5_000).step_by(37) {
            for pixel in frame(Ambiance::Campfire, elapsed_ms) {
                // Along the palette, the strongest of red and warm never
                // drops below ~175 (the dip between amber and warm white),
                // and the flicker keeps at least ~60 % of it: ≥ ~100.
                assert!(pixel.r.max(pixel.warm) >= 100, "{elapsed_ms} ms: {pixel:?}");
            }
        }
    }

    #[test]
    fn campfire_pixels_flicker_independently() {
        let pixels = frame(Ambiance::Campfire, 2_000);
        assert!(pixels.iter().any(|p| *p != pixels[0]), "not all the same");
    }

    /// The pixel where the bounce's light is the strongest.
    fn brightest(pixels: &[Rgbcct]) -> usize {
        let strength = |p: &Rgbcct| p.r as u16 + p.g as u16 + p.b as u16;
        // `max_by_key` returns the last of equal maxima: fine for a single head.
        (0..pixels.len())
            .max_by_key(|&i| strength(&pixels[i]))
            .unwrap()
    }

    #[test]
    fn bounce_goes_to_the_end_and_back() {
        assert_eq!(
            brightest(&frame(Ambiance::Bounce, 0)),
            0,
            "starts at the first pixel"
        );
        let half = BOUNCE_ROUND_TRIP_MS / 2;
        assert_eq!(
            brightest(&frame(Ambiance::Bounce, half)),
            29,
            "last pixel halfway"
        );
        let quarter = brightest(&frame(Ambiance::Bounce, half / 2));
        assert!(
            (13..=16).contains(&quarter),
            "in the middle at a quarter: {quarter}"
        );
    }

    #[test]
    fn bounce_lights_only_around_its_head() {
        let pixels = frame(Ambiance::Bounce, 0);
        assert!(
            pixels[BOUNCE_TAIL as usize..]
                .iter()
                .all(|p| *p == Rgbcct::OFF)
        );
    }

    #[test]
    fn bounce_changes_color_at_each_round_trip() {
        // Red first, then the next hue (yellow) on the second round trip.
        assert_eq!(frame(Ambiance::Bounce, 0)[0], Rgbcct::new(255, 0, 0, 0, 0));
        let next = frame(Ambiance::Bounce, BOUNCE_ROUND_TRIP_MS)[0];
        assert_eq!(next, Rgbcct::new(255, 255, 0, 0, 0));
        // Same color during the whole round trip.
        assert_eq!(bounce_color(1), bounce_color(BOUNCE_ROUND_TRIP_MS - 1));
    }

    #[test]
    fn bounce_cycles_through_six_colors() {
        let cycle = 360 / BOUNCE_HUE_STEP_DEGREES;
        assert_eq!(cycle, 6);
        assert_eq!(bounce_color(0), bounce_color(cycle * BOUNCE_ROUND_TRIP_MS));
        let colors: Vec<Rgbcct> = (0..cycle)
            .map(|n| bounce_color(n * BOUNCE_ROUND_TRIP_MS))
            .collect();
        for (i, a) in colors.iter().enumerate() {
            for b in &colors[i + 1..] {
                assert_ne!(a, b, "6 different colors");
            }
        }
    }

    #[test]
    fn pixel_check_goes_through_every_color_then_the_next_pixel() {
        // The color of the only pixel lit, at each step of the first turn.
        let segments = PIXEL_CHECK.len() as u32 - 1;
        for (step, stop) in PIXEL_CHECK.iter().enumerate().take(segments as usize) {
            // Rounded up: at or just past the step.
            let elapsed_ms = (step as u32 * PIXEL_CHECK_MS).div_ceil(segments);
            let pixel = frame(Ambiance::PixelCheck, elapsed_ms)[0];
            let channels = |p: Rgbcct| [p.r, p.g, p.b, p.warm, p.cold];
            for (got, wanted) in channels(pixel).into_iter().zip(channels(*stop)) {
                assert!(got.abs_diff(wanted) <= 2, "step {step}: {pixel:?}");
            }
        }
    }

    #[test]
    fn pixel_check_lights_one_pixel_at_a_time() {
        for turn in 0..30 {
            let pixels = frame(
                Ambiance::PixelCheck,
                turn * PIXEL_CHECK_MS + PIXEL_CHECK_MS / 2,
            );
            for (index, pixel) in pixels.iter().enumerate() {
                assert_eq!(*pixel != Rgbcct::OFF, index == turn as usize);
            }
        }
        // After the last pixel, the first one again.
        assert_eq!(
            frame(Ambiance::PixelCheck, 30 * PIXEL_CHECK_MS + 500),
            frame(Ambiance::PixelCheck, 500)
        );
        Ambiance::PixelCheck.render(500, &mut []); // no panic without pixels
    }

    #[test]
    fn only_sunset_is_still() {
        assert!(!Ambiance::Sunset.is_animated());
        assert!(Ambiance::Aurora.is_animated());
        assert!(Ambiance::Campfire.is_animated());
        assert!(Ambiance::Bounce.is_animated());
        assert!(Ambiance::PixelCheck.is_animated());
    }

    #[test]
    fn every_ambiance_has_a_name() {
        for ambiance in Ambiance::ALL {
            assert!(!ambiance.name().is_empty());
        }
    }
}
