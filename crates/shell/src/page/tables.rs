//! An importing engine's line under the game's name: its tables as a select (the one in use checked, each removable,
//! then the import and the list of all), what the one in use counts and whose it is.

use std::rc::Rc;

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
    open: bool,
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
        Self { library, trainers, runs, open_sources, open: false }
    }

    /// The select of `game`'s `tables`, the first in use when `current`, with the import and the list of all after them.
    fn select(&self, game: &Game, tables: Vec<Choice>, current: bool, cx: &Context<Self>) -> Option<AnyElement> {
        let tk = tokens(cx);
        let source = game.engine.as_ref().and_then(|engine| self.library.read(cx).import_kind(engine)).map(|(source, _)| source.clone())?;
        let count = tables.len();
        let shown = match tables.first().filter(|_| current) {
            Some(table) => SharedString::from(table.name.as_ref()),
            None => t(cx, key::PAGE_TABLE_NONE),
        };
        let face = h_flex().gap(tk.u(1.5)).child(icon(Icon::FileImport.path(), 13., tk.color.text_2)).child(shown);
        let trigger = select("table", face, cx).min_w(px(160.));
        let mods = |choice: &Choice| tf(cx, key::PAGE_TABLE_MODS, &[("count", Arg::Num(choice.offer.cheats.into()))]);
        let metas: Vec<SharedString> = tables.iter().map(mods).collect();
        let mut options: Vec<SharedString> = tables.iter().map(|choice| SharedString::from(choice.name.as_ref())).collect();
        options.extend([t(cx, key::PAGE_TABLE_IMPORT), t(cx, key::PAGE_TABLE_ALL)]);
        let (id, view, open_sources) = (game.id.clone(), cx.weak_entity(), self.open_sources.clone());
        let picked = tables.clone();
        let on_event = move |event, window: &mut Window, cx: &mut App| {
            view.update(cx, |view, cx| {
                match event {
                    MenuEvent::Open(open) => view.open = open,
                    MenuEvent::Pick(at) => {
                        view.open = false;
                        match picked.get(at) {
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
        let (id, view) = (game.id.clone(), cx.weak_entity());
        let on_act = move |at: usize, _action: usize, window: &mut Window, cx: &mut App| {
            let Some(trainer) = tables.get(at).map(|choice| choice.offer.id.clone()) else { return };
            let Some(library) = view
                .update(cx, |view, cx| {
                    view.open = false;
                    cx.notify();
                    view.library.clone()
                })
                .ok()
            else {
                return;
            };
            remove_from_game(&library, &id, &trainer, window, cx);
        };
        let (remove, held) = (t(cx, key::PAGE_TABLE_REMOVE), self.runs.read(cx).holds(&game.id));
        let mut menu = Dropdown::new(move |_| trigger, t(cx, key::PAGE_TABLES), options, if current { 0 } else { usize::MAX }, on_event)
            .group(0, t(cx, key::PAGE_TABLES_YOURS), None)
            .footer(count)
            .icon(count, Icon::FileImport.path())
            .icon(count + 1, Icon::Settings.path())
            .meta(count + 1, t(cx, key::PAGE_TABLE_SETTINGS))
            .on_act(on_act)
            .align(Align::Start)
            .disabled(held)
            .open(self.open);
        for (at, meta) in metas.into_iter().enumerate() {
            menu = menu.meta(at, meta).actions(at, [(Icon::Close.path(), remove.clone())]);
        }
        Some(match held {
            true => menu.tip(tip(t(cx, key::SOURCES_HELD))).into_any_element(),
            false => menu.into_any_element(),
        })
    }
}

impl Render for TableSelect {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let row = h_flex().flex_wrap().items_center().gap_x(tk.u(2.5)).gap_y(tk.u(1.)).text_color(tk.color.text_3);
        let Some(game) = self.library.read(cx).opened().cloned() else { return row };
        let tab = game.tabs.iter().find(|tab| Some(&tab.engine) == game.engine.as_ref());
        let current = tab.and_then(|tab| tab.current.clone());
        let tables: Vec<Choice> = tab.into_iter().flat_map(|tab| tab.choices().cloned()).collect();
        let slash = || text(Text::Meta, "/", cx).text_color(tk.color.text_4);
        let counts = current.as_ref().map(|current| self.counts(&game.id, current, cx));
        let mine = !tables.is_empty();
        row.children(self.select(&game, tables, current.is_some(), cx))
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
