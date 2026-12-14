//! A run of a game's trainer: the trainer prepared, the game's process found or started, the trainer inside it; and
//! what a run leaves in the game's profile.

use std::time::Duration;

use blocking::unblock;
use futures::{StreamExt, channel::mpsc, stream::BoxStream};
use model::{Failure, FailureKind, Install, Launch, Live, Match, Plan, Process, Rival, Rule, Target};

use crate::profile::{GameProfile, TrainerProfile, Values};

type Result<T> = std::result::Result<T, Failure>;

// Allow extra time when the user has to launch the game manually.
const LAUNCHED_WITHIN: Duration = Duration::from_secs(45);
const STARTED_BY_USER_WITHIN: Duration = Duration::from_secs(180);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    Preparing,
    /// Another app the trainer must not run beside is open; the run waits for it to close.
    WaitingForApp,
    Launching,
    WaitingForGame,
    Attaching,
}

/// The game's process and the live trainer: `install` as `matched` reads it (none: no record names it). Dropping the
/// future abandons the run; a trainer that is already in the game ends with its session.
pub async fn start(install: Install, matched: Option<Match>, plan: Plan, mut stage: impl FnMut(Stage)) -> Result<(Process, Live)> {
    let (build, app) = matched.map_or((None, None), |matched| (matched.build, matched.app));
    stage(Stage::Preparing);
    let prepared = plan.runner.prepare().await?;

    if let Some(rival) = &plan.rival {
        loop {
            let rival = rival.clone();
            let open = unblock(move || agent::all(&rival)).await?;
            if open.is_empty() {
                break;
            }
            stage(Stage::WaitingForApp);
            unblock(move || agent::exit(&open)).await?.await;
        }
    }

    let required = plan.launch == Launch::Required;
    let rule = rule(&plan.target, &install);
    let mut running_now = rule.clone();
    // A game the run must start counts at any age: one started a moment ago runs all the same.
    if required {
        running_now.target.minimum_age = Duration::ZERO;
    }
    // Still starting up, it is waited for, never started a second time.
    stage(Stage::WaitingForGame);
    let running = agent::settled(&running_now).await?;
    // Held until the run ends, whatever the outcome.
    let mut _ready = None;
    let process = match running {
        Some(_) if required => return Err(Failure::new(FailureKind::Restart)),
        Some(process) => process,
        None if plan.launch == Launch::User => return Err(Failure::new(FailureKind::ExternalLaunch)),
        None => {
            let ready = prepared.before_start(&install.origin, &rule.location).await?;
            stage(Stage::Launching);
            let (origin, location, arguments) = (install.origin, rule.location.clone(), plan.launch_arguments);
            // The launch call holds the stand-in until it returns, even when the run is dropped meanwhile.
            let launched =
                unblock(move || launchers::start(&origin, &location, app.as_deref(), arguments.as_deref()).map(|on| (ready, on)));
            let started;
            (_ready, started) = launched.await?;
            stage(Stage::WaitingForGame);
            let within = if started { plan.launch_within.unwrap_or(LAUNCHED_WITHIN) } else { STARTED_BY_USER_WITHIN };
            // Its timeout says who was to start the game.
            let kind = if started { FailureKind::NotStarted } else { FailureKind::NotRunning };
            let late = || Failure { detail: format!("the game did not start in {} s", within.as_secs()), ..Failure::new(kind) };
            agent::wait(&rule, within).await?.ok_or_else(late)?
        }
    };

    // Hotkeys and the overlay cannot reach an elevated game from a plain process.
    let found = process.clone();
    if unblock(move || agent::needs_elevation(&found)).await {
        return Err(Failure::new(FailureKind::Elevation));
    }
    stage(Stage::Attaching);
    Ok((process.clone(), prepared.attach(process, build).await?))
}

/// The game alone through its launcher, as the user would start it (blocking): for a trainer that attaches only then.
pub fn start_game(install: &Install, matched: Option<&Match>) -> Result<()> {
    let app = matched.and_then(|matched| matched.app.as_deref());
    let started = launchers::start(&install.origin, &install.location, app, None)?;
    let none = || Failure { detail: "no launcher here starts the game".into(), ..Failure::new(FailureKind::LaunchFailed) };
    started.then_some(()).ok_or_else(none)
}

