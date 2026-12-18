//! A table's records as cheats: what the sheet lists, and what each cheat sets in CE. Built in one pass, so the run
//! sets exactly what the sheet shows.

#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};

use icu_normalizer::ComposingNormalizerBorrowed;
use model::{Args, Cheat, Chord, Kind, Shown, Text};

use crate::{
    engine::{Hotkey, Record},
    texts::{FREEZE, UNGROUPED, UNSUPPORTED_BYTES, UNSUPPORTED_LUA, UNSUPPORTED_OTHER, UNSUPPORTED_TEXT, text},
};

/// Past 2^53 an f64 skips integers.
const EXACT: f64 = 9_007_199_254_740_992.;

/// The most characters of a cheat's notes: they are a table's own text.
const NOTES: usize = 512;

/// Each record's children, in table order.
type Kids<'a> = HashMap<Option<i64>, Vec<&'a Record>>;

/// The subgroup `(id, label)` of each record that sits in a divided block.
type Blocks = HashMap<i64, (String, String)>;

pub struct Mapped {
    pub cheats: Vec<Cheat>,
    /// By `Cheat::key`.
    pub bindings: HashMap<String, Binding>,
    /// The names of the listed records that run Lua, whether or not the table is trusted.
    pub lua: Vec<String>,
}

/// What setting a cheat does to its record.
#[derive(Debug, PartialEq)]
pub enum Binding {
    /// Activation: a hook on or off, a value frozen.
    Active(i64),
    /// The value, an integer unless `float`; CE reads it in hex when the record shows hex.
    Value { record: i64, float: bool, hex: bool },
    /// The value: the list's entry at the index sent.
    Choice { record: i64, values: Vec<String> },
    /// One of the table's hotkeys, run by CE as its key would: it sets or steps the value in the game.
    Hotkey { record: i64, hotkey: i64 },
}

/// Where a record shows.
struct Place {
    /// The innermost plain group's id, with the groups' names outer first.
    category: Option<(i64, String)>,
    /// The nearest hook above: its activation comes first.
    parent: Option<i64>,
    /// Authored groups only, outer first.
    groups: Vec<(String, String)>,
}

/// `trusted`: the user let the table's Lua run, so its Lua records map as the rest.
pub fn map(records: &[Record], trusted: bool) -> Mapped {
    // The first of a repeated id stands for it everywhere.
    let mut seen = HashSet::new();
    let unique: Vec<&Record> = records.iter().filter(|record| seen.insert(record.id)).collect();
    let by_id: HashMap<i64, &Record> = unique.iter().map(|&record| (record.id, record)).collect();
    let runs = lua(&unique, &by_id);
    let kids = kids(&unique);
    let mut blocks = blocks(&kids);
    let mut mapped = Mapped { cheats: Vec::new(), bindings: HashMap::new(), lua: Vec::new() };
    for &record in &unique {
        let Some(place) = place(record, &by_id) else { continue };
        let runs_lua = runs.contains(&record.id);
        if runs_lua {
            mapped.lua.push(author_name(record));
        }
        let runs_lua = runs_lua && !trusted;
        // A category: its name is on its records.
        if record.group && !record.hook && !runs_lua {
            continue;
        }
        let first = mapped.cheats.len();
        if runs_lua || !mapped.sets(record, &place, &by_id) {
            // Listed so the user sees what the table holds, never set.
            let unknown = place.cheat(record.id.to_string(), name(record), Kind::Unknown);
            let unsupported = Some(unsupported(record, runs_lua));
            mapped.cheats.push(Cheat { shown: Shown { unsupported, ..unknown.shown }, ..unknown });
        }
        // The record's own row is the first added.
        if let Some(main) = mapped.cheats.get_mut(first) {
            main.instructions = notes(record, &kids);
            main.shown.block = blocks.remove(&record.id);
        }
    }
    mapped
}

impl Mapped {
    /// The cheats that set something: one without a key is shown only.
    pub fn setting(&self) -> impl Iterator<Item = &Cheat> {
        self.cheats.iter().filter(|cheat| cheat.key.is_some())
    }

