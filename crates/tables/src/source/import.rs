//! A table coming in: the stages the user sees, the read through CE, and the file checked to replace a table.

use std::{
    fs,
    future::Future,
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{Context, Result, anyhow};
use blocking::unblock;
use futures::{
    FutureExt, StreamExt,
    channel::mpsc,
    future, select,
    stream::{self, BoxStream},
};
use model::{Draft, Failure, FailureKind, ImportStage, ImportStep, Ref, Text};
use sha2::{Digest, Sha256};

use crate::{
    cheat_engine::CheatEngine,
    index::{Entry, Index, missing, now},
    mapping::{Records, map},
    sheet,
    table::{self, ForCe},
    texts::{
        NOT_A_TABLE, STEP_CHECKED, STEP_CHECKED_DETAIL, STEP_COPYING, STEP_COPYING_DETAIL, STEP_READING, STEP_READING_DETAIL, app_text,
        text,
    },
};

/// Where the stages of one import or check go.
struct Steps<T>(mpsc::UnboundedSender<ImportStep<T>>);

impl<T> Steps<T> {
    fn stage(&self, name: Text, detail: Option<Text>, bytes: Option<(u64, u64)>) {
        let _ = self.0.unbounded_send(ImportStep::Stage(ImportStage { name, detail, bytes }));
    }
}

/// The stages `work` sends, then how it ended; `work` runs as the stream is polled.
fn run<T, F, Fut>(what: &'static str, work: F) -> BoxStream<'static, ImportStep<T>>
where
    T: Send + 'static,
    F: FnOnce(Steps<T>) -> Fut,
    Fut: Future<Output = Result<T>> + Send + 'static,
{
    let (tx, rx) = mpsc::unbounded();
    let working = work(Steps(tx.clone()));
    let driving = async move {
        let done = working.await.map_err(|e| crate::failed(what, e));
        let _ = tx.unbounded_send(ImportStep::Done(done));
    };
    stream::select(rx, stream::once(driving).filter_map(|()| future::ready(None))).boxed()
}

/// A file read and told to be a table.
struct Read {
    revision: String,
    xml: String,
    table: ForCe,
}

/// Blocking. Refused before CE starts unless UTF-8 and a `CheatTable`.
fn read_file(file: &PathBuf) -> Result<Read> {
    let bytes = fs::read(file).with_context(|| format!("read {}", file.display()))?;
    let revision = format!("{:x}", Sha256::digest(&bytes));
    let not_a_table = || Failure::new(FailureKind::Unsupported).saying(text(NOT_A_TABLE));
    let xml = String::from_utf8(bytes).with_context(not_a_table)?;
    let table = table::for_ce(&xml, false).with_context(not_a_table)?;
    Ok(Read { revision, xml, table })
}

/// The stage of a file read, with the count of its entries.
fn checked<T>(steps: &Steps<T>, table: &ForCe) {
    let detail = app_text(STEP_CHECKED_DETAIL).arg("count", table.entries() as u64);
    steps.stage(app_text(STEP_CHECKED), Some(detail), None);
}

/// CE's reads for one import: the copy and the reading are told once, whatever the number of reads.
struct Reader<T> {
    steps: Steps<T>,
    ce: Arc<CheatEngine>,
    /// Our copy of CE, once found or made.
    copy: Option<PathBuf>,
}

impl<T> Reader<T> {
    async fn read(&mut self, table: ForCe) -> Result<Records> {
        let copy = match &self.copy {
            Some(copy) => copy.clone(),
            None => {
                let copy = self.make_copy().await?;
                self.steps.stage(app_text(STEP_READING), Some(app_text(STEP_READING_DETAIL)), None);
                self.copy.insert(copy).clone()
            }
        };
        sheet::read(&copy, table).await
    }

    /// Our copy of CE, made first when there is none yet, with its progress told.
    async fn make_copy(&self) -> Result<PathBuf> {
        let ce = self.ce.clone();
        if !unblock(move || ce.needs_copy()).await {
            let ce = self.ce.clone();
            return unblock(move || ce.copy()).await;
        }
        let name = || app_text(STEP_COPYING);
        self.steps.stage(name(), Some(app_text(STEP_COPYING_DETAIL)), None);
        // Subscribed before the copy starts, and also by one that waits for another's copy.
        let progress = self.ce.subscribe();
        let ce = self.ce.clone();
        let (mut progress, mut copying) = (progress.fuse(), unblock(move || ce.copy()).fuse());
        loop {
            select! {
                done = progress.next() => match done {
                    Some(bytes) => self.steps.stage(name(), Some(app_text(STEP_COPYING_DETAIL)), Some(bytes)),
                    // The copy ended, or another one's did: the progress is closed.
                    None => return copying.await,
                },
                copied = copying => return copied,
            }
        }
    }
}

pub fn import(index: Arc<Index>, ce: Arc<CheatEngine>, path: PathBuf) -> BoxStream<'static, ImportStep<model::Imported>> {
    run("table import", move |steps| async move {
        let listed = {
            let (index, path) = (index.clone(), path.clone());
            unblock(move || read_file(&path).map(|read| (index.with_revision(&read.revision), read))).await?
        };
        let (listed, Read { revision, xml, table }) = listed;
        checked(&steps, &table);
        if let Some(listed) = listed {
            return Ok(super::imported(&listed));
        }
        let records = Reader { steps, ce, copy: None }.read(table).await?;
        let name = path.file_stem().map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
        let mapped = map(&records, false);
        let (cheats, lua, script) = (mapped.count(), mapped.lua, mapped.script);
        let entry =
            Entry { id: crate::random(), name, revision, cheats, lua, script, trusted: None, file: Some(path), imported: Some(now()) };
        let entry = unblock(move || index.add(entry, xml.as_bytes(), records)).await?;
        Ok(super::imported(&entry))
    })
}

/// The cheats that set something, by id and name, as mapped with or without the table's Lua trusted.
fn listed(records: &Records, trusted: bool) -> Vec<(String, String)> {
    map(records, trusted).setting().map(|cheat| (cheat.id.clone(), cheat.name.clone())).collect()
}

/// What the draft's token holds: the revision the entry had, the file's and where it is. Revisions are hex.
fn token(base: &str, revision: &str, path: &Path) -> String {
    format!("{base}:{revision}:{}", path.display())
}

pub fn check(index: Arc<Index>, ce: Arc<CheatEngine>, id: String, path: PathBuf) -> BoxStream<'static, ImportStep<Draft>> {
    run("table check", move |steps| async move {
        let found = {
            let (index, path, id) = (index.clone(), path.clone(), id.clone());
            unblock(move || {
                let entry = index.get(&id).ok_or_else(missing)?;
                let read = read_file(&path)?;
                let known = index.records(&read.revision);
                anyhow::Ok((entry.revision.clone(), entry.allows_lua(), read, known))
            })
            .await?
        };
        let (base, trusted, Read { revision, xml, table }, known) = found;
        checked(&steps, &table);
        let mut reader = Reader { steps, ce, copy: None };
        let after = match known {
            Some(records) => records,
            None => reader.read(table).await?,
        };
        // The same file keeps its answer; another is asked again.
        let now_listed = listed(&after, trusted && revision == base);
        let before = if revision == base {
            now_listed.clone()
        } else {
            let kept = {
                let (index, base) = (index.clone(), base.clone());
                unblock(move || index.records(&base)).await
            };
            let records = match kept {
                Some(records) => records,
                None => {
                    let (index, base) = (index.clone(), base.clone());
                    let table = unblock(move || table::for_ce(&index.text(&base)?, false).with_context(sheet::unread)).await?;
                    reader.read(table).await?
                }
            };
            listed(&records, trusted)
        };
        if revision != base {
            // Apart from the live files until `replace`.
            let (index, revision) = (index.clone(), revision.clone());
            unblock(move || index.stage(&revision, xml.as_bytes(), after)).await?;
        }
        Ok(Draft { id: Ref::new(&crate::source(), &id), token: token(&base, &revision, &path), before, after: now_listed })
    })
}

/// Commits the draft: refused when the table changed since the check.
pub async fn replace(index: Arc<Index>, draft: Draft) -> Result<Entry> {
    let invalid = || anyhow!("a draft of another source").context(Failure::new(FailureKind::Internal));
    let mut parts = draft.token.splitn(3, ':');
    let (Some(base), Some(revision), Some(path)) = (parts.next(), parts.next(), parts.next()) else { return Err(invalid()) };
    let (id, base, revision, path) = (draft.id.id().to_owned(), base.to_owned(), revision.to_owned(), PathBuf::from(path));
    unblock(move || index.commit(&id, &base, &revision, Some(path))).await
}
