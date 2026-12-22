//! One requested map's built-in pin media. Attachments already live on disk.

mod budget;
mod catalog;
#[cfg(test)]
mod tests;
mod transfer;

pub use catalog::Catalog;
use std::{
    future::poll_fn,
    pin::pin,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering::Relaxed},
    },
    task::Poll,
};

use blocking::unblock;
use futures::{StreamExt, stream::FuturesUnordered, task::AtomicWaker};
use model::Map;

use super::{Media, file, web};
use crate::{Registry, storage::Paths};
use budget::Budget;
use transfer::{Batch, Saved, Speed};

pub const MAX_PARALLEL: u8 = 16;
// A blocking source returns the entire file and can outlive a cancelled queue.
static BUFFERED: async_lock::Semaphore = async_lock::Semaphore::new(2);

pub struct Parallelism {
    limit: AtomicU8,
    changed: AtomicWaker,
}

impl Default for Parallelism {
    fn default() -> Self {
        Self { limit: AtomicU8::new(6), changed: AtomicWaker::new() }
    }
}

impl Parallelism {
    pub fn get(&self) -> u8 {
        self.limit.load(Relaxed)
    }

    pub fn set(&self, value: u8) {
        self.limit.store(value.clamp(1, MAX_PARALLEL), Relaxed);
        self.changed.wake();
    }
}

#[derive(Clone, Copy)]
pub struct Include {
    pub pictures: bool,
    pub videos: bool,
}

impl Default for Include {
    fn default() -> Self {
        Self { pictures: true, videos: false }
    }
}

pub struct Plan {
    paths: Paths,
    groups: [Group; 3],
    budget: Arc<Budget>,
}

struct Group {
    kind: Media,
    urls: Vec<Arc<str>>,
    sample: Sample,
    unavailable: usize,
}

#[derive(Default)]
struct Sample {
    count: usize,
    bytes: u64,
}

impl Sample {
    fn add(&mut self, bytes: u64) {
        self.count += 1;
        self.bytes = self.bytes.saturating_add(bytes);
    }

    fn estimate(&self, left: usize) -> Option<u64> {
        if left == 0 {
            return Some(0);
        }
        self.bytes.checked_mul(left as u64)?.checked_div(self.count as u64)
    }
}

impl Group {
    fn selected(&self, include: Include) -> bool {
        match self.kind {
            Media::Pictures => include.pictures,
            Media::Videos => include.videos,
            Media::Tiles => false,
        }
    }

    fn estimate(groups: &[Self], include: Include) -> Option<u64> {
        groups.iter().filter(|g| g.selected(include)).try_fold(0u64, |total, g| total.checked_add(g.sample.estimate(g.urls.len())?))
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Progress {
    pub cached: usize,
    pub unavailable: usize,
    pub total: usize,
    pub done: usize,
    pub failed: usize,
    pub bytes: u64,
    pub estimate: Option<u64>,
    pub per_second: u64,
    pub available: u64,
    pub full: bool,
}

impl Progress {
    pub fn finished(self) -> bool {
        self.full || self.done == self.total
    }

    pub fn seconds_left(self) -> Option<u64> {
        let left = self.estimate?.checked_sub(self.bytes)?;
        (self.per_second > 0 && left > 0 && left <= self.available).then(|| left.div_ceil(self.per_second))
    }
}

/// A refresh may only have supplied new group icons.
pub fn same_media(a: &Map, b: &Map) -> bool {
    a.pins.len() == b.pins.len()
        && a.regions.len() == b.regions.len()
        && a.pins.iter().zip(&b.pins).all(|(a, b)| a.at == b.at && a.image == b.image && a.video == b.video)
        && a.regions.iter().zip(&b.regions).all(|(a, b)| a.id == b.id && a.name == b.name && a.outlines == b.outlines)
}

impl Plan {
    pub fn pictures(&self) -> usize {
        self.total(Include { pictures: true, videos: false })
    }

    pub fn videos(&self) -> usize {
        self.total(Include { pictures: false, videos: true })
    }

    fn total(&self, include: Include) -> usize {
        self.groups.iter().filter(|g| g.selected(include)).map(|g| g.urls.len()).sum()
    }

    pub fn progress(&self, include: Include) -> Progress {
        let selected = self.groups.iter().filter(|g| g.selected(include));
        Progress {
            cached: selected.clone().map(|g| g.sample.count).sum(),
            unavailable: selected.map(|g| g.unavailable).sum(),
            total: self.total(include),
            estimate: Group::estimate(&self.groups, include),
            available: self.budget.left(),
            ..Progress::default()
        }
    }

    /// Lowering the limit drains existing requests. Dropping the future cancels the batch.
    pub async fn run(
        self,
        include: Include,
        registry: Arc<Registry>,
        parallel: Arc<Parallelism>,
        mut report: impl FnMut(Progress),
    ) -> Progress {
        let mut step = self.progress(include);
        let live = Arc::new(());
        let batch = Arc::new(Batch::new(self.paths, registry, self.budget, Arc::downgrade(&live)));
        let mut groups = self.groups.into_iter();
        let mut speed = Speed::default();
        let mut committed = 0u64;
        while let Some(group) = groups.next() {
            if !group.selected(include) || group.urls.is_empty() {
                continue;
            }
            let later = Group::estimate(groups.as_slice(), include);
            let mut sample = group.sample;
            let mut urls = group.urls.into_iter().peekable();
            let mut active = FuturesUnordered::new();
            let mut permit = pin!(BUFFERED.acquire());
            let mut left = urls.len();
            // No new file starts after one that did not fit; those under way still may.
            let mut full = false;
            while let Some(result) = poll_fn(|cx| {
                parallel.changed.register(cx.waker());
                if !step.finished() && speed.sample(cx, &batch, &mut step) {
                    report(step);
                }
                while !full && active.len() < parallel.get() as usize {
                    let Some(url) = urls.peek() else { break };
                    let guard = if web(url) {
                        None
                    } else {
                        let Poll::Ready(guard) = permit.as_mut().poll(cx) else { break };
                        permit.set(BUFFERED.acquire());
                        Some(guard)
                    };
                    let url = urls.next().unwrap();
                    let job = batch.clone();
                    active.push(unblock(move || {
                        let _permit = guard;
                        job.save(group.kind, &url)
                    }));
                }
                if active.is_empty() && urls.len() > 0 && !full {
                    return Poll::Pending;
                }
                active.poll_next_unpin(cx)
            })
            .await
            {
                match result {
                    Ok(Saved::New(size)) => {
                        sample.add(size);
                        committed += size;
                    }
                    Ok(Saved::Cached(size)) => sample.add(size),
                    Ok(Saved::Full) => {
                        full = true;
                        continue;
                    }
                    Ok(Saved::Missing) | Err(_) => step.failed += 1,
                }
                left -= 1;
                step.done += 1;
                batch.snapshot(&mut step);
                step.estimate = later.and_then(|rest| rest.checked_add(sample.estimate(left)?)?.checked_add(committed));
                report(step);
            }
            if full {
                step.full = true;
                batch.snapshot(&mut step);
                report(step);
                break;
            }
        }
        step
    }
}
