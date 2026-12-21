//! Presentation order is independent of activation and of the user's pins.

use std::collections::{BTreeSet, HashMap, HashSet};

use model::Cheat;

use super::{Line, Listing, Sheet};
use crate::profile::TrainerProfile;

/// The most rows a trainer opens unfolded: a bigger one opens with Pinned and its first section only.
const MOST_UNFOLDED: usize = 50;

pub(super) struct Tree {
    nodes: Vec<Node>,
    order: Vec<usize>,
    by_row: Vec<Option<usize>>,
    total: usize,
}

struct Node {
    parent: Option<usize>,
    level: usize,
    first: usize,
    fold: Option<String>,
    group: Option<String>,
    number: usize,
    rows: usize,
}

impl Node {
    /// A cheat's own row, not a group's heading.
    fn is_row(&self) -> bool {
        self.group.is_none()
    }
}

impl Tree {
    pub(super) fn new(cheats: &[Cheat], parents: &[Option<usize>], hosts: &[Option<usize>]) -> Self {
        let mut nodes: Vec<Node> = Vec::new();
        let mut by_row: Vec<Option<usize>> = vec![None; cheats.len()];
        let mut groups = HashMap::new();
        for (index, cheat) in cheats.iter().enumerate().filter(|(i, _)| hosts[*i].is_none()) {
            let path = &cheat.shown.groups;
            let mut parent = parents[index].and_then(|p| by_row[p]);
            let mut level = 0;
            let mut skip = 0;
            if let Some(at) = parent {
                let node = &mut nodes[at];
                let up = &cheats[node.first];
                node.fold.get_or_insert_with(|| format!("app:row:{}", up.id));
                level = node.level + 1;
                // A source may assign a dependent row to an unrelated category. Never split that family.
                skip = if path.starts_with(&up.shown.groups) { up.shown.groups.len() } else { path.len() };
            }
            let category = (parent.is_none() && path.is_empty()).then_some((&cheat.category, ""));
            let nested = path[skip..].iter().chain(&cheat.shown.block);
            for (id, name) in category.into_iter().chain(nested.map(|(id, name)| (id, name.as_str()))) {
                let at = *groups.entry((parent, id)).or_insert_with(|| {
                    nodes.push(Node {
                        parent,
                        level,
                        first: index,
                        fold: Some(id.clone()),
                        group: Some(name.to_owned()),
                        number: 0,
                        rows: 0,
                    });
                    nodes.len() - 1
                });
                parent = Some(at);
                level += 1;
            }
            by_row[index] = Some(nodes.len());
            nodes.push(Node { parent, level, first: index, fold: None, group: None, number: 0, rows: 1 });
        }
        // Parent-first input need not be contiguous. Build the preorder once, without recursing on user data.
        let mut children = vec![Vec::new(); nodes.len()];
        let mut stack = Vec::new();
        for at in (0..nodes.len()).rev() {
            if let Some(p) = nodes[at].parent {
                children[p].push(at);
                nodes[p].rows += nodes[at].rows;
            } else {
                stack.push(at);
            }
        }
        let mut order = Vec::with_capacity(nodes.len());
        let mut total = 0;
        while let Some(at) = stack.pop() {
            order.push(at);
            stack.append(&mut children[at]);
            if nodes[at].is_row() {
                total += 1;
                nodes[at].number = total;
            }
        }
        Self { nodes, order, by_row, total }
    }

    pub(super) fn rows(&self) -> impl Iterator<Item = usize> + '_ {
        self.order.iter().map(|&at| &self.nodes[at]).filter(|n| n.is_row()).map(|n| n.first)
    }

    fn ancestors(&self, index: usize) -> impl Iterator<Item = &Node> {
        let first = self.by_row.get(index).copied().flatten().and_then(|at| self.nodes[at].parent);
        std::iter::successors(first, |&at| self.nodes[at].parent).map(|at| &self.nodes[at])
    }

    fn folds(&self) -> impl Iterator<Item = &str> {
        self.order.iter().filter_map(|&at| self.nodes[at].fold.as_deref())
    }

    pub(super) fn defaults(&self) -> HashSet<String> {
        if self.total <= MOST_UNFOLDED {
            return HashSet::new();
        }
        self.folds().skip(1).map(str::to_owned).collect()
    }
}

impl Sheet {
    pub fn branch(&self, index: usize) -> Option<&str> {
        let tree = &self.outline.tree;
        tree.nodes[tree.by_row[index]?].fold.as_deref()
    }

