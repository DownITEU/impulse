//! Sources coming, going or replaced while the app runs (plugins), told once per burst of registry changes.

use client::{Change, Registry};
use futures::StreamExt;
use gpui_kit::{Context, EventEmitter, Task};
use model::SourceId;

pub struct SourcesChanged {
    pub changed: Vec<SourceId>,
    /// One of them has games, trainers or accounts, or had: what the page shows of a game may change.
    pub plays: bool,
}

pub struct Sources {
    _watch: Task<()>,
}

impl EventEmitter<SourcesChanged> for Sources {}

impl Sources {
    pub fn new(registry: &Registry, cx: &mut Context<Self>) -> Self {
        let mut changes = registry.changes();
        let _watch = cx.spawn(async move |sources, cx| {
            while let Some(change) = changes.next().await {
                let (mut changed, mut plays) = (Vec::new(), false);
                let mut note = |change: Change| {
                    plays |= change.plays;
                    if !changed.contains(&change.source) {
                        changed.push(change.source);
                    }
                };
                note(change);
                while let Ok(change) = changes.try_recv() {
                    note(change);
                }
                if sources.update(cx, |_, cx| cx.emit(SourcesChanged { changed, plays })).is_err() {
                    return;
                }
            }
        });
        Self { _watch }
    }
}
