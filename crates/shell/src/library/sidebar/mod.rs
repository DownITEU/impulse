//! The game list at the left: favorites first (those not installed after them), each part in the user's order, a
//! filter, `+ ADD`; and the pane's notice before there is a game. Its edge sizes it: free, a rail of thumbnails, or hidden.

mod actions;
mod away;
mod badges;
mod head;
mod order;
mod row;

use std::{
    collections::HashMap,
    sync::{Arc, Weak},
    time::Duration,
};

use actions::RowMenu;
pub use actions::{Actions, Favorite};
use away::Away;
use badges::{Engine, Look, Mark, Run, Words, hue, marks};
use client::library::{Game, GameId};
use gpui_kit::{
    AnyElement, App, Context, Div, ElementId, Entity, IntoElement, MouseButton, Pixels, Point, Render, SharedString, Task, Window,
    component::{
        h_flex,
        input::{InputEvent, InputState},
        scroll::ScrollableElement,
        v_flex,
    },
    div,
    prelude::*,
    px,
};
use i18n::Arg;
pub use order::Played;
pub(in crate::library) use order::order;
use row::section_title;
use tweak_ui::{
    Role, tokens,
    widgets::{Edge, Press, Side, Size, Span, Variant, WithTip, anchor, bar, grip, icon, pressable, tip},
};

use model::{Failure, Ref};

use super::{GamePicker, Library};
use crate::{
    settings::{Badges, Lead, Settings, Sort},
    ui::{
        anchor,
        assets::Icon,
        input::filter_input,
        key, notice_card,
        text::{Texts, day, failed, played, t, text as said, tf},
    },
};

/// A new install's width.
const WIDTH: f32 = 248.;
/// A rail's cell, square around the thumbnail, and its margins.
const CELL: f32 = 40.;
const RAIL: f32 = CELL + 16.;
const SPAN: Span = Span { min: 200., max: 400., stops: &[0., RAIL] };
/// Numbers for leads have no rail: nothing would be left of a row.
const BARE: Span = Span { stops: &[0.], ..SPAN };
/// A drag moves the edge on every pointer move: the width is written once it rests.
const SETTLE: Duration = Duration::from_millis(300);

/// What other slices mark on the rows.
#[derive(Default, PartialEq)]
pub struct Marks {
    /// The starred games, installed or not, each with the record it shows as while not listed.
    pub favorites: HashMap<GameId, Option<Ref>>,
    pub played: Played,
    pub live: Option<GameId>,
    /// A run under way, not live yet.
    pub waiting: Option<GameId>,
}

type MarksOf = Box<dyn Fn(&App) -> Marks>;
type Touring = Box<dyn Fn(&App) -> bool>;

/// A row as made on input; its number is its place across both sections, before any filter.
enum Entry {
    Game(Listed),
    /// An index into `away`.
    Away(usize),
}

/// A listed game with what its row says of it, made on input.
struct Listed {
    /// Its place in the library's list: its row's identity, which a sort does not move.
    place: usize,
    game: Arc<Game>,
    marks: Vec<Mark>,
    /// No engine on has a trainer for it.
    faint: bool,
    /// Its name and its marks' words: dots alone would say them by color.
    label: SharedString,
}

/// The prefs the rows are made with, and the texts' revision.
#[derive(Clone, Copy, PartialEq)]
struct Listing {
    badges: Badges,
    sort: Sort,
    trainer_only: bool,
    texts: u64,
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Hidden,
    /// The thumbnails alone.
    Rail,
    Open(f32),
}

pub struct Sidebar {
    library: Entity<Library>,
    settings: Entity<Settings>,
    picker: Entity<GamePicker>,
    filter: Entity<InputState>,
    marks_of: MarksOf,
    /// What `marks_of` gave last: the rows are made again only when it changes.
    marks: Marks,
    /// A tour runs: it shows the list open and leaves the user's width as it was.
    touring: Touring,
    /// The starred games the list does not hold; made again only when they or the catalog change.
    away: Vec<Away>,
    /// What `away` was made of: the catalog and the ids with their records, sorted.
    away_of: (Weak<Vec<model::Game>>, Vec<(GameId, Ref)>),
    /// Favorites (those not installed after them), then the rest.
    sections: [Vec<Entry>; 2],
    /// How the rows show their marks: words only while two or more engines are on.
    look: Badges,
    listing: Listing,
    /// The `⋮` menu is open.
    menu: bool,
    /// Where a right press off the rows opened it, in place of under `⋮`.
    menu_at: Option<Point<Pixels>>,
    row_menu: RowMenu,
    /// The row under the pointer: its name makes room for the star.
    hot: Option<ElementId>,
    /// A starred game's that is not installed, made with the others.
    not_installed: [Mark; 1],
    /// As the user dragged it; the prefs keep it once it rests.
    width: f32,
    /// A width the prefs do not have yet.
    unsaved: bool,
    _save: Task<()>,
}

