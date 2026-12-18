//! The open game's trainer as the cheat list prints it: its rows, its number fields and the controls it has.

use std::collections::HashMap;

use client::{
    bindings::{self, ValueKey},
    library::GameId,
    trainer::Sheet,
};
use gpui_kit::{App, Context, Entity, Focusable, SharedString, Subscription, Window, component::input::InputState};
use i18n::Arg;
use model::{Cheat, Chord, Kind};

use crate::ui::{
    key,
    text::{number, text, tf},
};

// Room for the largest amounts trainers take.
const INPUT_CHARS: usize = 12;

/// What a cheat row prints, made once so a frame allocates nothing for it.
pub struct Row {
    pub name: SharedString,
    pub search: String,
    /// Its section's name, when it is the first row there.
    pub section: SharedString,
    /// One cap per hotkey slot.
    pub keys: Vec<SharedString>,
    /// Each value key's line ("Set to 2") and cap, in `Sheet::value_keys`' order.
    pub values: Vec<(SharedString, SharedString)>,
    pub tip: Option<SharedString>,
    pub options: std::rc::Rc<[SharedString]>,
    /// The name of the cheat it waits on.
    pub parent: Option<SharedString>,
    /// An action's label on its value's row.
    pub label: Option<SharedString>,
    /// What a cheat that cannot be set is.
    pub unsupported: Option<SharedString>,
}

pub(super) struct Field {
    pub input: Entity<InputState>,
    pub once: bool,
    pub mounted: bool,
    pub staged: bool,
    pub _typed: Subscription,
}

pub(super) struct Draft {
    pub text: SharedString,
    once: bool,
}

impl Draft {
    fn capture(text: SharedString, once: bool, value: f64) -> Option<Self> {
        let changed = if once { !text.is_empty() } else { text != number(value).as_str() };
        changed.then_some(Self { text, once })
    }
}

pub struct Printed {
    pub game: GameId,
    pub rows: Vec<Row>,
    pub(super) fields: HashMap<usize, Field>,
    pub(super) drafts: HashMap<usize, Draft>,
    /// Each kind of control here once (a number with a button is its own): the control column is as wide as the widest.
    pub shapes: Vec<(Kind, bool)>,
    /// The trainer's notes, markdown.
    pub notes: Option<SharedString>,
}

impl Printed {
    pub fn new(game: GameId, sheet: &Sheet, cx: &App) -> Self {
        let rows: Vec<Row> = sheet
            .cheats()
            .iter()
            .zip(&sheet.hotkeys)
            .zip(&sheet.value_keys)
            .enumerate()
            .map(|(index, ((cheat, slots), keys))| {
                let mut row = row(cheat, slots, keys, cx);
                row.parent = sheet.parent(index).map(|at| sheet.cheats()[at].name.clone().into());
                // A search for an action finds the row it is drawn on.
                for action in sheet.actions(index) {
                    row.search.push('\n');
                    row.search.push_str(&sheet.cheats()[action].name.to_lowercase());
                }
                row
            })
            .collect();
        Self {
            game,
            rows,
            // Actions sit on their value's body line, and what cannot be set has no control.
            shapes: sheet
                .cheats()
                .iter()
                .filter(|cheat| cheat.shown.action.is_none() && cheat.kind != Kind::Unknown)
                .map(|cheat| (cheat.kind, cheat.args.button.is_some()))
                .fold(Vec::new(), |mut shapes, shape| {
                    if !shapes.contains(&shape) {
                        shapes.push(shape);
                    }
                    shapes
                }),
            fields: HashMap::new(),
            drafts: HashMap::new(),
            notes: sheet.notes.clone().map(SharedString::from),
        }
    }

    pub fn recap(&mut self, sheet: &Sheet, cx: &App) {
        let cheats = sheet.cheats().iter().zip(&sheet.hotkeys).zip(&sheet.value_keys);
        for (row, ((cheat, slots), keys)) in self.rows.iter_mut().zip(cheats) {
            row.keys = caps(cheat.kind, slots);
            row.values = values(cheat, keys, cx);
        }
    }

    pub fn input(&self, index: usize) -> Option<&Entity<InputState>> {
        self.fields.get(&index).map(|field| &field.input)
    }

    /// Keep a field through the next prepaint for blur. Without a host only drafts survive.
    pub fn recycle(&mut self, sheet: &Sheet, host: Option<&Window>, cx: &App) {
        self.fields.retain(|&index, field| {
            if host.is_some_and(|window| std::mem::take(&mut field.mounted) || field.input.focus_handle(cx).is_focused(window)) {
                return true;
            }
            if let Some(draft) = Draft::capture(field.input.read(cx).value(), field.once, sheet.values[index]) {
                self.drafts.insert(index, draft);
            }
            false
        });
    }

