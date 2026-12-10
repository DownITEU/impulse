//! LAUNCH's questions: before a run on a build the trainer was not confirmed on (some mods may not work), and after one
//! that found no game when its trainer attaches only to a game the user starts.

use client::library::{GameId, Support};
use gpui_kit::{Context, Entity, EventEmitter, IntoElement, Render, Window};
use i18n::Key;
use model::FailureKind;
use tweak_ui::{
    Role,
    widgets::{DialogHandle, Press, Size, Variant, button},
};

use super::{RunEvent, Runs, State};
use crate::{
    settings::Settings,
    ui::{
        dialog::{Kept, message, show, titled},
        key,
        text::t,
    },
};

/// The question closed: whoever drew it takes the focus back.
pub struct Closed;

#[derive(Clone)]
enum Question {
    Unconfirmed(GameId),
    StartOutside(GameId),
    Elevate(GameId),
}

pub struct Ask {
    runs: Entity<Runs>,
    settings: Entity<Settings>,
    /// The question asked; it stays after the answer, for the card's exit, until the next one replaces it.
    asking: Option<Question>,
    dialog: Option<DialogHandle>,
}

impl EventEmitter<Closed> for Ask {}

impl Ask {
    pub fn new(runs: Entity<Runs>, settings: Entity<Settings>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.subscribe_in(&runs, window, |ask, runs, event: &RunEvent, window, cx| match event {
            // A newer run makes it moot.
            RunEvent::Starting if matches!(ask.asking, Some(Question::StartOutside(_) | Question::Elevate(_))) => {
                ask.answer(false, window, cx)
            }
            // An open question keeps its place: the failure shows under the hero all the same.
            RunEvent::Failed if !ask.is_open(cx) => {
                let runs = runs.read(cx);
                let failed = |kind| move |game: &&GameId| matches!(runs.state(game), State::Failed(error) if error.kind == kind);
                if let Some(game) = runs.game().filter(failed(FailureKind::ExternalLaunch)).cloned() {
                    ask.open(Question::StartOutside(game), key::RUN_OUTSIDE_TITLE, window, cx);
                } else if let Some(game) = runs.game().filter(failed(FailureKind::Elevation)).cloned() {
                    ask.open(Question::Elevate(game), key::RUN_ELEVATE_TITLE, window, cx);
                }
            }
            _ => {}
        })
        .detach();
        Self { runs, settings, asking: None, dialog: None }
    }

    pub fn is_open(&self, cx: &Context<Self>) -> bool {
        self.dialog.is_open(cx)
    }

    /// LAUNCH: the run starts, after the question when the game's build is newer than the trainer's.
    pub fn launch(&mut self, game: GameId, support: Support, window: &mut Window, cx: &mut Context<Self>) {
        if support != Support::UpdatePending || self.settings.read(cx).prefs().skip_unconfirmed_warning {
            return self.runs.update(cx, |runs, cx| runs.start(game, cx));
        }
        self.open(Question::Unconfirmed(game), key::RUN_UNCONFIRMED_TITLE, window, cx);
    }

    fn open(&mut self, question: Question, title: Key, window: &mut Window, cx: &mut Context<Self>) {
        self.asking = Some(question);
        let closed = cx.weak_entity();
        let dialog = titled(title, None, cx.entity(), cx).on_close(move |_, cx| {
            closed.update(cx, |_, cx| cx.emit(Closed)).ok();
        });
        self.dialog = show(dialog, window, cx);
        cx.notify();
    }

    /// Closes the question, and carries it out when the answer is yes.
    fn answer(&mut self, yes: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(handle) = self.dialog.as_ref().filter(|handle| handle.is_open(cx)) else { return };
        handle.close(window, cx);
        match self.asking.clone().filter(|_| yes) {
            Some(Question::Unconfirmed(game)) => self.runs.update(cx, |runs, cx| runs.start(game, cx)),
            Some(Question::StartOutside(game)) => self.runs.update(cx, |runs, cx| runs.start_game(game, cx)),
            Some(Question::Elevate(game)) => self.runs.update(cx, |runs, cx| runs.restart_elevated(game, cx)),
            None => {}
        }
    }
}

impl Render for Ask {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cancel = button("ask-cancel", t(cx, key::RUN_ASK_CANCEL), Variant::Outline, Role::Neutral, Size::Md, cx)
            .on_press(cx.listener(|view, _, window, cx| view.answer(false, window, cx)));
        let yes = |id, caption| {
            button(id, t(cx, caption), Variant::Solid, Role::Accent, Size::Md, cx)
                .on_press(cx.listener(|view, _, window, cx| view.answer(true, window, cx)))
        };
        match self.asking {
            Some(Question::StartOutside(_)) => {
                return message(t(cx, key::RUN_OUTSIDE_BODY), [cancel, yes("ask-start", key::RUN_OUTSIDE_START)], cx);
            }
            Some(Question::Elevate(_)) => {
                return message(t(cx, key::RUN_ELEVATE_BODY), [cancel, yes("ask-elevate", key::RUN_ELEVATE_RESTART)], cx);
            }
            _ => {}
        }
        let always = button("unconfirmed-skip", t(cx, key::RUN_UNCONFIRMED_SKIP), Variant::Outline, Role::Neutral, Size::Md, cx).on_press(
            cx.listener(|view, _, window, cx| {
                view.settings.update(cx, |settings, cx| settings.edit(|prefs| prefs.skip_unconfirmed_warning = true, cx));
                view.answer(true, window, cx);
            }),
        );
        message(t(cx, key::RUN_UNCONFIRMED_BODY), [always, cancel, yes("unconfirmed-play", key::RUN_UNCONFIRMED_PLAY)], cx)
    }
}
