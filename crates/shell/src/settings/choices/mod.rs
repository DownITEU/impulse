//! What the user chose about one part of the app, as `Prefs` keeps it.

mod agreed;
mod layout;
mod mods;
mod sync;
mod toasts;

pub use agreed::Owed;
pub use layout::{Badges, Lead, Panels, Sort};
pub use mods::ModsChoices;
pub use sync::SyncChoices;
pub use toasts::{SHOW_FOR, ToastChoices};
