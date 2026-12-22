//! `games.json`: what the user keeps about a game, the star and the play time, and about its trainer, the mods a
//! run starts with, their collections, the pins and the folded sections.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::LazyLock,
};

use model::{Ref, TrainerVersion};
use serde::{Deserialize, Serialize};

use crate::{
    library::GameId,
    storage::{BEFORE_MOVES, Paths, Stored},
};

/// Cheat values by cheat id.
pub type Values = BTreeMap<String, f64>;
/// A collection name's most characters.
pub const NAME_LENGTH: usize = 24;
/// Most collections kept per trainer so `games.json` and remote views stay bounded.
pub const COLLECTIONS_LIMIT: usize = 32;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Collection {
    pub name: String,
    /// A key of `collections::ICONS`.
    pub icon: String,
    pub mods: Values,
}

impl Collection {
    /// `mods` named `name`, trimmed and cut at `NAME_LENGTH`; `None` without a name or a mod.
    pub fn new(name: &str, icon: &str, mods: Values) -> Option<Self> {
        let name: String = name.trim().chars().take(NAME_LENGTH).collect();
        (!name.is_empty() && !mods.is_empty()).then(|| Self { name, icon: icon.to_owned(), mods })
    }
}

/// A trainer's release the user chose, in place of the one that fits the build.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReleasePick {
    /// Its `TrainerVersion::id`.
    pub id: String,
    /// The newest release's date when it was chosen: a newer one ends the choice.
    newest: Option<String>,
}

impl ReleasePick {
    /// The one at `at` in `releases`, newest first; the offer's `revision` may know a newer one than the list.
    pub fn new(releases: &[TrainerVersion], at: usize, revision: Option<&str>) -> Option<Self> {
        let newest = releases.first().and_then(|release| release.released.as_deref()).max(revision);
        Some(Self { id: releases.get(at)?.id.clone(), newest: newest.map(str::to_owned) })
    }

    pub fn outdated(&self, revision: Option<&str>) -> bool {
        revision > self.newest.as_deref()
    }
}

/// How a game's overlay shows: inside its picture, as a window over it, or not at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayMode {
    InGame,
    Over,
    Off,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GameProfile {
    pub favorite: bool,
    /// Off the game list, starred or not; a search still finds it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// Runs that went live.
    pub sessions: u32,
    /// Seconds live: in all runs, and in the last one.
    pub played: u64,
    pub last: u64,
    /// When the last run went live, in seconds since the Unix epoch; 0 never.
    pub played_at: u64,
    /// The overlay drawn inside this game (IN-GAME) or not (OVER THE GAME); `None`: the app's choice. `overlay`.
    #[serde(skip_serializing_if = "Option::is_none")]
    overlay_in_game: Option<bool>,
    /// No overlay for this game (OFF), whatever the mode.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    overlay_off: bool,
    /// The game's own hotkeys switch; `None`: the app's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hotkeys: Option<bool>,
    /// Game units added to the height of a map's teleports (TELEPORT HEIGHT); `None` is 0.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub teleport_lift: Option<f64>,
    /// The map its maps open on, the one the user picked last, as `source:id`.
    #[serde(skip_serializing_if = "Option::is_none")]
    map: Option<String>,
    /// The release chosen of each trainer it used.
    #[serde(with = "crate::storage::by_ref", skip_serializing_if = "HashMap::is_empty")]
    pub releases: HashMap<Ref, ReleasePick>,
    /// The source's game it showed as when starred: a favorite's while its install is gone.
    #[serde(skip_serializing_if = "Option::is_none")]
    record: Option<String>,
}

impl GameProfile {
    /// The game's own overlay mode; `None`: the app's.
    pub fn overlay(&self) -> Option<OverlayMode> {
        match (self.overlay_off, self.overlay_in_game) {
            (true, _) => Some(OverlayMode::Off),
            (false, in_game) => in_game.map(|in_game| if in_game { OverlayMode::InGame } else { OverlayMode::Over }),
        }
    }

    /// Counts a play at `now` (Unix seconds).
    pub fn opened(&mut self, now: u64) {
        self.sessions += 1;
        self.played_at = now;
    }

