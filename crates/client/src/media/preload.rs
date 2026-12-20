//! One requested map's built-in pin media. Attachments already live on disk.

use std::{
    collections::HashSet,
    fs,
    io::{self, Write},
    sync::{Arc, Weak},
};

use anyhow::Result;
use blocking::unblock;
use model::Map;

use super::{
    ABSENT, Download, Media, TIMEOUT, cache_body,
    claim::Claim,
    file,
    limit::{MAX_BYTES, Space},
    request,
};
use crate::{Registry, storage::Paths};

#[cfg(test)]
mod tests;

pub struct Plan {
    paths: Paths,
    pictures: Vec<String>,
    videos: Vec<String>,
    pub cached: usize,
    pub unavailable: usize,
    space: Option<Space>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Progress {
    pub total: usize,
    pub done: usize,
    pub failed: usize,
    pub bytes: u64,
    pub full: bool,
}

impl Progress {
    pub fn finished(self) -> bool {
        self.full || self.done == self.total
    }
}

/// A refresh may only have supplied new group icons.
pub fn same_media(a: &Map, b: &Map) -> bool {
    a.pins.len() == b.pins.len() && a.pins.iter().zip(&b.pins).all(|(a, b)| a.image == b.image && a.video == b.video)
}

impl Plan {
    /// The map belongs to the UI thread. Hand off a bounded batch at a time, without fetching anything.
    pub async fn inspect(map: &Map, paths: Paths, limit: Option<u64>) -> Self {
        let mut plan = Self { paths, pictures: vec![], videos: vec![], cached: 0, unavailable: 0, space: None };
        let mut pictures = HashSet::new();
        let mut videos = HashSet::new();
        for pins in map.pins.chunks(512) {
            let mut batch = Vec::new();
            for pin in pins {
                if let Some(image) = &pin.image {
                    for url in [&image.preview, &image.full] {
                        if pictures.insert(url) {
                            batch.push((Media::Pictures, url.clone()));
                        }
                    }
                }
                if let Some(url) = &pin.video
                    && videos.insert(url)
                {
                    batch.push((Media::Videos, url.clone()));
                }
            }
            plan = unblock(move || {
                let (art, clips) = (plan.paths.pictures(), plan.paths.videos());
                for (kind, url) in batch {
                    let (dir, queue) = if kind == Media::Videos { (&clips, &mut plan.videos) } else { (&art, &mut plan.pictures) };
                    match fs::metadata(file(dir, &url)) {
                        Ok(meta) if meta.len() == 0 => plan.unavailable += 1,
                        Ok(_) => plan.cached += 1,
                        Err(_) => queue.push(url),
                    }
                }
                plan
            })
            .await;
        }
        if plan.total(true) > 0
            && let Some(limit) = limit
        {
            let paths = plan.paths.clone();
            plan.space = Some(unblock(move || Space::measure(&paths, limit)).await);
        }
        plan
    }

    pub fn budget(&self) -> u64 {
        self.space.map_or(MAX_BYTES, |space| space.available.min(MAX_BYTES))
    }

    pub fn pictures(&self) -> usize {
        self.pictures.len()
    }

    pub fn videos(&self) -> usize {
        self.videos.len()
    }

    pub fn total(&self, videos: bool) -> usize {
        self.pictures() + if videos { self.videos() } else { 0 }
    }

    /// One request at a time. Dropping this future stops the queue, not a running blocking GET.
    pub async fn run(self, videos: bool, registry: Arc<Registry>, mut report: impl FnMut(Progress)) -> Progress {
        let active = Arc::new(());
        let budget = self.budget();
        let mut progress = Progress { total: self.total(videos), ..Progress::default() };
        let clips = if videos { self.videos } else { Vec::new() };
        let pictures = self.pictures.into_iter().map(|url| (Media::Pictures, url));
        let clips = clips.into_iter().map(|url| (Media::Videos, url));
        for (kind, url) in pictures.chain(clips) {
            let remaining = budget - progress.bytes;
            let (paths, registry, live) = (self.paths.clone(), registry.clone(), Arc::downgrade(&active));
            match unblock(move || save(&paths, kind, &url, &registry, self.space, remaining, live)).await {
                Ok(Saved::Ready(bytes)) => progress.bytes += bytes,
                Ok(Saved::Full) => {
                    progress.full = true;
                    break;
                }
                Ok(Saved::Missing) | Err(_) => progress.failed += 1,
            }
            progress.done += 1;
            report(progress);
        }
        if progress.full {
            report(progress);
        }
        progress
    }
}

enum Saved {
    Ready(u64),
    Missing,
    Full,
}

fn save(paths: &Paths, kind: Media, url: &str, registry: &Registry, space: Option<Space>, remaining: u64, live: Weak<()>) -> Result<Saved> {
    let cache = kind.dir(paths);
    let path = file(&cache, url);
    let _claim = Claim::take(&path, TIMEOUT)?;
    match fs::metadata(&path) {
        Ok(meta) => return Ok(if meta.len() == 0 { Saved::Missing } else { Saved::Ready(0) }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    if remaining == 0 {
        return Ok(Saved::Full);
    }
    anyhow::ensure!(live.strong_count() > 0, "cancelled");
    let (status, body) = request(url, registry, &Download::Persist)?;
    let bytes = cache_body(url, &ABSENT, status, body)?;
    let size = bytes.len() as u64;
    if size > remaining {
        return Ok(Saved::Full);
    }
    anyhow::ensure!(live.strong_count() > 0, "cancelled");
    let mut staged = disk::stage(&cache)?;
    staged.write_all(&bytes)?;
    if space.is_some_and(|space| !space.fits(paths, remaining, size)) {
        return Ok(Saved::Full);
    }
    anyhow::ensure!(live.strong_count() > 0, "cancelled");
    staged.publish(&path)?;
    Ok(if bytes.is_empty() { Saved::Missing } else { Saved::Ready(size) })
}
