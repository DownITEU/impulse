//! The game list at the left: favorites first (those not installed after them), a filter, `+ ADD`; and the pane's
//! notice before there is a game. Its edge sizes it: free, a rail of thumbnails, or hidden.

mod badges;
mod row;

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Weak},
    time::Duration,
};

use badges::{Engine, Look, Mark, Run, Words, hue, marks};
use client::library::{Game, GameId, by_name};
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, IntoElement, Render, SharedString, Task, Window,
    component::{h_flex, input::InputState, scroll::ScrollableElement, v_flex},
    div,
    prelude::*,
    px,
};
use i18n::Arg;
use row::section_title;
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Edge, Press, Side, Size, Span, Variant, WithTip, anchor, bar, grip, icon, pressable, segmented, text, text_field, tip},
};

use model::{Failure, Image, Ref};

use super::{GamePicker, Library};
use crate::{
    settings::{Badges, Lead, Settings},
    ui::{
        anchor,
        assets::Icon,
        input::{filter_input, slash},
        key, notice_card,
        text::{Texts, failed, t, text as said, tf},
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
    game: Arc<Game>,
    marks: Vec<Mark>,
    /// No engine on has a trainer for it.
    faint: bool,
    /// Its name and its marks' words: dots alone would say them by color.
    label: SharedString,
}

/// A starred catalog game not installed.
struct Away {
    id: GameId,
    record: Ref,
    name: SharedString,
    /// Its name and `Not installed`, made with the marks.
    label: SharedString,
    /// Lower case, for the filter.
    search: String,
    thumbnail: Option<Image>,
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
    /// The starred games the list does not hold, by name; made again only when they or the catalog change.
    away: Vec<Away>,
    /// What `away` was made of: the catalog and the ids with their records, sorted.
    away_of: (Weak<Vec<model::Game>>, Vec<(GameId, Ref)>),
    /// Favorites (those not installed after them), then the rest.
    sections: [Vec<Entry>; 2],
    /// The rows say their marks in words, taller; else in dots.
    text: bool,
    /// What the marks were made with: the badges' choice and the texts' revision.
    badged: (Badges, u64),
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
    pub fn new(
        library: Entity<Library>,
        settings: Entity<Settings>,
        picker: Entity<GamePicker>,
        marks: impl Fn(&App) -> Marks + 'static,
        touring: impl Fn(&App) -> bool + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&library, |sidebar, _, cx| {
            sidebar.relist(cx);
            cx.notify();
        })
        .detach();
        cx.observe(&settings, |sidebar, _, cx| {
            // A slider's drag or a game's pick changes no mark: the badges' choice or the language does.
            if sidebar.badged != badging(&sidebar.settings, cx) {
                sidebar.rebadge(cx);
            }
            cx.notify();
        })
        .detach();
        let (filter, typed) = filter_input(key::LIBRARY_FILTER, window, cx);
        typed.detach();
        let width = settings.read(cx).prefs().sidebar.unwrap_or(WIDTH);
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
            text: false,
            badged: (Badges::Text, 0),
            not_installed: [Mark { word: SharedString::default(), role: Role::Neutral, framed: true }],
            width,
            unsaved: false,
            _save: Task::ready(()),
        };
        sidebar.relist(cx);
        sidebar
    }

    /// Takes the marks again: new favorites make the rows again, any change their marks.
    pub fn remark(&mut self, cx: &mut Context<Self>) {
        let marks = (self.marks_of)(cx);
        if marks == self.marks {
            return;
        }
        let relist = marks.favorites != self.marks.favorites;
        self.marks = marks;
        match relist {
            true => self.relist(cx),
            false => self.rebadge(cx),
        }
        cx.notify();
    }

    fn relist(&mut self, cx: &App) {
        self.refresh_away(cx);
        let favorites = &self.marks.favorites;
        let games = self
            .library
            .read(cx)
            .games()
            .iter()
            .map(|game| Entry::Game(Listed { game: game.clone(), marks: Vec::new(), faint: false, label: SharedString::default() }));
        let (mut starred, rest): (Vec<_>, Vec<_>) =
            games.partition(|entry| matches!(entry, Entry::Game(listed) if favorites.contains_key(&listed.game.id)));
        starred.extend((0..self.away.len()).map(Entry::Away));
        self.sections = [starred, rest];
        self.rebadge(cx);
    }

    /// Makes every row's marks again, from the engines on, the run and the badges' choice.
    fn rebadge(&mut self, cx: &App) {
        let library = self.library.read(cx);
        let switches = library.engines(cx);
        let engines: Vec<Engine> = (0..)
            .zip(switches.list())
            .filter(|(_, (_, on))| *on)
            .map(|(place, (engine, _))| Engine { id: engine.id.clone(), tag: said(cx, &engine.tag), role: hue(place) })
            .collect();
        self.badged = badging(&self.settings, cx);
        self.text = engines.len() > 1 && self.badged.0 == Badges::Text;
        self.not_installed[0].word = t(cx, key::TRAINER_NOT_INSTALLED);
        for away in &mut self.away {
            away.label = label(&away.name, &self.not_installed);
        }
        let words = Words {
            live: t(cx, key::LIBRARY_LIVE),
            waiting: t(cx, key::LIBRARY_WAITING),
            update: t(cx, key::LIBRARY_UPDATE),
            no_trainer: t(cx, key::LIBRARY_NO_TRAINER),
        };
        let look = Look { engines: &engines, words: &words, text: self.text, alone_marked: library.no_catalog() };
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
            listed.label = label(&listed.game.name, &listed.marks);
        }
    }

    fn search<'a>(&'a self, entry: &'a Entry) -> &'a str {
        match entry {
            Entry::Game(listed) => &listed.game.search,
            Entry::Away(at) => &self.away[*at].search,
        }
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

    /// Makes `away` again when the starred games the list does not hold, or the catalog, changed.
    fn refresh_away(&mut self, cx: &App) {
        let library = self.library.read(cx);
        let catalog = library.list().map_or_else(Weak::new, |list| Arc::downgrade(&list.catalog));
        let mut ids: Vec<(GameId, Ref)> = self
            .marks
            .favorites
            .iter()
            .filter(|(id, _)| library.game(id).is_none())
            .filter_map(|(id, record)| Some((id.clone(), record.clone()?)))
            .collect();
        ids.sort_by(|a, b| a.0.cmp(&b.0));
        if catalog.ptr_eq(&self.away_of.0) && ids == self.away_of.1 {
            return;
        }
        let wanted: HashSet<&Ref> = ids.iter().map(|(_, record)| record).collect();
        let records: HashMap<&Ref, &model::Game> = library
            .list()
            .map(|list| list.catalog.iter().filter(|record| wanted.contains(&record.id)).map(|record| (&record.id, record)).collect())
            .unwrap_or_default();
        self.away = ids
            .iter()
            .filter_map(|(id, record)| Some((id, *records.get(record)?)))
            .map(|(id, record)| Away {
                id: id.clone(),
                record: record.id.clone(),
                name: record.name.clone().into(),
                label: SharedString::default(),
                search: record.name.to_lowercase(),
                thumbnail: record.thumbnail.clone().map(Image::Url),
            })
            .collect();
        self.away.sort_by(|a, b| by_name(&a.search, &b.search));
        self.away_of = (catalog, ids);
    }

    /// `+ ADD` across the foot, or on the rail its `+` alone.
    fn add(&self, rail: bool, cx: &mut Context<Self>) -> AnyElement {
        const GROUP: &str = "add";
        let tk = tokens(cx);
        let (text_3, text_1) = (tk.color.text_3, tk.color.text_1);
        let press = cx.listener(|view, _, window, cx| view.picker.update(cx, |picker, cx| picker.add(window, cx)));
        let foot = h_flex().h(px(44.)).flex_none().border_t_1().border_color(tk.color.stroke_1);
        let name = t(cx, if rail { key::LIBRARY_ADD_GAME } else { key::LIBRARY_ADD });
        let add = pressable("add", name.clone(), Variant::Ghost, Role::Neutral, Size::Lg, cx)
            .size_full()
            .rounded_none()
            .text_color(text_3)
            .on_press(press);
        if rail {
            // An icon takes no color from its parent: it lights with the face as the caption does.
            let plus = icon(Icon::Plus.path(), 16., text_3).group_hover(GROUP, move |style| style.text_color(text_1));
            let add = add.group(GROUP).child(plus).tip(tip(name).side(Side::Right));
            return foot.child(anchor(anchor::ADD, add)).into_any_element();
        }
        foot.child(anchor(anchor::ADD, add.justify_start().px(tk.u(4.)).child(name))).into_any_element()
    }

    /// The count, the badges' choice while two or more engines are on, and the filter over the list.
    fn head(&self, count: usize, cx: &App) -> Div {
        let tk = tokens(cx);
        let choice = (self.library.read(cx).engines(cx).enabled().nth(1).is_some()).then(|| {
            const BADGES: [Badges; 2] = [Badges::Dots, Badges::Text];
            let at = BADGES.iter().position(|&badges| badges == self.settings.read(cx).prefs().badges).unwrap_or(1);
            let settings = self.settings.clone();
            let labels = [t(cx, key::LIBRARY_BADGES_DOTS), t(cx, key::LIBRARY_BADGES_TEXT)];
            segmented("badges", t(cx, key::BADGES), labels, at, move |at, _, cx| {
                settings.update(cx, |settings, cx| settings.edit(|prefs| prefs.badges = BADGES[at], cx));
            })
            .icons([Icon::BadgeDots.path(), Icon::BadgeWords.path()])
        });
        v_flex()
            .flex_none()
            .child(
                h_flex()
                    .h(px(44.))
                    .pl(tk.u(4.))
                    .pr(tk.u(2.5))
                    .justify_between()
                    .border_b_1()
                    .border_color(tk.color.stroke_1)
                    .child(
                        h_flex()
                            .gap(tk.u(1.75))
                            .child(text(Text::Meta, t(cx, key::LIBRARY_GAMES), cx).text_color(tk.color.text_3))
                            .child(text(Text::Meta, "/", cx).text_color(tk.color.text_4))
                            .child(text(Text::Meta, count.to_string(), cx).text_color(tk.color.text_2)),
                    )
                    .children(choice),
            )
            .child(text_field(&self.filter, t(cx, key::LIBRARY_FILTER)).mx(tk.u(3.)).mt(tk.u(2.5)).mb(tk.u(1.5)).leading(slash(cx)))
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
        let count = self.library.read(cx).games().len();
        let sectioned = !self.sections[0].is_empty();
        let mut first = 1;
        let mut rows = Vec::new();
        for (title, at) in [(t(cx, key::LIBRARY_FAVORITES), 0), (t(cx, key::LIBRARY_GAMES), 1)] {
            let section = &self.sections[at];
            let shown: Vec<_> = (first..).zip(section).filter(|(_, entry)| self.search(entry).contains(&query)).collect();
            first += section.len();
            if rail && !rows.is_empty() && !shown.is_empty() {
                let tk = tokens(cx);
                rows.push(div().flex_none().w(px(CELL)).my(tk.u(1.5)).border_t_1().border_color(tk.color.stroke_1).into_any_element());
            } else if !rail && sectioned && !shown.is_empty() {
                rows.push(section_title(title, shown.len(), cx).into_any_element());
            }
            rows.extend(shown.into_iter().map(|(number, entry)| match entry {
                Entry::Game(listed) => self.game_row(number, listed, rail, cx),
                Entry::Away(at) => self.away_row(number, &self.away[*at], rail, cx),
            }));
        }
        let tk = tokens(cx);
        if rows.is_empty() && self.sections.iter().any(|section| !section.is_empty()) {
            rows.push(
                text(Text::Meta, t(cx, key::LIBRARY_NO_MATCH), cx)
                    .px(tk.u(4.))
                    .py(tk.u(2.5))
                    .text_color(tk.color.text_4)
                    .into_any_element(),
            );
        }
        let top = tk.u(if rail { 2.5 } else { 1. });
        // The rail centers its cells whatever the density's margins.
        // Edge to edge open: the rows' wash fills the width.
        let list = v_flex().id("games").flex_1().min_h_0().when(rail, |list| list.items_center());
        let list = list.pt(top).pb(tk.u(3.)).children(rows).overflow_y_scrollbar();
        let width = self.width(cx);
        bar(Edge::Right, cx)
            .flex()
            .flex_col()
            .w(px(width))
            .flex_none()
            .h_full()
            .when(!rail, |bar| bar.child(self.head(count, cx)))
            .child(list)
            .child(self.add(rail, cx))
            .into_any_element()
    }
}

/// `name, Live, CE 2, Wand`: a row's accessible name.
fn label(name: &str, marks: &[Mark]) -> SharedString {
    marks.iter().fold(name.to_owned(), |label, mark| format!("{label}, {}", mark.word)).into()
}

fn badging(settings: &Entity<Settings>, cx: &App) -> (Badges, u64) {
    (settings.read(cx).prefs().badges, cx.global::<Texts>().revision())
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
