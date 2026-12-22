use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use super::Paths;
use crate::media::limit;

/// The bytes a batch may still store: measured once, spent as its files arrive. What others store meanwhile is left to
/// the next sweep.
pub(super) struct Budget(AtomicU64);

impl Budget {
    pub fn measure(paths: &Paths, limit: Option<u64>) -> Self {
        let free = limit.map_or(u64::MAX, |limit| limit.saturating_sub(limit::used(paths)));
        Self(free.min(limit::MAX_BYTES).into())
    }

    pub fn left(&self) -> u64 {
        self.0.load(Relaxed)
    }

    pub fn reservation(&self) -> Reservation<'_> {
        Reservation { budget: self, held: 0 }
    }
}

/// One file's bytes, given back unless it is kept.
pub(super) struct Reservation<'a> {
    budget: &'a Budget,
    held: u64,
}

impl Reservation<'_> {
    /// Whether `size` more fit. When not, the file's go back in the same step: another may need only that much to finish.
    pub fn reserve(&mut self, size: u64) -> bool {
        let fits = self.budget.0.update(Relaxed, Relaxed, |left| left.checked_sub(size).unwrap_or(left + self.held)) >= size;
        self.held = if fits { self.held + size } else { 0 };
        fits
    }

    pub fn keep(mut self) {
        self.held = 0;
    }
}

impl Drop for Reservation<'_> {
    fn drop(&mut self) {
        self.budget.0.fetch_add(self.held, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staged_chunks_share_the_budget_until_their_file_is_kept_or_dropped() {
        let budget = Budget(20.into());
        let mut first = budget.reservation();
        assert!(first.reserve(16));
        let mut small = budget.reservation();
        assert!(!budget.reservation().reserve(16) && small.reserve(4));
        assert_eq!(budget.left(), 0);
        small.keep();
        drop(first);
        assert_eq!(budget.left(), 16);
    }

    #[test]
    fn competing_streams_leave_room_for_one_to_finish_before_the_loser_unwinds() {
        let budget = Budget(40.into());
        let (mut first, mut second) = (budget.reservation(), budget.reservation());
        assert!(first.reserve(16) && second.reserve(16));
        assert!(!first.reserve(14));
        assert!(second.reserve(14));
        second.keep();
        drop(first);
        assert_eq!(budget.left(), 10);
    }
}
