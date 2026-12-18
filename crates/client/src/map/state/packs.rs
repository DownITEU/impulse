//! Packs: layers others shared over the map, each kept as taken in at `packs/<id>.json`; and My map as one to share.
//! What crosses threads (`Export`, `PackFile`) holds no `Rc`: the pack itself is read again where the state lives.

use std::{fs, path::PathBuf, rc::Rc};

use anyhow::{Context, Result, ensure};
use model::{Map, Ref};
use rustc_hash::FxHashSet as HashSet;
use serde::{Deserialize, Serialize};

use super::{
    IconRef, Preset, Saved, SavedView,
    records::{Record, flip, ids_on, is_on, live, stamp},
};
use crate::{
    map::media,
    storage::{self, MapFiles},
};

/// The format of a pack's file; a newer one is refused.
const FORMAT: u32 = 1;

/// A layer shared over a map: categories, groups, icons and pins as My map keeps them, and the map's pins it hides.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Pack {
    #[serde(flatten)]
    pub about: PackInfo,
    /// The map's `Ref` as text, and the map's name when it was made.
    pub map: String,
    pub title: String,
    /// When this device took it in.
    #[serde(skip_serializing_if = "is_zero")]
    pub updated: u64,
    #[serde(flatten)]
    pub(super) layer: Preset,
    /// The map's pins it hides.
    #[serde(skip_serializing_if = "HashSet::is_empty")]
    pub hidden: HashSet<String>,
    /// The author's views, when shared.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) views: Vec<SavedView>,
    /// Removed here: a tombstone, for a later sync.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(super) deleted: bool,
    /// In memory: the initials it is marked with.
    #[serde(skip)]
    pub badge: Rc<str>,
}

/// A pack's id, the author's revision (one more each export), and its words.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PackInfo {
    pub id: String,
    pub revision: u64,
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
}

/// A pack's found marks: the map's pins and its own.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PackFound {
    pub map: Vec<String>,
    pub pins: Vec<String>,
}

/// What a pack holds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PackCounts {
    pub categories: usize,
    pub groups: usize,
    pub pins: usize,
    pub hidden: usize,
    pub views: usize,
}

/// What an export shares besides My map.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PackShare {
    pub progress: bool,
    pub views: bool,
}

/// My map as a pack, ready to be written.
pub struct Export {
    pub about: PackInfo,
    pub counts: PackCounts,
    pub(crate) json: Vec<u8>,
    pub(crate) found: Option<Vec<u8>>,
    pub(crate) media: Vec<String>,
}

/// A pack file read and checked, as the import shows it.
pub struct PackFile {
    pub about: PackInfo,
    pub title: String,
    pub counts: PackCounts,
    pub(crate) map: String,
    pub(crate) file: PathBuf,
    /// `pack.json` as read: the import takes the file only while it still holds this.
    pub(crate) json: Vec<u8>,
    pub(crate) found: Option<PackFound>,
    /// Its media in the file: name and size; one it names but lacks shows nothing, as a file gone from the disk.
    pub(crate) media: Vec<(String, u64)>,
}

/// What taking a pack in would do; `takes`: whether it is taken at all.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PackFit {
    /// It is another map's.
    Elsewhere,
    /// My map's own, exported here: taking it in puts My map back as it was (`restore`).
    Own,
    New,
    /// It replaces the one kept, of that revision.
    Newer(u64),
    Older(u64),
    Same,
}

#[derive(Serialize, Deserialize)]
struct Wire<P> {
    format: u32,
    #[serde(flatten)]
    pack: P,
}

impl PackFit {
    pub fn takes(self) -> bool {
        self != Self::Elsewhere
    }
}

impl Pack {
    /// A pack's `json`, checked: ids, places and file names; a tombstone, a signature and an account's id are dropped.
    pub(crate) fn parse(json: &[u8]) -> Result<Self> {
        let Wire { format, mut pack } = serde_json::from_slice::<Wire<Self>>(json).context("not a pack")?;
        ensure!(format <= FORMAT, "a pack of a newer format");
        ensure!(pack.about.id.len() == 32 && pack.about.id.bytes().all(|byte| byte.is_ascii_hexdigit()), "a pack without an id");
        ensure!(Ref::parse(&pack.map).is_some(), "a pack of no map");
        let layer = &mut pack.layer;
        layer.pack = None;
        clean(&mut layer.categories)?;
        clean(&mut layer.groups)?;
        clean(&mut layer.icons)?;
        clean(&mut layer.pins)?;
        unique(pack.views.iter().map(|view| view.id.as_str()))?;
        ensure!(layer.icons.iter().all(|icon| media::canonical(&icon.media, true)), "an icon of an odd name");
        for pin in &mut layer.pins {
            let placed = [pin.at.0, pin.at.1].into_iter().chain(pin.position.into_iter().flatten()).all(f64::is_finite);
            ensure!(placed && pin.media.iter().all(|name| media::canonical(name, false)), "a pin out of place or of odd files");
            pin.account = None;
        }
        Ok(pack)
    }