    /// Keeps a run's `secs` live.
    pub fn closed(&mut self, secs: u64) {
        self.played += secs;
        self.last = secs;
    }

    pub fn map(&self) -> Option<Ref> {
        Ref::parse(self.map.as_deref()?)
    }

    pub fn set_map(&mut self, map: &Ref) {
        self.map = Some(map.to_string());
    }

    /// Stars or unstars the game, shown as `record` while not listed.
    pub fn toggle_favorite(&mut self, record: Option<&Ref>) {
        self.favorite = !self.favorite;
        if let Some(record) = record.filter(|_| self.favorite) {
            self.record = Some(record.to_string());
        }
    }

    /// Takes in `other`, kept under another id of the same game: counts add up, its choices fill those not made.
    fn absorb(&mut self, other: GameProfile) {
        self.favorite |= other.favorite;
        self.hidden |= other.hidden;
        self.sessions += other.sessions;
        self.played += other.played;
        self.played_at = self.played_at.max(other.played_at);
        if self.last == 0 {
            self.last = other.last;
        }
        if self.overlay().is_none() {
            self.set_overlay(other.overlay());
        }
        self.hotkeys = self.hotkeys.or(other.hotkeys);
        self.teleport_lift = self.teleport_lift.or(other.teleport_lift);
        self.map = self.map.take().or(other.map);
        for (trainer, pick) in other.releases {
            self.releases.entry(trainer).or_insert(pick);
        }
        self.record = self.record.take().or(other.record);
    }

