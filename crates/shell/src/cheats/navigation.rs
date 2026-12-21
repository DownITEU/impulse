//! A reveal mounts just the target in addition to the viewport. The row requests scroll after layout.

use client::trainer::Line;
use gpui_kit::{Context, Focusable, KeyDownEvent, Window};

use super::{CheatList, view::Scope};

impl CheatList {
    pub(super) fn clear_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_text(window, cx);
        self.set_scope(Scope::All, cx);
    }

    pub(super) fn clear_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shown = None;
        self.filter.update(cx, |field, cx| field.set_value("", window, cx));
        cx.notify();
    }

    pub(super) fn show_row(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(game) = self.selected(cx) else { return };
        self.clear_filters(window, cx);
        self.trainers.update(cx, |trainers, cx| trainers.reveal(&game, index, cx));
        self.select_row(index, window, cx);
    }

    /// Neither a tab nor Show them leaves rows out.
    fn is_whole(&self) -> bool {
        !self.only_refused && self.shown.as_ref().is_none_or(|shown| shown.scope == Scope::All)
    }

    /// A found row without the typed text: on its tab, or in its place in the whole list.
    fn land(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_whole() {
            return self.show_row(index, window, cx);
        }
        self.clear_text(window, cx);
        self.select_row(index, window, cx);
    }

    pub(super) fn selected_row(&self) -> Option<usize> {
        self.selection.as_ref().map(|&(index, _)| index)
    }

    fn select_row(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(printed) = &self.printed else { return };
        let Some(sheet) = self.trainers.read(cx).sheet(&printed.game) else { return };
        self.selection = Some((index, printed.trail(sheet, index)));
        self.tree_focus.focus(window, cx);
        self.reveal = Some(index);
        cx.notify();
    }

    pub(super) fn pick_row(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.shown.as_ref().is_some_and(|s| s.filtering) {
            return self.land(index, window, cx);
        }
        self.select_row(index, window, cx);
        let Some(game) = self.selected(cx) else { return };
        if let Some(id) = self.trainers.read(cx).sheet(&game).and_then(|s| s.branch(index)).map(str::to_owned) {
            self.toggle_fold(&id, cx);
        }
    }

    pub(super) fn navigate(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() || self.menu.is_some() || self.hotkeys.read(cx).active_cap().is_some() {
            return;
        }
        let typing = self.filter.read(cx).focus_handle(cx).is_focused(window);
        let key = event.keystroke.key.as_str();
        if typing {
            if !matches!(key, "down" | "enter" | "escape") {
                return;
            }
        } else if !self.tree_focus.is_focused(window) {
            return;
        }
        let (Some(shown), Some(printed)) = (&self.shown, &self.printed) else { return };
        let game = printed.game.clone();
        let Some(sheet) = self.trainers.read(cx).sheet(&game) else { return };
        let lines = &shown.listing.lines;
        let at = self.selected_row().and_then(|i| shown.positions[i]);
        let row = |line: &Line| match line {
            Line::Row { index, .. } => Some(*index),
            _ => None,
        };
        match key {
            "escape" if shown.typed => self.clear_text(window, cx),
            "escape" if self.only_refused => (self.only_refused, self.shown) = (false, None),
            "down" | "up" | "home" | "end" | "enter" if typing || key != "enter" => {
                let next = match key {
                    "up" => lines[..at.unwrap_or(lines.len())].iter().rev().find_map(row),
                    "end" => lines.iter().rev().find_map(row),
                    "down" if !typing => lines[at.map_or(0, |at| at + 1)..].iter().find_map(row),
                    _ => lines.iter().find_map(row),
                };
                if let Some(index) = next {
                    if key == "enter" {
                        self.land(index, window, cx);
                    } else {
                        self.select_row(index, window, cx);
                    }
                }
            }
            _ => {
                let Some(i) = self.selected_row() else { return };
                let parent = sheet.parent(i);
                let branch = sheet.branch(i).map(|id| sheet.folded.contains(id));
                match key {
                    "enter" if shown.filtering => self.land(i, window, cx),
                    "enter" if !sheet.unsupported(i) && sheet.waits(i) && parent.is_some() => self.show_row(parent.unwrap(), window, cx),
                    "left" | "right" if !shown.filtering && branch == Some(key == "right") => self.pick_row(i, window, cx),
                    "left" if parent.is_some_and(|parent| self.is_whole() || shown.contains(parent)) => {
                        self.land(parent.unwrap(), window, cx);
                    }
                    "enter" if branch.is_some() => self.pick_row(i, window, cx),
                    _ => return,
                }
            }
        }
        cx.stop_propagation();
    }
}
