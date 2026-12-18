//! The list's shape: sections, deeper groups as sub-headers, a row under its parent, a value's actions on its row, what
//! cannot be set folded at the end of its group. What pins do not change is made with the sheet; pins, folds, hidden
//! sections and a filter apply per draw.

#[cfg(test)]
mod tests;

use std::collections::{BTreeSet, HashMap, HashSet};

use model::{Cheat, Kind};

use super::{PINNED, Sheet};

/// A trainer of more rows opens with Pinned and its first section only.
const BIG: usize = 50;

/// What pins do not change, by cheat.
pub(super) struct Outline {
    /// How many parents up it nests.
    depth: Vec<usize>,
    /// The ancestor whose section and groups it shows in: a row nests under its parent wherever its own groups are.
    root: Vec<usize>,
    /// The value it acts on, drawn on that value's row.
    host: Vec<Option<usize>>,
    /// A value's actions, in order.
    actions: Vec<Vec<usize>>,
    /// It cannot be set, or nests under one that cannot: it folds into its group's last line.
    unsupported: Vec<bool>,
}

impl Outline {
    pub(super) fn new(cheats: &[Cheat], at: &HashMap<&str, usize>, parents: &[Option<usize>]) -> Self {
        let host: Vec<Option<usize>> = cheats.iter().map(|cheat| at.get(cheat.shown.action.as_ref()?.0.as_str()).copied()).collect();
        let mut actions = vec![Vec::new(); cheats.len()];
        for (index, value) in host.iter().enumerate() {
            if let Some(value) = *value {
                actions[value].push(index);
            }
        }
        let (mut depth, mut root, mut unsupported) =
            (vec![0; cheats.len()], (0..cheats.len()).collect::<Vec<_>>(), vec![false; cheats.len()]);
        for (index, cheat) in cheats.iter().enumerate() {
            let own = cheat.kind == Kind::Unknown;
            // A parent is listed first, so its own are known by now.
            match parents[index].filter(|&parent| parent < index) {
                Some(parent) => {
                    (depth[index], root[index], unsupported[index]) = (depth[parent] + 1, root[parent], own || unsupported[parent]);
                }
                None => unsupported[index] = own,
            }
        }
        Self { depth, root, host, actions, unsupported }
    }

    pub(super) fn unsupported(&self, index: usize) -> bool {
        self.unsupported[index]
    }
}

/// The lines a list draws and what they leave out.
#[derive(Debug, PartialEq)]
pub struct Listing {
    pub lines: Vec<Line>,
    /// Every row of the trainer but a value's actions, whatever the folds, the filter and the hidden sections.
    pub total: usize,
    /// The sections left out: those of the `hidden` ids that hold a row, outside Pinned.
    pub hidden: usize,
}

/// A line of the list, in the order drawn.
#[derive(Debug, PartialEq)]
pub enum Line {
    /// `first`: the row whose groups or category name it.
    Section { id: String, first: usize, rows: usize, live: usize, folded: bool },
    /// A deeper group, at `level` 1 and down.
    Group { id: String, name: String, level: usize, rows: usize, live: usize, folded: bool },
    /// What cannot be set in a section or group, on one line that opens; its rows follow it while open.
    Unsupported { id: String, level: usize, rows: Vec<usize>, open: bool },
    /// `number`: its place among every row, whatever the folds and the filter.
    Row { index: usize, level: usize, depth: usize, number: usize },
}

impl Sheet {
    /// Includes dependents whose parent can never be activated.
    pub fn unsupported(&self, index: usize) -> bool {
        self.outline.unsupported(index)
    }

