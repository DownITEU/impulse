use std::{sync::Arc, time::Duration};

use crate::{Chord, Rival, Runner, Target, Text};

/// A trainer's cheat list, as the user sees it, and what running exactly this list takes.
pub struct Trainer {
    pub cheats: Vec<Cheat>,
    /// Ids of the cheats the user pinned.
    pub pinned: Vec<String>,
    /// Whether a run of it tells where the player is, and can move the player.
    pub location: bool,
    pub teleport: bool,
    /// What to read before playing, markdown.
    pub notes: Option<String>,
    /// Which release of its trainer this is, when the source keeps a history (`TrainerVersion::id`).
    pub version: Option<String>,
    pub plan: Plan,
}

/// One release of a game's trainer, as the source's history lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct TrainerVersion {
    /// What `Trainers::trainer` is asked for; the source's own, never shown.
    pub id: String,
    /// The release's date, as the source gives it (ISO 8601); `None` for one not released.
    pub released: Option<String>,
    pub cheats: u32,
    /// The game builds it supports.
    pub builds: Vec<u32>,
}

#[derive(Clone)]
pub struct Plan {
    pub target: Target,
    pub launch: Launch,
    /// What a start of ours passes the game, remote text; a launcher that takes none ignores it.
    pub launch_arguments: Option<String>,
    /// How long a start of ours waits for the game, when the trainer says.
    pub launch_within: Option<Duration>,
    /// Closed before the game is looked for.
    pub rival: Option<Rival>,
    pub runner: Arc<dyn Runner>,
}

/// Who starts the game when it is not running.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Launch {
    /// The user; the run waits.
    User,
    /// The run.
    Start,
    /// The run only: a game started otherwise runs what this start avoids (an anti-cheat), so it is refused.
    Required,
}

pub struct Cheat {
    /// Unique within the trainer; pins refer to it.
    pub id: String,
    /// The variable the trainer sets; cheats may share one, and `None` sets nothing.
    pub key: Option<String>,
    pub name: String,
    /// Its section's id.
    pub category: String,
    /// The category in words; without them the category itself shows.
    pub category_name: Option<Text>,
    pub kind: Kind,
    pub args: Args,
    /// By slot (see `Kind::slots`), so a pair stays "decrease, increase" when one side is unset or unusable (`None`).
    pub hotkeys: Vec<Option<Chord>>,
    pub instructions: Option<String>,
    pub description: Option<String>,
    /// The cheat whose activation this one needs, as a hook before the value it reaches; it nests under it.
    pub parent: Option<String>,
    /// How a list with more than sections shows it; a flat source leaves it default.
    pub shown: Shown,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    /// The groups it sits in, outer first: an id unique in the trainer and a name. The first is its section.
    pub groups: Vec<(String, String)>,
    /// Nest under this row without requiring its activation.
    pub related: Option<String>,
    /// A run of sibling rows between dividers, never a section of its own.
    pub block: Option<(String, String)>,
    /// An action of a value (its freeze, a set or a step), drawn on that value's row: the value's id and its label there.
    pub action: Option<(String, Text)>,
    /// What it is, in words, when it cannot be set (`Kind::Unknown`).
    pub unsupported: Option<Text>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Toggle,
    Number,
    Slider,
    Button,
    Selection,
    Readout,
    /// Typed text, or hex bytes (`Args::bytes`), sent once.
    Text,
    Unknown,
}

impl Kind {
    /// Hotkey slots: a toggle flips, a button applies, a pair steps down and up (a selection wraps).
    pub fn slots(self) -> usize {
        match self {
            Self::Toggle | Self::Button => 1,
            Self::Number | Self::Slider | Self::Selection => 2,
            Self::Readout | Self::Text | Self::Unknown => 0,
        }
    }
}

/// A number or selection committed explicitly, not on edit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Apply {
    Set,
    Add,
}

#[derive(Default, Debug, PartialEq)]
pub struct Args {
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    /// A selection can start unselected (-1); that sentinel is never sent.
    pub initial: Option<f64>,
    pub options: Vec<String>,
    /// Ordered numeric choices, one per label. Empty for positional selections.
    pub presets: Vec<f64>,
    pub button: Option<Apply>,
    /// What a button cheat sends when pressed.
    pub pressed: f64,
    /// Each value is a write the game then owns, not a state: no rest to go back to, never kept or reset.
    pub once: bool,
    /// The source never lets its value come back at the next run, even when the user keeps mods.
    pub unkept: bool,
    /// The most a text holds: characters, or bytes when `bytes`.
    pub size: Option<u32>,
    /// A text of hex bytes, `??` for one left as it is.
    pub bytes: bool,
}

impl Args {
    pub fn option_value(&self, index: usize) -> Option<f64> {
        self.options.get(index)?;
        if self.presets.is_empty() { Some(index as f64) } else { self.presets.get(index).copied() }
    }

    pub fn option_index(&self, value: f64) -> Option<usize> {
        if self.presets.is_empty() {
            let index = value as usize;
            return (index < self.options.len() && value == index as f64).then_some(index);
        }
        self.presets.iter().position(|&preset| preset == value)
    }

    /// Never panics: trainers may send `min > max`.
    pub fn clamp(&self, value: f64) -> f64 {
        value.max(self.min.unwrap_or(f64::MIN)).min(self.max.unwrap_or(f64::MAX))
    }

    /// What a number or a slider moves by: trainers may send none, zero or less.
    pub fn stride(&self) -> f64 {
        self.step.filter(|step| *step > 0.).unwrap_or(1.)
    }
}
