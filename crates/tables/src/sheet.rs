//! A table's sheet: CE's records of its file, read once per revision and kept; mapped each time, which is quick.

use std::{path::Path, sync::Arc, time::Duration};

use anyhow::{Context, Result};
use futures::{
    FutureExt, StreamExt,
    stream::{self, BoxStream},
};
use model::{Failure, FailureKind, Launch, Pick, Plan, Snapshot, Target, Trainer};

use crate::{
    cheat_engine::CheatEngine,
    engine::Engine,
    failed,
    index::{Index, missing, offered_parts},
    mapping::{Mapped, Records, map},
    run::Runner,
    table::{self, ForCe},
    texts::{self, READ_FAILED, START_FAILED},
};

/// What a run of a table waits for after its process shows, as for a trainer that says nothing.
const MINIMUM_AGE: Duration = Duration::from_secs(8);

/// The sheet of `revision`, the one the offer was made of; the entry's latest when none is named.
pub fn trainer(index: Arc<Index>, ce: Arc<CheatEngine>, id: String, revision: Option<String>) -> BoxStream<'static, Snapshot<Trainer>> {
    let kept = {
        let index = index.clone();
        blocking::unblock(move || {
            let entry = index.get(&id)?;
            let offered = revision.unwrap_or_else(|| entry.offered());
            let (file, trusted) = offered_parts(&offered);
            // A replaced revision's files are gone, and an answer given since changes what was offered: out of date.
            (index.has(file) && trusted == entry.allows_lua()).then_some(())?;
            let mapped = index.records(file).map(|records| map(&records, trusted));
            // The count listed follows the mapping in use, while the entry still has that revision and answer.
            mapped.iter().for_each(|mapped| index.set_mapped(&entry.id, file, trusted, mapped.count(), &mapped.lua, mapped.script));
            Some((mapped, entry.id, file.to_owned(), trusted))
        })
    };
    stream::once(kept)
        .flat_map(move |found| -> BoxStream<'static, Snapshot<Trainer>> {
            let Some((mapped, id, revision, trusted)) = found else {
                return stream::iter([Snapshot::Cached(None), Snapshot::Fresh(Err(failed("table", missing())))]).boxed();
            };
            if let Some(mapped) = mapped {
                return stream::iter([Snapshot::Cached(Some(sheet(mapped, index.clone(), ce.clone(), revision, trusted)))]).boxed();
            }
            let fresh =
                fresh(index.clone(), ce.clone(), id, revision, trusted).map(|fresh| Snapshot::Fresh(fresh.map_err(|e| failed("table", e))));
            stream::iter([Snapshot::Cached(None)]).chain(stream::once(fresh)).boxed()
        })
        .boxed()
}

/// Reads the table again and keeps what CE answered.
async fn fresh(index: Arc<Index>, ce: Arc<CheatEngine>, id: String, revision: String, trusted: bool) -> Result<Trainer> {
    let table = stripped(index.clone(), revision.clone()).await?;
    let copy = {
        let ce = ce.clone();
        blocking::unblock(move || ce.copy()).await?
    };
    let records = read(&copy, table).await?;
    let mapped = map(&records, trusted);
    blocking::unblock(move || {
        index.set_mapped(&id, &revision, trusted, mapped.count(), &mapped.lua, mapped.script);
        if let Err(e) = index.keep_records(&revision, records) {
            log::warn!("table {id}: records not kept: {e:#}");
        }
        Ok(sheet(mapped, index, ce, revision, trusted))
    })
    .await
}

/// The kept file of `revision` as a sheet's read gives it to CE: without its start script, trusted or not.
pub async fn stripped(index: Arc<Index>, revision: String) -> Result<ForCe> {
    blocking::unblock(move || table::for_ce(&index.text(&revision)?, false).with_context(unread)).await
}

/// CE's records of `table`, read by `copy`, our copy of the user's CE, with no start script run.
pub async fn read(copy: &Path, table: ForCe) -> Result<Records> {
    let script = table.script();
    let engine = Engine::start(copy, None).await.with_context(|| Failure::new(FailureKind::Internal).saying(texts::text(START_FAILED)))?;
    Ok(Records { list: engine.load(table).await.with_context(unread)?, script })
}

pub fn unread() -> Failure {
    Failure::new(FailureKind::Internal).saying(texts::text(READ_FAILED))
}

/// Run on the install's biggest process: a table names no executable.
fn sheet(mapped: Mapped, index: Arc<Index>, ce: Arc<CheatEngine>, revision: String, trusted: bool) -> Trainer {
    let target = Target { image: None, minimum_age: MINIMUM_AGE, pick: Pick::Biggest, arguments: None };
    let runner = Arc::new(Runner::new(index, ce, revision, trusted, mapped.bindings));
    Trainer {
        cheats: mapped.cheats,
        pinned: Vec::new(),
        location: false,
        teleport: false,
        notes: None,
        version: None,
        plan: Plan { target, launch: Launch::User, launch_arguments: None, launch_within: None, rival: None, runner },
    }
}
