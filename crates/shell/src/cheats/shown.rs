//! The logical list changes with the sheet and its filters, not with the viewport or readout.

use std::{collections::HashMap, rc::Rc};

use client::{
    bindings::Target,
    trainer::{Line, Listing, PINNED, Sheet},
};
use gpui_kit::{App, Context, ElementId, SharedString, Window, px};
use tweak_ui::widgets::{MeasuredRows, Row, Rows};

use super::{CheatList, Menu, Printed, heads::Counts, kinds_of, row::Draw};
use crate::{
    run::busy,
    ui::{key, text::t},
};

pub(super) struct Shown {
    pub listing: Listing,
    pub shown: usize,
    pub filtering: bool,
    pub running: bool,
    pub active: bool,
    pub kept: usize,
    pub held: Vec<bool>,
    caps: bool,
    first_cap: Option<usize>,
    revision: u64,
    keys: Rc<[ElementId]>,
    tabs: Rc<[usize]>,
    positions: Vec<Option<usize>>,
    kinds: HashMap<usize, String>,
    cap: Option<(Target, usize)>,
}

impl Shown {
    pub fn contains(&self, index: usize) -> bool {
        self.positions.get(index).is_some_and(Option::is_some)
    }

    fn follow_cap(&mut self, target: Option<&Target>, sheet: &Sheet) {
        if self.cap.as_ref().map(|(previous, _)| previous) == target {
            return;
        }
        self.cap = target.filter(|_| self.caps).and_then(|target| {
            let id = match target {
                Target::Cheat { cheat, .. } | Target::Value { cheat, .. } => cheat,
                Target::Global(_) => return None,
            };
            let i = sheet.cheats().iter().position(|c| c.id == *id)?;
            Some((target.clone(), self.positions[i]?))
        });
    }
}

