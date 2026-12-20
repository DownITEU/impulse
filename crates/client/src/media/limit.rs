//! The media limit: kept in `resources.json`, held by dropping the least recently used files.

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError, Weak,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    time::SystemTime,
};

use serde::{Deserialize, Serialize};

use super::Media;
use crate::storage::Paths;

/// Largest finite cache choice, also the ceiling for a single pin download batch.
pub const MAX_BYTES: u64 = 10 << 30;

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// Bytes; `None`: no limit.
    pub limit: Option<u64>,
}

impl Default for Kept {
    fn default() -> Self {
        Self { limit: Some(MAX_BYTES) }
    }
}

// Only publication and accounting share a lock. A foreground write can spend the same space as a batch.
fn watching() -> MutexGuard<'static, Vec<Weak<Space>>> {
    static WATCHING: Mutex<Vec<Weak<Space>>> = Mutex::new(Vec::new());
    let mut active = WATCHING.lock().unwrap_or_else(PoisonError::into_inner);
    active.retain(|space| space.strong_count() > 0);
    active
}

struct Space {
    dirs: [PathBuf; 3],
    limit: u64,
    used: AtomicU64,
    version: AtomicU64,
}

impl Space {
    fn measure(&self) {
        let scan = || entries(&self.dirs).map(|(_, len, _)| len).sum();
        for _ in 0..2 {
            let version = self.version.load(Relaxed);
            let used = scan();
            let _gate = watching();
            // Even a deletion from an as-yet empty ledger invalidates the directory snapshot.
            if self.version.load(Relaxed) == version {
                self.used.store(used, Relaxed);
                return;
            }
        }
        // A steady stream of new tiles must not keep the popup waiting indefinitely.
        let _gate = watching();
        self.used.store(scan(), Relaxed);
    }

    fn free(&self) -> u64 {
        self.limit.saturating_sub(self.used.load(Relaxed))
    }
}

fn charge(active: &[Weak<Space>], file: &Path, old: u64, size: u64) {
    for space in active.iter().filter_map(Weak::upgrade) {
        if space.dirs.iter().any(|dir| file.parent() == Some(dir)) {
            space.used.update(Relaxed, Relaxed, |used| used.saturating_sub(old).saturating_add(size));
            space.version.fetch_add(1, Relaxed);
        }
    }
}

pub(super) fn store(file: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    let mut staged = disk::stage(file.parent().unwrap_or(Path::new("")))?;
    staged.write_all(bytes)?;
    let active = watching();
    let old = if active.is_empty() { 0 } else { fs::metadata(file).map_or(0, |meta| meta.len()) };
    staged.publish(file)?;
    charge(&active, file, old, bytes.len() as u64);
    Ok(())
}

pub(super) struct Budget {
    space: Option<Arc<Space>>,
    remaining: AtomicU64,
    staged: AtomicU64,
    full: AtomicBool,
}

impl Budget {
    pub fn measure(paths: &Paths, limit: Option<u64>) -> Self {
        let space = limit.map(|limit| {
            let space = Arc::new(Space {
                dirs: Media::ALL.map(|kind| kind.dir(paths)),
                limit,
                used: AtomicU64::new(0),
                version: AtomicU64::new(0),
            });
            watching().push(Arc::downgrade(&space));
            space.measure();
            space
        });
        Self { space, remaining: AtomicU64::new(MAX_BYTES), staged: AtomicU64::new(0), full: AtomicBool::new(false) }
    }

    fn capacity(&self) -> u64 {
        let left = self.remaining.load(Relaxed);
        self.space.as_ref().map_or(left, |space| left.min(space.free()))
    }

    pub fn remaining(&self) -> u64 {
        self.capacity().saturating_sub(self.staged.load(Relaxed))
    }

    pub fn reservation(&self) -> Reservation<'_> {
        Reservation { budget: self, held: 0 }
    }

    pub fn full(&self) -> bool {
        self.full.load(Relaxed)
    }

    // Stop admission on the first miss, but another already-started file may still fit.
    pub fn allows(&self, size: u64) -> bool {
        if size <= self.remaining() {
            return true;
        }
        let _gate = watching();
        self.fits(self.staged.load(Relaxed) + size)
    }

    fn fits(&self, size: u64) -> bool {
        let fits = size <= self.capacity();
        if !fits {
            self.full.store(true, Relaxed);
        }
        fits
    }
}

pub(super) struct Reservation<'a> {
    budget: &'a Budget,
    held: u64,
}

