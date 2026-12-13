//! A PC's hotkeys in the store: one small object, `keys-<device>.json`, only that PC writes (`bindings::Store::document`).
//! A round reads the others' that changed, merges them, and writes this PC's when it differs from the last written.

use std::io::Read;

use blocking::unblock;
use model::{Cloud, Failure, FailureKind, Object};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::{
    BUILD, Report,
    cursor::{Cursor, DEVICE_BYTES, Skipped},
};
use crate::{
    bindings::{WIRE, readable},
    map::state::Unread,
    storage::{Stored, hex},
};

/// The most a document may weigh: it is bytes another PC wrote.
const MAX_KEYS: u64 = 4 << 20;

pub(super) fn name(device: &str) -> String {
    format!("keys-{device}.json")
}

pub(super) fn is_name(name: &str) -> bool {
    let device = name.strip_prefix("keys-").and_then(|rest| rest.strip_suffix(".json"));
    device.is_some_and(|device| device.len() == 2 * DEVICE_BYTES && device.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

/// Reads the documents among `objects` that changed since the last round into `merge`, which answers this PC's; writes
/// that unless the store holds it, or this PC's own is of a newer format.
pub(super) async fn round(
    cloud: &dyn Cloud,
    objects: &[Object],
    own: &str,
    cursor: &mut Stored<Cursor>,
    merge: &mut impl AsyncFnMut(Vec<Vec<u8>>) -> anyhow::Result<Vec<u8>>,
    report: &mut Report,
) -> Result<(), Failure> {
    let (mut documents, mut read, mut own_newer) = (Vec::new(), Vec::new(), false);
    let changed: Vec<&Object> = objects.iter().filter(|object| cursor.seen.get(&object.handle) != Some(&object.checksum)).collect();
    for object in changed {
        let newer = match cursor.skipped.get(&object.handle) {
            Some(before) if before.checksum == object.checksum && before.build == BUILD => before.newer,
            _ => match fetch(cloud, object).await? {
                Ok(document) => {
                    documents.push(document);
                    read.push((object.handle.clone(), object.checksum.clone()));
                    continue;
                }
                Err(unread) => {
                    if let Unread::Damaged(why) = &unread {
                        log::warn!("hotkeys of the store not read: {why}");
                    }
                    let newer = unread == Unread::Newer;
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
        own_newer |= newer && object.name == own;
    }
    let ours = match merge(documents).await {
        Ok(ours) => ours,
        Err(e) => {
            log::warn!("the hotkeys of the store not merged: {e:#}");
            report.failed += 1;
            return Ok(());
        }
    };
    cursor.get_mut().seen.extend(read);
    if own_newer {
        return Ok(());
    }
    let mine: Vec<&Object> = objects.iter().filter(|object| object.name == own).collect();
    let digest = hex(&Sha256::digest(&ours));
    if mine.is_empty() || cursor.keys_written != digest {
        let written = cloud.put(own, ours, mine.first().map(|object| object.handle.as_str())).await?;
        let cursor = cursor.get_mut();
        cursor.keys_written = digest;
        cursor.seen.insert(written.handle, written.checksum);
    }
    // A name made twice, by a write whose answer was lost: one stays.
    for extra in mine.iter().skip(1) {
        if let Err(e) = cloud.delete(&extra.handle).await {
            log::warn!("a repeated object of the store not removed: {e}");
        }
    }
    Ok(())
}

/// The document `object` holds, read off this thread; `Unread` when it is none, or of a newer format.
async fn fetch(cloud: &dyn Cloud, object: &Object) -> Result<Result<Vec<u8>, Unread>, Failure> {
    if object.size > MAX_KEYS {
        return Ok(Err(Unread::Damaged(format!("{} bytes, past the bound", object.size))));
    }
    let body = cloud.open(&object.handle).await?;
    unblock(move || {
        let mut bytes = Vec::new();
        let broke = |e: std::io::Error| Failure { detail: format!("read hotkeys: {}", e.kind()), ..Failure::new(FailureKind::Offline) };
        body.take(MAX_KEYS + 1).read_to_end(&mut bytes).map_err(broke)?;
        #[derive(Deserialize)]
        struct Head {
            v: u32,
        }
        Ok(match serde_json::from_slice::<Head>(&bytes) {
            _ if bytes.len() as u64 > MAX_KEYS => Err(Unread::Damaged("past the bound".to_owned())),
            Ok(head) if head.v > WIRE => Err(Unread::Newer),
            Ok(_) => match readable(&bytes) {
                Ok(()) => Ok(bytes),
                Err(e) => Err(Unread::Damaged(format!("not a document: {e}"))),
            },
            Err(e) => Err(Unread::Damaged(format!("not a document: {e}"))),
        })
    })
    .await
}