/// The process `target` names in `install`.
pub fn rule(target: &Target, install: &Install) -> Rule {
    Rule { target: target.clone(), location: install.location.clone(), alternates: install.alternates.clone() }
}

/// Whether `rule`'s process runs now, then each change, at any age; dropping the stream stops the watch. For a
/// trainer that attaches only to a game the user started: Attach waits for it.
pub fn seen(rule: Rule) -> Result<BoxStream<'static, Option<Process>>> {
    let (sender, receiver) = mpsc::unbounded();
    let watch = agent::watch(rule, move |process| sender.unbounded_send(process).is_ok())?;
    Ok(receiver
        .map(move |process| {
            // The stream holds the watch: it ends with it.
            let _held = &watch;
            process
        })
        .boxed())
}

/// Ends the processes of `rival` (blocking), as the user asked while a run waits for them to close.
pub fn close(rival: &Rival) -> Result<()> {
    Ok(agent::end(&agent::all(rival)?)?)
}

/// Counts a run that went live at `now` (Unix seconds); the mods it starts with, when the game keeps them.
pub fn opened(game: &mut GameProfile, trainer: &mut TrainerProfile, now: u64) -> Option<Values> {
    game.sessions += 1;
    game.played_at = now;
    trainer.save_mods.then(|| trainer.values.clone())
}

/// Keeps a run's time, and the mods it `left` on when the game keeps them.
pub fn closed(game: &mut GameProfile, trainer: &mut TrainerProfile, secs: u64, left: Option<Values>) {
    game.played += secs;
    game.last = secs;
    if let Some(left) = left.filter(|_| trainer.save_mods) {
        trainer.values = left;
    }
}

#[cfg(test)]
mod tests {
    use std::{
        path::{Path, PathBuf},
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
    };

    use futures::{FutureExt, executor::block_on, future::BoxFuture};
    use model::{Attach, Origin, Pick, Runner, Target, Text};

    use super::*;

    /// Counts what the run asked of it; attaching always fails.
    #[derive(Default)]
    struct Probe {
        readied: AtomicUsize,
        attached: AtomicUsize,
    }

    struct Prepared(Arc<Probe>);
    struct Prepare(Arc<Probe>);

