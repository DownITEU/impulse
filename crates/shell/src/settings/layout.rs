//! How the window lays out the game list and the panels.

use i18n::Key;
use serde::{Deserialize, Serialize};

use crate::ui::key;

/// The leading item of a sidebar row.
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lead {
    Number,
    #[default]
    Thumbnail,
}

/// How a sidebar row shows its game's trainers while two or more engines are on, and its run.
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Badges {
    /// No marks at all.
    Hidden,
    /// Words under the name, in taller rows.
    #[default]
    Text,
    /// A dot each in the row's corner.
    Dots,
}

impl Badges {
    /// The choices as menus list them.
    pub const CHOICES: [(Key, Self); 3] =
        [(key::BADGES_HIDDEN, Self::Hidden), (key::BADGES_DOTS, Self::Dots), (key::BADGES_TEXT, Self::Text)];
}

/// The game list's order within each section.
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Sort {
    /// The last run that went live first; games never played after the rest, by name.
    LastPlayed,
    /// The most time live first.
    MostPlayed,
    #[default]
    Name,
    NameDescending,
}

impl Sort {
    pub const CHOICES: [(Key, Self); 4] = [
        (key::LIBRARY_SORT_PLAYED, Self::LastPlayed),
        (key::LIBRARY_SORT_MOST, Self::MostPlayed),
        (key::LIBRARY_SORT_NAME, Self::Name),
        (key::LIBRARY_SORT_NAME_BACK, Self::NameDescending),
    ];
}

/// Where the map and session panels sit.
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Panels {
    /// In a row over the cheat list.
    #[default]
    Top,
    /// In a column beside it.
    Side,
}
