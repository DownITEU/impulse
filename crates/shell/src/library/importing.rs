//! An import or a replace's check under way, then how it ended, while its dialog shows it: one at a time, a newer one
//! dropping the older. The file picker before it, for every caller (`⋯`, `+ Add`, the search).

use std::{collections::HashSet, path::PathBuf};

use client::library::{Choice, GameId};
use futures::{StreamExt, stream::BoxStream};
use gpui_kit::{App, Context, Entity, FileFilter, PathPromptOptions, SharedString, Task};
use model::{Draft, Failure, FailureKind, ImportStage, ImportStep, Imported, Ref, SourceId};

use super::{Library, LibraryEvent};
use crate::ui::{
    key,
    text::{t, text},
};

pub struct Importing {
    pub file: PathBuf,
    pub doing: Doing,
    /// The source's stages so far, the last under way.
    pub stages: Vec<ImportStage>,
    pub ended: Option<Result<Done, Failure>>,
    /// A checked file the user said yes to is going in: past stopping.
    pub committing: bool,
    // Dropped with it: the source's work stops.
    _work: Task<()>,
}

#[derive(Clone)]
pub enum Doing {
    /// A new import, made the game's trainer when it is for one.
    Import { game: Option<GameId>, source: SourceId },
    /// A newer file for an import.
    Replace(Ref),
}

pub enum Done {
    /// `linked`: it is the game's trainer now (a run may have taken the game meanwhile).
    Imported {
        imported: Imported,
        linked: bool,
    },
    /// Read, waiting for the user's yes.
    Checked(Draft, Changes),
    Replaced(Imported),
}

/// A checked file's mods against the import's, by name.
pub struct Changes {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub kept: usize,
}

impl Changes {
    fn of(draft: &Draft) -> Self {
        let ids = |list: &[(String, String)]| list.iter().map(|(id, _)| id.clone()).collect::<HashSet<_>>();
        let (before, after) = (ids(&draft.before), ids(&draft.after));
        let missing = |list: &[(String, String)], other: &HashSet<String>| {
            list.iter().filter(|(id, _)| !other.contains(id)).map(|(_, name)| name.clone()).collect::<Vec<_>>()
        };
        let (added, removed) = (missing(&draft.after, &before), missing(&draft.before, &after));
        Self { kept: draft.after.len() - added.len(), added, removed }
    }
}

impl Library {
    /// Imports `path` through `source`, then makes it `game`'s trainer, if any.
    pub fn import(&mut self, game: Option<GameId>, source: &SourceId, path: PathBuf, cx: &mut Context<Self>) {
        let steps = self.registry.import(source, path.clone());
        let doing = Doing::Import { game: game.clone(), source: source.clone() };
        self.follow(path, doing, steps, cx, move |library, imported, cx| {
            let linked = game.is_some_and(|game| library.set_trainer(&game, Some(Choice::imported(&imported)), cx));
            Done::Imported { imported, linked }
        });
    }

    /// Reads `path` to take `trainer`'s place: nothing changes until `commit_replace`.
    pub fn check_file(&mut self, trainer: Ref, path: PathBuf, cx: &mut Context<Self>) {
        let steps = self.registry.check_import(&trainer, path.clone());
        self.follow(path, Doing::Replace(trainer), steps, cx, |_, draft, _| {
            let changes = Changes::of(&draft);
            Done::Checked(draft, changes)
        });
    }

    /// The checked file takes its import's place, even if its dialog closes meanwhile.
    pub fn commit_replace(&mut self, cx: &mut Context<Self>) {
        let Some(importing) = &mut self.importing else { return };
        let Some(Ok(Done::Checked(draft, _))) = importing.ended.take() else { return };
        importing.committing = true;
        let replaced = self.replace(draft);
        cx.spawn(async move |library, cx| {
            let replaced = replaced.await;
            library
                .update(cx, |library, cx| {
                    // Its dialog closed, or a newer import has it: no one to tell.
                    if library.importing.as_ref().is_some_and(|importing| importing.committing) {
                        library.end(replaced.map(Done::Replaced), cx);
                    }
                })
                .ok();
        })
        .detach();
        cx.notify();
    }

    pub fn importing(&self) -> Option<&Importing> {
        self.importing.as_ref()
    }

    /// Its dialog closed: what is under way stops, what ended is let go.
    pub fn end_import(&mut self, cx: &mut Context<Self>) {
        if self.importing.take().is_some() {
            cx.notify();
        }
    }

    fn follow<T: 'static>(
        &mut self,
        file: PathBuf,
        doing: Doing,
        mut steps: BoxStream<'static, ImportStep<T>>,
        cx: &mut Context<Self>,
        done: impl FnOnce(&mut Self, T, &mut Context<Self>) -> Done + 'static,
    ) {
        let work = cx.spawn(async move |library, cx| {
            // Cut short (its source turned off) it ends with no answer.
            let mut ended = Err(Failure::new(FailureKind::Unsupported));
            while let Some(step) = steps.next().await {
                match step {
                    ImportStep::Stage(stage) => library.update(cx, |library, cx| library.staged(stage, cx)).ok(),
                    ImportStep::Done(result) => {
                        ended = result;
                        break;
                    }
                };
            }
            library
                .update(cx, |library, cx| {
                    let ended = ended.map(|value| done(library, value, cx));
                    library.end(ended, cx);
                })
                .ok();
        });
        self.importing = Some(Importing { file, doing, stages: Vec::new(), ended: None, committing: false, _work: work });
        cx.emit(LibraryEvent::Importing);
        cx.notify();
    }

    /// A stage again (a copy's progress) takes its own place.
    fn staged(&mut self, stage: ImportStage, cx: &mut Context<Self>) {
        let Some(importing) = &mut self.importing else { return };
        match importing.stages.last_mut().filter(|last| last.name == stage.name) {
            Some(last) => *last = stage,
            None => importing.stages.push(stage),
        }
        cx.notify();
    }

    fn end(&mut self, ended: Result<Done, Failure>, cx: &mut Context<Self>) {
        if let Some(importing) = &mut self.importing {
            importing.ended = Some(ended);
            cx.notify();
        }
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
