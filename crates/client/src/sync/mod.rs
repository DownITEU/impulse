//! Keeping the user's maps and hotkeys the same on their PCs, through a store of named objects (`model::Cloud`).
//!
//! Each PC writes one object holding all it knows of every map (the others' merged in), and only it writes it (`bundle`);
//! it reads the others' and merges them in. So two PCs never write the same object, and what one has that the store
//! lacks comes back with its next round. No GPUI: where a map's state lives while it is held is the caller's, who merges
//! through the closure it gives `cycle`.

mod bundle;
mod cursor;
mod files;
mod keys;
#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    io::Read,
    path::PathBuf,
    time::Instant,
};

use blocking::unblock;
use model::{Cloud, Failure, FailureKind, Object, Ref};

pub use self::cursor::Cursor;
use self::cursor::Skipped;
use crate::{
    map::state::{Merged, Unread},
    storage::Stored,
};

/// What a skipped object was read by: a newer build may read what this one cannot.
const BUILD: &str = env!("CARGO_PKG_VERSION");

/// What a round did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Maps that took in another PC's.
    pub merged: usize,
    /// This PC's maps written.
    pub pushed: usize,
    /// Bundles of a newer format than this build reads: left as they are.
    pub newer: usize,
    /// Bundles, maps in them and files not taken for what they are.
    pub damaged: usize,
    /// Maps whose merge failed here, and files not brought or sent but by a lost connection; the round went on.
    pub failed: usize,
    /// Files brought from the store and sent to it.
    pub fetched: usize,
    pub sent: usize,
    /// The store had no room for a file: the files wait, the maps went.
    pub full: bool,
    /// What the store holds, as this round leaves it.
    pub stored: Held,
}

/// Bytes the store holds, by kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    /// The PCs' bundles of maps.
    pub maps: u64,
    /// The pictures, clips and icons they name.
    pub files: u64,
}

/// Where a round is, once it read the store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Merging the maps: the one it is at, of all.
    Maps { done: usize, of: usize },
    /// Moving the files: those done with (moved or left), of all.
    Files { done: usize, of: usize },
    /// Writing this PC's maps.
    Writing,
}

/// The bundles a round read, seen once all their maps merged: handle, checksum and their maps (as `Ref` text).
#[derive(Default)]
struct Pulled {
    read: Vec<(String, String, Vec<String>)>,
    /// This PC's own bundle is of a newer format: it is not written over.
    own_newer: bool,
}