    pub fn set_overlay(&mut self, mode: Option<OverlayMode>) {
        self.overlay_off = mode == Some(OverlayMode::Off);
        self.overlay_in_game = match mode {
            Some(OverlayMode::InGame) => Some(true),
            Some(OverlayMode::Over) => Some(false),
            Some(OverlayMode::Off) | None => None,
        };
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModLayout {
    #[default]
    Auto,
    List,
    #[serde(alias = "dense")]
    Table,
}

impl ModLayout {
    pub fn resolve(self, total: usize) -> Self {
        match (self, total) {
            (Self::Auto, 80..) => Self::Table,
            (Self::Auto, _) => Self::List,
            _ => self,
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TrainerProfile {
    pub layout: ModLayout,
    /// Until explicitly chosen, only List is numbered.
    pub numbers: Option<bool>,
    /// The list is on its Pinned tab.
    pub pinned_only: bool,
    /// A run starts with `values` set.
    pub save_mods: bool,
    /// What the last run left on.
    pub values: Values,
    pub collections: Vec<Collection>,
    /// Cheat ids; `None` until the user pins or unpins: the source's pins.
    pub pinned: Option<BTreeSet<String>>,
    /// Section and group ids.
    pub folded: BTreeSet<String>,
    /// v1's folded sections, by printed title: a sheet turns the ones it has into ids.
    pub folded_labels: BTreeSet<String>,
    /// The user folded or unfolded one: a big trainer's default folds no longer apply.
    pub folds_chosen: bool,
    /// Section ids the list hides; their hotkeys still fire.
    pub hidden: BTreeSet<String>,
}

impl TrainerProfile {
    /// A trainer's before the user keeps anything.
    pub fn blank() -> &'static Self {
        &BLANK_TRAINER
    }

    /// The mods a run starts with, as kept; `None` unless the trainer saves them.
    pub fn saved(&self) -> Option<&Values> {
        self.save_mods.then_some(&self.values)
    }

    /// Keeps what a run `left` on, asked for only when the trainer saves mods.
    pub fn keep(&mut self, left: impl FnOnce() -> Values) {
        if self.save_mods {
            self.values = left();
        }
    }

    /// Adds `collection`, or updates `was` in place; `false` when adding past `COLLECTIONS_LIMIT`.
    pub fn keep_collection(&mut self, was: Option<&Collection>, collection: Collection) -> bool {
        match was {
            Some(was) => {
                if let Some(kept) = self.collections.iter_mut().find(|kept| *kept == was) {
                    (kept.name, kept.icon) = (collection.name, collection.icon);
                }
                true
            }
            None if self.collections.len() < COLLECTIONS_LIMIT => {
                self.collections.push(collection);
                true
            }
            None => false,
        }
    }
}

static BLANK_GAME: LazyLock<GameProfile> = LazyLock::new(GameProfile::default);
static BLANK_TRAINER: LazyLock<TrainerProfile> = LazyLock::new(TrainerProfile::default);

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    games: HashMap<GameId, GameProfile>,
    #[serde(with = "crate::storage::by_ref")]
    trainers: HashMap<Ref, TrainerProfile>,
}

pub struct Profiles {
    kept: Stored<Kept>,
}

impl Profiles {
    pub fn load(paths: &Paths) -> Self {
        Self { kept: Stored::load(paths.games()) }
    }

    pub fn game(&self, game: &GameId) -> &GameProfile {
        self.kept.games.get(game).unwrap_or(&BLANK_GAME)
    }

    pub fn trainer(&self, trainer: &Ref) -> &TrainerProfile {
        self.kept.trainers.get(trainer).unwrap_or(&BLANK_TRAINER)
    }

    /// Forgets what the user kept of `trainer`: pins, collections, values.
    pub fn forget_trainer(&mut self, trainer: &Ref) {
        if self.kept.trainers.contains_key(trainer) {
            self.kept.edit(|kept| kept.trainers.remove(trainer));
        }
    }

    /// The games the user starred, installed or not, in no order, each with the record it shows as while not listed.
    pub fn favorites(&self) -> impl Iterator<Item = (&GameId, Option<Ref>)> {
        let record = |id: &GameId, profile: &GameProfile| id.as_record().or_else(|| Ref::parse(profile.record.as_deref()?));
        self.kept.games.iter().filter(|(_, profile)| profile.favorite).map(move |(id, profile)| (id, record(id, profile)))
    }

    /// The games the user hid, in no order.
    pub fn hidden(&self) -> impl Iterator<Item = &GameId> {
        self.kept.games.iter().filter(|(_, game)| game.hidden).map(|(id, _)| id)
    }

    /// Each game Impulse ran, in no order: when its last run went live and its seconds live.
    pub fn played(&self) -> impl Iterator<Item = (&GameId, (u64, u64))> {
        self.kept.games.iter().filter(|(_, game)| game.sessions > 0).map(|(id, game)| (id, (game.played_at, game.played)))
    }

    /// Takes each game to the row its key moved to (`Library::moved_to`), merged in key order with what the row has;
    /// whether one moved.
    pub fn moved(&mut self, moved_to: impl Fn(&GameId) -> Option<GameId>) -> bool {
        let mut moves: Vec<(GameId, GameId)> = self.kept.games.keys().filter_map(|key| Some((key.clone(), moved_to(key)?))).collect();
        if moves.is_empty() {
            return false;
        }
        moves.sort();
        self.kept.keep_copy(BEFORE_MOVES);
        self.kept.edit(|kept| {
            for (from, to) in moves {
                if let Some(mut profile) = kept.games.remove(&from) {
                    if let Some(record) = from.as_record() {
                        profile.record.get_or_insert_with(|| record.to_string());
                    }
                    kept.games.entry(to).or_default().absorb(profile);
                }
            }
        });
        true
    }

    /// Changes a game's profile and saves.
    pub fn edit_game<R>(&mut self, game: &GameId, change: impl FnOnce(&mut GameProfile) -> R) -> R {
        self.kept.edit(|kept| change(kept.games.entry(game.clone()).or_default()))
    }

    /// Changes a trainer's profile and saves.
    pub fn edit_trainer<R>(&mut self, trainer: &Ref, change: impl FnOnce(&mut TrainerProfile) -> R) -> R {
        self.kept.edit(|kept| change(kept.trainers.entry(trainer.clone()).or_default()))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use model::SourceId;

    use super::*;
    use crate::storage::migrate;

    #[test]
    fn a_v1_profile_splits_into_its_game_and_trainer_and_survives_a_reload() {
        let dir = std::env::temp_dir().join(format!("impulse-profiles-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let paths = Paths::new(dir.clone());
        fs::write(paths.games(), br#"{"old":{"favorite":true,"save_mods":true,"folded":["PLAYER"]}}"#).unwrap();
        migrate(&paths, &SourceId::new("s").unwrap());
        let (old, trainer) = (GameId::record(&Ref::parse("s:old").unwrap()), Ref::parse("s:old").unwrap());
        let mut profiles = Profiles::load(&paths);
        assert!(profiles.game(&old).favorite && profiles.trainer(&trainer).save_mods);
        assert!(profiles.trainer(&trainer).folded_labels.contains("PLAYER") && profiles.trainer(&trainer).pinned.is_none());
        let new = GameId::record(&Ref::parse("s:new").unwrap());
        assert!(!profiles.game(&new).favorite);
        profiles.edit_game(&new, |game| game.sessions += 1);
        profiles.edit_trainer(&trainer, |trainer| {
            trainer.collections.push(Collection {
                name: "Boss".to_owned(),
                icon: "skull".to_owned(),
                mods: Values::from([("a".to_owned(), 1.)]),
            });
        });
        let back = Profiles::load(&paths);
        assert!(back.game(&old).favorite && back.game(&new).sessions == 1);
        assert_eq!(back.trainer(&trainer).collections[0].mods["a"], 1.);

        let mut capped = TrainerProfile::default();
        let item = |name: &str| Collection::new(name, "skull", Values::from([("a".to_owned(), 1.)])).unwrap();
        for at in 0..COLLECTIONS_LIMIT {
            assert!(capped.keep_collection(None, item(&format!("c{at}"))));
        }
        assert!(!capped.keep_collection(None, item("extra")));
        assert_eq!(capped.collections.len(), COLLECTIONS_LIMIT);
        let first = capped.collections[0].clone();
        assert!(capped.keep_collection(Some(&first), item("renamed")));
        assert_eq!(capped.collections[0].name, "renamed");

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn games_kept_by_records_merge_into_their_row_and_a_star_keeps_its_record() {
        let dir = std::env::temp_dir().join(format!("impulse-profiles-moved-{}", std::process::id()));
        let paths = Paths::new(dir.clone());
        let record = |id: &str| GameId::record(&Ref::parse(id).unwrap());
        let row = GameId::parse("store:steam:1@c:\\g").unwrap();
        let mut profiles = Profiles::load(&paths);
        let map = Ref::parse("m:isle").unwrap();
        profiles.edit_game(&record("s:1"), |game| (game.sessions, game.played, game.last, game.teleport_lift) = (2, 60, 10, Some(1.)));
        profiles.edit_game(&record("s:2"), |game| game.set_map(&map));
        profiles.edit_game(&record("s:2"), |game| {
            (game.favorite, game.sessions, game.played, game.last, game.teleport_lift) = (true, 1, 5, 5, Some(2.));
            game.set_overlay(Some(OverlayMode::Off));
        });
        profiles.edit_game(&record("s:3"), |game| game.favorite = true);
        // An install that moved: its game goes to the new folder's row, read as no record.
        let (old, new) = (GameId::parse("store:steam:4@c:\\old").unwrap(), GameId::parse("store:steam:4@d:\\new").unwrap());
        profiles.edit_game(&old, |game| (game.favorite, game.hidden) = (true, true));
        let moved_to = |key: &GameId| match key.as_record() {
            Some(of) => (of.id() != "3").then(|| row.clone()),
            None => (*key == old).then(|| new.clone()),
        };
        assert!(profiles.moved(moved_to));
        assert!(profiles.game(&record("s:3")).favorite, "a record no row holds stays");
        assert!(profiles.game(&new).favorite && profiles.game(&new).record.is_none() && !profiles.game(&old).favorite);
        let moved = Profiles::load(&paths);
        assert_eq!(moved.hidden().collect::<Vec<_>>(), [&new]);
        let game = moved.game(&row);
        assert_eq!((game.favorite, game.sessions, game.played, game.last, game.teleport_lift), (true, 3, 65, 10, Some(1.)));
        assert_eq!((game.overlay(), game.map()), (Some(OverlayMode::Off), Some(map)));
        let favorites: HashMap<_, _> = moved.favorites().map(|(id, record)| (id.clone(), record)).collect();
        assert_eq!(favorites[&row], Ref::parse("s:1"), "the first record's, in key order");
        assert!(paths.games().with_extension("v2.json").exists());

        let mut starred = GameProfile::default();
        starred.toggle_favorite(Ref::parse("s:9").as_ref());
        assert_eq!((starred.favorite, starred.record.as_deref()), (true, Some("s:9")));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_chosen_release_is_kept_until_a_newer_one_than_the_user_saw() {
        let release = |id: &str, date: &str| TrainerVersion { id: id.into(), released: Some(date.into()), cheats: 1, builds: Vec::new() };
        let (old, seen, new) = ("2026-11-05T23:23:32Z", "2026-11-22T19:12:07Z", "2026-12-01T00:00:00Z");
        let releases = [release("2", seen), release("1", old)];
        let pick = ReleasePick::new(&releases, 1, Some(old)).unwrap();
        assert!(!pick.outdated(Some(old)) && !pick.outdated(Some(seen)), "the catalog catching up with the list ends nothing");
        assert!(pick.outdated(Some(new)) && !pick.outdated(None));
        assert!(!ReleasePick::new(&releases, 1, Some(new)).unwrap().outdated(Some(new)), "a list older than the catalog");
        assert_eq!(ReleasePick::new(&releases, 2, None), None);

        let trainer = Ref::parse("s:1").unwrap();
        let kept = GameProfile { releases: HashMap::from([(trainer.clone(), pick.clone())]), ..Default::default() };
        let back: GameProfile = serde_json::from_str(&serde_json::to_string(&kept).unwrap()).unwrap();
        let mut row = GameProfile::default();
        assert!(!serde_json::to_string(&row).unwrap().contains("releases"));
        row.absorb(back);
        assert_eq!(row.releases[&trainer], pick, "kept through a restart and a move");
    }

    #[test]
    fn a_game_counts_each_run_and_its_time() {
        let mut game = GameProfile::default();
        game.opened(100);
        game.closed(30);
        game.opened(200);
        game.closed(12);
        assert_eq!((game.sessions, game.played, game.last, game.played_at), (2, 42, 12, 200));
    }

    #[test]
    fn one_game_history_serves_trainers_with_their_own_save_settings() {
        let values = |value| Values::from([("a".to_owned(), value)]);
        let mut on = TrainerProfile { save_mods: true, values: values(1.), ..Default::default() };
        let mut off = TrainerProfile { values: values(2.), ..Default::default() };
        let mut game = GameProfile::default();
        game.opened(5);
        assert_eq!(on.saved(), Some(&values(1.)));
        assert!(off.saved().is_none());
        on.keep(|| values(3.));
        off.keep(|| panic!("saving is off"));
        game.closed(20);
        assert_eq!((game.sessions, game.played, game.last), (1, 20, 20));
        assert_eq!((on.values, off.values), (values(3.), values(2.)));
    }

    #[test]
    fn a_game_keeps_its_own_overlay_mode_and_writes_none_without_one() {
        let mut earlier: GameProfile = serde_json::from_str(r#"{"favorite":true}"#).unwrap();
        assert_eq!(earlier.overlay(), None);
        assert!(!serde_json::to_string(&earlier).unwrap().contains("overlay"));
        for mode in [OverlayMode::InGame, OverlayMode::Over, OverlayMode::Off] {
            earlier.set_overlay(Some(mode));
            let back: GameProfile = serde_json::from_str(&serde_json::to_string(&earlier).unwrap()).unwrap();
            assert_eq!(back.overlay(), Some(mode));
        }
        earlier.set_overlay(None);
        assert!(!serde_json::to_string(&earlier).unwrap().contains("overlay"));
    }

    #[test]
    fn a_mode_kept_before_off_existed_reads_as_it_was() {
        let over: GameProfile = serde_json::from_str(r#"{"overlay_in_game":false}"#).unwrap();
        assert_eq!(over.overlay(), Some(OverlayMode::Over));
    }
}