    pub fn count(&self) -> u32 {
        self.setting().count() as u32
    }

    /// Adds what `record` sets: a hook's toggle, or a value with its freeze and hotkey buttons; `false` for neither.
    fn sets(&mut self, record: &Record, place: &Place, by_id: &HashMap<i64, &Record>) -> bool {
        let (id, name) = (record.id.to_string(), name(record));
        let (toggle, switched) = (action(record, "mrhToggleActivation"), switcher(record, by_id).is_some());
        if record.hook {
            // One its parent switches has no toggle of its own.
            if !switched {
                self.add(Cheat { hotkeys: vec![chord(toggle)], ..place.cheat(id, name, Kind::Toggle) }, Binding::Active(record.id));
            }
            return true;
        }
        let Some((kind, args, binding, float)) = value(record) else { return false };
        self.add(Cheat { args, ..place.cheat(id.clone(), name.clone(), kind) }, binding);
        if !switched {
            // Plain text, as the table's own names: most tables are in English.
            let named = toggle.map(|hotkey| clean(&hotkey.name)).filter(|named| !named.is_empty());
            let label = named.clone().map_or_else(|| text(FREEZE), Text::Plain);
            let frozen = place.cheat(format!("{id}/freeze"), named.unwrap_or_else(|| format!("Freeze {name}")), Kind::Toggle);
            let frozen = acting(frozen, &id, label);
            self.add(Cheat { hotkeys: vec![chord(toggle)], ..frozen }, Binding::Active(record.id));
        }
        self.buttons(record, place, &name, float);
        true
    }

    /// A button per hotkey that writes the value. CE runs the first hotkey of an id, and sets its value as it would a
    /// typed one.
    fn buttons(&mut self, record: &Record, place: &Place, name: &str, float: bool) {
        let mut ids = HashSet::new();
        let first = record.hotkeys.iter().filter(|hotkey| ids.insert(hotkey.id));
        let plain = first.filter(|hotkey| literal(&hotkey.value, float, record.hex).is_some());
        for (hotkey, sign) in plain.filter_map(|hotkey| Some((hotkey, writes(&hotkey.action)?))) {
            let named = Some(clean(&hotkey.name)).filter(|named| !named.is_empty());
            let (named, label) = match named {
                Some(named) => (named.clone(), named),
                None => {
                    let label = format!("{sign} {}", hotkey.value);
                    (format!("{name} {label}"), label)
                }
            };
            let button = place.cheat(format!("{}/hotkey/{}", record.id, hotkey.id), named, Kind::Button);
            let button = acting(button, &record.id.to_string(), Text::Plain(label));
            let args = Args { pressed: 1., ..Args::default() };
            let binding = Binding::Hotkey { record: record.id, hotkey: hotkey.id };
            self.add(Cheat { args, hotkeys: vec![chord(Some(hotkey))], ..button }, binding);
        }
    }

    /// A row that sets something, keyed by its id.
    fn add(&mut self, cheat: Cheat, binding: Binding) {
        self.bindings.insert(cheat.id.clone(), binding);
        self.cheats.push(Cheat { key: Some(cheat.id.clone()), ..cheat });
    }
}

impl Place {
    fn cheat(&self, id: String, name: String, kind: Kind) -> Cheat {
        Cheat {
            key: None,
            id,
            name,
            category: self.category.as_ref().map_or_else(String::new, |(id, _)| id.to_string()),
            category_name: Some(self.category.as_ref().map_or_else(|| text(UNGROUPED), |(_, name)| Text::Plain(name.clone()))),
            kind,
            args: Args::default(),
            hotkeys: Vec::new(),
            instructions: None,
            description: None,
            parent: self.parent.map(|id| id.to_string()),
            shown: Shown { groups: self.groups.clone(), ..Shown::default() },
        }
    }
}

/// `cheat` drawn on the row of the value `value`, as `label`.
fn acting(cheat: Cheat, value: &str, label: Text) -> Cheat {
    Cheat { shown: Shown { action: Some((value.to_owned(), label)), ..cheat.shown }, ..cheat }
}

