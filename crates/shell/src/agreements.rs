//! The one bridge from what the user agreed to (`Settings::agreed`) to `Registry::consent`, and the dialog that asks
//! what is owed once the first run is gone (an account source turned on). Nothing closes it but its two buttons.

use std::{collections::BTreeSet, sync::Arc};

use client::{Registry, engines::Refused};
use gpui_kit::{App, Context, Entity, IntoElement, Render, SharedString, Window, div, prelude::*};
use i18n::{Arg, Key};
use model::{EngineId, SourceId};
use tweak_ui::{
    Role, tokens,
    widgets::{DialogHandle, Press, Size, Variant, button, dialog, markdown, text as drawn},
};

use crate::{
    engines::Engines,
    first_run::FirstRun,
    settings::{Owed, Settings},
    sources::{Sources, SourcesChanged},
    ui::{
        dialog::{Kept, card, message, show},
        key,
        text::{Texts, t, text, tf},
    },
};

pub struct Agreements {
    settings: Entity<Settings>,
    registry: Arc<Registry>,
    engines: Entity<Engines>,
    first_run: Entity<FirstRun>,
    /// What the dialog shows and its buttons act on, never what became owed since; `None` while nothing is.
    asked: Option<Owed>,
    dialog: Option<DialogHandle>,
    /// Made as `asked` or the catalogs change: the catalog holds plain sentences, the lists are made here.
    body: SharedString,
}

impl Agreements {
    pub fn new(
        settings: Entity<Settings>,
        registry: Arc<Registry>,
        sources: &Entity<Sources>,
        engines: Entity<Engines>,
        first_run: Entity<FirstRun>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // Agreed: the dialog goes. An account source turned on asks its half; the first run asks on its own.
        cx.observe_in(&settings, window, |view, _, window, cx| view.sync(window, cx)).detach();
        cx.subscribe_in(sources, window, |view, _, _: &SourcesChanged, window, cx| view.sync(window, cx)).detach();
        cx.observe_in(&first_run, window, |view, _, window, cx| view.sync(window, cx)).detach();
        cx.observe(&engines, |_, _, cx| cx.notify()).detach();
        cx.observe_global::<Texts>(Self::reword).detach();
        let mut agreements = Self { settings, registry, engines, first_run, asked: None, dialog: None, body: SharedString::default() };
        agreements.sync(window, cx);
        agreements
    }

    /// Something is owed, or the first run is up: nothing after the agreements starts before.
    pub fn ahead(&self, cx: &App) -> bool {
        self.asked.is_some() || self.first_run.read(cx).is_up()
    }

    /// Opens each agreed source's consent; the dialog is up while something is owed and the first run is not.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let settings = self.settings.read(cx);
        settings.agreed().for_each(|id| self.registry.consent(&id));
        let owed = settings.owed();
        if owed != self.asked {
            self.asked = owed;
            self.reword(cx);
        }
        let due = self.asked.is_some() && !self.first_run.read(cx).is_up();
        match (due, self.dialog.is_open(cx)) {
            (true, false) => {
                let view = cx.entity();
                // Nothing runs before it is answered: only its buttons end it.
                let notice =
                    dialog(t(cx, key::DISCLAIMER_TITLE), move |_, _, cx| card(t(cx, key::DISCLAIMER_TITLE), None, view.clone(), cx))
                        .persistent();
                self.dialog = show(notice, window, cx);
            }
            (false, true) => self.dialog.close(window, cx),
            _ => {}
        }
        cx.notify();
    }

    fn reword(&mut self, cx: &mut Context<Self>) {
        self.body = self.asked.as_ref().map(|owed| body(owed, cx).into()).unwrap_or_default();
        cx.notify();
    }

    fn accept(&mut self, cx: &mut Context<Self>) {
        let Some(asked) = self.asked.clone() else { return };
        self.settings.update(cx, |settings, cx| settings.agree(&asked, cx));
    }

    /// The engines a decline leaves on: all on but those of the account sources asked, when the risk is not asked and
    /// one stays (one turning on now is listed off until its switch ends). `None`: the decline is Exit.
    fn kept_on(&self, cx: &App) -> Option<BTreeSet<EngineId>> {
        let asked = self.asked.as_ref().filter(|asked| !asked.risk)?;
        let ours = |source: &SourceId| asked.accounts.iter().any(|(id, _)| id == source);
        let list = self.engines.read(cx).list();
        let kept: BTreeSet<EngineId> =
            list.iter().filter(|(engine, on)| *on && !ours(&engine.source)).map(|(engine, _)| engine.id.clone()).collect();
        (!kept.is_empty()).then_some(kept)
    }
}

/// The names of the sources with an account, for a text that speaks of them: no catalog text names a source.
pub fn account_sources(registry: &Registry, cx: &App) -> String {
    registry.account_sources().iter().map(|(_, name)| text(cx, name).to_string()).collect::<Vec<_>>().join(", ")
}

/// An account half's line, which names its source.
pub fn account_line(cx: &App, key: Key, source: &str) -> SharedString {
    tf(cx, key, &[("sources", Arg::Str(source))])
}

fn body(owed: &Owed, cx: &App) -> String {
    let mut body = String::new();
    if owed.risk {
        body += &format!("**{}**\n\n{}\n\n", t(cx, key::DISCLAIMER_EVERYONE), t(cx, key::DISCLAIMER_RISK));
    }
    for (_, name) in &owed.accounts {
        let name = text(cx, name);
        let line = |key| account_line(cx, key, &name);
        let list = |keys: &[Key]| keys.iter().map(|&key| format!("- {}\n", line(key))).collect::<String>();
        body += &format!(
            "**{}**\n\n{}\n\n**{}**\n{}\n**{}**\n{}\n",
            line(key::DISCLAIMER_ACCOUNT),
            line(key::DISCLAIMER_LEAD),
            line(key::DISCLAIMER_DOES),
            list(&key::DISCLAIMER_DOES_LIST),
            line(key::DISCLAIMER_NOT),
            list(&key::DISCLAIMER_NOT_LIST),
        );
    }
    body
}

impl Render for Agreements {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kept = self.kept_on(cx);
        // A run holds every engine: say why the press did nothing.
        let held = kept.is_some() && matches!(self.engines.read(cx).choice_refused(), Some(Refused::Held));
        let held = held.then(|| drawn(tweak_ui::Text::Hint, t(cx, key::SOURCES_HELD), cx).text_color(tokens(cx).color.warning.ink));
        let decline = match kept {
            // Only an account's terms: its engine goes, the rest of the app stays.
            Some(kept) => button("disclaimer-exit", t(cx, key::DISCLAIMER_TURN_OFF), Variant::Outline, Role::Neutral, Size::Md, cx)
                .on_press(cx.listener(move |view, _, _, cx| {
                    view.engines.update(cx, |engines, cx| engines.choose(kept.clone(), cx));
                })),
            // Nothing runs before it is answered, and the tray icon goes with the app.
            None => button("disclaimer-exit", t(cx, key::DISCLAIMER_EXIT), Variant::Outline, Role::Neutral, Size::Md, cx)
                .on_press(cx.listener(|_, _, _, cx| cx.quit())),
        };
        let accept = button("disclaimer-accept", t(cx, key::DISCLAIMER_ACCEPT), Variant::Solid, Role::Accent, Size::Md, cx)
            .on_press(cx.listener(|view, _, _, cx| view.accept(cx)));
        message(div().child(markdown("disclaimer", self.body.clone(), cx)).children(held), [decline, accept], cx)
    }
}