    /// A value's actions, drawn on its row.
    pub fn actions(&self, index: usize) -> impl Iterator<Item = usize> + '_ {
        self.outline.actions[index].iter().copied()
    }

    /// How many parents up it nests.
    pub fn depth(&self, index: usize) -> usize {
        self.outline.depth[index]
    }

    /// Only a row at the top that can be set takes a pin: what nests under it and its actions move with it.
    pub fn pinnable(&self, index: usize) -> bool {
        self.outline.depth[index] == 0 && self.outline.host[index].is_none() && !self.outline.unsupported[index]
    }

    /// The top row it moves with: its own root's, or its value's for an action.
    pub(super) fn family(&self, index: usize) -> usize {
        self.outline.root[self.outline.host[index].unwrap_or(index)]
    }

    /// In Pinned: its top row is pinned.
    pub(super) fn in_pinned(&self, index: usize) -> bool {
        self.pinned.contains(&self.family(index))
    }

    /// Pinned families first, then visible sections. Filtering ignores folds but not hidden sections.
    pub fn listing(&self, shows: Option<&dyn Fn(usize) -> bool>, opened: &HashSet<String>, hidden: &BTreeSet<String>) -> Listing {
        self.walk(shows, opened, hidden, true)
    }

    /// Every line, no fold closed and no section hidden; an unsupported line's rows only in it.
    pub fn whole(&self) -> Vec<Line> {
        self.walk(None, &HashSet::new(), &BTreeSet::new(), false).lines
    }

    fn walk(&self, shows: Option<&dyn Fn(usize) -> bool>, opened: &HashSet<String>, hidden: &BTreeSet<String>, folds: bool) -> Listing {
        let mut walk = Walk { sheet: self, shows, opened, folds, lines: Vec::new(), open: Vec::new(), number: 0 };
        let mut pinned: Vec<usize> = self.own_rows().filter(|&index| self.in_pinned(index)).collect();
        // A family together, whatever lies between its rows in the trainer.
        pinned.sort_by_key(|&index| (self.family(index), index));
        if let Some(&first) = pinned.first() {
            walk.enter(PINNED, 0, first, None);
            for index in pinned {
                walk.place(index, 0);
            }
            walk.close();
        }
        let mut skipped = 0;
        for (id, rows) in self.buckets() {
            if hidden.contains(id) {
                skipped += 1;
                // Numbered still: a row keeps its number whatever is hidden.
                walk.number += rows.len();
                continue;
            }
            walk.enter(id, 0, self.outline.root[rows[0]], None);
            for index in rows {
                let groups = &self.cheats[self.outline.root[index]].shown.groups;
                let path = groups.get(1..).unwrap_or_default();
                // The groups open past the section that this row is not in close; the ones it is in and are not open open.
                let kept = walk.open[1..].iter().zip(path).take_while(|(open, (id, _))| open.id == id.as_str()).count();
                while walk.open.len() > kept + 1 {
                    walk.close();
                }
                for (level, (id, name)) in path.iter().enumerate().skip(kept) {
                    walk.enter(id, level + 1, index, Some(name.as_str()));
                }
                walk.place(index, path.len());
            }
            while !walk.open.is_empty() {
                walk.close();
            }
        }
        Listing { lines: walk.lines, total: walk.number, hidden: skipped }
    }

    /// Each section in the trainer's order, Pinned left out: its id, the row that names it and how many rows it holds.
    pub fn sections(&self) -> impl Iterator<Item = (&str, usize, usize)> {
        self.buckets().into_iter().map(|(id, rows)| (id, self.outline.root[rows[0]], rows.len()))
    }

    /// The rows drawn on their own: all but a value's actions.
    fn own_rows(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.cheats.len()).filter(|index| self.outline.host[*index].is_none())
    }

    /// The rows by section, in the trainer's order, but those in Pinned.
    fn buckets(&self) -> Vec<(&str, Vec<usize>)> {
        let mut buckets: Vec<(&str, Vec<usize>)> = Vec::new();
        let mut slots = HashMap::new();
        for index in self.own_rows().filter(|&index| !self.in_pinned(index)) {
            let id = self.section_of(index);
            let at = slots.entry(id).or_insert_with(|| {
                buckets.push((id, Vec::new()));
                buckets.len() - 1
            });
            buckets[*at].1.push(index);
        }
        buckets
    }

    fn section_of(&self, index: usize) -> &str {
        let cheat = &self.cheats[self.outline.root[index]];
        cheat.shown.groups.first().map_or(cheat.category.as_str(), |(id, _)| id.as_str())
    }

    /// On, or one of the actions on its row is.
    fn lit(&self, index: usize) -> bool {
        self.is_live(index) || self.actions(index).any(|action| self.is_live(action))
    }

    /// The folds a big trainer opens with: every section but the first drawn.
    pub(super) fn default_folds(&self) -> HashSet<String> {
        if self.own_rows().count() <= BIG {
            return HashSet::new();
        }
        let mut sections = self.own_rows().filter(|&index| !self.in_pinned(index)).map(|index| self.section_of(index));
        let first = sections.next();
        sections.filter(|&id| Some(id) != first).map(str::to_owned).collect()
    }
}