impl Reservation<'_> {
    pub fn reserve(&mut self, size: u64) -> bool {
        let _gate = watching();
        if !self.budget.fits(self.budget.staged.load(Relaxed) + size) {
            // Return the partial file before a competing stream asks for its last chunk.
            self.release();
            return false;
        }
        self.budget.staged.fetch_add(size, Relaxed);
        self.held += size;
        true
    }

    pub fn publish(&mut self, file: &Path, publish: impl FnOnce() -> anyhow::Result<()>) -> anyhow::Result<bool> {
        let active = watching();
        if !self.budget.fits(self.held) {
            self.release();
            return Ok(false);
        }
        publish()?;
        self.budget.remaining.fetch_sub(self.held, Relaxed);
        charge(&active, file, 0, self.held);
        self.release();
        Ok(true)
    }

    fn release(&mut self) {
        self.budget.staged.fetch_sub(std::mem::take(&mut self.held), Relaxed);
    }
}

impl Drop for Reservation<'_> {
    fn drop(&mut self) {
        self.release();
    }
}

/// Remeasure active allowances even after a partial clear.
pub fn clear(kind: Media, paths: &Paths) {
    let dir = kind.dir(paths);
    let _ = fs::remove_dir_all(&dir);
    let mut affected = Vec::new();
    for space in watching().iter().filter_map(Weak::upgrade) {
        if space.dirs.contains(&dir) {
            space.version.fetch_add(1, Relaxed);
            affected.push(space);
        }
    }
    for space in affected {
        space.measure();
    }
}

fn entries(dirs: &[PathBuf]) -> impl Iterator<Item = (SystemTime, u64, PathBuf)> {
    dirs.iter().flat_map(|dir| fs::read_dir(dir).into_iter().flatten().flatten()).filter_map(|entry| {
        // A write under way and an empty file (an absent one's mark) stay.
        if entry.file_name().to_str().is_some_and(|name| name.starts_with(disk::TEMP)) {
            return None;
        }
        let meta = entry.metadata().ok().filter(|meta| meta.is_file() && meta.len() > 0)?;
        Some((meta.modified().ok()?, meta.len(), entry.path()))
    })
}

/// Deletes the least recently used files in `dirs` until they hold at most `limit` bytes (blocking).
/// A file in use cannot be deleted on Windows and stays.
pub fn sweep(dirs: &[PathBuf], limit: u64) -> bool {
    let mut files: Vec<_> = entries(dirs).collect();
    let mut total: u64 = files.iter().map(|(_, len, _)| len).sum();
    if total <= limit {
        return false;
    }
    files.sort();
    let mut freed = 0;
    for (stamp, listed, path) in files {
        if total <= limit {
            break;
        }
        let active = watching();
        let Ok(meta) = fs::metadata(&path) else { continue };
        let len = meta.len();
        total = total.saturating_sub(listed).saturating_add(len);
        if len > 0 && total > limit && meta.modified().ok() == Some(stamp) && fs::remove_file(&path).is_ok() {
            charge(&active, &path, len, 0);
            total -= len;
            freed += len;
        }
    }
    log::info!("media limit: {} MB freed", freed >> 20);
    freed != 0
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::storage::{Paths, Stored};

    #[test]
    fn the_oldest_files_go_first_and_the_limit_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("impulse-limit-{}", std::process::id()));
        let (pictures, videos) = (dir.join("art"), dir.join("videos"));
        let start = SystemTime::now() - Duration::from_secs(1000);
        for (index, (folder, name)) in [(&videos, "old"), (&pictures, "mid"), (&videos, "new")].into_iter().enumerate() {
            fs::create_dir_all(folder).unwrap();
            fs::write(folder.join(name), [0; 100]).unwrap();
            let file = fs::File::options().write(true).open(folder.join(name)).unwrap();
            file.set_modified(start + Duration::from_secs(index as u64 * 100)).unwrap();
        }
        // Old 0-byte absence sentinels and `.t-*` temp files must stay untouched when sweeping.
        for (name, bytes) in [("absent", &[][..]), (".t-1-0", &[1; 100][..])] {
            let path = pictures.join(name);
            fs::write(&path, bytes).unwrap();
            fs::File::options().write(true).open(&path).unwrap().set_modified(start).unwrap();
        }
        sweep(&[pictures.clone(), videos.clone()], 150);
        assert!(!videos.join("old").exists() && !pictures.join("mid").exists() && videos.join("new").exists());
        assert!(pictures.join("absent").exists() && pictures.join(".t-1-0").exists());

        let paths = Paths::new(dir.clone());
        assert_eq!(Stored::<Kept>::load(paths.resources()).limit, Some(10 << 30));
        Stored::<Kept>::load(paths.resources()).edit(|kept| kept.limit = Some(2 << 30));
        assert_eq!(Stored::<Kept>::load(paths.resources()).limit, Some(2 << 30));
        Stored::<Kept>::load(paths.resources()).edit(|kept| kept.limit = None);
        assert_eq!(Stored::<Kept>::load(paths.resources()).limit, None);
        let _ = fs::remove_dir_all(&dir);
    }
}
