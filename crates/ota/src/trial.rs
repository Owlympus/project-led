//! The trial of a new program (ADR-0021): it must prove that it works, or
//! the lamp goes back to the previous one.

/// How long the lamp must stay on the network without a break to pass.
pub const PROOF_MS: u64 = 20_000;

/// What the flash remembers about the program that starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// Just installed, never started.
    New,
    /// Already started once, without passing its trial.
    OnTrial,
    /// Anything else: passed, or flashed over USB.
    None,
}

/// What to do when the lamp starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Startup {
    Normal,
    /// Mark the program [`Mark::OnTrial`], then start its trial.
    BeginTrial,
    /// The program crashed, froze or never joined the network last time.
    GoBack,
}

impl Startup {
    /// Decided from the mark left in the flash. The new program gets a
    /// single chance: if the lamp starts again before it passed, something
    /// went wrong (or the power was cut: then just send the update again).
    pub const fn from_mark(mark: Mark) -> Self {
        match mark {
            Mark::New => Startup::BeginTrial,
            Mark::OnTrial => Startup::GoBack,
            Mark::None => Startup::Normal,
        }
    }
}

/// Measures how long the lamp has been reachable. On the network, it can at
/// least receive the next update: that is what must never break.
#[derive(Debug, Default)]
pub struct Trial {
    reachable_since: Option<u64>,
}

impl Trial {
    /// Call it regularly, with the time in milliseconds. `true` once passed.
    pub fn check(&mut self, now_ms: u64, reachable: bool) -> bool {
        if !reachable {
            self.reachable_since = None;
            return false;
        }
        // `get_or_insert`: the time already there, or now.
        let since = *self.reachable_since.get_or_insert(now_ms);
        now_ms - since >= PROOF_MS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_program_gets_one_chance() {
        assert_eq!(Startup::from_mark(Mark::New), Startup::BeginTrial);
        assert_eq!(Startup::from_mark(Mark::OnTrial), Startup::GoBack);
        assert_eq!(Startup::from_mark(Mark::None), Startup::Normal);
    }

    #[test]
    fn a_lamp_that_stays_on_the_network_passes() {
        let mut trial = Trial::default();
        assert!(!trial.check(5_000, false));
        assert!(!trial.check(6_000, true));
        assert!(!trial.check(6_000 + PROOF_MS - 1, true));
        assert!(trial.check(6_000 + PROOF_MS, true));
    }

    #[test]
    fn a_break_starts_the_count_again() {
        let mut trial = Trial::default();
        trial.check(0, true);
        trial.check(PROOF_MS - 1, false);
        assert!(!trial.check(PROOF_MS, true));
        assert!(!trial.check(2 * PROOF_MS - 1, true));
        assert!(trial.check(2 * PROOF_MS, true));
    }
}
