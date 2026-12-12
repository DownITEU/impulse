//! The engines' switches: one at a time, off the UI thread (a source starts or stops).

use std::{collections::BTreeSet, sync::Arc};

use blocking::unblock;
use client::{
    engines::{self, Refused},
    library::Game,
};
use gpui_kit::{Context, Task};
use model::{Engine, EngineId};

#[derive(Clone)]
enum Ask {
    Set(EngineId, bool),
    Choose(BTreeSet<EngineId>),
}

pub struct Engines {
    engines: Arc<engines::Engines>,
    /// Each engine available here and whether it is on, as the last switch left them.
    list: Vec<(Engine, bool)>,
    switching: bool,
    /// Asked while switching: it runs next.
    next: Option<Ask>,
    /// Why the last switch was refused, until the next.
    refused: Option<(Ask, Refused)>,
    _switch: Task<()>,
}

impl Engines {
    pub fn new(engines: Arc<engines::Engines>) -> Self {
        Self { list: engines.list(), engines, switching: false, next: None, refused: None, _switch: Task::ready(()) }
    }

    pub fn list(&self) -> &[(Engine, bool)] {
        &self.list
    }

    /// Those on, in order.
    pub fn enabled(&self) -> impl Iterator<Item = &Engine> {
        self.list.iter().filter(|(_, on)| *on).map(|(engine, _)| engine)
    }

    /// The engines `game` can switch between, and the one in use among them: two or more on, for an installed game.
    pub fn choices(&self, game: &Game) -> Option<(Vec<&Engine>, usize)> {
        let on: Vec<_> = self.enabled().collect();
        if on.len() < 2 || !game.installed() {
            return None;
        }
        let current = on.iter().position(|engine| Some(&engine.id) == game.engine.as_ref()).unwrap_or_default();
        Some((on, current))
    }

    /// A switch runs, or one asked waits for it.
    pub fn switching(&self) -> bool {
        self.switching
    }

    /// Why turning `id` on or off was refused.
    pub fn refused(&self, id: &EngineId) -> Option<&Refused> {
        match &self.refused {
            Some((Ask::Set(asked, _), why)) if asked == id => Some(why),
            _ => None,
        }
    }

    /// Why the last choice was refused.
    pub fn choice_refused(&self) -> Option<&Refused> {
        self.refused.as_ref().filter(|(ask, _)| matches!(ask, Ask::Choose(_))).map(|(_, why)| why)
    }

    /// Turns `id` on or off; the last asked while switching runs next.
    pub fn set(&mut self, id: EngineId, on: bool, cx: &mut Context<Self>) {
        self.ask(Ask::Set(id, on), cx);
    }

    /// Exactly `picked` on, in one switch; the last asked while switching runs next.
    pub fn choose(&mut self, picked: BTreeSet<EngineId>, cx: &mut Context<Self>) {
        self.ask(Ask::Choose(picked), cx);
    }

    fn ask(&mut self, ask: Ask, cx: &mut Context<Self>) {
        if self.switching {
            self.next = Some(ask);
            return;
        }
        (self.switching, self.refused) = (true, None);
        let (engines, asked) = (self.engines.clone(), ask.clone());
        self._switch = cx.spawn(async move |this, cx| {
            let done = unblock(move || match &asked {
                Ask::Set(id, on) => engines.set(id, *on),
                Ask::Choose(picked) => engines.choose(picked),
            })
            .await;
            this.update(cx, |this, cx| {
                (this.list, this.switching) = (this.engines.list(), false);
                this.refused = done.err().map(|why| (ask, why));
                if let Some(next) = this.next.take() {
                    this.ask(next, cx);
                }
                cx.notify();
            })
            .ok();
        });
        cx.notify();
    }
}