/// One round: the bundles new since the last are read and each map merged by `merge` (given the map and its documents
/// new since the last round, it answers what this PC then holds of it), the files the maps name that one side lacks moved
/// when `media` (their folder) is given and those none names swept, then this PC's bundle written when it changed. `local` names the maps this PC
/// has something of; `step` hears where the round is. With `keys` given, the hotkeys go too (`keys::round`). A store
/// that cannot be reached ends the round; one with no room for a file sends no more files, and the maps still go. The
/// cursor changes in memory only: the caller saves it.
pub async fn cycle(
    cloud: &dyn Cloud,
    cursor: &mut Stored<Cursor>,
    local: &[Ref],
    media: Option<PathBuf>,
    keys: Option<impl AsyncFnMut(Vec<Vec<u8>>) -> anyhow::Result<Vec<u8>>>,
    mut step: impl FnMut(Step),
    mut merge: impl AsyncFnMut(Ref, Vec<Vec<u8>>) -> anyhow::Result<Merged>,
) -> Result<Report, Failure> {
    let mut laps = vec![Instant::now()];
    let (mut report, own) = (Report::default(), bundle::name(&cursor.device));
    let (mut bundles, mut keyed, mut there) = (Vec::new(), Vec::new(), HashMap::<String, Vec<Object>>::new());
    for object in cloud.list().await? {
        if keys::is_name(&object.name) {
            keyed.push(object);
        } else if bundle::is_name(&object.name) {
            report.stored.maps += object.size;
            bundles.push(object);
        } else if let Some(name) = files::parse_name(&object.name) {
            report.stored.files += object.size;
            there.entry(name.to_owned()).or_default().push(object);
        }
    }
    laps.push(Instant::now());
    // By the map's `Ref` text: the map and its documents new since the last round.
    let mut maps: BTreeMap<String, (Ref, Vec<Vec<u8>>)> = local.iter().map(|id| (id.to_string(), (id.clone(), Vec::new()))).collect();
    let Pulled { read, own_newer } = pull(cloud, &bundles, &own, cursor, &mut maps, &mut report).await?;
    laps.push(Instant::now());

    let of = maps.len();
    let (mut ours, mut named, mut failed) = (Vec::with_capacity(of), BTreeSet::new(), BTreeSet::new());
    for (done, (text, (id, documents))) in maps.into_iter().enumerate() {
        step(Step::Maps { done, of });
        let took = !documents.is_empty();
        match merge(id, documents).await {
            Ok(merged) => {
                report.merged += usize::from(took);
                named.extend(merged.media);
                ours.push(merged.bytes);
            }
            Err(e) => {
                log::warn!("a map's documents not merged: {e:#}");
                report.failed += 1;
                failed.insert(text);
            }
        }
    }
    // On disk by now: taken in for good, unless a map of theirs was not.
    let seen: Vec<_> = read.into_iter().filter(|(.., held)| held.iter().all(|map| !failed.contains(map))).collect();
    if !seen.is_empty() {
        cursor.get_mut().seen.extend(seen.into_iter().map(|(handle, checksum, _)| (handle, checksum)));
    }
    laps.push(Instant::now());

    // No map names a file only when every PC's were taken in whole.
    let whole = failed.is_empty() && report.newer == 0 && report.damaged == 0;
    let unnamed: Vec<Object> = there.iter().filter(|(name, _)| !named.contains(*name)).flat_map(|(_, copies)| copies.clone()).collect();
    // Before the maps that name them: another PC finds them as it reads those.
    if let Some(dir) = media {
        files::carry(cloud, cursor, dir, there, named, &mut report, |done, of| step(Step::Files { done, of })).await?;
    }
    laps.push(Instant::now());
    // Without a map that did not merge, the bundle would leave it out until the next round.
    if !own_newer && failed.is_empty() && !ours.is_empty() {
        push(cloud, &bundles, &own, cursor, ours, &mut step, &mut report).await?;
    }
    // After the push: this PC's last bundle may name a file until it is written over.
    files::sweep(cloud, cursor, unnamed, whole && report.failed == 0, &mut report).await?;
    if let Some(mut merge) = keys {
        let own = keys::name(&cursor.device);
        keys::round(cloud, &keyed, &own, cursor, &mut merge, &mut report).await?;
    }
    laps.push(Instant::now());
    let took: Vec<u128> = laps.windows(2).map(|lap| (lap[1] - lap[0]).as_millis()).collect();
    log::debug!("sync round: list, read, merge, files, write and keys took {took:?} ms");
    Ok(report)
}