/// What a record that is never set holds, in words.
fn unsupported(record: &Record, runs_lua: bool) -> Text {
    text(match record.kind.as_str() {
        _ if runs_lua => UNSUPPORTED_LUA,
        "vtString" | "vtUnicodeString" => UNSUPPORTED_TEXT,
        "vtByteArray" => UNSUPPORTED_BYTES,
        _ => UNSUPPORTED_OTHER,
    })
}

/// Records whose activation runs a `{$lua}` script: their own, or one CE activates along with them.
fn lua(records: &[&Record], by_id: &HashMap<i64, &Record>) -> HashSet<i64> {
    let mut lua = HashSet::new();
    for &record in records.iter().filter(|record| record.lua) {
        let mut next = Some(record);
        // Ends: an id is marked once.
        while let Some(up) = next.filter(|up| lua.insert(up.id)) {
            next = switcher(up, by_id);
        }
    }
    lua
}

/// `None` when a record above hides it for good.
fn place(record: &Record, by_id: &HashMap<i64, &Record>) -> Option<Place> {
    let (mut groups, mut inner, mut parent) = (Vec::new(), None, None);
    let mut above = record.parent;
    // A chain longer than the table is a loop in a damaged copy.
    for _ in 0..by_id.len() {
        let Some(&up) = above.and_then(|id| by_id.get(&id)) else { break };
        if up.hides {
            return None;
        }
        if up.hook && switcher(up, by_id).is_none() {
            parent.get_or_insert(up.id);
        } else if up.group {
            inner.get_or_insert(up.id);
            groups.push((up.id.to_string(), name(up)));
        }
        above = up.parent;
    }
    groups.reverse();
    let category = inner.map(|id| (id, groups.iter().map(|(_, name)| name.as_str()).collect::<Vec<_>>().join(" / ")));
    Some(Place { category, parent, groups })
}

fn kids<'a>(records: &[&'a Record]) -> Kids<'a> {
    let mut kids = Kids::new();
    for &record in records {
        kids.entry(record.parent).or_default().push(record);
    }
    kids
}

/// A plain group with no record in it, drawn as words (a note) or none (a divider line such as `-----`).
fn leaf(record: &Record, kids: &Kids) -> Option<Option<String>> {
    let plain = record.group && !record.hook && !kids.contains_key(&Some(record.id));
    plain.then(|| Some(clean(&record.name)).filter(|text| text.chars().any(char::is_alphanumeric)))
}

/// The notes under `record`, as one line.
fn notes(record: &Record, kids: &Kids) -> Option<String> {
    if record.hides {
        return None;
    }
    let notes: Vec<String> = kids.get(&Some(record.id))?.iter().filter_map(|&kid| leaf(kid, kids)?).collect();
    Some(notes.join(" | ").chars().take(NOTES).collect()).filter(|line: &String| !line.is_empty())
}

/// Records repeated between divider lines are slots: each nonempty block, numbered from 01, is a subgroup of its
/// parent, named by the divider that opens it. Only a parent with two or more such blocks has them.
fn blocks(kids: &Kids) -> Blocks {
    let mut blocks = Blocks::new();
    for siblings in kids.values() {
        let mut found: Vec<(i64, Vec<i64>)> = Vec::new();
        for &record in siblings {
            match (leaf(record, kids), found.last_mut()) {
                (Some(None), _) => found.push((record.id, Vec::new())),
                (None, Some((_, members))) => members.push(record.id),
                _ => {}
            }
        }
        found.retain(|(_, members)| !members.is_empty());
        if found.len() < 2 {
            continue;
        }
        for (number, (divider, members)) in found.iter().enumerate() {
            let block = (format!("{divider}/block"), format!("{:02}", number + 1));
            blocks.extend(members.iter().map(|&id| (id, block.clone())));
        }
    }
    blocks
}

/// The parent CE switches it on along with: its activation is that parent's.
fn switcher<'a>(record: &Record, by_id: &HashMap<i64, &'a Record>) -> Option<&'a Record> {
    record.parent.and_then(|id| by_id.get(&id).copied()).filter(|parent| parent.switches)
}

