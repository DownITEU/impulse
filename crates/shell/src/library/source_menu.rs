//! The hero's `⋯`: switches the open game's sources.

use std::path::PathBuf;

use client::{
    Load,
    library::{
        Game, GameId,
        sources::{Entry, Label, entries},
    },
};
use gpui_kit::{App, Context, Entity, FileFilter, PathPromptOptions, SharedString, Window};
use i18n::Arg;
use model::{SourceId, TrainerVersion};

use super::{
    GamePicker, Library,
    picker::{picked_file, prompt},
    tables::remove_from_game,
};
use crate::ui::{
    key,
    text::{t, text, tf},
};

/// The `⋯` menu of a game: its options, each row's action, the source in use and where the engine's group starts.
pub struct SourceMenu {
    pub options: Vec<SharedString>,
    pub actions: Vec<Entry>,
    pub current: usize,
    pub engine: usize,
}

impl SourceMenu {
    pub fn at(&self, entry: &Entry) -> Option<usize> {
        self.actions.iter().position(|action| action == entry)
    }
}

pub fn source_options(library: &Library, game: &Game, cx: &App) -> SourceMenu {
    let import =
        game.engine.as_ref().and_then(|engine| library.import_kind(engine)).map(|(source, kind)| (source.clone(), kind.name.clone()));
    let (entries, current, engine) = entries(game, import.as_ref());
    let (actions, labels): (Vec<_>, Vec<_>) = entries.into_iter().unzip();
    SourceMenu { options: labels.iter().map(|label| caption(label, cx)).collect(), actions, current, engine }
}

fn caption(label: &Label, cx: &App) -> SharedString {
    match label {
        Label::Store(store) => store.clone().into(),
        Label::Exe(file) => tf(cx, key::LIBRARY_SOURCE_EXE, &[("file", Arg::Str(file))]),
        Label::Add => t(cx, key::LIBRARY_SOURCE_ADD),
        Label::Change => t(cx, key::LIBRARY_SOURCE_CHANGE),
        Label::Remove => t(cx, key::LIBRARY_SOURCE_REMOVE),
        Label::Trainer => t(cx, key::LIBRARY_SOURCE_TRAINER),
        Label::OwnTrainer => t(cx, key::LIBRARY_SOURCE_OWN_TRAINER),
        Label::Import(name) => tf(cx, key::LIBRARY_SOURCE_IMPORT, &[("name", Arg::Str(&text(cx, name)))]),
        Label::Unimport => t(cx, key::PAGE_TABLE_REMOVE),
        Label::Version => t(cx, key::LIBRARY_SOURCE_VERSION),
        Label::Overlay => t(cx, key::PAGE_OVERLAY),
    }
}

/// The Version row's list: each release's day and mods, the newest marked; and the one shown, if listed.
pub fn version_rows(releases: Option<&Load<Vec<TrainerVersion>>>, shown: Option<&str>, cx: &App) -> (Vec<SharedString>, Option<usize>) {
    let note = |key| (vec![t(cx, key)], None);
    match releases {
        None | Some(Load::Pending) => note(key::LIBRARY_VERSION_LOADING),
        Some(Load::Failed(_)) => note(key::LIBRARY_VERSION_NONE),
        Some(Load::Ready(releases)) if releases.is_empty() => note(key::LIBRARY_VERSION_NONE),
        Some(Load::Ready(releases)) => {
            let row = |(at, release): (usize, &TrainerVersion)| {
                let day = release.released.as_deref().map_or("", |date| date.get(..10).unwrap_or(date));
                let key = if at == 0 { key::LIBRARY_VERSION_LATEST } else { key::LIBRARY_VERSION_ROW };
                tf(cx, key, &[("date", Arg::Str(day)), ("count", Arg::Num(release.cheats.into()))])
            };
            let current = releases.iter().position(|release| Some(release.id.as_str()) == shown);
            (releases.iter().enumerate().map(row).collect(), current)
        }
    }
}

pub fn pick_source(library: &Entity<Library>, picker: &Entity<GamePicker>, id: GameId, entry: Entry, window: &mut Window, cx: &mut App) {
    match entry {
        Entry::Use(true) => library.update(cx, |library, cx| library.switch(&id, cx)),
        Entry::Pick => {
            let (paths, library) = (prompt(cx), library.downgrade());
            cx.spawn(async move |cx| {
                if let Some(exe) = picked_file(paths).await {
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
            let trainer = library.read(cx).game(&id).and_then(|game| Some(game.trainer_from.as_ref()?.offer.id.clone()));
            if let Some(trainer) = trainer {
                remove_from_game(library, &id, &trainer, window, cx);
            }
        }
        Entry::Use(false) | Entry::Version | Entry::Overlay => {}
    }
}

/// Imports `file` (asked for when `None`) through `source` as `id`'s trainer (as no game's for `None`); its dialog
/// tells how it goes. Nothing once `source` is gone.
pub fn import(library: &Entity<Library>, id: Option<GameId>, source: SourceId, file: Option<PathBuf>, cx: &mut App) {
    if let Some(file) = file {
        library.update(cx, |library, cx| library.import(id, &source, file, cx));
        return;
    }
    pick_file(library, &source.clone(), move |library, file, cx| library.import(id, &source, file, cx), cx);
}

/// The file picker on `source`'s kind of file, then `then` with the one picked; nothing when cancelled or the kind is
/// gone.
pub(super) fn pick_file(
    library: &Entity<Library>,
    source: &SourceId,
    then: impl FnOnce(&mut Library, PathBuf, &mut Context<Library>) + 'static,
    cx: &mut App,
) {
    let Some((_, kind)) = library.read(cx).import_kinds().iter().find(|(kind, _)| kind == source) else { return };
    let filter = FileFilter { name: text(cx, &kind.name), extensions: kind.extensions.iter().cloned().map(SharedString::from).collect() };
    let prompt = Some(t(cx, key::LIBRARY_IMPORT_PICK));
    let picked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt, filter: Some(filter) });
    let library = library.downgrade();
    cx.spawn(async move |cx| {
        let file = match picked.await {
            Ok(Ok(Some(mut files))) => files.pop(),
            Ok(Err(e)) => {
                log::warn!("file picker: {e:#}");
                None
            }
            _ => None,
        };
        if let Some(file) = file {
            library.update(cx, |library, cx| then(library, file, cx)).ok();
        }
    })
    .detach();
}
