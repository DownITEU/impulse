use std::{
    fs,
    sync::{Arc, OnceLock},
};

use blocking::unblock;
use model::{Map, Point};
use rustc_hash::{FxHashMap, FxHashSet};

use super::{Budget, Group, Media, Paths, Plan, file};
use crate::map::geometry::crossings;

struct File {
    url: Arc<str>,
    bytes: Option<u64>,
}

#[derive(Default)]
struct Area {
    rings: Vec<Vec<Point>>,
    members: OnceLock<Vec<u64>>,
}

impl Area {
    fn include(&self, rows: &[(usize, Point)], selected: &mut [u64]) {
        let members = self.members.get_or_init(|| {
            let mut area = vec![0; selected.len()];
            let mut ring = vec![0; selected.len()];
            for outline in &self.rings {
                ring.fill(0);
                crossings(outline, rows, |i| ring[i / 64] ^= 1 << (i % 64));
                // Each outline is an outer ring, including where two of them overlap.
                union(&mut area, &ring);
            }
            area
        });
        union(selected, members);
    }
}

fn union(target: &mut [u64], source: &[u64]) {
    for (to, from) in target.iter_mut().zip(source) {
        *to |= *from;
    }
}

/// One cache snapshot and one live allowance for all choices in a download popup.
pub struct Catalog {
    paths: Paths,
    // Preview, original and clip indices for each media pin in map order.
    pins: Vec<[Option<usize>; 3]>,
    rows: Vec<(usize, Point)>,
    files: Vec<File>,
    regions: FxHashMap<String, Area>,
    budget: Arc<Budget>,
}

impl Catalog {
    /// The UI owns the map. Only unique URLs cross to the disk worker, in bounded batches.
    pub async fn inspect(map: &Map, paths: Paths, limit: Option<u64>) -> Arc<Self> {
        let mut pins = Vec::new();
        let mut rows = Vec::new();
        let mut files = Vec::new();
        let mut pictures = FxHashMap::default();
        let mut videos = FxHashMap::default();
        for batch in map.pins.chunks(512) {
            let mut pending = Vec::new();
            for pin in batch {
                if pin.image.is_none() && pin.video.is_none() {
                    continue;
                }
                let mut index = |kind, url: &str| {
                    let at = files.len() + pending.len();
                    pending.push((kind, Arc::<str>::from(url)));
                    at
                };
                let mut picture = |url| *pictures.entry(url).or_insert_with(|| index(Media::Pictures, url));
                let preview = pin.image.as_ref().map(|image| picture(image.preview.as_str()));
                let original = pin.image.as_ref().map(|image| picture(image.full.as_str()));
                let clip = pin.video.as_deref().map(|url| *videos.entry(url).or_insert_with(|| index(Media::Videos, url)));
                rows.push((pins.len(), pin.at));
                pins.push([preview, original, clip]);
            }
            if pending.is_empty() {
                continue;
            }
            let (art, clips) = (Media::Pictures.dir(&paths), Media::Videos.dir(&paths));
            files = unblock(move || {
                for (kind, url) in pending {
                    let dir = if kind == Media::Videos { &clips } else { &art };
                    let bytes = fs::metadata(file(dir, &url)).ok().map(|meta| meta.len());
                    files.push(File { url, bytes });
                }
                files
            })
            .await;
        }
        let mut regions = FxHashMap::<String, Area>::default();
        for region in &map.regions {
            regions.entry(region.id.clone()).or_default().rings.extend_from_slice(&region.outlines);
        }
        unblock(move || {
            rows.sort_unstable_by(|(_, a), (_, b)| a.y.total_cmp(&b.y));
            let budget = Arc::new(Budget::measure(&paths, limit));
            Arc::new(Self { paths, pins, rows, files, regions, budget })
        })
        .await
    }

    /// Empty means the whole map, including pins outside every named region.
    pub async fn plan(self: &Arc<Self>, regions: Vec<String>) -> Plan {
        let catalog = self.clone();
        unblock(move || catalog.select(regions)).await
    }

    fn select(&self, regions: Vec<String>) -> Plan {
        let mut selected = vec![if regions.is_empty() { u64::MAX } else { 0 }; self.pins.len().div_ceil(64)];
        for id in regions.into_iter().collect::<FxHashSet<_>>() {
            if let Some(area) = self.regions.get(&id) {
                area.include(&self.rows, &mut selected);
            }
        }
        // A shared picture belongs to the earliest phase in this selection, not on the whole map.
        let mut seen = vec![false; self.files.len()];
        let mut groups = [Media::Pictures, Media::Pictures, Media::Videos].map(|kind| Group {
            kind,
            urls: Vec::new(),
            sample: Default::default(),
            unavailable: 0,
        });
        let pins = self.pins.iter().enumerate().filter(|(i, _)| selected[i / 64] & (1 << (i % 64)) != 0);
        for (phase, group) in groups.iter_mut().enumerate() {
            for index in pins.clone().filter_map(|(_, pin)| pin[phase]) {
                if std::mem::replace(&mut seen[index], true) {
                    continue;
                }
                let file = &self.files[index];
                match file.bytes {
                    Some(0) => group.unavailable += 1,
                    Some(bytes) => group.sample.add(bytes),
                    None => group.urls.push(file.url.clone()),
                }
            }
        }
        Plan { groups, paths: self.paths.clone(), budget: self.budget.clone() }
    }
}
