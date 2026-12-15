//! The search's dialog: its field, the providers' groups before anything is typed, then their rows ranked as one.

use client::search::rank;
use gpui_kit::{AnyElement, App, Context, IntoElement, Render, SharedString, Window, div, prelude::*};
use tweak_ui::widgets::{DialogHandle, Press, dialog};

use super::{Item, Provider};
use crate::ui::{
    choices::{Filter, area, body, choice, grouped, tags},
    dialog::{Kept, headed, show},
    key,
    text::t,
};

pub struct Search {
    providers: Vec<Box<dyn Provider>>,
    /// What the last dialog listed: it stays for the card's exit, and the next one replaces it.
    open: Option<Open>,
    dialog: Option<DialogHandle>,
}

struct Open {
    items: Vec<Item>,
    /// Before anything is typed: the groups' rows in order, by index into `items`, and each head at its first row.
    start: Vec<usize>,
    heads: Vec<(usize, SharedString)>,
    filter: Filter,
}

impl Search {
    /// `providers`, in the order their groups show.
    pub fn new(providers: Vec<Box<dyn Provider>>) -> Self {
        Self { providers, open: None, dialog: None }
    }

    pub fn is_open(&self, cx: &App) -> bool {
        self.dialog.is_open(cx)
    }

    /// Opens the search, every provider asked anew.
    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (mut items, mut start, mut heads) = (Vec::new(), Vec::new(), Vec::new());
        for provider in &self.providers {
            let (found, at) = (provider.find(cx), items.len());
            for (head, rows) in found.groups.into_iter().filter(|(_, rows)| !rows.is_empty()) {
                heads.push((start.len(), head));
                start.extend(rows.into_iter().map(|row| at + row));
            }
            items.extend(found.items);
        }
        let filter = Filter::new(key::PICKER_FIND_FILTER, Self::filter_mut, Self::refilter, Self::choose, window, cx);
        self.open = Some(Open { items, start, heads, filter });
        self.dialog.close(window, cx);
        let body = cx.entity();
        let opened = dialog(t(cx, key::PICKER_FIND_TITLE), move |handle, _, cx| {
            headed(t(cx, key::PICKER_FIND_TITLE), 520., Some(handle), body.clone(), cx)
        });
        self.dialog = show(opened, window, cx);
        // After the dialog took the focus for its card.
        if let Some(open) = &self.open {
            open.filter.focus(window, cx);
        }
        self.refilter(cx);
    }

    pub fn dismiss(&mut self, window: &mut Window, cx: &mut App) {
        self.dialog.close(window, cx);
    }

    fn filter_mut(&mut self) -> Option<&mut Filter> {
        self.open.as_mut().map(|open| &mut open.filter)
    }

    fn refilter(&mut self, cx: &mut Context<Self>) {
        let Some(open) = &mut self.open else { return };
        let query = open.filter.query(cx);
        let rows = match query.is_empty() {
            true => open.start.clone(),
            false => rank(&open.items, &query, |item| (&item.search, &item.english, item.tier as u8)),
        };
        open.filter.show(rows);
        cx.notify();
    }

    /// `index`: into the items.
    fn choose(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let run = self.open.as_ref().filter(|_| self.is_open(cx)).and_then(|open| open.items.get(index)).map(|item| item.run.clone());
        if let Some(run) = run {
            self.dismiss(window, cx);
            run(window, cx);
        }
    }
}

impl Open {
    fn body(&self, cx: &Context<Search>) -> AnyElement {
        let blank = self.filter.query(cx).is_empty();
        let heads: &[(usize, SharedString)] = if blank { &self.heads } else { &[] };
        let rows = self
            .filter
            .shown
            .iter()
            .enumerate()
            .map(|(row, &index)| {
                let item = &self.items[index];
                let head = heads.iter().take_while(|(first, _)| *first <= row).last().map(|(_, head)| head);
                let tag = if head == Some(&item.tag) { SharedString::default() } else { item.tag.clone() };
                choice(("found", index), item.name.clone(), item.icon, row == self.filter.selected, cx)
                    .on_activate(cx.listener(move |view, _, window, cx| view.choose(index, window, cx)))
                    .child(tags(item.meta.clone(), tag, cx))
            })
            .collect();
        let title = t(cx, key::PICKER_FIND_TITLE);
        let at = heads.iter().map(|&(at, _)| at).collect();
        let field = self.filter.driving(title.clone(), at, Search::filter_mut, cx);
        let (scroll, selected) = (&self.filter.scroll, self.filter.selected);
        let list = grouped(area("found", scroll), title, rows, heads, selected, cx);
        body(None, key::PICKER_FIND, field, list, scroll, self.filter.shown.is_empty() && !blank, cx)
    }
}

impl Render for Search {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match &self.open {
            Some(open) => open.body(cx),
            None => div().into_any_element(),
        }
    }
}