impl Sidebar {
    /// Whoever owns what `marks` reads calls `remark` when it may have changed.
    #[expect(clippy::too_many_arguments, reason = "the slices it lists, and what the page gives it: marks, a tour, row menus")]
    pub fn new(
        library: Entity<Library>,
        settings: Entity<Settings>,
        picker: Entity<GamePicker>,
        marks: impl Fn(&App) -> Marks + 'static,
        touring: impl Fn(&App) -> bool + 'static,
        actions: Actions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&library, |sidebar, _, cx| {
            sidebar.relist(cx);
            cx.notify();
        })
        .detach();
        cx.observe(&settings, |sidebar, _, cx| {
            // A slider's drag or a game's pick changes no row: the list's prefs or the language do.
            let was = std::mem::replace(&mut sidebar.listing, listing(&sidebar.settings, cx));
            if (was.sort, was.trainer_only) != (sidebar.listing.sort, sidebar.listing.trainer_only) {
                sidebar.relist(cx);
            } else if was != sidebar.listing {
                sidebar.rebadge(cx);
            }
            cx.notify();
        })
        .detach();
        let (filter, typed) = filter_input(key::LIBRARY_FILTER, window, cx);
        typed.detach();
        // A row the filter hides never says the pointer left it.
        cx.subscribe(&filter, |sidebar, _, event: &InputEvent, _| {
            if matches!(event, InputEvent::Change) {
                sidebar.hot = None;
            }
        })
        .detach();
        let width = settings.read(cx).prefs().sidebar.unwrap_or(WIDTH);
        let listing = listing(&settings, cx);
        cx.on_app_quit(|sidebar, cx| {
            sidebar.save(cx);
            async {}
        })
        .detach();
        let mut sidebar = Self {
            library,
            settings,
            picker,
            filter,
            marks: marks(cx),
            marks_of: Box::new(marks),
            touring: Box::new(touring),
            away: Vec::new(),
            away_of: (Weak::new(), Vec::new()),
            sections: Default::default(),
            look: Badges::Text,
            listing,
            menu: false,
            menu_at: None,
            row_menu: RowMenu::new(actions),
            hot: None,
            not_installed: [Mark { word: SharedString::default(), role: Role::Neutral, framed: true }],
            width,
            unsaved: false,
            _save: Task::ready(()),
        };
        sidebar.relist(cx);
        sidebar
    }

    /// Takes the marks again: new favorites or play make the rows again, any change their marks.
    pub fn remark(&mut self, cx: &mut Context<Self>) {
        let marks = (self.marks_of)(cx);
        if marks == self.marks {
            return;
        }
        let relist = marks.favorites != self.marks.favorites || marks.played != self.marks.played;
        self.marks = marks;
        match relist {
            true => self.relist(cx),
            false => self.rebadge(cx),
        }
        cx.notify();
    }

    fn relist(&mut self, cx: &App) {
        // Row ids are places in the list, which may now be other games'.
        self.hot = None;
        self.refresh_away(cx);
        let favorites = &self.marks.favorites;
        let games = self.library.read(cx).games().iter().enumerate().map(|(place, game)| {
            Entry::Game(Listed { place, game: game.clone(), marks: Vec::new(), faint: false, label: SharedString::default() })
        });
        let (mut starred, rest): (Vec<_>, Vec<_>) =
            games.partition(|entry| matches!(entry, Entry::Game(listed) if favorites.contains_key(&listed.game.id)));
        starred.extend((0..self.away.len()).map(Entry::Away));
        self.sections = [starred, rest];
        self.rebadge(cx);
        if self.listing.trainer_only {
            self.sections[1].retain(|entry| !matches!(entry, Entry::Game(listed) if listed.faint));
        }
        self.sort();
    }

    /// Makes every row's marks again, from the engines on, the run and the badges' choice. Hidden, they are not drawn but
    /// still said.
    fn rebadge(&mut self, cx: &App) {
        let library = self.library.read(cx);
        let switches = library.engines(cx);
        let engines: Vec<Engine> = (0..)
            .zip(switches.list())
            .filter(|(_, (_, on))| *on)
            .map(|(place, (engine, _))| Engine { id: engine.id.clone(), tag: said(cx, &engine.tag), role: hue(place) })
            .collect();
        self.look = match self.listing.badges {
            Badges::Text if engines.len() < 2 => Badges::Dots,
            badges => badges,
        };
        let history = |id| match (self.listing.sort, self.marks.played.get(id)) {
            (Sort::LastPlayed, Some(&(at, _))) if at > 0 => {
                day(cx, at).map(|date| tf(cx, key::LIBRARY_PLAYED_ON, &[("date", Arg::Str(&date))]))
            }
            (Sort::MostPlayed, Some(&(_, secs))) => Some(played(secs, cx)),
            _ => None,
        };
        self.not_installed[0].word = t(cx, key::TRAINER_NOT_INSTALLED);
        for away in &mut self.away {
            away.label = label(&away.name, &self.not_installed, history(&away.id));
        }
        let words = Words {
            live: t(cx, key::LIBRARY_LIVE),
            waiting: t(cx, key::LIBRARY_WAITING),
            update: t(cx, key::LIBRARY_UPDATE),
            no_trainer: t(cx, key::LIBRARY_NO_TRAINER),
        };
        let look = Look { engines: &engines, words: &words, alone_marked: library.no_catalog() };
        let count =
            |tag: &str, held: usize| tf(cx, key::LIBRARY_ENGINE_COUNT, &[("engine", Arg::Str(tag)), ("count", Arg::Num(held as f64))]);
        let (live, waiting) = (self.marks.live.as_ref(), self.marks.waiting.as_ref());
        for listed in self.sections.iter_mut().flatten().filter_map(|entry| match entry {
            Entry::Game(listed) => Some(listed),
            Entry::Away(_) => None,
        }) {
            let run = match Some(&listed.game.id) {
                id if id == live => Run::Live,
                id if id == waiting => Run::Waiting,
                _ => Run::Idle,
            };
            (listed.marks, listed.faint) = marks(&listed.game, run, &look, count);
            listed.label = label(&listed.game.name, &listed.marks, history(&listed.game.id));
        }
    }

    fn search<'a>(&'a self, entry: &'a Entry) -> &'a str {
        match entry {
            Entry::Game(listed) => &listed.game.search,
            Entry::Away(at) => &self.away[*at].search,
        }
    }

    /// Closes its menus: the page leaves for the game.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.menu = false;
        self.row_menu.close();
        cx.notify();
    }

    /// The width it is drawn at.
    pub fn width(&self, cx: &App) -> f32 {
        match self.shape(cx) {
            Shape::Hidden => 0.,
            Shape::Rail => RAIL,
            Shape::Open(width) => width,
        }
    }

    fn shape(&self, cx: &App) -> Shape {
        let width = self.width;
        if width >= SPAN.min {
            Shape::Open(width.min(SPAN.max))
        } else if (self.touring)(cx) {
            Shape::Open(WIDTH)
        } else if width <= 0. {
            Shape::Hidden
        } else if width == RAIL && self.thumbnails(cx) {
            Shape::Rail
        } else {
            Shape::Open(SPAN.min)
        }
    }

    fn thumbnails(&self, cx: &App) -> bool {
        self.settings.read(cx).prefs().lead == Lead::Thumbnail
    }

    fn resize(&mut self, width: f32, cx: &mut Context<Self>) {
        (self.width, self.unsaved) = (width, true);
        cx.notify();
        self._save = cx.spawn(async move |sidebar, cx| {
            cx.background_executor().timer(SETTLE).await;
            sidebar.update(cx, Self::save).ok();
        });
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.unsaved) {
            let width = self.width;
            self.settings.update(cx, |settings, cx| settings.edit(|prefs| prefs.sidebar = Some(width), cx));
        }
    }

    /// `+ ADD` across the foot, or on the rail its `+` alone.
    fn add(&self, rail: bool, cx: &mut Context<Self>) -> AnyElement {
        const GROUP: &str = "add";
        let tk = tokens(cx);
        let (text_3, text_1) = (tk.color.text_3, tk.color.text_1);
        let press = cx.listener(|view, _, window, cx| view.picker.update(cx, |picker, cx| picker.add(window, cx)));
        let foot = h_flex().h(px(44.)).flex_none().border_t_1().border_color(tk.color.stroke_1);
        let name = t(cx, if rail { key::LIBRARY_ADD_GAME } else { key::LIBRARY_ADD });
        // An icon takes no color from its parent: it lights with the face as the caption does.
        let plus = icon(Icon::Plus.path(), if rail { 16. } else { 13. }, text_3).group_hover(GROUP, move |style| style.text_color(text_1));
        let add = pressable("add", name.clone(), Variant::Ghost, Role::Neutral, Size::Lg, cx)
            .group(GROUP)
            .size_full()
            .rounded_none()
            .text_color(text_3)
            .on_press(press)
            .child(plus);
        if rail {
            let add = add.tip(tip(name).side(Side::Right));
            return foot.child(anchor(anchor::ADD, add)).into_any_element();
        }
        foot.child(anchor(anchor::ADD, add.justify_start().px(tk.u(4.)).gap(tk.u(2.)).child(name))).into_any_element()
    }
}

