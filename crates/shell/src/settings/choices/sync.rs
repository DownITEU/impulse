use serde::{Deserialize, Serialize};

/// What the user chose about keeping the maps and hotkeys the same on their PCs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncChoices {
    /// Rounds run by themselves; off, only SYNC NOW runs one.
    pub auto: bool,
    /// The pins' pictures and clips go too.
    pub media: bool,
    /// The hotkeys go too: the app's and the trainers', not whether and where they fire.
    pub keys: bool,
}

impl Default for SyncChoices {
    fn default() -> Self {
        Self { auto: true, media: true, keys: true }
    }
}
