//! The open game's import that runs its own code, not asked about yet: the question, once the startup notices settled,
//! with no other dialog up and no run active. Closed unanswered, it waits until the game is left.

use client::library::GameId;
use gpui_kit::{App, Context, Entity, Window};
use model::{Ref, Trust};
use tweak_ui::widgets::{DialogHandle, Dialogs};

use crate::{
    library::{Library, ask_trust},
    run::{RunEvent, Runs},
};

/// What a question asks about: the game, its import and that import's revision.
type Subject = (GameId, Ref, Option<String>);

pub(super) struct CodeNotice {
    library: Entity<Library>,
    runs: Entity<Runs>,
    settled: bool,
    asking: Option<(DialogHandle, Subject)>,
    /// Closed unanswered: not asked again while their game stays open.
    dismissed: Vec<Subject>,
}

impl CodeNotice {
    pub fn new(library: Entity<Library>, runs: Entity<Runs>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_in(&library, window, |notice, _, window, cx| notice.reconcile(window, cx)).detach();
        cx.subscribe_in(&runs, window, |notice, _, event: &RunEvent, window, cx| {
            if event.changes_state() {
                notice.reconcile(window, cx);
            }
        })
        .detach();
        // An import's own dialog, or Settings, may have been over it.
        if let Some(dialogs) = Dialogs::of(window, cx) {
            dialogs.observe(window, cx, |notice, window, cx| notice.reconcile(window, cx)).detach();
        }
        Self { library, runs, settled: false, asking: None, dismissed: Vec::new() }
    }

    /// The startup notices are done: the question may open.
    pub fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settled = true;
        self.reconcile(window, cx);
    }

    /// The open game's import in use, while its code is not asked about and its listed revision is the game's.
    fn due(&self, cx: &App) -> Option<Subject> {
        let library = self.library.read(cx);
        let game = library.opened()?;
        let offer = game.offer()?;
        let imported = library.imported(&offer.id).filter(|imported| imported.offer.revision == offer.revision)?;
        (imported.code.as_ref()?.trust == Trust::Unasked).then(|| (game.id.clone(), offer.id.clone(), offer.revision.clone()))
    }

    fn reconcile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let due = self.due(cx);
        if let Some((handle, asked)) = self.asking.take() {
            match handle.is_open(cx) {
                true if due.as_ref() == Some(&asked) => {
                    self.asking = Some((handle, asked));
                    return;
                }
                // About another game or revision, or answered elsewhere.
                true => handle.close(window, cx),
                false => self.dismissed.push(asked),
            }
        }
        let open = self.library.read(cx).open_id();
        self.dismissed.retain(|(game, ..)| Some(game) == open);
        let Some(due) = due.filter(|due| !self.dismissed.contains(due)) else { return };
        let busy = Dialogs::of(window, cx).is_some_and(|dialogs| dialogs.any_open(cx)) || self.runs.read(cx).is_active();
        if !self.settled || busy {
            return;
        }
        let Some(imported) = self.library.read(cx).imported(&due.1).cloned() else { return };
        self.asking = ask_trust(&self.library, &imported, window, cx).map(|handle| (handle, due));
    }
}
