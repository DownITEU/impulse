//! An importing engine's line under the game's name: its tables as a select (the one in use checked, each removable,
//! then the import and the list of all), what the one in use counts and whose it is.

use std::{rc::Rc, sync::Arc};

use client::library::{Choice, Game};
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, IntoElement, Render, SharedString, Window, base::Align, component::h_flex, prelude::*, px,
};
use i18n::Arg;
use tweak_ui::{
    Text, tokens,
    widgets::{Dropdown, MenuEvent, WithTip, icon, select, text, tip},
};

use crate::{
    library::{Library, import, remove_from_game},
    run::Runs,
    trainer::Trainers,
    ui::{
        assets::Icon,
        key,
        text::{t, tf},
    },
};

/// Opens Settings on its Sources tab.
pub type OpenSources = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct TableSelect {
    library: Entity<Library>,
    trainers: Entity<Trainers>,
    runs: Entity<Runs>,
    open_sources: OpenSources,
    open: Option<(Arc<Game>, Rc<[SharedString]>)>,
}

impl TableSelect {
    pub fn new(
        library: Entity<Library>,
        trainers: Entity<Trainers>,
        runs: Entity<Runs>,
        open_sources: OpenSources,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&library, |_, _, cx| cx.notify()).detach();
        cx.observe(&trainers, |_, _, cx| cx.notify()).detach();
        cx.observe(&runs, |_, _, cx| cx.notify()).detach();
        Self { library, trainers, runs, open_sources, open: None }
    }

    fn available(&self, game: &Arc<Game>, cx: &App) -> bool {
        self.library.read(cx).opened().is_some_and(|open| Arc::ptr_eq(open, game)) && !self.runs.read(cx).holds(&game.id)
    }

    fn select(&self, game: &Arc<Game>, current: Option<&Choice>, cx: &Context<Self>) -> Option<AnyElement> {
        let tk = tokens(cx);
        let source = game.engine.as_ref().and_then(|engine| self.library.read(cx).import_kind(engine)).map(|(source, _)| source.clone())?;
        let count = game.active_tab().map_or(0, |tab| tab.kept.len() + usize::from(current.is_some()));
        let shown = match current {
            Some(table) => SharedString::from(table.name.as_ref()),
            None => t(cx, key::PAGE_TABLE_NONE),
        };
        let face = h_flex().gap(tk.u(1.5)).child(icon(Icon::FileImport.path(), 13., tk.color.text_2)).child(shown.clone());
        let trigger = select("table", face, cx).min_w(px(160.));
        let (id, view, open_sources) = (game.id.clone(), cx.weak_entity(), self.open_sources.clone());
        let picked = game.clone();
        let on_event = move |event, window: &mut Window, cx: &mut App| {
            view.update(cx, |view, cx| {
                if !view.available(&picked, cx) {
                    return;
                }
                match event {
                    MenuEvent::Open(open) => {
                        view.open = open.then(|| {
                            let labels = picked
                                .active_tab()
                                .into_iter()
                                .flat_map(|tab| tab.choices())
                                .map(|choice| SharedString::from(choice.name.as_ref()));
                            let footer = [t(cx, key::PAGE_TABLE_IMPORT), t(cx, key::PAGE_TABLE_ALL)];
                            (picked.clone(), labels.chain(footer).collect())
                        })
                    }
                    MenuEvent::Pick(at) => {
                        view.open = None;
                        match table(&picked, at) {
                            Some(choice) => {
                                view.library.update(cx, |library, cx| library.set_trainer(&id, Some(choice.clone()), cx));
                            }
                            None if at == count => import(&view.library, Some(id.clone()), source.clone(), None, cx),
                            None => open_sources(window, cx),
                        }
                    }
                    MenuEvent::PickIn(..) => {}
                }
                cx.notify();
            })
            .ok();
        };
        let current = if current.is_some() { 0 } else { usize::MAX };
        let name = t(cx, key::PAGE_TABLES);
        let Some((_, labels)) = &self.open else {
            let held = self.runs.read(cx).holds(&game.id);
            let menu = Dropdown::new(move |_| trigger, name, [shown], current, on_event).disabled(held);
            return Some(if held { menu.tip(tip(t(cx, key::SOURCES_HELD))).into_any_element() } else { menu.into_any_element() });
        };
        let (id, view, tables) = (game.id.clone(), cx.weak_entity(), game.clone());
        let on_act = move |at: usize, _action: usize, window: &mut Window, cx: &mut App| {
            let Some(trainer) = table(&tables, at).map(|choice| choice.offer.id.clone()) else { return };
            let Ok(Some(library)) = view.update(cx, |view, cx| {
                view.open = None;
                cx.notify();
                view.available(&tables, cx).then(|| view.library.clone())
            }) else {
                return;
            };
            remove_from_game(&library, &id, &trainer, window, cx);
        };
        let remove = t(cx, key::PAGE_TABLE_REMOVE);
        let tables = game.clone();
        let menu = Dropdown::windowed(move |_| trigger, name, labels.clone(), current, px(360.), on_event)
            .group(0, t(cx, key::PAGE_TABLES_YOURS), None)
            .footer(count)
            .details(move |at, cx| {
                let choice = table(&tables, at).unwrap();
                let meta = tf(cx, key::PAGE_TABLE_MODS, &[("count", Arg::Num(choice.offer.cheats.into()))]);
                (meta, vec![(Icon::Close.path(), remove.clone())])
            })
            .icon(count, Icon::FileImport.path())
            .icon(count + 1, Icon::Settings.path())
            .meta(count + 1, t(cx, key::PAGE_TABLE_SETTINGS))
            .on_act(on_act)
            .align(Align::Start)
            .open(true);
        Some(menu.into_any_element())
    }
}

