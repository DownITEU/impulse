use std::sync::{Mutex, mpsc};

use futures::{FutureExt, executor::block_on};
use model::{Downloads, Failure, Picture, Source, SourceId};

use super::*;
use crate::{
    Capabilities,
    map::state::tests::{map, pin},
    media::{
        Fetched, cached, known_missing, panel_picture, path, picture,
        tests::{asked, served},
    },
};

const SMALL: &str = "server://cdn/small";
const FULL: &str = "server://cdn/full";

fn photos(preview: &str, full: &str) -> Map {
    let mut map = map();
    let mut place = pin("place");
    place.image = Some(Picture { preview: preview.into(), full: full.into() });
    map.pins.push(place);
    map
}

#[test]
fn ten_thousand_pins_share_previews_and_originals_but_videos_are_opt_in() {
    let (root, registry, server) = served("preload-shared");
    let paths = Paths::new(root.clone());
    let registry = Arc::new(registry);
    let mut map = map();
    for id in 0..10_000 {
        let mut place = pin(&id.to_string());
        place.image = Some(Picture { preview: SMALL.into(), full: FULL.into() });
        place.video = Some(FULL.into());
        map.pins.push(place);
    }
    let inspect = || block_on(Plan::inspect(&map, paths.clone(), None));
    let plan = inspect();
    assert_eq!((plan.pictures(), plan.videos(), asked(&server)), (2, 1, 0));
    assert_eq!(plan.budget(), MAX_BYTES);
    let mut steps = Vec::new();
    let result = block_on(plan.run(false, registry.clone(), |p| steps.push((p.done, p.total))));
    assert_eq!(steps, [(1, 2), (2, 2)]);
    assert_eq!(result.bytes, (SMALL.len() + FULL.len()) as u64);
    assert!(!result.full && result.failed == 0 && !paths.videos().exists());
    assert_eq!(picture(&paths.pictures(), FULL, &registry).unwrap().unwrap(), FULL.as_bytes());
    assert!(matches!(panel_picture(&paths.pictures(), SMALL, &registry, 1024), Fetched::Ready(b) if b == SMALL.as_bytes()));
    let plan = inspect();
    assert_eq!((plan.cached, plan.total(false), plan.total(true), asked(&server)), (2, 0, 1, 2));
    let result = block_on(plan.run(true, registry.clone(), |_| {}));
    assert_eq!((result.total, result.bytes), (1, FULL.len() as u64));
    assert!(path(&paths.videos(), FULL, &registry).is_ok());
    let plan = inspect();
    assert_eq!((plan.cached, plan.total(true), asked(&server)), (3, 0, 3));
    assert!(!paths.tiles().exists() && !paths.map_media().exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_restart_only_fetches_missing_files_and_rechecks_before_each_request() {
    let (root, registry, server) = served("preload-restart");
    let paths = Paths::new(root.clone());
    let registry = Arc::new(registry);
    let map = photos(SMALL, FULL);
    let tile = paths.tiles().join("terrain");
    disk::replace(&tile, b"kept").unwrap();
    let inspect = |limit| block_on(Plan::inspect(&map, paths.clone(), Some(limit)));
    let plan = inspect(4 + SMALL.len() as u64);
    let result = block_on(plan.run(false, registry.clone(), |_| {}));
    assert!(result.full);
    assert_eq!((result.done, result.total, asked(&server)), (1, 2, 1));
    assert_eq!(inspect(1).budget(), 0);
    let plan = inspect(1024);
    assert_eq!((plan.total(true), plan.cached), (1, 1));
    let result = block_on(plan.run(false, registry.clone(), |_| {}));
    assert_eq!((result.bytes, asked(&server)), (FULL.len() as u64, 2));
    assert_eq!(fs::read(tile).unwrap(), b"kept");
    let new = "server://cdn/another";
    let plan = block_on(Plan::inspect(&photos(new, new), paths.clone(), None));
    assert_eq!(plan.pictures(), 1);
    picture(&paths.pictures(), new, &registry).unwrap();
    let result = block_on(plan.run(false, registry, |_| {}));
    assert_eq!((result.done, result.failed, result.bytes, asked(&server)), (1, 0, 0, 3));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_exhausted_budget_only_stops_at_a_file_still_missing() {
    let (root, registry, server) = served("preload-last-byte");
    let paths = Paths::new(root.clone());
    let registry = Arc::new(registry);
    let plan = block_on(Plan::inspect(&photos(SMALL, FULL), paths.clone(), Some(SMALL.len() as u64)));
    let result = block_on(plan.run(false, registry.clone(), |step| {
        if step.done == 1 {
            picture(&paths.pictures(), FULL, &registry).unwrap();
        }
    }));
    assert_eq!((result.done, result.total, result.full, asked(&server)), (2, 2, false, 2));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn simultaneous_batch_card_and_panel_reads_fetch_a_single_copy() {
    let (root, registry, server) = served("preload-shared-request");
    let paths = Paths::new(root.clone());
    let registry = Arc::new(registry);
    let plan = block_on(Plan::inspect(&photos(SMALL, SMALL), paths.clone(), None));
    let start = std::sync::Barrier::new(3);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            start.wait();
            assert_eq!(picture(&paths.pictures(), SMALL, &registry).unwrap().unwrap(), SMALL.as_bytes());
        });
        scope.spawn(|| {
            start.wait();
            assert!(matches!(panel_picture(&paths.pictures(), SMALL, &registry, 1024), Fetched::Ready(b) if b == SMALL.as_bytes()));
        });
        start.wait();
        let result = block_on(plan.run(false, registry.clone(), |_| {}));
        assert_eq!((result.done, result.failed), (1, 0));
    });
    assert_eq!(asked(&server), 1);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_background_refresh_only_invalidates_changed_media() {
    let first = photos(SMALL, FULL);
    let mut next = photos(SMALL, FULL);
    next.pins[0].name = "changed".into();
    assert!(same_media(&first, &next));
    next.pins[0].video = Some(FULL.into());
    assert!(!same_media(&first, &next));
    assert!(!same_media(&first, &photos(SMALL, SMALL)));
}

#[test]
fn foreground_downloads_share_the_space_that_was_free_at_inspection() {
    let (root, registry, _) = served("preload-space");
    let paths = Paths::new(root.clone());
    let plan = block_on(Plan::inspect(&photos(SMALL, SMALL), paths.clone(), Some(SMALL.len() as u64)));
    let tile = "server://cdn/tile";
    assert!(matches!(crate::media::tile(&paths.tiles(), tile, &registry), Fetched::Ready(_)));
    let result = block_on(plan.run(false, Arc::new(registry), |_| {}));
    assert!(result.full && result.bytes == 0);
    assert!(!file(&paths.pictures(), SMALL).exists());
    assert_eq!(cached(&paths.tiles(), tile).unwrap(), tile.as_bytes());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_oversize_file_is_not_published_and_only_a_real_absence_is_remembered() {
    let (root, registry, server) = served("preload-errors");
    let paths = Paths::new(root.clone());
    let registry = Arc::new(registry);
    let plan = block_on(Plan::inspect(&photos(SMALL, FULL), paths.clone(), Some(1)));
    let mut last = None;
    let result = block_on(plan.run(false, registry.clone(), |step| last = Some(step)));
    assert!(last.is_some_and(|p| p.finished() && p.full));
    assert!(result.full && result.done == 0 && result.bytes == 0 && asked(&server) == 1);
    assert!(!file(&paths.pictures(), SMALL).exists());
    let (gone, refused) = ("server://cdn/gone", "server://cdn/refused");
    let map = photos(gone, refused);
    let inspect = || block_on(Plan::inspect(&map, paths.clone(), None));
    let result = block_on(inspect().run(false, registry, |_| {}));
    assert_eq!((result.done, result.failed, result.bytes), (2, 2, 0));
    assert!(known_missing(&paths.pictures(), gone));
    let plan = inspect();
    assert_eq!((plan.cached, plan.unavailable, plan.pictures()), (0, 1, 1));
    assert_eq!(plan.pictures, [refused]);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn cancelling_in_flight_keeps_finished_files_and_never_starts_the_next_one() {
    struct Paused {
        requested: mpsc::Sender<String>,
        resume: Mutex<mpsc::Receiver<()>>,
    }
    impl Source for Paused {
        fn id(&self) -> SourceId {
            SourceId::new("server").unwrap()
        }
    }
    impl Downloads for Paused {
        fn download(&self, url: &str) -> Result<Vec<u8>, Failure> {
            self.requested.send(url.to_owned()).unwrap();
            if url == FULL {
                self.resume.lock().unwrap().recv().unwrap();
            }
            Ok(url.as_bytes().to_vec())
        }
    }
    let (root, _, _) = served("preload-cancel");
    let paths = Paths::new(root.clone());
    let mut map = photos(SMALL, FULL);
    map.pins[0].video = Some("server://cdn/clip".into());
    let (requested, requests) = mpsc::channel();
    let (release, resume) = mpsc::channel();
    let registry = Registry::default();
    let paused = Paused { requested, resume: Mutex::new(resume) };
    registry.add(Capabilities { downloads: Some(Arc::new(paused)), ..Capabilities::default() });
    let plan = block_on(Plan::inspect(&map, paths.clone(), None));
    let mut work = Box::pin(plan.run(true, Arc::new(registry), |_| {}));
    let wait = std::time::Duration::from_secs(5);
    block_on(async {
        let started = unblock(move || {
            assert_eq!(requests.recv_timeout(wait).unwrap(), SMALL);
            assert_eq!(requests.recv_timeout(wait).unwrap(), FULL);
            requests
        });
        futures::select! {
            requests = started.fuse() => {
                drop(work);
                release.send(()).unwrap();
                assert_eq!(requests.recv_timeout(wait), Err(mpsc::RecvTimeoutError::Disconnected));
            },
            _ = work.as_mut().fuse() => panic!("the second request should still be running"),
        }
    });
    assert_eq!(cached(&paths.pictures(), SMALL).unwrap(), SMALL.as_bytes());
    assert!(!file(&paths.pictures(), FULL).exists());
    let rest = block_on(Plan::inspect(&map, paths, None));
    assert_eq!((rest.cached, rest.pictures(), rest.videos()), (1, 1, 1));
    fs::remove_dir_all(root).unwrap();
}
