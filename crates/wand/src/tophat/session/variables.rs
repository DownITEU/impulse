//! The cheats' variables as Wand keeps them: our write stored before it is sent, the trainer's own reports over it, in
//! the order they come. The `wm_` protocol variables are not among them.

use std::collections::HashMap;

/// The verdict code of a value the trainer took but changed.
const CHANGED: u64 = 1;

#[derive(Default)]
pub(super) struct Variables(HashMap<String, Option<f64>>);

impl Variables {
    /// Only the variables the run declared are kept: a trainer may report any name.
    pub(super) fn declare(&mut self, names: &[String]) {
        let cheats = names.iter().filter(|name| !name.starts_with("wm_"));
        self.0.extend(cheats.map(|name| (name.clone(), None)));
    }

    pub(super) fn report(&mut self, name: &str, value: f64) {
        if let Some(kept) = self.0.get_mut(name) {
            *kept = Some(value);
        }
    }

    /// Keeps our write of `name`; its value before it.
    pub(super) fn write(&mut self, name: &str, value: f64) -> Option<f64> {
        self.0.get_mut(name).and_then(|kept| kept.replace(value))
    }

    pub(super) fn get(&self, name: &str) -> Option<f64> {
        self.0.get(name).copied().flatten()
    }
}

/// Wand's value error: an activation (1 over an unset or 0) taken as changed while the trainer reported 0 before
/// its verdict, so the toggle went back off.
pub(super) fn put_back(code: u64, before: Option<f64>, value: f64, at_verdict: Option<f64>) -> bool {
    code == CHANGED && before.unwrap_or(0.) == 0. && value == 1. && at_verdict == Some(0.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_declared_cheat_variables_are_kept() {
        let mut variables = Variables::default();
        variables.declare(&["hp".into(), "wm_event_kill".into()]);
        variables.report("hp", 5.);
        variables.report("wm_event_kill", 1.);
        variables.report("other", 1.);
        assert_eq!((variables.get("hp"), variables.get("wm_event_kill"), variables.get("other")), (Some(5.), None, None));
        assert_eq!(variables.0.len(), 1);
    }

    #[test]
    fn a_write_gives_the_value_before_it_and_a_later_report_wins() {
        let mut variables = Variables::default();
        variables.declare(&["god".into()]);
        assert_eq!(variables.write("god", 1.), None);
        variables.report("god", 0.);
        assert_eq!(variables.write("god", 1.), Some(0.));
        assert_eq!(variables.get("god"), Some(1.));
    }

    #[test]
    fn only_an_activation_the_trainer_turned_back_off_is_put_back() {
        assert!(put_back(CHANGED, None, 1., Some(0.)));
        assert!(put_back(CHANGED, Some(0.), 1., Some(0.)));
        // Already on, set, refused, another value, or no report of 0 before the verdict.
        assert!(!put_back(CHANGED, Some(1.), 1., Some(0.)));
        assert!(!put_back(0, None, 1., Some(0.)));
        assert!(!put_back(2, None, 1., Some(0.)));
        assert!(!put_back(CHANGED, None, 5., Some(0.)));
        assert!(!put_back(CHANGED, None, 1., Some(1.)));
    }
}
