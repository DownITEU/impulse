//! Settings' search: a field over the rail; while it holds text the rail gives way to what it finds, by page. The same
//! finds are Settings' share of the search everywhere.

use std::{
    hash::{Hash, Hasher},
    iter,
    rc::Rc,
};

use client::search::rank;
use gpui_kit::{
    AnyElement, App, Context, Entity, IntoElement, ScrollHandle, SharedString, Subscription, WeakEntity, Window,
    component::{
        input::{InputEvent, InputState},
        scroll::ScrollableElement,
    },
    div,
    prelude::*,
};
use i18n::Key;
use rustc_hash::FxHasher;
use tweak_ui::{
    Text, tokens,
    widgets::{Anchor, Press, drives_grouped, text},
};

use super::{
    Listed,
    index::Fold,
    view::{Destination, SettingsView, Tab},
};
use crate::{
    search::{Found, Item, Provider, Tier},
    ui::{
        Run,
        choices::{choice, grouped},
        input::{field, input},
        key,
        text::{self as words, Texts, english, english_of, t},
    },
};

pub(super) struct Finder {
    field: Entity<InputState>,
    /// What the field finds, as it read then, grouped by page in the rail's order.
    found: Vec<Hit>,
    /// Each page's name at its first find.
    heads: Vec<(usize, SharedString)>,
    /// Into `found`: what Enter opens.
    selected: usize,
    scroll: ScrollHandle,
    _kept: [Subscription; 3],
}

impl Finder {
    pub(super) fn new(window: &mut Window, cx: &mut Context<SettingsView>) -> Self {
        let (field, relabel) = input(key::SETTINGS_FIND, window, cx);
        let typed = cx.subscribe_in(&field, window, |view, _, event: &InputEvent, window, cx| match event {
            InputEvent::Change => view.refind(cx),
            InputEvent::PressEnter { .. } => view.go(view.finder.selected, window, cx),
            _ => {}
        });
        // A language changes what each find says and which match.
        let texts = cx.observe_global::<Texts>(|view, cx| view.refind(cx));
        let (found, heads, scroll) = (Vec::new(), Vec::new(), ScrollHandle::new());
        Self { field, found, heads, selected: 0, scroll, _kept: [typed, relabel, texts] }
    }
}

/// `anchor` for the row of `id`, the same however the list around it changes: a kept find never lands on another row.
pub(super) fn row_of(anchor: Anchor, id: &impl Hash) -> Anchor {
    let mut hasher = FxHasher::default();
    id.hash(&mut hasher);
    anchor.item(hasher.finish() as usize)
}

/// A row named at run time (an engine, a folder, a component): found by what it says now, and its English.
pub(super) struct Named {
    anchor: Anchor,
    name: SharedString,
    about: SharedString,
    english: String,
}

impl Named {
    pub(super) fn new(anchor: Anchor, name: &model::Text, about: &model::Text, cx: &App) -> Self {
        let english = [name, about].map(|text| english_of(cx, text)).into_iter().filter(|line| !line.is_empty()).collect::<Vec<_>>();
        Self { anchor, name: words::text(cx, name), about: words::text(cx, about), english: english.join("\n") }
    }
}

/// Where a find opens: its row's anchor and the fold it sits in.
type Row = (Anchor, Option<Fold>);

/// A page or a row as the search finds it.
#[derive(Clone)]
struct Hit {
    tab: Tab,
    /// `None`: the page itself.
    row: Option<Row>,
    name: SharedString,
    /// Lower case: its name, then its hint and its section, a line each.
    search: String,
    english: String,
}

impl Hit {
    fn new(tab: Tab, row: Option<Row>, name: SharedString, also: &[SharedString], english: String) -> Self {
        let search = iter::once(&name).chain(also).map(|line| line.to_lowercase()).collect::<Vec<_>>().join("\n");
        Self { tab, row, name, search, english }
    }

    /// One that reads as `title` and `also`, found by their English too.
    fn keyed(tab: Tab, row: Option<Row>, title: Key, also: &[Key], cx: &App) -> Self {
        let keys = iter::once(&title).chain(also);
        let english = keys.map(|&key| english(cx, key)).filter(|line| !line.is_empty()).collect::<Vec<_>>().join("\n");
        let also: Vec<_> = also.iter().map(|&key| t(cx, key)).collect();
        Self::new(tab, row, t(cx, title), &also, english)
    }

    fn link(&self) -> Destination {
        match self.row {
            Some((anchor, fold)) => Destination::Row(self.tab, anchor, fold),
            None => Destination::Tab(self.tab),
        }
    }
}

/// `tab`'s place in the rail, its name and its glyph.
fn page(tab: Tab) -> (usize, Key, &'static str) {
    Tab::all().enumerate().find(|(_, (of, ..))| *of == tab).map_or((0, key::SETTINGS, ""), |(at, (_, name, glyph))| (at, name, glyph))
}

