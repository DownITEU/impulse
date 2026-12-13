//! When a round runs and what it leaves: the schedule, the pause after a failure, the round through `client::sync::cycle`.

use std::time::{Duration, Instant};

use blocking::unblock;
use client::{
    map::state,
    storage::Stored,
    sync::{self, Cursor, Held, Report, Step},
};
use gpui_kit::{App, Context, Task};
use model::{Failure, FailureKind, Ref};

use super::{FilesCame, Health, Syncer};

/// After the app starts, and after a change of the maps: long enough to gather a burst of them into one round.
pub(super) const START: Duration = Duration::from_secs(20);
pub(super) const EDITED: Duration = Duration::from_secs(20);
/// Between rounds that found nothing wrong.
const EVERY: Duration = Duration::from_secs(5 * 60);
/// A round asked for while one ran follows it this soon.
const AGAIN: Duration = Duration::from_secs(2);
/// The pause after a failed round: offline (longer each time), no room, a map not merged, anything else.
const OFFLINE: [Duration; 3] = [Duration::from_secs(60), Duration::from_secs(2 * 60), Duration::from_secs(5 * 60)];
const FULL: Duration = Duration::from_secs(30 * 60);
const UNMERGED: Duration = Duration::from_secs(2 * 60);
const FAILED: Duration = Duration::from_secs(5 * 60);

/// One sign-in's rounds: how they went and what waits. A connect or a disconnect starts them over.
#[derive(Default)]
pub(super) struct Rounds {
    pub(super) health: Health,
    pub(super) running: bool,
    /// Where the round that runs is, once it has listed the store.
    pub(super) progress: Option<Step>,
    /// When a round last ended well, and what the store held then.
    pub(super) last: Option<(Instant, Held)>,
    /// That round found no room for a file: the files wait, the maps go on.
    pub(super) no_room: bool,
    /// What the account may hold, once the store told (none inside: no limit).
    pub(super) quota: Option<Option<u64>>,
    /// A timer fired while a round ran: the round that ends is followed by another soon.
    again: bool,
    /// The user asked for a round while one ran: it follows at once.
    asked: bool,
    /// The cursor, out of here while a round has it.
    cursor: Option<Stored<Cursor>>,
    /// When the next round is due, and the earliest one may be after a failure.
    due: Option<Instant>,
    blocked: Option<Instant>,
    failures: u32,
    _round: Option<Task<()>>,
    _quota: Option<Task<()>>,
    _timer: Option<Task<()>>,
}

impl Syncer {
    /// SYNC NOW, whatever the choice and the pause after a failure; asked while a round runs, one follows it.
    pub fn sync_now(&mut self, cx: &mut Context<Self>) {
        if self.rounds.running {
            self.rounds.asked = true;
        } else {
            self.run(cx);
        }
    }

    /// Rounds by themselves on arm the next, off end the wait for it; pictures and clips turned on go now.
    pub(super) fn choices_changed(&mut self, cx: &mut Context<Self>) {
        if self.auto(cx) {
            self.arm(EVERY, cx);
        } else {
            (self.rounds.due, self.rounds._timer) = (None, None);
        }
        let (media, was) = (self.media(cx), self.media_seen);
        self.media_seen = media;
        if media && !was && self.connected() {
            self.sync_now(cx);
        }
    }

    /// Rounds run by themselves: connected, the sign-in good, none being made, the choice on.
    fn eligible(&self, cx: &App) -> bool {
        self.connected() && self.consent.is_none() && self.auto(cx)
    }

    /// A round is due `after` from now, unless an earlier one already is; never before the pause a failure asked for.
    pub(super) fn arm(&mut self, after: Duration, cx: &mut Context<Self>) {
        if !self.eligible(cx) {
            return;
        }
        let rounds = &mut self.rounds;
        let mut at = Instant::now() + after;
        if let Some(blocked) = rounds.blocked {
            at = at.max(blocked);
        }
        // An earlier deadline stands, unless a pause that came since lies past it.
        if rounds.due.is_some_and(|due| due <= at && rounds.blocked.is_none_or(|blocked| due >= blocked)) {
            return;
        }
        rounds.due = Some(at);
        rounds._timer = Some(cx.spawn(async move |sync, cx| {
            cx.background_executor().timer(at.saturating_duration_since(Instant::now())).await;
            sync.update(cx, |sync, cx| sync.tick(cx)).ok();
        }));
    }

    /// The timer's time came: a round runs unless one does (it is followed by another), or the pause is not over.
    fn tick(&mut self, cx: &mut Context<Self>) {
        self.rounds.due = None;
        if !self.eligible(cx) {
            return;
        }
        // A timer may fire a little early: the round waits for the pause's end, not for the next edit.
        if self.rounds.blocked.is_some_and(|blocked| Instant::now() < blocked) {
            return self.arm(Duration::ZERO, cx);
        }
        if self.rounds.running {
            self.rounds.again = true;
        } else {
            self.run(cx);
        }
    }

