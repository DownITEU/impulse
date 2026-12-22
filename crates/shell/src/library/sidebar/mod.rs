//! The game list at the left: favorites first (those not installed after them), the hidden games last when asked for,
//! each part in the user's order, a filter, `+ ADD`; and the pane's notice before there is a game. Its edge sizes it:
//! free, a rail of thumbnails, or hidden.

mod actions;
mod away;
mod badges;
mod head;
mod order;
mod row;
mod shown;

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Weak},
    time::Duration,
};

use actions::RowMenu;
pub use actions::{Actions, Favorite};
use away::Away;
use badges::{Engine, Look, Mark, Run, Words, hue, marks};
use client::library::{Game, GameId};
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, IntoElement, Pixels, Point, Render, SharedString, Task, Window,
    component::{VirtualListScrollHandle, h_flex, input::InputState},
    div,
    prelude::*,
    px,
};
use i18n::Arg;
pub use order::Played;
pub(in crate::library) use order::order;
use shown::Shown;
use tweak_ui::{
    Role, tokens,
    widgets::{Edge, Press, Side, Size, Span, Variant, WithTip, anchor, bar, grip, icon, pressable, tip},
};

use model::{Failure, Ref};

use super::{GamePicker, Library, RowsChanged};
use crate::{
    settings::{Badges, Lead, Settings, Sort},
    ui::{
        anchor,
        assets::Icon,
        input::filter_with,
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
/// The hidden games' place in `sections`.
const HIDDEN: usize = 2;
/// A drag moves the edge on every pointer move: the width is written once it rests.
const SETTLE: Duration = Duration::from_millis(300);

/// What other slices mark on the rows.
#[derive(Default, PartialEq)]
pub struct Marks {
    /// The starred games, installed or not, each with the record it shows as while not listed.
    pub favorites: HashMap<GameId, Option<Ref>>,
    pub hidden: HashSet<GameId>,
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
    key: u64,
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
    show_hidden: bool,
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
    /// Favorites (those not installed after them), the rest, then the hidden ones.
    sections: [Vec<Entry>; 3],
    /// How the rows show their marks: words only while two or more engines are on.
    look: Badges,
    listing: Listing,
    /// The `⋮` menu is open.
    menu: bool,
    /// Where a right press off the rows opened it, in place of under `⋮`.
    menu_at: Option<Point<Pixels>>,
    row_menu: RowMenu,
    query: String,
    shown: Shown,
    scroll: VirtualListScrollHandle,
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
        cx.observe(&library, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&library, |sidebar, _, _: &RowsChanged, cx| sidebar.relist(cx)).detach();
        cx.observe(&settings, |sidebar, _, cx| {
            // A slider's drag or a game's pick changes no row: the list's prefs or the language do.
            let was = std::mem::replace(&mut sidebar.listing, listing(&sidebar.settings, cx));
            if (was.sort, was.trainer_only) != (sidebar.listing.sort, sidebar.listing.trainer_only) {
                sidebar.relist(cx);
            } else if was.show_hidden != sidebar.listing.show_hidden {
                sidebar.refilter(cx);
            } else if was != sidebar.listing {
                sidebar.rebadge(cx);
            }
            sidebar.reshape(cx);
        })
        .detach();
        let (filter, typed) = filter_with(key::LIBRARY_FILTER, window, cx, |sidebar, filter, cx| {
            sidebar.query = filter.value().to_lowercase();
            sidebar.refilter(cx);
            sidebar.scroll.set_offset(Point::default());
        });
        typed.detach();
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
            query: String::new(),
            shown: Shown::default(),
            scroll: VirtualListScrollHandle::new(),
            not_installed: [Mark { word: SharedString::default(), role: Role::Neutral, framed: true }],
            width,
            unsaved: false,
            _save: Task::ready(()),
        };
        sidebar.relist(cx);
        sidebar
    }

    /// Takes the marks again: new favorites, hidden games or play make the rows again, any change their marks.
    pub fn remark(&mut self, cx: &mut Context<Self>) {
        let marks = (self.marks_of)(cx);
        if marks == self.marks {
            return;
        }
        let was = &self.marks;
        let relist = marks.favorites != was.favorites || marks.hidden != was.hidden || marks.played != was.played;
        self.marks = marks;
        match relist {
            true => self.relist(cx),
            false => self.rebadge(cx),
        }
        cx.notify();
    }

    fn relist(&mut self, cx: &App) {
        self.row_menu.close();
        self.refresh_away(cx);
        let mut sections: [Vec<Entry>; 3] = Default::default();
        for game in self.library.read(cx).games() {
            let section = match &game.id {
                id if self.marks.hidden.contains(id) => HIDDEN,
                id => usize::from(!self.marks.favorites.contains_key(id)),
            };
            sections[section].push(Entry::Game(Listed {
                key: gpui_kit::hash(&game.id),
                game: game.clone(),
                marks: Vec::new(),
                faint: false,
                label: SharedString::default(),
            }));
        }
        sections[0].extend((0..self.away.len()).map(Entry::Away));
        self.sections = sections;
        self.rebadge(cx);
        if self.listing.trainer_only {
            self.sections[1].retain(|entry| !matches!(entry, Entry::Game(listed) if listed.faint));
        }
        self.sort();
        self.refilter(cx);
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
        self.reshape(cx);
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
        let total = self.library.read(cx).games().len() + self.away.len() - self.shown.left_out;
        let list = self.list(rail, total, cx);
        let matches = self.shown.matches;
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
    Listing { badges: prefs.badges, sort: prefs.sort, trainer_only: prefs.with_trainer_only, show_hidden: prefs.show_hidden, texts }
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