/// A number (typed, then set) or a list, each value written once: the game's value is never read back; and whether it
/// is a float. `None` for a kind that is neither, or a list with a value not a plain number.
fn value(record: &Record) -> Option<(Kind, Args, Binding, bool)> {
    let (args, float) = number(record)?;
    if !record.choices.is_empty() {
        let options = record.choices.iter().map(|choice| clean(&choice.name)).collect();
        let values = record.choices.iter().map(|choice| literal(&choice.value, float, record.hex)).collect::<Option<_>>()?;
        let args = Args { options, once: true, ..Args::default() };
        return Some((Kind::Selection, args, Binding::Choice { record: record.id, values }, float));
    }
    let binding = Binding::Value { record: record.id, float, hex: record.hex };
    Some((Kind::Number, Args { button: Some(model::Apply::Set), once: true, ..args }, binding, float))
}

/// `text` if a plain number of the record's type: CE runs a value with math or brackets as Lua.
fn literal(text: &str, float: bool, hex: bool) -> Option<String> {
    let text = text.trim();
    let plain = match (float, hex) {
        (true, _) => text.parse::<f64>().is_ok_and(f64::is_finite),
        (false, true) => i64::from_str_radix(text, 16).is_ok(),
        (false, false) => text.parse::<i64>().is_ok(),
    };
    plain.then(|| text.to_owned())
}

/// A hotkey that writes the value, as its button's name tells it: CE runs it on the value in the game.
fn writes(action: &str) -> Option<char> {
    match action {
        "mrhSetValue" => Some('='),
        "mrhIncreaseValue" => Some('+'),
        "mrhDecreaseValue" => Some('-'),
        _ => None,
    }
}

/// The bounds its type holds and whether it is a float; `None` for a type not a number.
fn number(record: &Record) -> Option<(Args, bool)> {
    let (min, max) = match (record.kind.as_str(), record.signed) {
        // Shown in hex, CE would write a float as the bits of a double.
        ("vtSingle" | "vtDouble", _) if !record.hex => return Some((Args::default(), true)),
        ("vtByte", false) => (0., u8::MAX.into()),
        ("vtByte", true) => (i8::MIN.into(), i8::MAX.into()),
        ("vtWord", false) => (0., u16::MAX.into()),
        ("vtWord", true) => (i16::MIN.into(), i16::MAX.into()),
        ("vtDword", false) => (0., u32::MAX.into()),
        ("vtDword", true) => (i32::MIN.into(), i32::MAX.into()),
        ("vtQword", false) => (0., EXACT),
        ("vtQword", true) => (-EXACT, EXACT),
        _ => return None,
    };
    Some((Args { min: Some(min), max: Some(max), step: Some(1.), ..Args::default() }, false))
}

/// Exact: a freeze that lets the value rise or fall (`...AllowIncrease`) is no plain toggle.
fn action<'a>(record: &'a Record, action: &str) -> Option<&'a Hotkey> {
    record.hotkeys.iter().find(|hotkey| hotkey.action == action)
}

fn chord(hotkey: Option<&Hotkey>) -> Option<Chord> {
    let vks: Option<Vec<u16>> = hotkey?.keys.iter().map(|&vk| u16::try_from(vk).ok()).collect();
    Chord::from_vks(&vks?)
}

fn author_name(record: &Record) -> String {
    Some(clean(&record.name)).filter(|name| !name.is_empty()).unwrap_or_else(|| format!("#{}", record.id))
}

fn name(record: &Record) -> String {
    let original = author_name(record);
    let mut title = original.as_str();
    for &mark in b"=-<>#*~_" {
        let run = [mark; 3];
        if title.as_bytes().starts_with(&run) {
            title = title.trim_start_matches(char::from(mark));
        }
        if title.as_bytes().ends_with(&run) {
            title = title.trim_end_matches(char::from(mark));
        }
    }
    let title = title.trim();
    if title.is_empty() || title.len() == original.len() { original } else { title.to_owned() }
}

/// NFKC: tables write names in math-bold letters our fonts lack.
fn clean(text: &str) -> String {
    ComposingNormalizerBorrowed::new_nfkc().normalize(text).trim().to_owned()
}
