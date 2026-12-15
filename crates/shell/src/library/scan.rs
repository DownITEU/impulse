//! Listing the games: with each copy of the catalog, or without one.

use std::sync::Arc;

use blocking::unblock;
use client::{Registry, library as listing};
use futures::StreamExt;
use gpui_kit::{AsyncApp, Context, Task, WeakEntity};
use model::Snapshot;

use super::Library;

/// Lists with each copy of the catalog; until there is one, the launchers' games without their records.
pub(super) fn listen(registry: &Arc<Registry>, cx: &mut Context<Library>) -> Task<()> {
    let mut games = registry.games();
    cx.spawn(async move |library, cx| {
        // The list without a catalog runs beside the stream: a slow scan holds up neither a copy nor its failure.
        let (mut have_copy, mut without) = (false, None::<Task<()>>);
        while let Some(snapshot) = games.next().await {
            let (all, failure) = match snapshot {
                Snapshot::Cached(Some(all)) | Snapshot::Fresh(Ok(all)) => (Some(all), None),
                Snapshot::Fresh(Err(e)) if !have_copy => (None, Some(e)),
                Snapshot::Cached(None) => (None, None),
                Snapshot::Fresh(Err(_)) => continue,
            };
            have_copy |= all.is_some();
            library
                .update(cx, |library, cx| {
                    if all.is_some() {
                        library.scanned = false;
                    }
                    library.catalog_failure = failure;
                    cx.notify();
                })
                .ok();
            match all {
                Some(all) => {
                    without = None;
                    rescan(&library, Arc::new(all), cx).await;
                }
                None if without.is_none() => {
                    let library = library.clone();
                    without = Some(cx.spawn(async move |cx| rescan(&library, Arc::default(), cx).await));
                }
                None => {}
            }
        }
        // A source may end its stream after a failure: the list without a catalog still lands.
        if let Some(without) = without {
            without.await;
        }
        library
            .update(cx, |library, cx| {
                library.catalog_ready = true;
                cx.emit(super::OwnersChanged);
            })
            .ok();
    })
}

/// Lists the installed games of `games` anew, with the executables the user picked. A first list shows the last
/// scan's installs at once: reading the launchers takes minutes on a cold disk with hundreds of games.
pub(super) async fn rescan(library: &WeakEntity<Library>, mut games: Arc<Vec<model::Game>>, cx: &mut AsyncApp) {
    loop {
        let Ok((picked, version, seq, paths, registry, first)) = library.update(cx, |library, _| {
            library.scan_seq += 1;
            let first = library.list.is_none();
            (library.picked.snapshot(), library.picked.version(), library.scan_seq, library.paths.clone(), library.registry.clone(), first)
        }) else {
            return;
        };
        if first {
            let (all, picked, paths) = (games.clone(), picked.clone(), paths.clone());
            if let Some(list) = unblock(move || listing::kept(&all, &picked, &paths)).await {
                library
                    .update(cx, |library, cx| {
                        // Another scan's list may have come meanwhile: it is newer.
                        if library.scan_seq == seq && library.picked.version() == version {
                            library.set(list, cx);
                        }
                    })
                    .ok();
            }
        }
        let (all, scan_paths) = (games.clone(), paths.clone());
        let (list, installs) = unblock(move || listing::scan(&all, &picked, &scan_paths)).await;
        // `Some(true)`: shown; `Some(false)`: the picked executables changed meanwhile; `None`: a newer scan runs.
        let shown = library.update(cx, |library, cx| {
            if library.scan_seq != seq {
                return None;
            }
            let current = library.picked.version() == version;
            if current {
                library.scanned = true;
                library.set(list, cx);
                library.landed(cx);
            }
            Some(current)
        });
        match shown {
            // Kept once shown: a list dropped for a newer one never reaches the next start.
            Ok(Some(true)) => {
                if let Some(installs) = installs {
                    unblock(move || installs.keep(&paths)).await;
                }
                return;
            }
            Ok(Some(false)) => {}
            _ => return,
        }
        // Again, with the catalog as it is now.
        if let Some(all) = catalog(registry.as_ref()).await {
            games = Arc::new(all);
        }
    }
}

/// The source's games, the disk copy when there is one.
pub(super) async fn catalog(registry: &Registry) -> Option<Vec<model::Game>> {
    let mut snapshots = registry.games();
    while let Some(snapshot) = snapshots.next().await {
        match snapshot {
            Snapshot::Cached(Some(all)) | Snapshot::Fresh(Ok(all)) => return Some(all),
            Snapshot::Fresh(Err(_)) => return None,
            Snapshot::Cached(None) => {}
        }
    }
    None
}
