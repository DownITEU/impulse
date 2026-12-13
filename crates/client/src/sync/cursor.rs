//! What this PC knows of the store between rounds, saved once a round ends. Lost or damaged, the next round reads
//! everything again and writes this PC's maps anew: what merges only adds, so that is safe.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::storage::{self, Paths, Stored};

/// A PC's id, in random bytes: its bundle's name holds it as hex.
pub(super) const DEVICE_BYTES: usize = 4;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Cursor {
    /// This PC among the user's, made once: its documents are named by it, and only it writes them.
    pub(super) device: String,
    /// Whose store the rest is about: another account starts over.
    account: String,
    /// The bundles as last merged here: handle to checksum.
    pub(super) seen: HashMap<String, String>,
    /// The digest of the maps this PC last wrote.
    pub(super) written: String,
    /// The digest of the hotkeys this PC last wrote.
    pub(super) keys_written: String,
    /// Objects not taken, by handle: they are not fetched again until their bytes or this build change.
    pub(super) skipped: HashMap<String, Skipped>,
    /// The store's files no map names, by handle: since when (ms), as rounds found them.
    pub(super) unnamed: HashMap<String, u64>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Skipped {
    pub checksum: String,
    pub build: String,
    /// Of a newer format, not damaged.
    pub newer: bool,
}

impl Cursor {
    /// The cursor kept for `account`'s store (blocking, tiny).
    pub fn open(paths: &Paths, account: &str) -> Stored<Self> {
        let mut cursor = Stored::<Self>::load(paths.sync());
        if cursor.device.is_empty() || cursor.account != account {
            cursor.edit(|cursor| {
                let device = match std::mem::take(&mut cursor.device) {
                    kept if kept.is_empty() => storage::random_hex::<DEVICE_BYTES>(),
                    kept => kept,
                };
                *cursor = Self { device, account: account.to_owned(), ..Self::default() };
            });
        }
        cursor
    }

    pub fn device(&self) -> &str {
        &self.device
    }
}
