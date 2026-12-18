//! What the sidebar lists and the map shows: the filters, the search and the open group.

use std::rc::Rc;

use client::map::state::{Group, Hide, Layers, Link, Saved, Tally, UserPin, View, pack_of};
use gpui_kit::Context;
use model::Map;
use rustc_hash::FxHashSet;

use super::{Board, BoardEvent};
use crate::{Load, map::group};

/// A place a list shows: the map's pin by index, or the user's by id.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Place {
    Map(usize),
    Mine(Rc<str>),
}

/// An open group: its category and place in it, and its id, which outlives a copy of the map or of the state.
pub(super) struct Scope {
    at: (usize, usize),
    id: Link,
}

impl Board {
    pub(in crate::map) fn search(&mut self, query: String) {
        self.query = query;
        self.index();
        self.match_marks();
    }

    pub fn set_query(&mut self, query: String, cx: &mut Context<Self>) {
        self.search(query);
        cx.emit(BoardEvent::Filtered);
        cx.notify();
    }

    pub fn searching(&self) -> bool {
        !self.query.is_empty()
    }

    /// The open group's category and place in it.
    pub fn scope(&self) -> Option<(usize, usize)> {
        self.scope.as_ref().map(|scope| scope.at)
    }

    /// Built-in views replace the filters but keep the search, scope and My pins switch.
    pub fn available(&self, map: &Map) -> Tally {
        let marks = self.marks(map);
        let pins =
            (0..map.pins.len()).filter(|&i| !self.layers.hides(i) && self.matches(map, i)).map(|i| self.saved.found(&map.pins[i].id));
        let mine = self.saved.pins().filter(|pin| marks.matches(pin) && marks.enabled(pin)).map(|pin| self.saved.found_mine(pin));
        pins.chain(mine).fold(Tally::default(), |mut tally, found| {
            tally.add(found);
            tally
        })
    }

    pub fn scoped_group(&self) -> Option<&Group> {
        self.scope().map(|at| self.layers.group(at))
    }

    /// Drilling into a group narrows the current search without losing it on Back.
    pub fn set_scope(&mut self, at: Option<(usize, usize)>, cx: &mut Context<Self>) {
        self.scope = at.map(|at| Scope { at, id: self.layers.group(at).id.clone() });
        self.packs_only = false;
        cx.emit(BoardEvent::Filtered);
        cx.notify();
    }

    /// FROM PACKS, which goes with its group however the group goes (a reload, another map); ORIGINAL sets it aside.
    pub fn packs_only(&self) -> bool {
        self.packs_only && self.scope.is_some() && !self.saved.original()
    }

    /// FROM PACKS or ALL in the open group's list.
    pub fn set_packs_only(&mut self, on: bool, cx: &mut Context<Self>) {
        self.packs_only = on && self.scope.is_some();
        cx.emit(BoardEvent::Filtered);
        cx.notify();
    }

    /// The open group by its id, in fresher layers.
    pub(super) fn rescope(&mut self) {
        self.scope = self.scope.take().and_then(|Scope { id, .. }| self.layers.at(&id).map(|at| Scope { at, id }));
    }

    // Most maps are never searched: the lowercased copy of every description waits for the first query.
    pub(super) fn index(&mut self) {
        let Load::Ready(map) = &self.map else { return };
        if self.query.is_empty() || !self.haystacks.is_empty() {
            return;
        }
        self.haystacks = map
            .pins
            .iter()
            .map(|pin| {
                format!("{}\n{}\n{}\n{}", pin.name, group(map, pin).name, map.categories[pin.group.0].name, pin.description).to_lowercase()
            })
            .collect();
    }

    fn matches(&self, map: &Map, index: usize) -> bool {
        let pin = &map.pins[index];
        let seen = match self.layers.hider(index) {
            Hide::No => !self.packs_only(),
            Hide::Packs => self.scope.is_some(),
            Hide::User => false,
        };
        seen && self.scope().is_none_or(|scope| pin.group == scope)
            && (self.query.is_empty() || self.haystacks[index].contains(&self.query))
    }

    /// A group can be inspected even when switched off, including pins hidden by its packs.
    pub fn listed(&self, map: &Map, index: usize) -> bool {
        if self.scope.is_some() { self.matches(map, index) && self.passes(map, index) } else { self.shows(map, index) }
    }

    pub fn shows(&self, map: &Map, index: usize) -> bool {
        !self.layers.hides(index)
            && self.matches(map, index)
            && self.passes(map, index)
            && !self.saved.view().hides(&self.layers.group(map.pins[index].group).id)
    }

