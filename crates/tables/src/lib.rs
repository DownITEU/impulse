//! Cheat tables, run by the user's own Cheat Engine: hidden, driven from here, never shipped with the app.

mod cheat_engine;
mod engine;
mod index;
mod mapping;
mod run;
mod sheet;
mod source;
mod table;
mod texts;

pub use source::Tables;

const SOURCE: &str = "tables";

fn source() -> model::SourceId {
    model::SourceId::new(SOURCE).expect("a valid source id")
}

/// The user's Cheat Engine runs its tables.
const ENGINE: &str = "cheat-engine";

fn engine() -> model::EngineId {
    model::EngineId::new(ENGINE).expect("a valid engine id")
}

/// The value behind `mutex`, also once a thread panicked while holding it: a copy, a list or a choice goes on.
fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A file removed once dropped.
struct Temporary(std::path::PathBuf);

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Logged under `what`, then the user's failure.
fn failed(what: &str, error: anyhow::Error) -> model::Failure {
    log::warn!("{what}: {error:#}");
    error.into()
}

/// 32 hex digits from the system's random source.
fn random() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the system's random source");
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