/// Reads the bundles among `bundles` that changed since they were last merged, this PC's own included (an older build's,
/// or a repeated one, may hold what it lacks), into `maps`.
async fn pull(
    cloud: &dyn Cloud,
    bundles: &[Object],
    own: &str,
    cursor: &mut Stored<Cursor>,
    maps: &mut BTreeMap<String, (Ref, Vec<Vec<u8>>)>,
    report: &mut Report,
) -> Result<Pulled, Failure> {
    let mut pulled = Pulled::default();
    let changed: Vec<&Object> = bundles.iter().filter(|object| cursor.seen.get(&object.handle) != Some(&object.checksum)).collect();
    for object in changed {
        let newer = match cursor.skipped.get(&object.handle) {
            Some(before) if before.checksum == object.checksum && before.build == BUILD => before.newer,
            _ => match read(cloud, object).await? {
                Ok(opened) => {
                    report.damaged += opened.damaged;
                    let mut held = Vec::with_capacity(opened.maps.len());
                    for (id, document) in opened.maps {
                        let text = id.to_string();
                        maps.entry(text.clone()).or_insert_with(|| (id, Vec::new())).1.push(document);
                        held.push(text);
                    }
                    // One with a damaged map is read again each round: what that map names is unknown.
                    if opened.damaged == 0 {
                        pulled.read.push((object.handle.clone(), object.checksum.clone(), held));
                    }
                    continue;
                }
                Err(unread) => {
                    if let Unread::Damaged(why) = &unread {
                        log::warn!("a bundle of the store not read: {why}");
                    }
                    let newer = unread == Unread::Newer;
                    // Not fetched again until its bytes or this build change.
                    let skipped = Skipped { checksum: object.checksum.clone(), build: BUILD.to_owned(), newer };
                    cursor.get_mut().skipped.insert(object.handle.clone(), skipped);
                    newer
                }
            },
        };
        match newer {
            true => report.newer += 1,
            false => report.damaged += 1,
        }
        pulled.own_newer |= newer && object.name == own;
    }
    Ok(pulled)
}

/// What the bundle `object` holds, unpacked off this thread.
async fn read(cloud: &dyn Cloud, object: &Object) -> Result<Result<bundle::Opened, Unread>, Failure> {
    if object.size > bundle::MAX_BUNDLE {
        return Ok(Err(Unread::Damaged(format!("{} bytes, past the bound", object.size))));
    }
    let body = cloud.open(&object.handle).await?;
    unblock(move || {
        let mut packed = Vec::new();
        // A read that breaks is the connection's, not the bundle's: it is not skipped for it.
        let broke = |e: std::io::Error| Failure { detail: format!("read a bundle: {}", e.kind()), ..Failure::new(FailureKind::Offline) };
        body.take(bundle::MAX_BUNDLE + 1).read_to_end(&mut packed).map_err(broke)?;
        Ok(bundle::open(&packed))
    })
    .await
}

/// This PC's bundle `name` of the maps `ours`, written unless the store already has it, and its repeats removed.
/// `bundles`: the store's.
async fn push(
    cloud: &dyn Cloud,
    bundles: &[Object],
    name: &str,
    cursor: &mut Stored<Cursor>,
    ours: Vec<Vec<u8>>,
    step: &mut impl FnMut(Step),
    report: &mut Report,
) -> Result<(), Failure> {
    let own: Vec<&Object> = bundles.iter().filter(|object| object.name == name).collect();
    let last = (!own.is_empty()).then(|| cursor.written.clone());
    match unblock(move || bundle::pack(&ours, last.as_deref())).await {
        Ok(Some((digest, packed))) => {
            step(Step::Writing);
            let first = own.first();
            let written = cloud.put(name, packed, first.map(|object| object.handle.as_str())).await?;
            report.pushed += 1;
            report.stored.maps = report.stored.maps.saturating_sub(first.map_or(0, |object| object.size)) + written.size;
            // What was just written is not read back as another PC's.
            let cursor = cursor.get_mut();
            cursor.written = digest;
            cursor.seen.insert(written.handle, written.checksum);
        }
        Ok(None) => {}
        // The others would refuse it whole: the last one written stays.
        Err(why) => {
            log::warn!("this PC's maps not written: {why}");
            report.failed += 1;
            return Ok(());
        }
    }
    // A name made twice, by a write whose answer was lost: their maps were merged, one stays.
    for extra in own.iter().skip(1) {
        match cloud.delete(&extra.handle).await {
            Ok(()) => report.stored.maps = report.stored.maps.saturating_sub(extra.size),
            Err(e) => log::warn!("a repeated object of the store not removed: {e}"),
        }
    }
    Ok(())
}