impl SettingsView {
    /// Opens Settings with the focus in its search, as Ctrl+F does while it is on top.
    pub fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open(window, cx);
        // An open list would stay over the page with no key to close it.
        self.menu = None;
        self.fields_follow(window, cx);
        self.finder.field.update(cx, |field, cx| field.focus(window, cx));
    }

    /// Whether its dialog is the one on top.
    pub fn on_top(&self, cx: &App) -> bool {
        self.dialog.as_ref().is_some_and(|dialog| dialog.is_top(cx))
    }

    /// Settings' share of the search everywhere.
    pub fn finds(view: WeakEntity<Self>) -> Box<dyn Provider> {
        Box::new(Finds(view))
    }

    /// Each look starts with an empty search; emptied by code, the field says no change.
    pub(super) fn find_anew(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finder.field.update(cx, |field, cx| field.set_value("", window, cx));
        self.refind(cx);
    }

    pub(super) fn searching(&self, cx: &App) -> bool {
        !self.finder.field.read(cx).value().trim().is_empty()
    }

    fn listed(&self, tab: Tab) -> Listed {
        match (tab, self.tabs.of(tab)) {
            (_, Some(page)) => page.listed,
            (Tab::Appearance, _) => Self::appearance_listed,
            (Tab::Sources, _) => Self::sources_listed,
            _ => Self::app_listed,
        }
    }

    /// `tab`'s rows named at run time.
    fn named(&self, tab: Tab, cx: &App) -> Vec<Named> {
        match tab {
            Tab::Sources => [self.engines_named(cx), self.folders_named(cx), self.components_named(cx)].into_iter().flatten().collect(),
            _ => Vec::new(),
        }
    }

    /// Every page and its rows in the rail's order, as they read now.
    fn hits(&self, cx: &App) -> Vec<Hit> {
        Tab::all()
            .flat_map(|(tab, name, _)| {
                let settings = (self.listed(tab))().into_iter().map(move |setting| {
                    let also: Vec<Key> = setting.hint.into_iter().chain(setting.section).collect();
                    Hit::keyed(tab, Some((setting.anchor(), setting.fold)), setting.title, &also, cx)
                });
                let named = self.named(tab, cx).into_iter();
                let named = named.map(move |named| Hit::new(tab, Some((named.anchor, None)), named.name, &[named.about], named.english));
                iter::once(Hit::keyed(tab, None, name, &[], cx)).chain(settings).chain(named)
            })
            .collect()
    }

    fn refind(&mut self, cx: &mut Context<Self>) {
        let query = self.finder.field.read(cx).value().trim().to_lowercase();
        // Made as the user types, none for an empty field: engines, folders and components change.
        let hits = if query.is_empty() { Vec::new() } else { self.hits(cx) };
        let mut found: Vec<Hit> =
            rank(&hits, &query, |hit| (&hit.search, &hit.english, 0)).into_iter().map(|at| hits[at].clone()).collect();
        // By page, best first in each.
        found.sort_by_key(|hit| page(hit.tab).0);
        let starts = (0..found.len()).filter(|&row| row == 0 || found[row - 1].tab != found[row].tab);
        let heads = starts.map(|row| (row, t(cx, page(found[row].tab).1))).collect();
        let finder = &mut self.finder;
        (finder.found, finder.heads, finder.selected) = (found, heads, 0);
        finder.scroll.scroll_to_item(0);
        cx.notify();
    }

    /// Opens find `row`'s page at it; the finds stay for the next.
    fn go(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(link) = self.finder.found.get(row).map(Hit::link) else { return };
        self.finder.selected = row;
        self.open_at(link, window, cx);
    }

    /// The field over the rail, which drives the finds below it.
    pub(super) fn search_field(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let finder = &self.finder;
        let view = cx.weak_entity();
        let heads = finder.heads.iter().map(|&(row, _)| row).collect();
        let move_to = move |row, _: &mut Window, cx: &mut App| {
            view.update(cx, |view, cx| {
                view.finder.selected = row;
                cx.notify();
            })
            .ok();
        };
        drives_grouped(
            field(&finder.field, t(cx, key::SETTINGS_FIND), cx),
            finder.found.len(),
            finder.selected,
            Some(finder.scroll.clone()),
            heads,
            move_to,
        )
    }

    /// What the field finds, in the rail's place.
    pub(super) fn finds_list(&self, cx: &Context<Self>) -> AnyElement {
        let (finder, tk) = (&self.finder, tokens(cx));
        if finder.found.is_empty() {
            return text(Text::Meta, t(cx, key::SETTINGS_FIND_NONE), cx).text_color(tk.color.text_3).px(tk.u(2.5)).into_any_element();
        }
        let rows = finder
            .found
            .iter()
            .enumerate()
            .map(|(row, hit)| {
                let glyph = hit.row.is_none().then(|| page(hit.tab).2);
                choice(("setting-found", row), hit.name.clone(), glyph, row == finder.selected, cx)
                    .on_activate(cx.listener(move |view, _, window, cx| view.go(row, window, cx)))
            })
            .collect();
        let area = div().id("settings-found").size_full().overflow_y_scroll().track_scroll(&finder.scroll).flex().flex_col();
        let list = grouped(area, t(cx, key::SETTINGS_FIND), rows, &finder.heads, finder.selected, cx);
        div().relative().flex_1().min_h_0().child(list).vertical_scrollbar(&finder.scroll).into_any_element()
    }
}

/// Settings' share of the search everywhere: its pages, then every setting, each opening where it is.
struct Finds(WeakEntity<SettingsView>);

impl Provider for Finds {
    fn find(&self, cx: &App) -> Found {
        let Some(view) = self.0.upgrade() else { return Found::default() };
        let (hits, settings) = (view.read(cx).hits(cx), t(cx, key::SETTINGS));
        let pages = hits.iter().enumerate().filter(|(_, hit)| hit.row.is_none()).map(|(at, _)| at).collect();
        let item = |hit: Hit| {
            let (_, name, glyph) = page(hit.tab);
            let tag = if hit.row.is_some() { t(cx, name) } else { settings.clone() };
            let (view, link) = (self.0.clone(), hit.link());
            let run: Run = Rc::new(move |window, cx| {
                view.update(cx, |view, cx| view.open_at(link, window, cx)).ok();
            });
            Item { name: hit.name, search: hit.search, english: hit.english, tag, meta: None, icon: Some(glyph), tier: Tier::Settings, run }
        };
        Found { items: hits.into_iter().map(item).collect(), groups: vec![(settings, pages)] }
    }
}
