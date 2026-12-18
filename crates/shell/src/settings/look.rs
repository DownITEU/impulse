//! The user's look: the kit's `look` draws it, `theme.json` keeps it, written only here once a change settles and at
//! quit; the looks saved by name in `looks.json`.

use std::{
    cell::RefCell,
    env,
    rc::{Rc, Weak},
    time::Duration,
};

use client::{
    looks::{self, Looks, Patch, Refused},
    storage::{Paths, Stored},
};
use gpui_kit::{App, Task};
use serde_json::Value;
use tweak_theme::{Knobs, Overrides};
use tweak_ui::look;

/// A slider's drag saves once it stops.
pub(super) const SETTLE: Duration = Duration::from_millis(300);
/// The default look.
pub const BASE: &str = "hud";
/// Accents older builds kept by name in the prefs; lime is the base's own.
const LEGACY: [(&str, u32); 3] = [("AMBER", 0xFFB020), ("CYAN", 0x4DE2FF), ("WHITE", 0xF2F2F2)];

/// The file and the newest patch the look handed over, not yet in it.
struct Pending {
    file: Stored<looks::Theme>,
    newest: Option<Patch>,
    write: Task<()>,
}

pub(super) struct Look {
    looks: Stored<Looks>,
}

impl Look {
    /// Publishes the saved look. An accent an older build kept by name moves into a theme never saved; false when that
    /// move failed, so the prefs keep it.
    pub fn open(paths: &Paths, legacy: &str, cx: &mut App) -> (Self, bool) {
        let mut file = Stored::<looks::Theme>::load(paths.theme());
        let moved = migrate(&mut file, legacy);
        let text = file.look.as_ref().and_then(|look| serde_json::to_string(look).ok());
        let pending = Rc::new(RefCell::new(Pending { file, newest: None, write: Task::ready(()) }));
        let saver = Rc::downgrade(&pending);
        look::open(cx, text.as_deref(), session().as_deref(), move |json, cx| changed(&saver, &json, cx));
        // The app's, not the window's: the last change is written however the window went.
        cx.on_app_quit(move |_| {
            flush(&Rc::downgrade(&pending));
            async {}
        })
        .detach();
        (Self { looks: Stored::load(paths.looks()) }, moved)
    }

    pub fn tweak(&self, edit: impl FnOnce(&mut Knobs), cx: &mut App) {
        look::tweak(cx, edit);
    }

    pub fn pick(&self, preset: &str, cx: &mut App) {
        look::pick(cx, preset);
    }

    /// A theme file pasted or loaded; anything but one changes nothing.
    pub fn paste(&self, json: &str, cx: &mut App) {
        look::paste(cx, json);
    }

    /// The colors set by hand, the preset's under the file's.
    pub fn colors(&self, cx: &App) -> Overrides {
        tweak_theme::read(&[&file(cx)]).1
    }

    /// `slot` of the file's `overrides` set to `color`, or dropped; through a paste, as `look` edits knobs only.
    pub fn recolor(&self, slot: &str, color: Option<u32>, cx: &mut App) {
        let mut file = file(cx);
        let mut set = match file.remove("overrides") {
            Some(Value::Object(set)) => set,
            _ => Patch::new(),
        };
        match color {
            Some(hex) => drop(set.insert(slot.into(), Value::String(format!("#{hex:06X}")))),
            None => drop(set.remove(slot)),
        }
        if !set.is_empty() {
            file.insert("overrides".into(), Value::Object(set));
        }
        paste_file(&file, cx);
    }

    /// `key` dropped from the file, so the preset's or the language's own value shows again.
    pub fn forget(&self, key: &str, cx: &mut App) {
        let mut file = file(cx);
        if file.remove(key).is_some() {
            paste_file(&file, cx);
        }
    }

    pub fn looks(&self) -> &Looks {
        &self.looks
    }

    /// The look on screen saved as `name`.
    pub fn save(&mut self, name: &str, cx: &App) -> Result<(), Refused> {
        let look = file(cx);
        self.looks.try_edit(|looks| looks.save(name, look)).unwrap_or_else(|error| {
            log::warn!("a look not saved: {error:#}");
            Err(Refused::TooBig)
        })
    }

