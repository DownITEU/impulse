//! The engines the user runs (`engines.json`): each one `app` composes as a slot, built and registered while it is on.
//! Blocking: the caller runs a switch off the UI thread. One switch at a time, none while something holds them.

use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use model::{Engine, EngineId, Launch};
use serde::{Deserialize, Serialize};

use crate::{
    Capabilities, Registry,
    run::{self, Denied},
    storage::{Paths, Stored},
};

/// One engine as `app` composes it.
pub struct Slot {
    pub engine: Engine,
    /// Not here: never built nor listed (Cheat Engine under Wine).
    pub available: bool,
    /// Its capabilities (blocking); what outlives them ends in `retire`.
    pub make: Box<dyn Fn() -> Built + Send + Sync>,
}

pub struct Built {
    pub capabilities: Capabilities,
    /// Run once it is unregistered.
    pub retire: Option<Retire>,
}

pub type Retire = Box<dyn FnOnce() + Send>;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct File {
    /// One not listed is on.
    off: BTreeSet<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refused {
    /// A run holds every engine.
    Held,
    /// Another switch is under way.
    Switching,
    /// One engine stays on.
    Last,
}

pub struct Engines {
    registry: Arc<Registry>,
    slots: Vec<Slot>,
    /// Engines known to serve one game together, in no order.
    together: Vec<(EngineId, EngineId)>,
    state: Mutex<State>,
}

struct State {
    file: Stored<File>,
    /// The engines built and registered, each with what retires it.
    on: Vec<(EngineId, Option<Retire>)>,
    switching: bool,
    holds: usize,
}

impl State {
    fn is_on(&self, id: &EngineId) -> bool {
        self.on.iter().any(|(on, _)| on == id)
    }
}

/// While it lives no engine is switched.
pub struct Held(Arc<Engines>);

impl Drop for Held {
    fn drop(&mut self) {
        self.0.state().holds -= 1;
    }
}

impl Engines {
    /// Builds and registers the engines on (blocking). None of those here on: the first one here, this run only.
    /// Not `chosen` (a first start, before the user's `choose`): nothing is built. `together`: each pair of engines
    /// that may serve one game at once.
    pub fn start(paths: &Paths, registry: Arc<Registry>, slots: Vec<Slot>, together: Vec<(EngineId, EngineId)>, chosen: bool) -> Arc<Self> {
        let file = Stored::<File>::load(paths.engines());
        let here = || slots.iter().filter(|slot| slot.available);
        let mut wanted: Vec<&Slot> = here().filter(|slot| chosen && !file.off.contains(slot.engine.id.as_str())).collect();
        if chosen && wanted.is_empty() {
            wanted.extend(here().next());
        }
        let on = wanted.into_iter().map(|slot| (slot.engine.id.clone(), register(&registry, slot))).collect();
        let state = Mutex::new(State { file, on, switching: false, holds: 0 });
        let engines = Arc::new(Self { registry, slots, together, state });
        engines.report(&engines.state(), if chosen { "at start" } else { "at a first start, before the choice" });
        engines
    }

    /// The engines here, each with whether it is on.
    pub fn list(&self) -> Vec<(Engine, bool)> {
        let state = self.state();
        self.slots.iter().filter(|slot| slot.available).map(|slot| (slot.engine.clone(), state.is_on(&slot.engine.id))).collect()
    }

    /// Whether `candidate` may serve a game that `occupied` engines (pending and stopping too) already serve.
    pub fn admit<'a>(&self, candidate: &EngineId, launch: Launch, occupied: impl Iterator<Item = &'a EngineId>) -> Result<(), Denied> {
        let beside = |a: &EngineId, b: &EngineId| self.together.iter().any(|(x, y)| (x, y) == (a, b) || (x, y) == (b, a));
        run::admit(candidate, launch, occupied, beside)
    }

    /// Holds every engine as it is; `None` while one switches.
    pub fn hold(self: &Arc<Self>) -> Option<Held> {
        let mut state = self.state();
        if state.switching {
            return None;
        }
        state.holds += 1;
        Some(Held(self.clone()))
    }

    /// Turns `id` on or off (blocking), then keeps the choice. One already so, or not here, changes nothing.
    pub fn set(&self, id: &EngineId, on: bool) -> Result<(), Refused> {
        self.switch(|wanted| {
            if on {
                wanted.insert(id.clone());
            } else {
                wanted.remove(id);
            }
        })
    }

    /// Exactly `picked` on (those here), in one switch (blocking), then keeps it.
    pub fn choose(&self, picked: &BTreeSet<EngineId>) -> Result<(), Refused> {
        self.switch(|wanted| wanted.clone_from(picked))
    }

    /// Makes the engines on what `change` makes of them: those starting first, so one is always on.
    fn switch(&self, change: impl FnOnce(&mut BTreeSet<EngineId>)) -> Result<(), Refused> {
        let here = |id: &EngineId| self.slots.iter().find(|slot| slot.available && slot.engine.id == *id);
        let (starting, leaving) = {
            let mut state = self.state();
            if state.switching {
                return Err(Refused::Switching);
            }
            if state.holds > 0 {
                return Err(Refused::Held);
            }
            let mut wanted: BTreeSet<EngineId> = state.on.iter().map(|(id, _)| id.clone()).collect();
            change(&mut wanted);
            wanted.retain(|id| here(id).is_some());
            if wanted.is_empty() {
                return Err(Refused::Last);
            }
            let starting: Vec<&Slot> = wanted.iter().filter(|id| !state.is_on(id)).filter_map(&here).collect();
            let (kept, leaving): (Vec<_>, Vec<_>) = std::mem::take(&mut state.on).into_iter().partition(|(id, _)| wanted.contains(id));
            state.on = kept;
            if starting.is_empty() && leaving.is_empty() {
                return Ok(());
            }
            state.switching = true;
            (starting, leaving)
        };
        let started: Vec<_> = starting.into_iter().map(|slot| (slot.engine.id.clone(), register(&self.registry, slot))).collect();
        for (id, retire) in leaving {
            // Unregistered first: nothing new reaches it while what outlives it ends.
            if let Some(slot) = here(&id) {
                drop(self.registry.remove(&slot.engine.source));
            }
            if let Some(retire) = retire {
                retire();
            }
        }
        let mut state = self.state();
        state.on.extend(started);
        let on: BTreeSet<String> = state.on.iter().map(|(id, _)| id.as_str().to_owned()).collect();
        let off: Vec<String> = self.slots.iter().filter(|slot| slot.available).map(|slot| slot.engine.id.as_str().to_owned()).collect();
        // Kept per engine here: one not here (under Wine) keeps its choice.
        state.file.edit(|file| {
            for id in off {
                if on.contains(&id) {
                    file.off.remove(&id);
                } else {
                    file.off.insert(id);
                }
            }
        });
        state.switching = false;
        self.report(&state, "switched");
        Ok(())
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// For a user's log: each engine on, off or not here.
    fn report(&self, state: &State, when: &str) {
        let how = |slot: &Slot| match (slot.available, state.is_on(&slot.engine.id)) {
            (false, _) => "not here",
            (true, true) => "on",
            (true, false) => "off",
        };
        let each: Vec<String> = self.slots.iter().map(|slot| format!("{} {}", slot.engine.id.as_str(), how(slot))).collect();
        log::info!("engines {when}: {}", each.join(", "));
    }
}

/// Builds `slot` and registers it; what retires it.
fn register(registry: &Registry, slot: &Slot) -> Option<Retire> {
    let built = (slot.make)();
    registry.add(built.capabilities);
    built.retire
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use futures::{
        StreamExt,
        stream::{self, BoxStream},
    };
    use model::{Game, Games, Snapshot, Source, SourceId, Text};

    use super::*;

    struct Fake(SourceId);

    impl Source for Fake {
        fn id(&self) -> SourceId {
            self.0.clone()
        }
    }

    impl Games for Fake {
        fn games(&self) -> BoxStream<'static, Snapshot<Vec<Game>>> {
            stream::empty().boxed()
        }
    }

    /// An engine named `name`; `retired` counts its retirements.
    fn slot(name: &str, available: bool, retired: &Arc<AtomicUsize>) -> Slot {
        let source = SourceId::new(name).unwrap();
        let (plain, retired) = (|text: &str| Text::Plain(text.into()), retired.clone());
        let engine = Engine {
            id: EngineId::new(name).unwrap(),
            source: source.clone(),
            name: plain(name),
            tag: plain(name),
            hint: plain(""),
            about: plain(""),
            needs: Vec::new(),
        };
        let make = move || {
            let retired = retired.clone();
            Built {
                capabilities: Capabilities { games: Some(Arc::new(Fake(source.clone()))), ..Capabilities::default() },
                retire: Some(Box::new(move || {
                    retired.fetch_add(1, Ordering::Relaxed);
                })),
            }
        };
        Slot { engine, available, make: Box::new(make) }
    }

    fn id(name: &str) -> EngineId {
        EngineId::new(name).unwrap()
    }

    fn on(engines: &Engines) -> Vec<(String, bool)> {
        engines.list().into_iter().map(|(engine, on)| (engine.id.as_str().to_owned(), on)).collect()
    }

    #[test]
    fn an_engine_turned_off_is_unregistered_retired_and_kept_off_and_the_last_one_stays_on() {
        let dir = std::env::temp_dir().join(format!("impulse-engines-{}", std::process::id()));
        let (paths, retired) = (Paths::new(dir.clone()), Arc::new(AtomicUsize::new(0)));
        let registry = Arc::new(Registry::default());
        let engines =
            Engines::start(&paths, registry.clone(), vec![slot("a", true, &retired), slot("b", true, &retired)], Vec::new(), true);
        assert!(registry.has(&SourceId::new("a").unwrap()) && registry.has(&SourceId::new("b").unwrap()));

        assert_eq!(engines.set(&id("a"), false), Ok(()));
        assert!(!registry.has(&SourceId::new("a").unwrap()));
        assert_eq!(retired.load(Ordering::Relaxed), 1);
        assert_eq!(engines.set(&id("b"), false), Err(Refused::Last));
        assert_eq!(engines.set(&id("a"), false), Ok(()), "already off");

        let held = engines.hold().unwrap();
        assert_eq!(engines.set(&id("a"), true), Err(Refused::Held));
        drop(held);

        let registry = Arc::new(Registry::default());
        let again = Engines::start(&paths, registry.clone(), vec![slot("a", true, &retired), slot("b", true, &retired)], Vec::new(), true);
        assert_eq!(on(&again), [("a".into(), false), ("b".into(), true)], "kept off");
        assert_eq!(again.set(&id("a"), true), Ok(()));
        assert!(registry.has(&SourceId::new("a").unwrap()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn with_none_here_on_the_first_here_runs_and_the_choice_stays() {
        let dir = std::env::temp_dir().join(format!("impulse-engines-here-{}", std::process::id()));
        let (paths, retired) = (Paths::new(dir.clone()), Arc::new(AtomicUsize::new(0)));
        let slots = || vec![slot("a", true, &retired), slot("b", true, &retired)];
        Engines::start(&paths, Arc::new(Registry::default()), slots(), Vec::new(), true).set(&id("a"), false).unwrap();

        // `b` is not here (Cheat Engine under Wine): `a` runs, still saved off.
        let registry = Arc::new(Registry::default());
        let engines =
            Engines::start(&paths, registry.clone(), vec![slot("a", true, &retired), slot("b", false, &retired)], Vec::new(), true);
        assert_eq!(on(&engines), [("a".into(), true)]);
        assert!(registry.has(&SourceId::new("a").unwrap()));
        assert!(std::fs::read_to_string(paths.engines()).unwrap().contains("\"a\""));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_first_start_builds_nothing_until_the_choice_which_switches_once_and_stays() {
        let dir = std::env::temp_dir().join(format!("impulse-engines-first-{}", std::process::id()));
        let (paths, retired) = (Paths::new(dir.clone()), Arc::new(AtomicUsize::new(0)));
        let registry = Arc::new(Registry::default());
        let engines =
            Engines::start(&paths, registry.clone(), vec![slot("a", true, &retired), slot("b", true, &retired)], Vec::new(), false);
        assert_eq!(on(&engines), [("a".into(), false), ("b".into(), false)], "nothing before the choice");
        assert_eq!(engines.choose(&BTreeSet::new()), Err(Refused::Last));

        assert_eq!(engines.choose(&[id("b")].into()), Ok(()));
        assert_eq!(on(&engines), [("a".into(), false), ("b".into(), true)]);
        assert_eq!(engines.choose(&[id("a")].into()), Ok(()), "back and picked again");
        assert!(registry.has(&SourceId::new("a").unwrap()) && !registry.has(&SourceId::new("b").unwrap()));
        assert_eq!(retired.load(Ordering::Relaxed), 1);

        let again = Engines::start(
            &paths,
            Arc::new(Registry::default()),
            vec![slot("a", true, &retired), slot("b", true, &retired)],
            Vec::new(),
            true,
        );
        assert_eq!(on(&again), [("a".into(), true), ("b".into(), false)], "the choice stays");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn engines_serve_one_game_together_only_as_composed_in_either_order() {
        let dir = std::env::temp_dir().join(format!("impulse-engines-admit-{}", std::process::id()));
        let (paths, retired) = (Paths::new(dir.clone()), Arc::new(AtomicUsize::new(0)));
        let slots = vec![slot("a", true, &retired), slot("b", true, &retired), slot("c", true, &retired)];
        let engines = Engines::start(&paths, Arc::new(Registry::default()), slots, vec![(id("a"), id("b")), (id("c"), id("a"))], true);
        let admit = |candidate: &str, launch, held: &[&str]| {
            let held: Vec<EngineId> = held.iter().map(|name| id(name)).collect();
            engines.admit(&id(candidate), launch, held.iter())
        };
        assert_eq!(admit("b", Launch::Required, &[]), Ok(()));
        assert_eq!((admit("b", Launch::Start, &["a"]), admit("a", Launch::Start, &["b"])), (Ok(()), Ok(())));
        assert_eq!((admit("c", Launch::User, &["a"]), admit("a", Launch::User, &["c"])), (Ok(()), Ok(())));
        assert_eq!(admit("c", Launch::User, &["b"]), Err(Denied::Incompatible));
        assert_eq!(admit("c", Launch::User, &["a", "b"]), Err(Denied::Incompatible));
        assert_eq!(admit("a", Launch::User, &["a"]), Err(Denied::Occupied));
        assert_eq!(admit("b", Launch::Required, &["a"]), Err(Denied::MustStartFirst));
        let _ = std::fs::remove_dir_all(dir);
    }
}
