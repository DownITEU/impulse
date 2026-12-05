//! The hero's `⋯`: switches the open game's sources.

use client::{
    Load,
    library::{
        Game,
        sources::{Entry, Label, entries},
    },
};
use gpui_kit::{App, Entity, SharedString, Window};
use i18n::Arg;
use model::TrainerVersion;

use super::{
    GamePicker, Library,
    picker::{picked_file, prompt},
};
use crate::ui::{
    key,
    text::{t, tf},
};

/// The menu's options, the one in use and the Version row, if it has one.
pub fn source_options(game: &Game, cx: &App) -> (Vec<SharedString>, usize, Option<usize>) {
    let (entries, current) = entries(game);
    let version = entries.iter().position(|(entry, _)| *entry == Entry::Version);
    (entries.into_iter().map(|(_, label)| caption(&label, cx)).collect(), current, version)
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
        Label::Version => t(cx, key::LIBRARY_SOURCE_VERSION),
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

pub fn pick_source(library: &Entity<Library>, picker: &Entity<GamePicker>, game: &Game, at: usize, window: &mut Window, cx: &mut App) {
    let (id, entry) = (game.id.clone(), entries(game).0.get(at).map(|(entry, _)| *entry));
    match entry {
        Some(Entry::Use(true)) => library.update(cx, |library, cx| library.switch(&id, cx)),
        Some(Entry::Pick) => {
            let (paths, library) = (prompt(cx), library.downgrade());
            cx.spawn(async move |cx| {
                if let Some(exe) = picked_file(paths).await {
                    library.update(cx, |library, cx| library.pick(id, exe, cx)).ok();
                }
            })
            .detach();
        }
        Some(Entry::Forget) => library.update(cx, |library, cx| library.forget(&id, cx)),
        Some(Entry::Trainer) => picker.update(cx, |picker, cx| picker.trainer(&id, window, cx)),
        Some(Entry::OwnTrainer) => library.update(cx, |library, cx| library.set_trainer(&id, None, cx)),
        Some(Entry::Use(false) | Entry::Version) | None => {}
    }
}