    pub fn load(&self, id: u32, cx: &mut App) {
        if let Some(json) = self.looks.get(id).and_then(|look| serde_json::to_string(look).ok()) {
            look::paste(cx, &json);
        }
    }

    pub fn remove(&mut self, id: u32) {
        self.looks.edit(|looks| looks.remove(id));
    }

    pub fn rename(&mut self, id: u32, name: &str) -> Result<(), Refused> {
        self.looks.try_edit(|looks| looks.rename(id, name)).unwrap_or_else(|error| {
            log::warn!("a look not renamed: {error:#}");
            Err(Refused::TooBig)
        })
    }
}

/// The theme file as the look holds it.
fn file(cx: &App) -> Patch {
    look::json(cx).and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default()
}

fn paste_file(file: &Patch, cx: &mut App) {
    if let Ok(json) = serde_json::to_string(file) {
        look::paste(cx, &json);
    }
}

/// `IMPULSE_KNOBS` over the file for this run, in a debug build: what a shot of a look needs.
fn session() -> Option<String> {
    cfg!(debug_assertions).then(|| env::var("IMPULSE_KNOBS").ok()).flatten()
}

/// Moves a legacy accent into a theme never saved; false only when that write failed.
fn migrate(file: &mut Stored<looks::Theme>, legacy: &str) -> bool {
    match LEGACY.iter().find(|(name, _)| *name == legacy) {
        Some(&(_, hex)) if file.look.is_none() => file
            .try_edit(|theme| theme.look = Some(accented(hex)))
            .inspect_err(|error| log::warn!("the accent stays in the prefs: {error:#}"))
            .is_ok(),
        _ => true,
    }
}

fn accented(hex: u32) -> Patch {
    let mut patch = tweak_theme::extending(BASE);
    patch.insert("accent".into(), Value::String(format!("#{hex:06X}")));
    patch
}

fn changed(pending: &Weak<RefCell<Pending>>, json: &str, cx: &mut App) {
    let (Some(shared), Ok(patch)) = (pending.upgrade(), serde_json::from_str::<Patch>(json)) else { return };
    let later = pending.clone();
    let mut pending = shared.borrow_mut();
    pending.newest = Some(patch);
    pending.write = cx.spawn(async move |cx| {
        cx.background_executor().timer(SETTLE).await;
        flush(&later);
    });
}

fn flush(pending: &Weak<RefCell<Pending>>) {
    let Some(pending) = pending.upgrade() else { return };
    let mut pending = pending.borrow_mut();
    if let Some(patch) = pending.newest.take() {
        pending.file.edit(|theme| theme.look = Some(patch));
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn theme(name: &str) -> Stored<looks::Theme> {
        let dir = env::temp_dir().join(format!("impulse-look-{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&dir));
        fs::create_dir_all(&dir).unwrap();
        Stored::load(Paths::new(dir).theme())
    }

    #[test]
    fn an_old_accent_moves_only_into_a_theme_never_saved() {
        let mut file = theme("legacy");
        assert!(migrate(&mut file, "LIME") && file.look.is_none(), "the base's own accent needs no file");
        assert!(migrate(&mut file, "CYAN"));
        assert_eq!(file.look.as_ref().unwrap()["accent"], "#4DE2FF");
        assert_eq!(file.look.as_ref().unwrap()["extends"], BASE);
        assert!(migrate(&mut file, "AMBER"));
        assert_eq!(file.look.as_ref().unwrap()["accent"], "#4DE2FF", "a saved theme wins over the prefs");
    }

    #[test]
    fn only_the_newest_change_is_written_and_once() {
        let pending = Rc::new(RefCell::new(Pending { file: theme("flush"), newest: None, write: Task::ready(()) }));
        let patch: Patch = serde_json::from_str(r#"{"radius":6}"#).unwrap();
        pending.borrow_mut().newest = Some(patch.clone());
        flush(&Rc::downgrade(&pending));
        assert_eq!(pending.borrow().file.look.as_ref(), Some(&patch));
        assert!(pending.borrow().newest.is_none());
    }
}