    pub fn counts(&self) -> PackCounts {
        let layer = &self.layer;
        let (categories, groups, pins) = (layer.categories.len(), layer.groups.len(), layer.pins.len());
        PackCounts { categories, groups, pins, hidden: self.hidden.len(), views: self.views.len() }
    }

    /// The files its pins and icons show, each once, icons marked.
    pub(super) fn media(&self) -> Vec<(&str, bool)> {
        let mut seen = HashSet::default();
        let pins = self.layer.pins.iter().flat_map(|pin| pin.media.iter().map(|name| (name.as_str(), false)));
        let icons = self.layer.icons.iter().map(|icon| (&*icon.media, true));
        pins.chain(icons).filter(|(name, _)| seen.insert(*name)).collect()
    }
}

impl PackFile {
    /// `json` checked as a pack, with its `found` and the sizes of the media `file` holds (`held`).
    pub(crate) fn new(file: PathBuf, json: Vec<u8>, found: Option<PackFound>, held: impl Fn(&str) -> Option<u64>) -> Result<Self> {
        let pack = Pack::parse(&json)?;
        ensure!(!pack.deleted, "a removed pack");
        let mut media = Vec::new();
        for (name, icon) in pack.media() {
            let Some(size) = held(name) else { continue };
            ensure!(!icon || size <= media::ICON_BYTES, "an icon too large");
            media.push((name.to_owned(), size));
        }
        let (about, title, counts, map) = (pack.about.clone(), pack.title.clone(), pack.counts(), pack.map.clone());
        Ok(Self { about, title, counts, map, file, json, found, media })
    }

    pub fn has_progress(&self) -> bool {
        self.found.is_some()
    }

    /// Writes the pack where the map's state keeps it, stamped now. Blocking.
    pub(crate) fn keep(&self, files: &MapFiles) -> Result<()> {
        let mut pack = Pack::parse(&self.json)?;
        pack.updated = stamp(0);
        pack.write(files)
    }
}

impl Pack {
    fn write(&self, files: &MapFiles) -> Result<()> {
        let serde_json::Value::Object(object) = serde_json::to_value(Wire { format: FORMAT, pack: self })? else {
            unreachable!("a pack is an object")
        };
        disk::write_versioned(&files.pack(&self.about.id), object)
    }
}

impl Saved {
    /// My map as last exported.
    pub fn exported(&self) -> Option<&PackInfo> {
        self.mine.pack.as_ref()
    }

    /// Whether what changes reaches the disk: not while the state is kept in memory only.
    pub fn writes(&self) -> bool {
        self.progress.saves()
    }

    /// My map as a pack of `about`'s words, of `map` named `title`: the id of its last export, else a new one, one
    /// revision on; its progress too when `progress`, the user's views when `views`. A look at it: `reserve` takes the
    /// revision.
    pub fn export(&self, map: &Ref, title: &str, about: PackInfo, PackShare { progress, views }: PackShare) -> Export {
        let last = self.exported();
        let id = last.map_or_else(storage::random_hex::<16>, |last| last.id.clone());
        let about = PackInfo { id, revision: last.map_or(1, |last| last.revision + 1), ..about };
        let groups = live(&self.mine.groups);
        let worn = groups.clone().filter_map(|group| group.icon.as_ref()).chain(self.my_pins().filter_map(|pin| pin.icon.as_ref()));
        let worn: HashSet<&str> = worn.filter_map(|icon| if let IconRef::Own(id) = icon { Some(&**id) } else { None }).collect();
        let layer = Preset {
            categories: live(&self.mine.categories).cloned().collect(),
            groups: groups.cloned().collect(),
            icons: self.my_icons().filter(|icon| worn.contains(&*icon.id)).cloned().collect(),
            pins: self.my_pins().cloned().map(|pin| super::UserPin { account: None, ..pin }).collect(),
            ..Preset::default()
        };
        let hidden = ids_on(&self.progress.hidden).cloned().collect();
        let views = if views { self.views().iter().map(SavedView::shared).collect() } else { Vec::new() };
        let pack = Pack { about, map: map.to_string(), title: title.to_owned(), layer, hidden, views, ..Pack::default() };
        let found = progress.then(|| {
            let mine: HashSet<&str> = self.my_pins().map(|pin| &*pin.id).collect();
            let pins = ids_on(&self.progress.mine).filter(|id| mine.contains(id.as_str())).cloned().collect();
            PackFound { map: ids_on(&self.progress.found).cloned().collect(), pins }
        });
        let json = serde_json::to_vec(&Wire { format: FORMAT, pack: &pack }).expect("a pack is JSON");
        let found = found.map(|found| serde_json::to_vec(&found).expect("found pins are JSON"));
        let media = pack.media().into_iter().map(|(name, _)| name.to_owned()).collect();
        Export { counts: pack.counts(), about: pack.about, json, found, media }
    }

    /// `export`, whose revision is taken, written or not: two exports never share one.
    pub fn reserve(&mut self, map: &Ref, title: &str, about: PackInfo, share: PackShare) -> Export {
        let export = self.export(map, title, about, share);
        self.mine.get_mut().pack = Some(export.about.clone());
        export
    }

