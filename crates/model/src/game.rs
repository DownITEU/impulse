use std::path::PathBuf;

use crate::{AntiCheat, Art, EngineId, MapOffer, Origin, Ref, StoreId};

/// A game a source knows; the store releases of one title are separate games.
#[derive(Clone)]
pub struct Game {
    pub id: Ref,
    /// Shared by one title's store releases.
    pub title_id: String,
    pub name: String,
    /// The title's other names, for a search.
    pub terms: Vec<String>,
    pub store_ids: Vec<StoreId>,
    /// The record's pages in its store, an app's link or a web one; remote data.
    pub purchase: Vec<String>,
    /// The executable, relative to the install, whose PE timestamp is the build.
    pub exe: Option<String>,
    /// One per `standalone:` store id.
    pub standalone: Vec<Standalone>,
    /// The application a package's start opens, by its `uwp:` store id, when the source names one; remote data.
    pub package_apps: Vec<(StoreId, String)>,
    /// A wide picture, then a small one.
    pub cover: Option<String>,
    pub thumbnail: Option<String>,
    /// The title's maps, the first one first.
    pub maps: Vec<MapOffer>,
    pub trainer: Option<Offer>,
}

/// Where to find a game no store knows.
#[derive(Clone)]
pub struct Standalone {
    pub store_id: String,
    /// Relative to a located folder; its presence confirms the install.
    pub launcher: String,
    pub locators: Vec<Locator>,
}

#[derive(Clone)]
pub enum Locator {
    Directory(String),
    /// `HIVE\key\path\ValueName`
    RegistryValue(String),
    /// A key under `...\CurrentVersion\Uninstall`, whose `InstallLocation` is read.
    UninstallKey(String),
}

/// What the game list knows about a trainer before it is opened.
#[derive(Clone, PartialEq)]
pub struct Offer {
    /// Who supplied it.
    pub id: Ref,
    /// What runs it.
    pub engine: EngineId,
    pub cheats: u32,
    /// The game builds it supports; `None`: it names none, so no build is checked.
    pub builds: Option<Vec<u32>>,
    /// Changes whenever the trainer does. With a history (`Trainers::versions`) it is the newest release's date, as
    /// `TrainerVersion::released` has it.
    pub revision: Option<String>,
    /// Its source gave it up: newer builds of the game get no update.
    pub retired: bool,
}

/// An installed app as its launcher records it, or an executable the user picked: local, of no source.
#[derive(Clone, Debug, PartialEq)]
pub struct Install {
    pub origin: Origin,
    /// Other ids the launcher gives the same install.
    pub aliases: Vec<StoreId>,
    pub location: PathBuf,
    /// Other folders its process may run from.
    pub alternates: Vec<PathBuf>,
    /// The launcher's own name for it, as spelled there.
    pub label: Option<String>,
    pub kind: AppKind,
    /// The start executable, relative to `location`, when the launcher names one.
    pub exe: Option<String>,
    /// The launcher's own pictures of it.
    pub art: Art,
    /// Sorted, without repeats.
    pub anti_cheat: Vec<AntiCheat>,
}

impl Install {
    /// A game at `location`, nothing else known yet.
    pub fn new(origin: Origin, location: PathBuf) -> Self {
        Self {
            origin,
            location,
            aliases: Vec::new(),
            alternates: Vec::new(),
            label: None,
            kind: AppKind::Game,
            exe: None,
            art: Art::default(),
            anti_cheat: Vec::new(),
        }
    }
}

/// What a launcher says an app is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppKind {
    #[default]
    Game,
    /// A tool, redistributable, runtime, DLC or application.
    Extra,
}

/// What a source's game reads of an install: a run's build and start.
#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    pub record: Ref,
    /// Its version file's; `None` when it could not be read.
    pub build: Option<u32>,
    /// The package application to start, its game's `package_apps` entry for the install's origin.
    pub app: Option<String>,
    /// The launcher that recorded the record at the install's folder, when not the install's own: it starts the game.
    pub via: Option<StoreId>,
}