    fn heading<'a>(&'a self, node: &'a Node, section: &impl Fn(usize) -> &'a str) -> &'a str {
        if node.parent.is_none() { section(node.first) } else { node.group.as_deref().unwrap_or(&self.cheats[node.first].name) }
    }

    /// Only mounted results and the selection need a formatted path.
    pub fn trail<'a>(&'a self, index: usize, section: impl Fn(usize) -> &'a str) -> String {
        let mut path = Vec::new();
        for node in self.outline.tree.ancestors(index) {
            let name = self.heading(node, &section);
            if !name.is_empty() {
                path.push(name);
            }
        }
        path.reverse();
        path.join(" / ")
    }

    /// Each word can match a different ancestor. A parent's notes and hotkeys match only the parent.
    pub fn search<'a>(&'a self, words: &[&str], section: impl Fn(usize) -> &'a str, text: impl Fn(usize) -> &'a str) -> Vec<bool> {
        let tree = &self.outline.tree;
        let mut found = vec![false; self.cheats.len()];
        // The outermost matching ancestor stays in effect until we leave its subtree.
        let mut levels = vec![usize::MAX; words.len()];
        for &at in &tree.order {
            let node = &tree.nodes[at];
            let label = node.fold.as_ref().map(|_| self.heading(node, &section).to_lowercase());
            let row = node.is_row().then(|| text(node.first));
            let mut matched = true;
            for (word, level) in words.iter().zip(&mut levels) {
                if *level >= node.level {
                    *level = if label.as_ref().is_some_and(|s| s.contains(word)) { node.level } else { usize::MAX };
                }
                if let Some(text) = row
                    && *level == usize::MAX
                {
                    matched &= text.contains(word);
                }
            }
            if row.is_some() {
                found[node.first] = matched;
            }
        }
        found
    }

    pub fn fold_all(&self, folded: bool, profile: &mut TrainerProfile) {
        self.keep_folds(profile);
        for id in self.outline.tree.folds() {
            if folded {
                profile.folded.insert(id.to_owned());
            } else {
                profile.folded.remove(id);
            }
        }
    }

    pub fn behind_fold(&self, index: usize) -> bool {
        self.outline.tree.ancestors(index).any(|node| node.fold.as_ref().is_some_and(|id| self.folded.contains(id)))
    }

    /// Reveal changes no activation state, nor the folds of sibling branches.
    pub fn reveal(&self, index: usize, profile: &mut TrainerProfile) {
        self.keep_folds(profile);
        for id in self.outline.tree.ancestors(index).filter_map(|node| node.fold.as_ref()) {
            profile.folded.remove(id);
        }
    }

    pub fn sections(&self) -> impl Iterator<Item = (&str, usize, usize)> {
        self.outline.tree.nodes.iter().filter_map(|node| {
            if node.parent.is_some() {
                return None;
            }
            Some((node.fold.as_deref()?, node.first, node.rows))
        })
    }

    /// Counts cover every visible category, even when folded. A filtered view is a flat set of matches.
    pub fn listing(&self, shows: Option<&dyn Fn(usize) -> bool>, hidden: &BTreeSet<String>) -> Listing {
        let Tree { nodes, order, total, .. } = &self.outline.tree;
        let mut listing = Listing { total: *total, ..Listing::default() };
        let mut live = Vec::new();
        if shows.is_none() {
            live.resize(nodes.len(), 0);
            for (at, node) in nodes.iter().enumerate().rev() {
                if node.is_row() {
                    live[at] += usize::from(self.lit(node.first));
                }
                if let Some(p) = node.parent {
                    live[p] += live[at];
                }
            }
        }
        let mut skip = false;
        let mut closed = usize::MAX;
        for &at in order {
            let node = &nodes[at];
            let index = node.first;
            if node.level == 0 {
                skip = node.fold.as_ref().is_some_and(|id| hidden.contains(id));
                listing.hidden += usize::from(skip);
            }
            if skip {
                if !listing.hidden_match && node.is_row() {
                    listing.hidden_match = shows.is_none_or(|show| show(index));
                }
                continue;
            }
            if node.level <= closed {
                closed = usize::MAX;
            }
            let folded = shows.is_none() && node.fold.as_ref().is_some_and(|id| self.folded.contains(id));
            if let Some(name) = &node.group {
                if shows.is_some() || node.level > closed {
                    continue;
                }
                let id = node.fold.clone().unwrap();
                let (rows, live) = (node.rows, live[at]);
                listing.lines.push(if node.level == 0 {
                    Line::Section { id, first: index, rows, live, folded }
                } else {
                    Line::Group { id, name: name.clone(), level: node.level, rows, live, folded }
                });
            } else {
                listing.pinned += usize::from(self.pinned.contains(&index));
                listing.active += usize::from(self.lit(index));
                if !shows.is_none_or(|show| show(index)) {
                    continue;
                }
                listing.shown += 1;
                if node.level > closed {
                    continue;
                }
                let depth = self.depth(index);
                listing.lines.push(Line::Row { index, level: node.level.saturating_sub(depth + 1), depth, number: node.number });
            }
            if folded {
                closed = node.level;
            }
        }
        listing
    }
}