    /// A one-time write holds the user's text alone until the session takes it.
    pub fn put(&mut self, index: usize, value: f64, window: &mut Window, cx: &mut App) {
        if self.drafts.get(&index).is_some_and(|draft| !draft.once) {
            self.drafts.remove(&index);
        }
        if let Some(field) = self.fields.get(&index) {
            field.put(value, window, cx);
        }
    }

    pub fn refill(&mut self, values: &[f64], window: &mut Window, cx: &mut App) {
        self.drafts.retain(|_, draft| draft.once);
        for (&index, field) in &self.fields {
            field.put(values[index], window, cx);
        }
    }
}

impl Field {
    fn put(&self, value: f64, window: &mut Window, cx: &mut App) {
        if !self.once {
            self.input.update(cx, |input, cx| input.set_value(number(value), window, cx));
        }
    }
}

/// A field that takes a number as a trainer does.
pub(super) fn number_input(window: &mut Window, cx: &mut Context<InputState>) -> InputState {
    InputState::new(window, cx)
        .validate(|text, _| text.len() <= INPUT_CHARS && text.bytes().all(|b| b.is_ascii_digit() || b == b'-' || b == b'.'))
}

// A long dash: a hyphen is too short to sit centered in a cap.
const UNBOUND: &str = "—";

fn body(chord: &Option<Chord>) -> String {
    chord.map_or_else(|| UNBOUND.to_owned(), |chord| chord.to_string())
}

fn caps(kind: Kind, slots: &[Option<Chord>]) -> Vec<SharedString> {
    slots.iter().enumerate().map(|(slot, chord)| bindings::cap(kind, slot, &body(chord)).into()).collect()
}

/// A selection's value key sets an option: it is named by it.
fn values(cheat: &Cheat, keys: &[ValueKey], cx: &App) -> Vec<(SharedString, SharedString)> {
    let line = |value: f64| match cheat.kind {
        Kind::Selection => cheat.args.options.get(value as usize).cloned().unwrap_or_else(|| number(value)),
        _ => number(value),
    };
    let line = |value| tf(cx, key::HOTKEYS_SET_TO, &[("value", Arg::Str(&line(value)))]);
    keys.iter().map(|key| (line(key.value), body(&key.chord).into())).collect()
}

/// An unsupported line's kinds ("Lua, text"): each once, in the order its rows come.
pub fn kinds_of<'a>(said: impl Iterator<Item = &'a str>) -> String {
    let mut kinds: Vec<&str> = Vec::new();
    for kind in said {
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    kinds.join(", ")
}

/// A cheat's section as printed: its first group, else the source's worded category, else its id.
pub fn section(cheat: &Cheat, cx: &App) -> SharedString {
    match (cheat.shown.groups.first(), &cheat.category_name) {
        (Some((_, name)), _) => name.clone().into(),
        (None, Some(name)) => text(cx, name),
        (None, None) => cheat.category.clone().into(),
    }
}

fn row(cheat: &Cheat, slots: &[Option<Chord>], keys: &[ValueKey], cx: &App) -> Row {
    Row {
        name: cheat.name.clone().into(),
        search: cheat.name.to_lowercase(),
        section: section(cheat, cx),
        keys: caps(cheat.kind, slots),
        values: values(cheat, keys, cx),
        tip: cheat.instructions.clone().or_else(|| cheat.description.clone()).filter(|text| !text.is_empty()).map(SharedString::from),
        options: cheat.args.options.iter().cloned().map(SharedString::from).collect(),
        parent: None,
        label: cheat.shown.action.as_ref().map(|(_, label)| text(cx, label)),
        unsupported: cheat.shown.unsupported.as_ref().map(|what| text(cx, what)),
    }
}

#[cfg(test)]
mod tests {
    use model::{Chord, Kind};

    use super::{Draft, caps};

    #[test]
    fn recycling_keeps_only_user_text_and_never_rounds_a_draft() {
        assert!(Draft::capture("1.2346".into(), false, 1.23456).is_none());
        assert!(Draft::capture("".into(), true, 7.).is_none());
        for (text, once) in [("", false), ("-", false), ("7.00", true), ("7", true)] {
            assert_eq!(Draft::capture(text.to_owned().into(), once, 7.).unwrap().text, text);
        }
    }

    #[test]
    fn every_slot_gets_a_cap_with_its_pair_arrow() {
        let chords = |all: &[&[u16]]| all.iter().map(|vks| Chord::from_vks(vks)).collect::<Vec<_>>();
        assert_eq!(caps(Kind::Number, &chords(&[&[18, 117], &[]])), ["↓ ALT+F6", "↑ —"]);
        assert_eq!(caps(Kind::Selection, &chords(&[&[112], &[113]])), ["← F1", "→ F2"]);
        assert_eq!(caps(Kind::Toggle, &chords(&[&[112]])), ["F1"]);
    }
}
