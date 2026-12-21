//! Retained controls can deliver input before the next render.

use super::CheatList;
use crate::run::RunId;
use gpui_kit::{App, Context, Window};

pub(super) struct Owner(gpui_kit::WeakEntity<CheatList>, usize);

impl Owner {
    pub fn update(&self, cx: &mut App, act: impl FnOnce(&mut CheatList, &mut Context<CheatList>)) {
        _ = self.0.update(cx, |list, cx| {
            if list.owns(self.1, cx) {
                act(list, cx);
            }
        });
    }

    pub fn current(&self, cx: &App) -> Option<gpui_kit::Entity<CheatList>> {
        self.0.upgrade().filter(|list| list.read(cx).owns(self.1, cx))
    }
}

impl CheatList {
    pub(super) fn owner(&self, cx: &Context<Self>) -> Owner {
        Owner(cx.weak_entity(), self.edition)
    }

    pub(super) fn owns(&self, edition: usize, cx: &App) -> bool {
        let Some(printed) = &self.printed else { return false };
        self.edition == edition
            && self.library.read(cx).open_id() == Some(&printed.game)
            && self.trainers.read(cx).sheet(&printed.game).is_some_and(|s| s.id == printed.sheet)
            && self.runs.read(cx).live_id(&printed.game, cx) == printed.run
    }

    pub(super) fn attempt(&self, cx: &App) -> Option<RunId> {
        if !self.owns(self.edition, cx) {
            return None;
        }
        self.printed.as_ref()?.run
    }

    pub(super) fn action<E: ?Sized + 'static, F>(
        &self,
        cx: &Context<Self>,
        act: F,
    ) -> impl Fn(&E, &mut Window, &mut App) + 'static + use<E, F>
    where
        F: Fn(&mut Self, &E, &mut Window, &mut Context<Self>) + 'static,
    {
        let owner = self.owner(cx);
        move |event, window, cx| owner.update(cx, |list, cx| act(list, event, window, cx))
    }
}