fn table(game: &Game, at: usize) -> Option<&Choice> {
    game.active_tab()?.choices().nth(at)
}

impl Render for TableSelect {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let row = h_flex().flex_wrap().items_center().gap_x(tk.u(2.5)).gap_y(tk.u(1.)).text_color(tk.color.text_3);
        let Some(game) = self.library.read(cx).opened() else {
            self.open = None;
            return row;
        };
        if self.open.as_ref().is_some_and(|(from, _)| !self.available(from, cx)) {
            self.open = None;
        }
        let tab = game.active_tab();
        let current = tab.and_then(|tab| tab.current.as_ref());
        let slash = || text(Text::Meta, "/", cx).text_color(tk.color.text_4);
        let counts = current.map(|current| self.counts(&game.id, current, cx));
        let mine = current.is_some() || tab.is_some_and(|tab| !tab.kept.is_empty());
        row.children(self.select(game, current, cx))
            .when_some(counts, |row, counts| row.child(slash()).child(counts))
            .when(mine, |row| row.child(slash()).child(text(Text::Meta, t(cx, key::PAGE_TABLE_YOURS), cx)))
    }
}

impl TableSelect {
    /// The mods of `current`, and how many wait for a script and cannot be set once its sheet is in.
    fn counts(&self, game: &client::library::GameId, current: &Choice, cx: &App) -> Div {
        let tk = tokens(cx);
        let sheet = self.trainers.read(cx).sheet(game).filter(|sheet| sheet.trainer == current.offer.id).map(|sheet| sheet.counts());
        let dot = || text(Text::Meta, "·", cx).text_color(tk.color.text_4);
        let mods = sheet.map_or(current.offer.cheats as usize, |counts| counts.work + counts.wait);
        let said = |key, count: usize| text(Text::Meta, tf(cx, key, &[("count", Arg::Num(count as f64))]), cx);
        let row = h_flex().gap(tk.u(1.5)).child(said(key::PAGE_TABLE_MODS, mods));
        match sheet {
            Some(counts) => row
                .when(counts.wait > 0, |row| row.child(dot()).child(said(key::PAGE_TABLE_WAIT, counts.wait)))
                .when(counts.unsupported > 0, |row| row.child(dot()).child(said(key::CHEATS_UNSUPPORTED_COUNT, counts.unsupported))),
            None => row,
        }
    }
}
