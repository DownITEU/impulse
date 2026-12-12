//! How the window lays out the game list and the panels.

use serde::{Deserialize, Serialize};

/// The leading item of a sidebar row.
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lead {
    Number,
    #[default]
    Thumbnail,
}

/// How a sidebar row shows its game's trainers while two or more engines are on.
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Badges {
    /// Words under the name, in taller rows.
    #[default]
    Text,
    /// A dot each in the row's corner.
    Dots,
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
