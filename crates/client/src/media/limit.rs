//! The media limit: kept in `resources.json`, held by dropping the least recently used files.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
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

// Ordinary cache writes can consume space while a batch is open. Only rescan if they could exhaust it.
static WRITTEN: AtomicU64 = AtomicU64::new(0);

pub(super) fn store(file: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    disk::replace(file, bytes)?;
    WRITTEN.fetch_add(bytes.len() as u64, Ordering::Relaxed);
    Ok(())
}

#[derive(Clone, Copy)]
pub(super) struct Space {
    limit: u64,
    written: u64,
    pub available: u64,
}

impl Space {
    pub fn measure(paths: &Paths, limit: u64) -> Self {
        let written = WRITTEN.load(Ordering::Relaxed);
        let dirs = Media::ALL.map(|kind| kind.dir(paths));
        let used = entries(&dirs).map(|(_, len, _)| len).sum();
        Self { limit, written, available: limit.saturating_sub(used) }
    }

    pub fn fits(self, paths: &Paths, remaining: u64, size: u64) -> bool {
        let added = WRITTEN.load(Ordering::Relaxed) - self.written;
        added <= remaining.saturating_sub(size) || size <= Self::measure(paths, self.limit).available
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
pub fn sweep(dirs: &[PathBuf], limit: u64) {
    let mut files: Vec<_> = entries(dirs).collect();
    let before: u64 = files.iter().map(|(_, len, _)| len).sum();
    if before <= limit {
        return;
    }
    files.sort();
    let mut total = before;
    for (_, len, path) in files {
        if total <= limit {
            break;
        }
        if fs::remove_file(&path).is_ok() {
            total -= len;
        }
    }
    log::info!("media limit: {} MB freed", (before - total) >> 20);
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
