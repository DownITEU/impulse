use std::{
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use client::{
    media::preload::{Catalog, Include, Parallelism, Plan, Progress, same_media},
    storage::Paths,
};
use gpui_kit::{App, Context, EventEmitter, SharedString, Task, Window};
use model::Map;
use rustc_hash::FxHashSet;
use tweak_ui::widgets::MultiSelection;

use super::{Menu, Stage};
use crate::{
    map::named_regions,
    ui::{art::Router, key, text::t},
};

pub(in crate::map::stage) struct Download {
    parallel: Arc<Parallelism>,
    phase: Phase,
    _work: Task<()>,
}

enum Phase {
    Draft(Box<Draft>),
    Transfer(Progress),
}

struct Draft {
    map: Rc<Map>,
    limit: Option<u64>,
    include: Include,
    parts: Vec<Vec<String>>,
    picker: Rc<MultiSelection>,
    ready: Option<(Arc<Catalog>, Plan)>,
}

pub(super) fn percent(step: Progress) -> usize {
    step.done * 100 / step.total
}

/// How much of the transfer is done, for a bar.
pub(super) fn fraction(step: Progress) -> f32 {
    step.done as f32 / step.total as f32
}

impl Draft {
    fn new(map: Rc<Map>, limit: Option<u64>, ids: &[String], include: Include, cx: &App) -> Option<Self> {
        let groups = named_regions(&map);
        let labels = groups.iter().map(|(region, _)| SharedString::from(region.name.clone())).collect();
        let parts: Vec<_> = groups.into_iter().map(|(_, parts)| parts).collect();
        let selected = selected_groups(&parts, ids)?;
        let picker = Rc::new(MultiSelection::new(labels, selected, t(cx, key::MAP_DOWNLOAD_WHOLE)));
        Some(Self { map, limit, include, parts, picker, ready: None })
    }

    fn pieces(&self) -> Vec<String> {
        self.picker.indices().flat_map(|at| self.parts[at].iter().cloned()).collect()
    }

    fn inspect(&self, paths: Paths, cx: &mut Context<Stage>) -> Task<()> {
        let (map, limit) = (self.map.clone(), self.limit);
        self.calculate(async move { Catalog::inspect(&map, paths, limit).await }, cx)
    }

    // Keep at most one polygon pass in flight. Intermediate picks need no pass of their own.
    fn calculate(&self, catalog: impl Future<Output = Arc<Catalog>> + 'static, cx: &mut Context<Stage>) -> Task<()> {
        let initial = self.picker.clone();
        cx.spawn(async move |stage, cx| {
            let catalog = catalog.await;
            loop {
                let Ok(Some((picker, ids))) = stage.update(cx, |stage, _| {
                    let draft = stage.draft()?;
                    draft.picker.same_options(&initial).then(|| (draft.picker.clone(), draft.pieces()))
                }) else {
                    return;
                };
                let plan = catalog.plan(ids).await;
                let Ok(true) = stage.update(cx, |stage, cx| {
                    let Some(draft) = stage.draft() else { return false };
                    if !Rc::ptr_eq(&draft.picker, &picker) {
                        return true;
                    }
                    draft.ready = Some((catalog.clone(), plan));
                    cx.emit(Changed);
                    false
                }) else {
                    return;
                };
            }
        })
    }
}

fn selected_groups(parts: &[Vec<String>], ids: &[String]) -> Option<Vec<usize>> {
    if ids.is_empty() {
        return Some(Vec::new());
    }
    let ids: FxHashSet<_> = ids.iter().collect();
    let selected: Vec<_> =
        parts.iter().enumerate().filter_map(|(i, pieces)| pieces.iter().any(|id| ids.contains(id)).then_some(i)).collect();
    // Losing every selected region on refresh must not widen the download to the whole map.
    (!selected.is_empty()).then_some(selected)
}

pub(in crate::map::stage) struct Changed;
impl EventEmitter<Changed> for Stage {}

impl Download {
    pub(in crate::map::stage) fn running(&self) -> bool {
        matches!(self.phase, Phase::Transfer(step) if !step.finished())
    }
}

impl Stage {
    pub(in crate::map) fn pin_media(&mut self, region: Option<&str>, limit: Option<u64>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.download.as_ref().is_some_and(Download::running) {
            let Some((map, paths)) = self.board.read(cx).pin_media() else { return };
            let ids = region.map(str::to_owned);
            let Some(draft) = Draft::new(map, limit, ids.as_slice(), Include::default(), cx) else { return };
            let work = draft.inspect(paths, cx);
            self.download = Some(Download { parallel: Arc::default(), phase: Phase::Draft(Box::new(draft)), _work: work });
        }
        self.set_menu(Menu::Media, window, cx);
    }

    pub(in crate::map::stage) fn clear_download(&mut self, cx: &mut Context<Self>) {
        if self.download.take().is_none() {
            return;
        }
        if self.menu == Menu::Media {
            self.menu = Menu::Closed;
        }
        cx.emit(Changed);
    }

    pub(in crate::map::stage) fn refresh_download(&mut self, first: bool, cx: &mut Context<Self>) {
        let Some(job) = &mut self.download else { return };
        // A download is of the map it began on.
        if first {
            return self.clear_download(cx);
        }
        let Some((map, paths)) = self.board.read(cx).pin_media() else { return self.clear_download(cx) };
        if let Phase::Draft(draft) = &mut job.phase {
            if same_media(&draft.map, &map) {
                draft.map = map;
            } else {
                let Some(next) = Draft::new(map, draft.limit, &draft.pieces(), draft.include, cx) else { return self.clear_download(cx) };
                job._work = next.inspect(paths, cx);
                **draft = next;
            }
        }
        if self.menu == Menu::Media {
            cx.emit(Changed);
        }
    }

    fn draft(&mut self) -> Option<&mut Draft> {
        let Phase::Draft(draft) = &mut self.download.as_mut()?.phase else { return None };
        Some(draft)
    }

    pub(in crate::map) fn media_evicted(&mut self, cx: &mut Context<Self>) {
        let Some(Download { phase: Phase::Draft(draft), _work, .. }) = &mut self.download else { return };
        let Some((_, paths)) = self.board.read(cx).pin_media() else { return };
        draft.ready = None;
        *_work = draft.inspect(paths, cx);
        cx.emit(Changed);
    }

    pub(super) fn pick_region(&mut self, picker: &MultiSelection, at: Option<usize>, cx: &mut Context<Self>) {
        let Some(job) = &mut self.download else { return };
        let Phase::Draft(draft) = &mut job.phase else { return };
        if !draft.picker.same_options(picker) {
            return;
        }
        let selection = Rc::make_mut(&mut draft.picker);
        match at {
            Some(at) => selection.toggle(at),
            None => selection.set_selected([]),
        }
        if let Some((catalog, _)) = draft.ready.take() {
            job._work = draft.calculate(std::future::ready(catalog), cx);
        }
        cx.emit(Changed);
    }

    pub(super) fn toggle_media(&mut self, field: fn(&mut Include) -> &mut bool, cx: &mut Context<Self>) {
        if let Some(draft) = self.draft() {
            let on = field(&mut draft.include);
            *on = !*on;
            cx.emit(Changed);
        }
    }

    pub(super) fn set_parallel(&self, value: u8, cx: &mut Context<Self>) {
        if let Some(job) = &self.download
            && value != job.parallel.get()
        {
            job.parallel.set(value);
            cx.emit(Changed);
        }
    }

    pub(super) fn start_download(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = &mut self.download else { return };
        let Phase::Draft(draft) = &mut job.phase else { return };
        let Some((_, plan)) = &draft.ready else { return };
        let include = draft.include;
        let start = plan.progress(include);
        if start.total == 0 || start.available == 0 {
            cx.emit(Changed);
            return;
        }
        let (_, plan) = draft.ready.take().unwrap();
        job.phase = Phase::Transfer(start);
        let registry = Router::registry(cx);
        let parallel = job.parallel.clone();
        job._work = cx.spawn(async move |stage, cx| {
            let mut painted = Instant::now();
            plan.run(include, registry, parallel, |step| {
                stage
                    .update(cx, |stage, cx| {
                        let Some(Download { phase: Phase::Transfer(old), .. }) = &mut stage.download else { return };
                        let detail = stage.menu == Menu::Media && painted.elapsed() >= Duration::from_millis(150);
                        let changed = step.finished() || detail || percent(*old) != percent(step);
                        *old = step;
                        if changed {
                            painted = Instant::now();
                            cx.emit(Changed);
                        }
                    })
                    .ok();
            })
            .await;
        });
        self.set_menu(Menu::Closed, window, cx);
    }
}

#[derive(Clone, Copy)]
pub(super) struct Counts {
    pub pictures: usize,
    pub videos: usize,
    pub step: Progress,
}

#[derive(Clone)]
pub(super) enum Details {
    Draft { picker: Option<Rc<MultiSelection>>, include: Include, counts: Option<Counts> },
    Transfer(Progress),
}

pub(super) enum Display {
    Hidden,
    Chip(Progress),
    Open(Details, u8),
}

impl Display {
    pub(super) fn picker(&self) -> Option<&MultiSelection> {
        match self {
            Self::Open(Details::Draft { picker, .. }, _) => picker.as_deref(),
            _ => None,
        }
    }
}

impl Stage {
    pub(super) fn display(&self) -> Display {
        let Some(job) = &self.download else { return Display::Hidden };
        let details = match (&job.phase, self.menu) {
            (Phase::Transfer(step), Menu::Closed) => return Display::Chip(*step),
            (Phase::Transfer(step), Menu::Media) => Details::Transfer(*step),
            (Phase::Draft(draft), Menu::Media) => Details::Draft {
                picker: (!draft.parts.is_empty()).then(|| draft.picker.clone()),
                include: draft.include,
                counts: draft.ready.as_ref().map(|(_, plan)| Counts {
                    pictures: plan.pictures(),
                    videos: plan.videos(),
                    step: plan.progress(draft.include),
                }),
            },
            _ => return Display::Hidden,
        };
        Display::Open(details, job.parallel.get())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_selects_its_whole_group_even_after_a_reorder() {
        let mut parts = vec![vec!["a".into(), "b".into()], vec!["c".into()]];
        assert_eq!(selected_groups(&parts, &["b".into()]), Some([0].into()));
        parts.reverse();
        assert_eq!(selected_groups(&parts, &["a".into(), "b".into()]), Some([1].into()));
        assert_eq!(selected_groups(&parts, &["missing".into()]), None);
        assert_eq!(selected_groups(&parts, &[]), Some(Vec::new()));
    }
}
