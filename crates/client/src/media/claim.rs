//! A cold preview, lightbox or batch can ask for the same cache entry at once.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::{Condvar, Mutex, PoisonError},
    time::Duration,
};

use anyhow::{Result, ensure};

static BUSY: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());
static RELEASED: Condvar = Condvar::new();

#[must_use]
pub(super) struct Claim<'a>(&'a Path);

impl<'a> Claim<'a> {
    /// Recheck the file after claiming it: the previous writer may have just finished.
    pub(super) fn take(path: &'a Path, timeout: Duration) -> Result<Self> {
        let busy = BUSY.lock().unwrap_or_else(PoisonError::into_inner);
        let (mut busy, _) = RELEASED.wait_timeout_while(busy, timeout, |busy| busy.contains(path)).unwrap_or_else(PoisonError::into_inner);
        ensure!(busy.insert(path.to_owned()), "media still loading");
        Ok(Self(path))
    }
}

impl Drop for Claim<'_> {
    fn drop(&mut self) {
        BUSY.lock().unwrap_or_else(PoisonError::into_inner).remove(self.0);
        RELEASED.notify_all();
    }
}
