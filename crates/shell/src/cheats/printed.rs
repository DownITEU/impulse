//! The open game's trainer as the cheat list prints it: its rows, its number fields and the controls it has.

use std::collections::{BTreeSet, HashMap, HashSet};

use client::{
    bindings,
    library::GameId,
    trainer::{Line, Sheet},
};
use gpui_kit::{App, AppContext as _, Entity, SharedString, Subscription, Window, component::input::InputState};
use model::{Cheat, Chord, Kind};

use crate::ui::{
    key,
    text::{t, text},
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
    /// Per slot: another slot of the game holds the same keys.
    pub shared: Vec<bool>,
    pub tip: Option<SharedString>,
    pub options: Vec<SharedString>,
    /// The name of the cheat it waits on.
    pub parent: Option<SharedString>,
    /// An action's label on its value's row.
    pub label: Option<SharedString>,
    /// What a cheat that cannot be set is.
    pub unsupported: Option<SharedString>,
}

pub struct Printed {
    pub game: GameId,
    pub rows: Vec<Row>,
    /// The number and slider cheats' text fields, by cheat index: they show the value.
    pub inputs: HashMap<usize, Entity<InputState>>,
    /// A one-time write's field (`Args::once`): the user's text alone, emptied once the session takes it.
    pub writes: HashMap<usize, Entity<InputState>>,
    /// The writes whose field holds text: Send is lit.
    pub staged: HashSet<usize>,
    /// What the fields without a button send on Enter or blur, and the writes' staging.
    pub typed: Vec<Subscription>,
    /// Each kind of control here once (a number with a button is its own): the control column is as wide as the widest.
    pub shapes: Vec<(Kind, bool)>,
    /// The trainer's notes, markdown.
    pub notes: Option<SharedString>,
    /// Deeper groups' names by id, and each unsupported line's kinds ("Lua, text") by its id: a draw copies none.
    pub groups: HashMap<String, SharedString>,
    pub kinds: HashMap<String, SharedString>,
}

impl Printed {
    pub fn new(game: GameId, sheet: &Sheet, window: &mut Window, cx: &mut App) -> Self {
        let (mut inputs, mut writes) = (HashMap::new(), HashMap::new());
        for (index, cheat) in sheet.cheats().iter().enumerate().filter(|(_, cheat)| matches!(cheat.kind, Kind::Number | Kind::Slider)) {
            let once = cheat.args.once;
            let input = cx.new(|cx| {
                let input = InputState::new(window, cx)
                    .validate(|text, _| text.len() <= INPUT_CHARS && text.bytes().all(|b| b.is_ascii_digit() || b == b'-' || b == b'.'));
                match once {
                    true => input.placeholder(t(cx, key::CHEATS_VALUE)),
                    false => input.default_value(number(sheet.values[index])),
                }
            });
            if once { &mut writes } else { &mut inputs }.insert(index, input);
        }
        let shared = bindings::shared(&sheet.hotkeys);
        let rows: Vec<Row> = sheet
            .cheats()
            .iter()
            .zip(&sheet.hotkeys)
            .zip(shared)
            .enumerate()
            .map(|(index, ((cheat, slots), shared))| {
                let mut row = row(cheat, slots, shared, cx);
                row.parent = sheet.parent(index).map(|at| sheet.cheats()[at].name.clone().into());
                // A search for an action finds the row it is drawn on.
                for action in sheet.actions(index) {
                    row.search.push('\n');
                    row.search.push_str(&sheet.cheats()[action].name.to_lowercase());
                }
                row
            })
            .collect();
        let groups = sheet.cheats().iter().flat_map(|cheat| cheat.shown.groups.iter().skip(1));
        let groups = groups.map(|(id, name)| (id.clone(), SharedString::from(name.clone()))).collect();
        Self {
            game,
            kinds: kinds(sheet, &rows),
            rows,
            groups,
            // Actions sit on their value's body line, and what cannot be set has no control.
            shapes: sheet
                .cheats()
                .iter()
                .filter(|cheat| cheat.shown.action.is_none() && cheat.kind != Kind::Unknown)
                .map(|cheat| (cheat.kind, cheat.args.button))
                .fold(Vec::new(), |mut shapes, shape| {
                    if !shapes.contains(&shape) {
                        shapes.push(shape);
                    }
                    shapes
                }),
            inputs,
            writes,
            staged: HashSet::new(),
            typed: Vec::new(),
            notes: sheet.notes.clone().map(SharedString::from),
        }
    }