impl CheatList {
    pub(super) fn prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let running = self.is_running(cx);
        let Some(printed) = self.printed.as_mut() else { return };
        let Some(sheet) = self.trainers.read(cx).sheet(&printed.game) else { return };
        printed.recycle(sheet, Some(window), cx);
        let printed = self.printed.as_ref().expect("printed above");
        let caps = self.docked.is_none_or(|dock| dock.hotkeys) && busy(self.runs.read(cx), &printed.game, cx).is_none();
        if self.shown.as_ref().is_none_or(|shown| (shown.running, shown.caps) != (running, caps)) {
            self.shown = Some(self.project(sheet, printed, running, caps, cx));
        }
        let shown = self.shown.as_mut().expect("prepared above");
        let cap = self.hotkeys.read(cx).active_cap().filter(|target| target.trainer() == Some(&sheet.trainer));
        shown.follow_cap(cap, sheet);
        let lost_cap = cap.is_some() && shown.cap.is_none();
        let lost_menu = match self.menu {
            Some(Menu::Cheat(i)) => !running || !shown.contains(i),
            Some(Menu::Keys(i) | Menu::KeysList(i)) => !caps || !shown.contains(i),
            _ => false,
        };
        if lost_menu {
            self.menu = None;
            self.adding = None;
        }
        if lost_cap {
            self.hotkeys.update(cx, |keys, cx| keys.cancel(cx));
        }
    }

    fn project(&self, sheet: &Sheet, printed: &Printed, running: bool, caps: bool, cx: &App) -> Shown {
        let query = self.filter.read(cx).value().trim().to_lowercase();
        let refused = self.runs.read(cx).refusals(&printed.game).filter(|_| self.only_refused);
        let matches = |i: usize| {
            printed.rows[i].search.contains(&query)
                && refused.is_none_or(|marks| marks.contains_key(&i) || sheet.actions(i).any(|action| marks.contains_key(&action)))
        };
        let filtering = !query.is_empty() || refused.is_some();
        let profile = self.trainers.read(cx).trainer_profile(&printed.game);
        let listing = sheet.listing(filtering.then_some(&matches as &dyn Fn(usize) -> bool), &self.opened, &profile.hidden);
        let mut positions = vec![None; printed.rows.len()];
        let mut tabs = Vec::new();
        let mut kinds = HashMap::new();
        let mut shown = 0;
        let mut first_cap = None;
        let mut occurrences = HashMap::new();
        let keys = listing
            .lines
            .iter()
            .enumerate()
            .map(|(at, line)| {
                let (kind, id) = match line {
                    Line::Row { index, .. } => {
                        let i = *index;
                        positions[i] = Some(at);
                        let keyed = caps && !printed.rows[i].keys.is_empty();
                        if keyed {
                            first_cap.get_or_insert(at);
                        }
                        let access = super::row::access(sheet, i, running);
                        let mut tab = keyed || sheet.pinnable(i) || access.control;
                        for action in sheet.actions(i) {
                            positions[action] = Some(at);
                            tab |= access.actions || caps && !printed.rows[action].keys.is_empty();
                        }
                        if tab {
                            tabs.push(at);
                        }
                        return ("row", i).into();
                    }
                    Line::Section { id, rows, .. } => {
                        shown += rows;
                        ("section", id)
                    }
                    Line::Group { id, .. } => ("group", id),
                    Line::Unsupported { id, rows, .. } => {
                        if !filtering {
                            kinds.insert(at, kinds_of(rows.iter().filter_map(|&i| printed.rows[i].unsupported.as_deref())));
                        }
                        ("unsupported", id)
                    }
                };
                if !filtering {
                    tabs.push(at);
                }
                // A nested group can resume after another group in the same section.
                let occurrence = occurrences.entry((kind, id)).or_insert(0usize);
                *occurrence += 1;
                (kind, gpui_kit::hash(&(id, *occurrence))).into()
            })
            .collect();
        let active = running && sheet.active() > 0;
        let kept = if running { 0 } else { sheet.restorable(&profile.values).count() };
        let held = profile.collections.iter().map(|collection| running && sheet.holds(&collection.mods)).collect();
        Shown {
            listing,
            shown,
            filtering,
            running,
            active,
            kept,
            held,
            caps,
            first_cap,
            revision: gpui_kit::hash(&keys),
            keys,
            tabs: tabs.into(),
            positions,
            kinds,
            cap: None,
        }
    }

    pub(super) fn lines(&self, rows: Rows, shown: &Shown, cx: &Context<Self>) -> Rows {
        let scroll = if self.docked.is_some() { &self.dock_scroll } else { &self.page_scroll };
        let mut retain = Vec::new();
        retain.extend(shown.first_cap);
        if let Some(Menu::Cheat(i) | Menu::Keys(i) | Menu::KeysList(i)) = self.menu {
            retain.extend(shown.positions[i]);
        }
        if let Some((_, at)) = &shown.cap {
            retain.push(*at);
        }
        let keys = shown.keys.clone();
        let run = MeasuredRows {
            scroll: scroll.clone(),
            count: keys.len(),
            revision: shown.revision,
            estimate: px(44.),
            tabs: shown.tabs.clone(),
            retain,
        };
        rows.measured(("sheet", self.edition), run, move |i, _| keys[i].clone(), cx.processor(Self::line))
    }

    fn line(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) -> Row {
        if let Line::Row { index, .. } = self.shown.as_ref().unwrap().listing.lines[at] {
            self.mount_field(index, window, cx);
        }
        let shown = self.shown.as_ref().unwrap();
        let printed = self.printed.as_ref().unwrap();
        let fold = |closed| (!shown.filtering).then_some(closed);
        let counts = |rows, live| Counts { rows, live: if shown.running { live } else { 0 } };
        match &shown.listing.lines[at] {
            Line::Section { id, first, rows, live, folded } => {
                let title = if id == PINNED { t(cx, key::CHEATS_PINNED) } else { printed.rows[*first].section.clone() };
                let why = if at == 0 { busy(self.runs.read(cx), &printed.game, cx) } else { None };
                self.section((id, title), counts(*rows, *live), fold(*folded), why, cx).into()
            }
            Line::Group { id, name, level, rows, live, folded } => {
                self.group((id, SharedString::from(name.clone())), *level, counts(*rows, *live), fold(*folded), cx).into()
            }
            Line::Unsupported { id, level, rows, open } => {
                let kinds = shown.kinds.get(&at).map_or("", String::as_str);
                self.unsupported((id.clone(), *level), (rows.len(), kinds), fold(*open), cx).into()
            }
            Line::Row { index, level, depth, number } => {
                let trainers = self.trainers.read(cx);
                let sheet = trainers.sheet(&printed.game).unwrap();
                let profile = trainers.trainer_profile(&printed.game);
                let kept = profile.save_mods.then_some(&profile.values);
                let game = self.reading.as_ref().map(|(readout, ..)| readout.read(cx));
                let draw = Draw { sheet, printed, live: shown.running, caps: shown.caps, kept, game };
                self.cheat_row(&draw, (*index, *level, *depth, *number), shown.first_cap == Some(at), cx).into()
            }
        }
    }
}
