//! How late keys reach the hook: Windows holds every app's keys until a low-level hook answers, so a late hook is
//! input lag system-wide.

use std::fmt;

/// At least this late, a key counts as late.
const LATE_MS: u32 = 50;
/// Windows drops a hook that holds a key past `LowLevelHooksTimeout` (at most a second): a stamp further behind is made
/// up by whoever sent the key (0 from some), no lag.
const MADE_UP_MS: u32 = 10_000;

#[derive(Clone, Copy, Default)]
pub(crate) struct Lag {
    keys: u32,
    late: u32,
    worst: u32,
}

impl Lag {
    /// A key stamped `at` reached the hook at `now`, both `GetTickCount`: how late, for the first late key only.
    pub(crate) fn note(&mut self, at: u32, now: u32) -> Option<u32> {
        // Wraps with the tick count; a stamp ahead wraps far past the cut, so it is no lag too.
        let elapsed = now.wrapping_sub(at);
        let ms = if elapsed <= MADE_UP_MS { elapsed } else { 0 };
        self.keys += 1;
        self.worst = self.worst.max(ms);
        if ms < LATE_MS {
            return None;
        }
        self.late += 1;
        (self.late == 1).then_some(ms)
    }

    pub(crate) fn any_late(&self) -> bool {
        self.late > 0
    }
}

impl fmt::Display for Lag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} keys, {} at least {LATE_MS} ms late, the worst {} ms", self.keys, self.late, self.worst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_late_key_is_told_and_a_stamp_ahead_is_no_lag() {
        let mut lag = Lag::default();
        let notes =
            [(100, 110), (100, 400), (100, 200), (105, 100), (u32::MAX - 9, 50), (0, 356_010_671)].map(|(at, now)| lag.note(at, now));
        assert_eq!(notes, [None, Some(300), None, None, None, None]);
        assert_eq!(lag.to_string(), "6 keys, 3 at least 50 ms late, the worst 300 ms", "a stamp of 0 is no lag");
    }
}
