//! What the HUD's MODS dock shows beside a mod's name, where room is short: one choice for all games.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModsChoices {
    pub numbers: bool,
    pub hotkeys: bool,
}

impl Default for ModsChoices {
    fn default() -> Self {
        Self { numbers: true, hotkeys: true }
    }
}
