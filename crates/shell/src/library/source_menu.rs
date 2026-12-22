//! The hero's `⋯`: switches the open game's sources.

use client::{
    Load,
    library::{
        Game, GameId,
        sources::{Entry, GAME_SETTINGS, Label, entries},
    },
};
use gpui_kit::{App, Entity, SharedString, Window};
use i18n::{Arg, Key};
use model::TrainerVersion;

use super::{GamePicker, Library, importing::import, picker::pick_exe, tables::remove_from_game};
use crate::ui::{
    assets::Icon,
    key,
    text::{t, text, tf},
};

/// The rows in display order; the source in use and where the engine's group starts, unless a run holds the game.
pub struct SourceMenu {
    rows: Vec<(Entry, Label)>,
    pub current: Option<usize>,
    pub engine: Option<usize>,
}

impl SourceMenu {
    pub fn has(&self, entry: &Entry) -> bool {
        self.rows.iter().any(|(action, _)| action == entry)
    }

    /// What each row does, its caption and icon. `hidden`: the game is off the list, so its row puts it back.
    pub fn rows(self, hidden: bool, cx: &App) -> impl Iterator<Item = (Entry, SharedString, &'static str)> {
        self.rows.into_iter().map(move |(entry, label)| {
            let (caption, icon) = option(&label, hidden, cx);
            (entry, caption, icon)
        })
    }
}

pub fn source_options(library: &Library, game: &Game, held: bool) -> SourceMenu {
    if held && library.held(&game.id) {
        return SourceMenu { rows: GAME_SETTINGS.into(), current: None, engine: None };
    }
    let import =
        game.engine.as_ref().and_then(|engine| library.import_kind(engine)).map(|(source, kind)| (source.clone(), kind.name.clone()));
    let (mut rows, current, engine) = entries(game, import.as_ref());
    if held {
        rows.drain(..engine - GAME_SETTINGS.len());
        return SourceMenu { rows, current: None, engine: None };
    }
    SourceMenu { rows, current: Some(current), engine: Some(engine) }
}

/// The caption and icon of the command that hides a game, or shows a `hidden` one.
pub fn hide_face(hidden: bool) -> (Key, &'static str) {
    if hidden { (key::PAGE_UNHIDE, Icon::Eye.path()) } else { (key::PAGE_HIDE, Icon::EyeOff.path()) }
}

fn option(label: &Label, hidden: bool, cx: &App) -> (SharedString, &'static str) {
    match label {
        Label::Store(store) => (store.clone().into(), Icon::Drive.path()),
        Label::Exe(file) => (tf(cx, key::LIBRARY_SOURCE_EXE, &[("file", Arg::Str(file))]), Icon::File.path()),
        Label::Add => (t(cx, key::LIBRARY_SOURCE_ADD), Icon::File.path()),
        Label::Change => (t(cx, key::LIBRARY_SOURCE_CHANGE), Icon::Edit.path()),
        Label::Remove => (t(cx, key::LIBRARY_SOURCE_REMOVE), Icon::Minus.path()),
        Label::Trainer => (t(cx, key::LIBRARY_SOURCE_TRAINER), Icon::Replace.path()),
        Label::OwnTrainer => (t(cx, key::LIBRARY_SOURCE_OWN_TRAINER), Icon::Undo.path()),
        Label::Import(name) => (tf(cx, key::LIBRARY_SOURCE_IMPORT, &[("name", Arg::Str(&text(cx, name)))]), Icon::FileImport.path()),
        Label::Unimport => (t(cx, key::PAGE_TABLE_REMOVE), Icon::Minus.path()),
        Label::Version => (t(cx, key::LIBRARY_SOURCE_VERSION), Icon::Clock.path()),
        Label::Overlay => (t(cx, key::PAGE_OVERLAY_MODE), Icon::Layers.path()),
        Label::Hotkeys => (t(cx, key::PAGE_HOTKEYS), Icon::Keyboard.path()),
        Label::Hide => {
            let (caption, icon) = hide_face(hidden);
            (t(cx, caption), icon)
        }
    }
}

/// A Version row: its date, then its mod count.
type Release = (SharedString, Option<SharedString>);

/// Only a release matching the displayed sheet can supply the Version menu's check and caption.
pub fn version_rows(
    releases: Option<&Load<Vec<TrainerVersion>>>,
    shown: Option<&str>,
    cx: &App,
) -> (Vec<Release>, Option<usize>, Option<SharedString>) {
    let note = |key| (vec![(t(cx, key), None)], None, None);
    match releases {
        None | Some(Load::Pending) => note(key::LIBRARY_VERSION_LOADING),
        Some(Load::Failed(_)) => note(key::LIBRARY_VERSION_NONE),
        Some(Load::Ready(releases)) if releases.is_empty() => note(key::LIBRARY_VERSION_NONE),
        Some(Load::Ready(releases)) => {
            let mut current = None;
            let mut caption = None;
            let mut rows = Vec::with_capacity(releases.len());
            for (at, release) in releases.iter().enumerate() {
                let day = release.released.as_deref().map(|date| date.get(..10).unwrap_or(date)).filter(|day| !day.is_empty());
                let label = match (at, day) {
                    (0, Some(day)) => tf(cx, key::LIBRARY_VERSION_NEWEST, &[("date", Arg::Str(day))]),
                    (0, None) => t(cx, key::LIBRARY_VERSION_CURRENT_LATEST),
                    (_, Some(day)) => day.into(),
                    (_, None) => t(cx, key::LIBRARY_VERSION_UNDATED),
                };
                rows.push((label, Some(tf(cx, key::TRAINER_MODS, &[("count", Arg::Num(release.cheats.into()))]))));
                if current.is_none() && Some(release.id.as_str()) == shown {
                    current = Some(at);
                    caption = match at {
                        0 => Some(t(cx, key::LIBRARY_VERSION_CURRENT_LATEST)),
                        _ => day.map(SharedString::from),
                    };
                }
            }
            (rows, current, caption)
        }
    }
}

pub fn pick_source(library: &Entity<Library>, picker: &Entity<GamePicker>, id: GameId, entry: Entry, window: &mut Window, cx: &mut App) {
    match entry {
        Entry::Use(true) => library.update(cx, |library, cx| library.switch(&id, cx)),
        Entry::Pick => {
            let (exe, library) = (pick_exe(cx), library.downgrade());
            cx.spawn(async move |cx| {
                if let Some(exe) = exe.await {
                    library.update(cx, |library, cx| library.pick(id, exe, None, cx)).ok();
                }
            })
            .detach();
        }
        Entry::Forget => library.update(cx, |library, cx| library.forget(&id, cx)),
        Entry::Trainer => picker.update(cx, |picker, cx| picker.trainer(&id, window, cx)),
        Entry::OwnTrainer => {
            library.update(cx, |library, cx| library.set_trainer(&id, None, cx));
        }
        Entry::Import(source) => import(library, Some(id), source, None, cx),
        Entry::Unimport => {
            let trainer = library.read(cx).game(&id).and_then(|game| Some(game.trainer_from()?.offer.id.clone()));
            if let Some(trainer) = trainer {
                remove_from_game(library, &id, &trainer, window, cx);
            }
        }
        Entry::Use(false) | Entry::Version | Entry::Overlay | Entry::Hotkeys | Entry::Hide => {}
    }
}
