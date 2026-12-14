//! What merges record by record (a later sync, an import): records stamped, a delete kept as a tombstone, and flags
//! whose later stamp wins.

// Looked up per drawn pin each frame.
use rustc_hash::FxHashMap as HashMap;
use serde::{Deserialize, Serialize};

use super::{OwnCategory, OwnGroup, OwnIcon, UserPin};

/// A yes or no that merges: the later `updated` wins.
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub(super) struct Flag {
    pub(super) on: bool,
    pub(super) updated: u64,
}

pub(super) type Flags = HashMap<String, Flag>;

pub(super) fn is_on(flags: &Flags, id: &str) -> bool {
    flags.get(id).is_some_and(|flag| flag.on)
}

pub(super) fn flip(flags: &mut Flags, id: &str) {
    let flag = flags.entry(id.to_owned()).or_default();
    (flag.on, flag.updated) = (!flag.on, stamp(flag.updated));
}

/// Takes in the flags `other` holds: the later stamp wins, and `on` at an equal one, so two copies end alike. Whether
/// anything here changed.
pub(super) fn merge_flags(flags: &mut Flags, other: &Flags) -> bool {
    let mut changed = false;
    for (id, theirs) in other {
        let wins = |ours: &Flag| (theirs.updated, theirs.on) > (ours.updated, ours.on);
        if flags.get(id).is_none_or(wins) {
            flags.insert(id.clone(), *theirs);
            changed = true;
        }
    }
    changed
}

/// Every flag off, stamped: a delete that merges.
pub(super) fn all_off(flags: &mut Flags) {
    for flag in flags.values_mut().filter(|flag| flag.on) {
        (flag.on, flag.updated) = (false, stamp(flag.updated));
    }
}

pub(super) fn ids_on(flags: &Flags) -> impl Iterator<Item = &String> {
    flags.iter().filter(|(_, flag)| flag.on).map(|(id, _)| id)
}

pub(super) use crate::storage::stamp;

/// A record of a layer: kept by id, stamped, deleted as a tombstone.
pub(super) trait Record {
    fn id(&self) -> &str;
    fn updated(&self) -> u64;
    fn deleted(&self) -> bool;
    fn mark(&mut self, updated: u64, deleted: bool);
}

macro_rules! record {
    ($($kind:ty),*) => {$(
        impl Record for $kind {
            fn id(&self) -> &str {
                &self.id
            }
            fn updated(&self) -> u64 {
                self.updated
            }
            fn deleted(&self) -> bool {
                self.deleted
            }
            fn mark(&mut self, updated: u64, deleted: bool) {
                (self.updated, self.deleted) = (updated, deleted);
            }
        }
    )*};
}

record!(OwnCategory, OwnGroup, OwnIcon, UserPin);

/// Takes in the records `other` holds, by id: the later stamp wins, a delete at an equal one, then the larger text,
/// so two copies end alike. Nothing is removed. Whether anything here changed.
pub(super) fn merge_records<T: Record + Serialize + Clone>(records: &mut Vec<T>, other: &[T]) -> bool {
    let mut at: HashMap<String, usize> = records.iter().enumerate().map(|(at, record)| (record.id().to_owned(), at)).collect();
    let mut changed = false;
    for theirs in other {
        match at.get(theirs.id()) {
            None => {
                at.insert(theirs.id().to_owned(), records.len());
                records.push(theirs.clone());
            }
            Some(&at) if wins(theirs, &records[at]) => records[at] = theirs.clone(),
            Some(_) => continue,
        }
        changed = true;
    }
    changed
}

/// `merge_records`' order. The text is made only for a tie: a merge compares every record a document shares with ours.
fn wins<T: Record + Serialize>(theirs: &T, ours: &T) -> bool {
    let text = |record: &T| serde_json::to_string(record).unwrap_or_default();
    let stamped = |record: &T| (record.updated(), record.deleted());
    stamped(theirs).cmp(&stamped(ours)).then_with(|| text(theirs).cmp(&text(ours))).is_gt()
}

pub(super) fn live<T: Record>(records: &[T]) -> impl DoubleEndedIterator<Item = &T> + Clone {
    records.iter().filter(|record| !record.deleted())
}

fn live_mut<'a, T: Record>(records: &'a mut [T], id: &str) -> Option<&'a mut T> {
    records.iter_mut().find(|record| record.id() == id && !record.deleted())
}

/// Changes the live record `id` and stamps it.
pub(super) fn touch<T: Record>(records: &mut [T], id: &str, change: impl FnOnce(&mut T)) {
    if let Some(record) = live_mut(records, id) {
        change(record);
        record.mark(stamp(record.updated()), false);
    }
}

pub(super) fn delete<T: Record>(records: &mut [T], id: &str) {
    if let Some(record) = live_mut(records, id) {
        tombstone(record);
    }
}

pub(super) fn tombstone<T: Record>(record: &mut T) {
    record.mark(stamp(record.updated()), true);
}
