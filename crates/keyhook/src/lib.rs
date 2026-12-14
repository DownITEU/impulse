//! Hotkeys, ported from Easymic's `Core/Hotkeys` without its input router: matching, capture and the
//! keyboard and mouse hook, for every hotkey of the app. A trigger is a `model::Trigger`: a chord or a key.

mod capture;
mod hook;
mod lag;
mod matcher;
mod mouse;

pub use capture::{Capture, Outcome, Step};
pub use hook::{Hook, Stroke, caps_lock, foreground_pid};
pub use matcher::{Binding, Matcher};
