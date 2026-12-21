//! Which engines may serve one game at once.

use model::{EngineId, Launch};

/// Why an engine may not join the game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Denied {
    /// The engine already serves it.
    Occupied,
    /// It is not known to run beside an engine that serves it.
    Incompatible,
    /// Its trainer must start the game, and the game is already held.
    MustStartFirst,
}

/// Whether `candidate` may serve a game that `occupied` engines hold (pending and stopping ones too): the first one
/// starts anything; each later one is checked against every one of them, and attaches only.
pub fn admit<'a>(
    candidate: &EngineId,
    launch: Launch,
    occupied: impl Iterator<Item = &'a EngineId>,
    beside: impl Fn(&EngineId, &EngineId) -> bool,
) -> Result<(), Denied> {
    let mut decision = Ok(());
    for held in occupied {
        if held == candidate {
            return Err(Denied::Occupied);
        }
        if !beside(held, candidate) {
            decision = Err(Denied::Incompatible);
        } else if launch == Launch::Required && decision.is_ok() {
            decision = Err(Denied::MustStartFirst);
        }
    }
    decision
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(name: &str) -> EngineId {
        EngineId::new(name).unwrap()
    }

    /// A with B, A with C; B and C never.
    fn beside(a: &EngineId, b: &EngineId) -> bool {
        let pair = (a.as_str(), b.as_str());
        matches!(pair, ("a", "b") | ("b", "a") | ("a", "c") | ("c", "a"))
    }

    fn admitted(candidate: &str, launch: Launch, occupied: &[&str]) -> Result<(), Denied> {
        let occupied: Vec<EngineId> = occupied.iter().map(|name| id(name)).collect();
        admit(&id(candidate), launch, occupied.iter(), beside)
    }

    #[test]
    fn the_first_engine_starts_anything_and_a_later_one_only_attaches() {
        assert_eq!(admitted("b", Launch::Required, &[]), Ok(()));
        assert_eq!(admitted("b", Launch::Start, &["a"]), Ok(()));
        assert_eq!(admitted("b", Launch::Required, &["a"]), Err(Denied::MustStartFirst));
    }

    #[test]
    fn the_same_engine_is_occupied() {
        assert_eq!(admitted("a", Launch::User, &["a"]), Err(Denied::Occupied));
        assert_eq!(admitted("a", Launch::User, &["b", "a"]), Err(Denied::Occupied));
    }

    #[test]
    fn a_third_engine_needs_every_pair_in_either_order() {
        assert_eq!(admitted("c", Launch::User, &["a", "b"]), Err(Denied::Incompatible));
        assert_eq!(admitted("b", Launch::User, &["a", "c"]), Err(Denied::Incompatible));
        assert_eq!(admitted("b", Launch::User, &["c"]), Err(Denied::Incompatible));
        assert_eq!(admitted("x", Launch::User, &["a"]), Err(Denied::Incompatible), "no unknown pairs");
    }
}