    pub(super) fn run(&mut self, cx: &mut Context<Self>) {
        let Some(email) = self.email.clone() else { return };
        if self.rounds.running {
            return;
        }
        let rounds = &mut self.rounds;
        (rounds.running, rounds.progress, rounds.due, rounds._timer) = (true, None, None, None);
        let mut cursor = rounds.cursor.take().unwrap_or_else(|| Cursor::open(&self.paths, &email));
        let media = self.media(cx).then(|| self.paths.map_media());
        // Taken as the round starts: switched off meanwhile, the round still carries them.
        let hotkeys = self.keys(cx).then(|| self.hotkeys.downgrade());
        let (store, maps, paths, era) = (self.store.clone(), self.maps.downgrade(), self.paths.clone(), self.era);
        self.rounds._round = Some(cx.spawn(async move |sync, cx| {
            let (mut ui, shown) = (cx.clone(), sync.clone());
            let step = |step| {
                shown
                    .update(&mut ui, |sync, cx| {
                        sync.rounds.progress = Some(step);
                        cx.notify();
                    })
                    .ok();
            };
            let mut keys_cx = cx.clone();
            let keys = hotkeys.map(|hotkeys| {
                async move |documents: Vec<Vec<u8>>| hotkeys.update(&mut keys_cx, |hotkeys, cx| hotkeys.merge(&documents, cx))?
            });
            let outcome = match unblock(move || state::known(&paths)).await {
                Ok(known) => {
                    let local: Vec<Ref> = known.into_iter().map(|known| known.id).collect();
                    sync::cycle(&*store, &mut cursor, &local, media, keys, step, async |id, documents| {
                        maps.update(cx, |maps, cx| maps.merge(id, documents, cx))?.await
                    })
                    .await
                }
                // A map left out would leave this PC's bundle too.
                Err(e) => {
                    log::warn!("the maps' folders not read: {e}");
                    Err(Failure::new(FailureKind::Internal))
                }
            };
            sync.update(cx, |sync, cx| sync.finished(era, cursor, outcome, cx)).ok();
        }));
        cx.notify();
    }

    fn finished(&mut self, era: u64, mut cursor: Stored<Cursor>, outcome: Result<Report, Failure>, cx: &mut Context<Self>) {
        // Another sign-in came since: this round's word is about a store that is no longer the one.
        if era != self.era {
            return;
        }
        // A tiny file, saved here so that no sign-in can come between the check and the write.
        cursor.flush();
        let rounds = &mut self.rounds;
        (rounds.cursor, rounds.running, rounds.progress) = (Some(cursor), false, None);
        let again = std::mem::take(&mut rounds.again);
        // A round cut short may have brought files before it ended.
        if !matches!(&outcome, Ok(report) if report.fetched == 0) {
            cx.emit(FilesCame);
        }
        if let Ok(report) = &outcome {
            log::debug!("sync round: {report:?}");
        }
        match outcome {
            // A map that failed to merge or save is not synced, whatever the rest did: it is tried again soon.
            Ok(report) if report.failed > 0 => self.paused(Health::Failed, UNMERGED, cx),
            Ok(report) => {
                let rounds = &mut self.rounds;
                (rounds.health, rounds.failures, rounds.blocked) = (Health::Fine, 0, None);
                (rounds.last, rounds.no_room) = (Some((Instant::now(), report.stored)), report.full);
                self.ask_quota(cx);
                self.arm(if again { AGAIN } else { EVERY }, cx);
            }
            Err(failure) => {
                log::warn!("a sync round failed: {failure}");
                match failure.kind {
                    FailureKind::Offline => {
                        let pause = OFFLINE[(self.rounds.failures as usize).min(OFFLINE.len() - 1)];
                        self.paused(Health::Offline, pause, cx);
                    }
                    // Nothing runs until the user signs in again.
                    FailureKind::SignedOut => (self.rounds.health, self.rounds.due, self.rounds._timer) = (Health::SignedOut, None, None),
                    FailureKind::Full => self.paused(Health::Full, FULL, cx),
                    _ => self.paused(Health::Failed, FAILED, cx),
                }
            }
        }
        // Asked for while this one ran: it follows now, whatever the choice of rounds by themselves.
        if std::mem::take(&mut self.rounds.asked) && self.rounds.health != Health::SignedOut {
            self.run(cx);
        }
        cx.notify();
    }

    /// A word of the tab's only, asked apart from the round so a slow answer holds nothing back. Unanswered, it is
    /// asked again after the next good round.
    fn ask_quota(&mut self, cx: &mut Context<Self>) {
        if self.rounds.quota.is_some() {
            return;
        }
        let store = self.store.clone();
        self.rounds._quota = Some(cx.spawn(async move |sync, cx| {
            let Ok(quota) = store.quota().await else { return };
            sync.update(cx, |sync, cx| {
                sync.rounds.quota = Some(quota);
                cx.notify();
            })
            .ok();
        }));
    }

    /// The round did not end well: the next waits at least `pause`, whatever else asks for one sooner.
    fn paused(&mut self, health: Health, pause: Duration, cx: &mut Context<Self>) {
        let rounds = &mut self.rounds;
        rounds.failures += 1;
        (rounds.health, rounds.blocked) = (health, Some(Instant::now() + pause));
        self.arm(pause, cx);
    }
}