    impl Runner for Prepare {
        fn prepare(&self) -> BoxFuture<'_, Result<Box<dyn Attach>>> {
            let prepared: Box<dyn Attach> = Box::new(Prepared(self.0.clone()));
            async move { Ok(prepared) }.boxed()
        }
    }

    impl Attach for Prepared {
        fn before_start(&self, _: &Origin, _: &Path) -> BoxFuture<'static, Result<Option<Box<dyn Send>>>> {
            self.0.readied.fetch_add(1, Ordering::SeqCst);
            async { Ok(None) }.boxed()
        }

        fn attach(self: Box<Self>, _: Process, _: Option<u32>) -> BoxFuture<'static, Result<Live>> {
            self.0.attached.fetch_add(1, Ordering::SeqCst);
            async { Err(Failure::new(FailureKind::Refused)) }.boxed()
        }
    }

    /// A run of this test process as the game, younger than `minimum_age` counts as starting up.
    fn of_me(probe: &Arc<Probe>, origin: Origin, launch: Launch, minimum_age: Duration) -> (Install, Plan) {
        let me = std::env::current_exe().unwrap();
        let image = Some(me.file_name().unwrap().to_string_lossy().into_owned());
        let target = Target { image, minimum_age, pick: Pick::Biggest, arguments: None };
        let location = PathBuf::from(me.parent().unwrap());
        let install = Install::new(origin, location);
        let runner = Arc::new(Prepare(probe.clone()));
        (install, Plan { target, launch, launch_arguments: None, launch_within: None, rival: None, runner })
    }

    fn start_of(run: (Install, Plan)) -> Failure {
        block_on(start(run.0, None, run.1, |_| {})).err().unwrap()
    }

    #[test]
    fn a_running_game_is_refused_untouched_when_the_run_must_start_it() {
        let probe = Arc::new(Probe::default());
        let me = std::env::current_exe().unwrap();
        let run = |launch, minimum_age| of_me(&probe, Origin::Picked(me.clone()), launch, minimum_age);

        // Younger than the rule's age, and still refused.
        let refused = start_of(run(Launch::Required, Duration::from_secs(3600)));
        assert_eq!(refused.kind, FailureKind::Restart);
        assert_eq!((probe.readied.load(Ordering::SeqCst), probe.attached.load(Ordering::SeqCst)), (0, 0));

        let attached = start_of(run(Launch::Start, Duration::ZERO));
        assert_eq!(attached.kind, FailureKind::Refused, "a run that may attach does");
        assert_eq!((probe.readied.load(Ordering::SeqCst), probe.attached.load(Ordering::SeqCst)), (0, 1));
    }

    #[test]
    fn a_game_still_starting_up_is_waited_for_not_started_again() {
        let probe = Arc::new(Probe::default());
        // Age beyond what this test process has already accumulated so settled() must wait for it.
        let me = agent::of(std::process::id()).unwrap();
        let now_unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
        let now_ticks = (now_unix.as_nanos() / 100) as u64 + 116_444_736_000_000_000;
        let age = Duration::from_nanos(now_ticks.saturating_sub(me.created).saturating_mul(100));
        let origin = Origin::Launcher(model::StoreId::parse("itch:0").unwrap());
        let started = std::time::Instant::now();
        let attached = start_of(of_me(&probe, origin, Launch::Start, age + Duration::from_millis(700)));
        assert!(started.elapsed() >= Duration::from_millis(600), "settled must wait for minimum_age");
        assert_eq!(attached.kind, FailureKind::Refused);
        assert_eq!((probe.readied.load(Ordering::SeqCst), probe.attached.load(Ordering::SeqCst)), (0, 1));
    }

    #[test]
    fn a_game_the_user_starts_is_not_waited_for_when_it_is_not_running() {
        let probe = Arc::new(Probe::default());
        let origin = Origin::Launcher(model::StoreId::parse("itch:0").unwrap());
        let (install, mut plan) = of_me(&probe, origin, Launch::User, Duration::ZERO);
        plan.target.image = Some("not-running-anywhere.exe".into());
        assert_eq!(start_of((install, plan)).kind, FailureKind::ExternalLaunch);
        assert_eq!((probe.readied.load(Ordering::SeqCst), probe.attached.load(Ordering::SeqCst)), (0, 0));
    }

    #[test]
    fn a_rival_that_is_not_running_changes_nothing() {
        let probe = Arc::new(Probe::default());
        let me = std::env::current_exe().unwrap();
        let stages = |rival: Option<Rival>| {
            let (install, mut plan) = of_me(&probe, Origin::Picked(me.clone()), Launch::Start, Duration::ZERO);
            plan.rival = rival;
            let mut seen = Vec::new();
            let failed = block_on(start(install, None, plan, |stage| seen.push(stage))).err().unwrap();
            assert_eq!(failed.kind, FailureKind::Refused, "the run went on to attach");
            seen
        };
        let absent = Rival { name: Text::Plain("Nothing".into()), images: vec![r"C:\no-such-impulse-rival\app-*\rival.exe".into()] };
        let expected = [Stage::Preparing, Stage::WaitingForGame, Stage::Attaching];
        assert_eq!(stages(None), expected);
        assert_eq!(stages(Some(absent.clone())), expected);
        assert!(close(&absent).is_ok(), "nothing to end");
    }

    #[test]
    fn a_run_keeps_its_mods_only_when_the_game_saves_them() {
        let left = || Some(Values::from([("god".to_owned(), 1.)]));
        let (mut game, mut trainer) = (GameProfile::default(), TrainerProfile::default());
        assert_eq!(opened(&mut game, &mut trainer, 7), None);
        closed(&mut game, &mut trainer, 30, left());
        assert!(trainer.values.is_empty());
        trainer.save_mods = true;
        closed(&mut game, &mut trainer, 12, left());
        assert_eq!((game.sessions, game.played, game.last, game.played_at), (1, 42, 12, 7));
        assert_eq!(opened(&mut game, &mut trainer, 9), left());
        assert_eq!(game.played_at, 9);
    }
}