impl Render for Sidebar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shape = self.shape(cx);
        if shape == Shape::Hidden {
            return div().into_any_element();
        }
        let rail = shape == Shape::Rail;
        // The rail has no filter: what was typed waits for the list's return.
        let query = if rail { String::new() } else { self.filter.read(cx).value().to_lowercase() };
        let total = self.library.read(cx).games().len() + self.away.len();
        let mut matches = 0;
        let sectioned = !self.sections[0].is_empty();
        let mut first = 1;
        let mut rows = Vec::new();
        for (title, at) in [(t(cx, key::LIBRARY_FAVORITES), 0), (t(cx, key::LIBRARY_GAMES), 1)] {
            let section = &self.sections[at];
            let shown: Vec<_> = (first..).zip(section).filter(|(_, entry)| self.search(entry).contains(&query)).collect();
            first += section.len();
            matches += shown.len();
            if rail && !rows.is_empty() && !shown.is_empty() {
                let tk = tokens(cx);
                rows.push(div().flex_none().w(px(CELL)).my(tk.u(1.5)).border_t_1().border_color(tk.color.stroke_1).into_any_element());
            } else if !rail && sectioned && !shown.is_empty() {
                rows.push(section_title(title, shown.len(), cx).into_any_element());
            }
            rows.extend(shown.into_iter().map(|(number, entry)| match entry {
                Entry::Game(listed) => self.game_row(number, listed, rail, cx),
                Entry::Away(at) => self.away_row(number, *at, rail, cx),
            }));
        }
        let tk = tokens(cx);
        if matches == 0 && total > 0 {
            rows.push(self.no_matches(rail, &query, cx).into_any_element());
        }
        let top = tk.u(if rail { 2.5 } else { 1. });
        // The rail centers its cells whatever the density's margins.
        // Edge to edge open: the rows' wash fills the width.
        let list = v_flex().id("games").flex_1().min_h_0().when(rail, |list| list.items_center());
        let list = list.when(!rail, |list| list.on_mouse_down(MouseButton::Right, Self::on_right_off(cx)));
        let list = list.pt(top).pb(tk.u(3.)).children(rows).overflow_y_scrollbar();
        let width = self.width(cx);
        let panel = bar(Edge::Right, cx)
            .id("game-list")
            .flex()
            .flex_col()
            .w(px(width))
            .flex_none()
            .h_full()
            .when(!rail, |bar| bar.child(self.head(matches, total, cx)))
            .child(list)
            .child(self.add(rail, cx));
        self.with_actions(panel, cx).into_any_element()
    }
}

