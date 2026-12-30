//! Version numbers: `1.2.3` for people, a single number to compare them.

use core::fmt;

/// A program's version, `major.minor.patch` as in `Cargo.toml`. Compared
/// like numbers: 0.10.0 is newer than 0.9.5.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u32);

/// Each part of the version stays below this: 1.2.3 becomes 1_002_003.
const STEP: u32 = 1000;

impl Version {
    /// Reads `major.minor.patch`, each below 1000. `None` for anything else
    /// (`1.2`, `1.2.3-beta`…).
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.');
        let mut number = 0;
        for _ in 0..3 {
            let part = parts.next()?;
            // `parse` would accept "+1".
            if !part.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            let part: u32 = part.parse().ok()?;
            if part >= STEP {
                return None;
            }
            number = number * STEP + part;
        }
        parts.next().is_none().then_some(Self(number))
    }

    pub const fn from_number(number: u32) -> Self {
        Self(number)
    }

    pub const fn number(self) -> u32 {
        self.0
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (rest, patch) = (self.0 / STEP, self.0 % STEP);
        write!(f, "{}.{}.{patch}", rest / STEP, rest % STEP)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::string::ToString;

    use super::*;

    #[test]
    fn versions_are_read_and_written_the_same() {
        for text in ["0.0.0", "0.1.0", "1.2.3", "999.999.999"] {
            assert_eq!(Version::parse(text).unwrap().to_string(), text);
        }
    }

    #[test]
    fn newer_versions_are_greater() {
        let versions = ["0.1.0", "0.1.1", "0.9.5", "0.10.0", "1.0.0"];
        assert!(
            versions
                .map(|text| Version::parse(text).unwrap())
                .is_sorted()
        );
    }

    #[test]
    fn anything_else_is_refused() {
        for text in [
            "", "1", "1.2", "1.2.3.4", "1.2.x", "1..3", "+1.2.3", "1.1000.0", "1.2.3-b",
        ] {
            assert_eq!(Version::parse(text), None, "{text}");
        }
    }
}