    /// What taking `offer` in on `map` would do.
    pub fn fit(&self, offer: &PackFile, map: &Ref) -> PackFit {
        if offer.map != map.to_string() {
            return PackFit::Elsewhere;
        }
        if self.exported().is_some_and(|mine| mine.id == offer.about.id) {
            return PackFit::Own;
        }
        match self.packs.iter().find(|pack| pack.about.id == offer.about.id) {
            None => PackFit::New,
            Some(kept) if offer.about.revision > kept.about.revision => PackFit::Newer(kept.about.revision),
            Some(kept) if offer.about.revision < kept.about.revision => PackFit::Older(kept.about.revision),
            Some(_) => PackFit::Same,
        }
    }

    /// `offer`, kept on disk by `pack::install`, in place of the one of its id, whose found marks stay; its progress
    /// when `progress`, found only added (the map's pins `map` has, and its own, as `progress.mine` keeps a pack's).
    pub fn add_pack(&mut self, map: &Map, offer: &PackFile, progress: bool) -> Result<()> {
        let pack = Rc::new(Pack::parse(&offer.json)?.scoped());
        if let Some(found) = offer.found.as_ref().filter(|_| progress) {
            let own: HashSet<&str> = pack.layer.pins.iter().map(|pin| &*pin.id).collect();
            self.add_found(map, found, |id| Some(super::stack::key(&pack.about.id, id)).filter(|id| own.contains(id.as_str())));
        }
        match self.packs.binary_search_by(|kept| kept.about.id.cmp(&pack.about.id)) {
            Ok(at) => self.packs[at] = pack,
            Err(at) => self.packs.insert(at, pack),
        }
        Ok(())
    }

    /// `found`'s marks, only added: the map's pins `map` has, and the pins `own` names by their key here.
    pub(super) fn add_found(&mut self, map: &Map, found: &PackFound, own: impl Fn(&str) -> Option<String>) {
        let pins: HashSet<&str> = map.pins.iter().map(|pin| pin.id.as_str()).collect();
        for id in found.map.iter().filter(|id| pins.contains(id.as_str())) {
            self.set_found(id, true);
        }
        // Only those still off: a store asked for mutably is saved.
        let off: Vec<String> = found.pins.iter().filter_map(|id| own(id)).filter(|id| !is_on(&self.progress.mine, id)).collect();
        if !off.is_empty() {
            let flags = &mut self.progress.get_mut().mine;
            off.iter().for_each(|id| flip(flags, id));
        }
    }

    /// REMOVE PACK: its file becomes a tombstone, then it goes, on again when taken in again; its found marks stay.
    pub fn remove_pack(&mut self, files: &MapFiles, id: &str) -> Result<()> {
        let Some(at) = self.packs.iter().position(|pack| pack.about.id == id) else { return Ok(()) };
        let kept = &self.packs[at];
        let about = PackInfo { id: kept.about.id.clone(), revision: kept.about.revision, ..PackInfo::default() };
        Pack { about, map: kept.map.clone(), updated: stamp(kept.updated), deleted: true, ..Pack::default() }.write(files)?;
        self.packs.remove(at);
        let view = self.view.get_mut();
        view.hidden_presets.remove(id);
        if view.active.as_deref().and_then(super::pack_of) == Some(id) {
            view.active = None;
        }
        Ok(())
    }
}

/// The packs `files` keeps for map `id`, by id: each in the file of its id; one that does not read is passed over.
/// Blocking.
pub(super) fn load(files: &MapFiles, id: &Ref) -> Vec<Rc<Pack>> {
    let Ok(dir) = fs::read_dir(files.packs()) else { return Vec::new() };
    let (map, read) = (id.to_string(), |file: &PathBuf| fs::read(file).ok());
    let parse = |file: PathBuf| {
        let pack = Pack::parse(&read(&file)?).inspect_err(|e| log::warn!("a pack not read: {e:#}")).ok()?;
        (file == files.pack(&pack.about.id) && pack.map == map && !pack.deleted).then_some(pack)
    };
    let mut packs: Vec<Rc<Pack>> = dir.flatten().map(|entry| entry.path()).filter_map(parse).map(|pack| Rc::new(pack.scoped())).collect();
    packs.sort_by(|a, b| a.about.id.cmp(&b.about.id));
    packs
}

/// Drops the tombstones; the ids left must be `unique`.
fn clean<T: Record>(records: &mut Vec<T>) -> Result<()> {
    records.retain(|record| !record.deleted());
    unique(records.iter().map(Record::id))
}

/// Ids within a file: unique, and short words of letters, digits, `-` and `_`.
pub(super) fn unique<'a>(ids: impl Iterator<Item = &'a str>) -> Result<()> {
    let mut seen = HashSet::default();
    for id in ids {
        let word = (1..=64).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
        ensure!(word && seen.insert(id), "a repeated or odd id");
    }
    Ok(())
}

fn is_zero(value: &u64) -> bool {
    *value == 0
}