/// Shared by accessibility and the row's status tips.
fn label(name: &str, marks: &[Mark], history: Option<SharedString>) -> SharedString {
    let mut label = name.to_owned();
    for detail in marks.iter().map(|mark| &mark.word).chain(history.iter()) {
        label.push_str(", ");
        label.push_str(detail);
    }
    label.into()
}

fn listing(settings: &Entity<Settings>, cx: &App) -> Listing {
    let prefs = settings.read(cx).prefs();
    let texts = cx.global::<Texts>().revision();
    Listing { badges: prefs.badges, sort: prefs.sort, trainer_only: prefs.with_trainer_only, texts }
}

/// The list's edge, which the page lays over the pane's: dragged, it sizes the list. None while a tour shows the list.
pub fn edge(sidebar: &Entity<Sidebar>, cx: &App) -> Option<impl IntoElement> {
    let this = sidebar.read(cx);
    if (this.touring)(cx) {
        return None;
    }
    let span = if this.thumbnails(cx) { SPAN } else { BARE };
    let sidebar = sidebar.downgrade();
    Some(grip("sidebar-edge", t(cx, key::LIBRARY_RESIZE), this.width(cx), span, move |width, _, cx| {
        sidebar.update(cx, |sidebar, cx| sidebar.resize(width, cx)).ok();
    }))
}

/// The pane before there is a game to open.
pub fn vacant(library: &Library, cx: &App) -> Div {
    match (library.list(), library.catalog_failure()) {
        (None, _) => notice_card(t(cx, key::LIBRARY_SCANNING_TAG), t(cx, key::LIBRARY_SCANNING), t(cx, key::LIBRARY_SCANNING_BODY), cx),
        (Some(_), Some(failure)) => catalog_failed(failure, cx),
        (Some(_), None) => notice_card(t(cx, key::LIBRARY_EMPTY_TAG), t(cx, key::LIBRARY_EMPTY), t(cx, key::LIBRARY_EMPTY_BODY), cx),
    }
}

/// The notice where a catalog record would show: the catalog could not be read.
pub fn catalog_failed(failure: &Failure, cx: &App) -> Div {
    notice_card(t(cx, key::CATALOG_FAILED_TAG), t(cx, key::CATALOG_FAILED), failed(cx, key::CATALOG_FAILED_BODY, failure), cx)
}