    pub fn recap(&mut self, sheet: &Sheet) {
        let shared = bindings::shared(&sheet.hotkeys);
        for (((row, cheat), slots), shared) in self.rows.iter_mut().zip(sheet.cheats()).zip(&sheet.hotkeys).zip(shared) {
            row.keys = caps(cheat.kind, slots);
            row.shared = shared;
        }
    }

    /// A cheat's text field follows its value.
    pub fn put(&self, index: usize, value: f64, window: &mut Window, cx: &mut App) {
        if let Some(input) = self.inputs.get(&index) {
            input.update(cx, |input, cx| input.set_value(number(value), window, cx));
        }
    }

    /// Each unsupported line's kinds again: a pin moves rows between lines.
    pub fn relist(&mut self, sheet: &Sheet) {
        self.kinds = kinds(sheet, &self.rows);
    }

    /// Every field but a write's follows the sheet's `values` (a reset, a collection set at rest).
    pub fn refill(&self, values: &[f64], window: &mut Window, cx: &mut App) {
        for &index in self.inputs.keys() {
            self.put(index, values[index], window, cx);
        }
    }
}

// A long dash: a hyphen is too short to sit centered in a cap.
const UNBOUND: &str = "—";

fn caps(kind: Kind, slots: &[Option<Chord>]) -> Vec<SharedString> {
    let body = |chord: &Option<Chord>| chord.map_or_else(|| UNBOUND.to_owned(), |chord| chord.to_string());
    slots.iter().enumerate().map(|(slot, chord)| bindings::cap(kind, slot, &body(chord)).into()).collect()
}

/// Each unsupported line's kinds by its id.
fn kinds(sheet: &Sheet, rows: &[Row]) -> HashMap<String, SharedString> {
    // As a filter matching every row: folds do not hide a line.
    let lines = sheet.listing(Some(&|_| true), &HashSet::new(), &BTreeSet::new()).lines;
    let lines = lines.into_iter().filter_map(|line| match line {
        Line::Unsupported { id, rows: under, .. } => Some((id, under)),
        _ => None,
    });
    lines.map(|(id, under)| (id, kinds_of(under.iter().filter_map(|&index| rows[index].unsupported.as_deref())).into())).collect()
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

fn row(cheat: &Cheat, slots: &[Option<Chord>], shared: Vec<bool>, cx: &App) -> Row {
    Row {
        name: cheat.name.clone().into(),
        search: cheat.name.to_lowercase(),
        section: section(cheat, cx),
        keys: caps(cheat.kind, slots),
        shared,
        tip: cheat.instructions.clone().or_else(|| cheat.description.clone()).filter(|text| !text.is_empty()).map(SharedString::from),
        options: cheat.args.options.iter().cloned().map(SharedString::from).collect(),
        parent: None,
        label: cheat.shown.action.as_ref().map(|(_, label)| text(cx, label)),
        unsupported: cheat.shown.unsupported.as_ref().map(|what| text(cx, what)),
    }
}

/// `3`, `0.5`, `0.25`: the value's own decimals, four at most, so a field left as shown sends nothing.
pub fn number(value: f64) -> String {
    let text = format!("{value:.4}");
    match text.trim_end_matches('0').trim_end_matches('.') {
        "-0" => "0".to_owned(),
        text => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use model::{Chord, Kind};

    use super::{caps, number};

    #[test]
    fn a_value_prints_its_own_decimals_up_to_four() {
        assert_eq!([3., 0.5, 0.25, -1.5, 100., 0.1 + 0.2, -0.].map(number), ["3", "0.5", "0.25", "-1.5", "100", "0.3", "0"]);
    }

    #[test]
    fn every_slot_gets_a_cap_with_its_pair_arrow() {
        let chords = |all: &[&[u16]]| all.iter().map(|vks| Chord::from_vks(vks)).collect::<Vec<_>>();
        assert_eq!(caps(Kind::Number, &chords(&[&[18, 117], &[]])), ["↓ ALT+F6", "↑ —"]);
        assert_eq!(caps(Kind::Selection, &chords(&[&[112], &[113]])), ["← F1", "→ F2"]);
        assert_eq!(caps(Kind::Toggle, &chords(&[&[112]])), ["F1"]);
    }
}