    /// What tells which of the user's pins are listed and shown.
    pub fn marks(&self, map: &Map) -> Marks {
        Marks {
            saved: self.saved.clone(),
            layers: self.layers.clone(),
            scope: self.scope(),
            matched: self.searching().then(|| self.matched.clone()),
            teleports: self.teleports(map),
            packs_only: self.packs_only(),
        }
    }

    /// The search's finds among the user's pins: by name, group, category and description, as the map's.
    pub(super) fn match_marks(&mut self) {
        let query = &self.query;
        let finds = |pin: &&UserPin| {
            let (group, category) = match self.layers.group_of(pin) {
                Some((category, group)) => {
                    let category = &self.layers.categories[category];
                    (category.groups[group].name.as_str(), category.name.as_str())
                }
                None => ("", ""),
            };
            [pin.name.as_str(), group, category, &pin.description].iter().any(|words| words.to_lowercase().contains(query.as_str()))
        };
        let matched =
            if query.is_empty() { FxHashSet::default() } else { self.saved.pins().filter(finds).map(|pin| pin.id.clone()).collect() };
        self.matched = Rc::new(matched);
    }

    /// The filters; TELEPORTABLE ONLY counts where the trainer teleports.
    fn passes(&self, map: &Map, index: usize) -> bool {
        let pin = &map.pins[index];
        !filtered(self.saved.view(), self.saved.found(&pin.id), pin.position.is_some(), self.teleports(map))
    }

    /// Whether a place is found by its name (a map pin's haystack's first line), not its group or description.
    pub fn named(&self, place: &Place) -> bool {
        match place {
            Place::Map(index) => self.haystacks[*index].lines().next().is_some_and(|name| name.contains(&self.query)),
            Place::Mine(id) => self.saved.pin(id).is_some_and(|pin| pin.name.to_lowercase().contains(&self.query)),
        }
    }

    pub fn is_found(&self, map: &Map, place: &Place) -> bool {
        match place {
            Place::Map(index) => self.saved.found(&map.pins[*index].id),
            Place::Mine(id) => self.saved.pin(id).is_some_and(|pin| self.saved.found_mine(pin)),
        }
    }
}

/// What UNFOUND ONLY, FOUND ONLY and TELEPORTABLE ONLY (where the trainer `teleports`) leave out.
fn filtered(view: &View, found: bool, placed: bool, teleports: bool) -> bool {
    view.filters.unfound_only && found || view.filters.found_only && !found || view.filters.teleport_only && teleports && !placed
}

/// What tells which of the user's pins are listed and shown, as the map's are: a frame holds one while it paints.
#[derive(Clone)]
pub struct Marks {
    pub saved: Rc<Saved>,
    pub layers: Rc<Layers>,
    scope: Option<(usize, usize)>,
    // While a search runs, the pins it finds.
    matched: Option<Rc<FxHashSet<Rc<str>>>>,
    teleports: bool,
    packs_only: bool,
}

impl Marks {
    fn matches(&self, pin: &UserPin) -> bool {
        (!self.packs_only || pack_of(&pin.id).is_some())
            && self.scope.is_none_or(|scope| Some(scope) == self.layers.group_of(pin))
            && self.matched.as_ref().is_none_or(|matched| matched.contains(&pin.id))
    }

    fn enabled(&self, pin: &UserPin) -> bool {
        self.saved.view().pins_shown() || pack_of(&pin.id).is_some() || self.layers.group_of(pin).is_some()
    }

    fn passes(&self, pin: &UserPin) -> bool {
        self.matches(pin) && !filtered(self.saved.view(), self.saved.found_mine(pin), pin.position.is_some(), self.teleports)
    }

    pub fn listed(&self, pin: &UserPin) -> bool {
        if self.scope.is_some() { self.passes(pin) } else { self.shows(pin) }
    }

    pub fn shows(&self, pin: &UserPin) -> bool {
        self.passes(pin)
            && self.enabled(pin)
            && self.layers.group_of(pin).is_none_or(|at| !self.saved.view().hides(&self.layers.group(at).id))
    }

    /// As drawn, bottom to top: the oldest first, the open one last, which shows whatever hides the rest.
    pub fn order<'a>(&'a self, open: Option<&'a str>) -> impl DoubleEndedIterator<Item = &'a UserPin> {
        let saved = &self.saved;
        saved.pins().filter(move |pin| Some(&*pin.id) != open && self.shows(pin)).chain(open.and_then(|id| saved.pin(id)))
    }
}