/// A section or group the walk is in.
struct Open<'a> {
    id: &'a str,
    level: usize,
    /// Its header's place in the lines, unless a fold above hides it.
    at: Option<usize>,
    folded: bool,
    unsupported: Vec<usize>,
}

struct Walk<'a, 'f> {
    sheet: &'a Sheet,
    shows: Option<&'f dyn Fn(usize) -> bool>,
    opened: &'f HashSet<String>,
    /// The sheet's folds close sections and groups.
    folds: bool,
    lines: Vec<Line>,
    open: Vec<Open<'a>>,
    number: usize,
}

impl<'a> Walk<'a, '_> {
    /// Rows go into the lines: nothing above it is folded.
    fn drawn(&self) -> bool {
        self.open.last().is_some_and(|open| open.at.is_some() && !open.folded)
    }

    /// Its header now; its counts once it closes.
    fn enter(&mut self, id: &'a str, level: usize, first: usize, name: Option<&'a str>) {
        let folded = self.folds && self.shows.is_none() && self.sheet.folded.contains(id);
        let at = (self.open.is_empty() || self.drawn()).then_some(self.lines.len());
        if at.is_some() {
            let id = id.to_owned();
            self.lines.push(match name {
                Some(name) => Line::Group { id, name: name.to_owned(), level, rows: 0, live: 0, folded },
                None => Line::Section { id, first, rows: 0, live: 0, folded },
            });
        }
        self.open.push(Open { id, level, at, folded, unsupported: Vec::new() });
    }

    /// Numbered whether shown or not; `true` when shown, counted in the headers above it.
    fn count(&mut self, index: usize) -> bool {
        self.number += 1;
        if !self.shows.is_none_or(|shows| shows(index)) {
            return false;
        }
        let lit = usize::from(self.sheet.lit(index));
        for open in self.open.iter().filter_map(|open| open.at) {
            if let Line::Section { rows, live, .. } | Line::Group { rows, live, .. } = &mut self.lines[open] {
                (*rows, *live) = (*rows + 1, *live + lit);
            }
        }
        true
    }

    /// A row under the innermost open header, `level` deep, or into its unsupported line.
    fn place(&mut self, index: usize, level: usize) {
        let outline = &self.sheet.outline;
        if outline.unsupported[index] {
            self.open.last_mut().expect("a section is open").unsupported.push(index);
        } else if self.count(index) && self.drawn() {
            self.lines.push(Line::Row { index, level, depth: outline.depth[index], number: self.number });
        }
    }

    /// Its unsupported line goes last; a header nothing shows under goes.
    fn close(&mut self) {
        let last = self.open.last_mut().expect("one is open");
        let (unsupported, level, of) = (std::mem::take(&mut last.unsupported), last.level, last.id);
        if !unsupported.is_empty() {
            let id = format!("{of}/unsupported");
            let open = self.shows.is_some() || self.opened.contains(&id);
            let (drawn, at) = (self.drawn(), self.lines.len());
            let mut rows = Vec::new();
            if drawn {
                self.lines.push(Line::Unsupported { id, level, rows: Vec::new(), open });
            }
            for index in unsupported {
                // Counted and numbered as any row; drawn under the line only while it is open.
                if self.count(index) {
                    rows.push(index);
                    if drawn && open {
                        self.lines.push(Line::Row { index, level, depth: self.sheet.outline.depth[index], number: self.number });
                    }
                }
            }
            if drawn && rows.is_empty() {
                self.lines.truncate(at);
            } else if let Some(Line::Unsupported { rows: shown, .. }) = self.lines.get_mut(at) {
                *shown = rows;
            }
        }
        let closed = self.open.pop().expect("one is open");
        if let Some(header) = closed.at
            && let Line::Section { rows: 0, .. } | Line::Group { rows: 0, .. } = self.lines[header]
        {
            self.lines.truncate(header);
        }
    }
}
