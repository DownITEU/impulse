//! A trainer running in a game process, whoever provides it.

use std::path::Path;

use futures::{FutureExt, future::BoxFuture, stream::BoxStream};

use crate::{Failure, Origin, Process};

type Result<T> = std::result::Result<T, Failure>;

/// What one cheat list takes to run.
pub trait Runner: Send + Sync {
    /// Before the game is looked for, e.g. fetching the trainer.
    fn prepare(&self) -> BoxFuture<'_, Result<Box<dyn Attach>>>;
}

pub trait Attach: Send {
    /// Readies the install for a start the run makes or waits for, as the source decides from how it starts;
    /// dropping the value returned undoes it, without blocking the thread that drops it.
    fn before_start(&self, _origin: &Origin, _install: &Path) -> BoxFuture<'static, Result<Option<Box<dyn Send>>>> {
        async { Ok(None) }.boxed()
    }

    /// `process` as found: an attach refuses a process that is no longer this one. `build` is the install's
    /// (`Match::build`), the game's version the trainer is told; `None` when unknown.
    fn attach(self: Box<Self>, process: Process, build: Option<u32>) -> BoxFuture<'static, Result<Live>>;
}

/// Dropping it ends the run; `stop` is the clean way.
pub trait Session: Send + Sync {
    /// Sets the variable a cheat's `key` names; `Err` when the trainer refuses it. A run asks one at a time, in order.
    fn set<'a>(&'a self, key: &'a str, value: f64) -> BoxFuture<'a, Result<()>>;
    /// `Err`: the trainer's cleanup is unconfirmed, so its cheats may stay on.
    fn stop(&self) -> BoxFuture<'_, Result<()>>;
    /// Where the player is, in the game's own coordinates; an axis the trainer does not tell is NaN.
    fn position(&self) -> BoxFuture<'_, Result<[f64; 3]>>;
    /// Recheck `valid` after waiting for the position slot and before committing the move.
    fn teleport<'a>(&'a self, to: [f64; 3], valid: &'a (dyn Fn() -> bool + Sync)) -> BoxFuture<'a, Result<()>>;
    /// The game's own values of the variables `keys` name, one per key: `None` where it cannot be read now. Shown only,
    /// never set back.
    fn read<'a>(&'a self, _keys: &'a [String]) -> BoxFuture<'a, Result<Vec<Option<f64>>>> {
        async { Err(Failure::new(crate::FailureKind::Unsupported)) }.boxed()
    }
    /// Writes a `Kind::Text` cheat's text, as `set` a number.
    fn write_text<'a>(&'a self, _key: &'a str, _text: &'a str) -> BoxFuture<'a, Result<()>> {
        async { Err(Failure::new(crate::FailureKind::Unsupported)) }.boxed()
    }
}

pub struct Live {
    pub session: Box<dyn Session>,
    /// Ends with the session: the game closed or the trainer left.
    pub events: BoxStream<'static, Event>,
}

pub enum Event {
    Log(String),
    Status(String),
    /// The game's value of the variable `key` names, as the trainer set it by itself. Shown only, never set back; a
    /// source that pushes these has no `read`.
    Value {
        key: String,
        value: f64,
    },
    /// Why the run ends by itself, other than the game closing; the last event.
    Failed(Failure),
}
