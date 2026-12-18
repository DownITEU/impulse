//! A hotkey's menu at a right press on its cap: new keys, none, its default, and none for each hotkey that fires with it.
//! Its items are made only while it is open.

use client::bindings::{Choice, Target};
use gpui_kit::{App, Context, Div, Entity, Stateful};
use i18n::Arg;
use model::{Chord, Key, Kind};
use tweak_ui::widgets::{ContextMenu, Item as MenuItem, context_menu};

use super::Hotkeys;
use crate::ui::{
    assets::Icon,
    key,
    text::{t, tf},
};

enum Pick {
    Change,
    Choose(Target, Choice),
    Block(bool),
    Hold(bool),
    Remove,
}

/// `area`, the cap or the button that holds it, with `target`'s menu.
pub(super) fn keys_menu(hotkeys: &Entity<Hotkeys>, target: &Target, area: Stateful<Div>, cx: &App) -> ContextMenu {
    let open = hotkeys.read(cx).menu.as_ref() == Some(target);
    let (items, picks): (Vec<_>, Vec<_>) = match open {
        true => items(hotkeys.read(cx), target, cx).into_iter().unzip(),
        false => (Vec::new(), Vec::new()),
    };
    let (picked, opened) = (hotkeys.clone(), hotkeys.clone());
    let (of, shown) = (target.clone(), target.clone());
    context_menu(t(cx, key::HOTKEYS_MENU), area, items, move |at, window, cx| {
        let Some(pick) = picks.get(at) else { return };
        picked.update(cx, |hotkeys, cx| match pick {
            Pick::Change => hotkeys.capture(of.clone(), window, cx),
            Pick::Choose(target, choice) => hotkeys.choose(target, *choice, cx),
            Pick::Block(block) => hotkeys.set_blocks(&of, *block, cx),
            Pick::Hold(hold) => hotkeys.set_holds(&of, *hold, cx),
            Pick::Remove => hotkeys.remove_value_key(&of, cx),
        });
    })
    .open(open, move |open, _, cx| opened.update(cx, |hotkeys, cx| hotkeys.show_menu(open.then(|| shown.clone()), cx)))
}

fn items(hotkeys: &Hotkeys, target: &Target, cx: &App) -> Vec<(MenuItem, Pick)> {
    let (now, default, kind) = hotkeys.keys(target, cx);
    let required = |target: &Target| matches!(target, Target::Global(global) if global.required());
    let default_keys = default.map_or_else(|| t(cx, key::HOTKEYS_NONE).to_string(), |chord| chord.to_string());
    let valued = matches!(target, Target::Value { .. });
    let mut items = vec![
        (MenuItem::new(t(cx, key::HOTKEYS_CHANGE)).icon(Icon::Keyboard.path()), Pick::Change),
        (
            MenuItem::new(t(cx, key::HOTKEYS_UNSET)).icon(Icon::Close.path()).disabled(required(target) || now.is_none()),
            Pick::Choose(target.clone(), Choice::Unbound),
        ),
    ];
    // A value key has no default: the user made it.
    if !valued {
        let item = MenuItem::new(tf(cx, key::HOTKEYS_DEFAULT, &[("keys", Arg::Str(&default_keys))])).icon("icons/undo-2.svg");
        items.push((item.disabled(now == default), Pick::Choose(target.clone(), Choice::Default)));
    }
    if !matches!(target, Target::Global(_)) {
        let blocks = hotkeys.flags(target).block;
        let item = MenuItem::new(t(cx, key::HOTKEYS_BLOCK)).icon(Icon::EyeOff.path()).checked(blocks).rule();
        items.push((item, Pick::Block(!blocks)));
    }
    if kind == Some(Kind::Toggle) {
        let holds = hotkeys.flags(target).hold;
        items.push((MenuItem::new(t(cx, key::HOTKEYS_HOLD)).icon(Icon::HandGrab.path()).checked(holds), Pick::Hold(!holds)));
    }
    if valued {
        items.push((MenuItem::new(t(cx, key::HOTKEYS_REMOVE)).icon(Icon::Trash.path()).danger(), Pick::Remove));
    }
    let with = hotkeys.clash(target).map_or(&[][..], |clash| &clash.with[..]);
    for (at, (other, name)) in with.iter().enumerate() {
        let item = MenuItem::new(tf(cx, key::HOTKEYS_UNSET_OTHER, &[("name", Arg::Str(name))]))
            .icon(Icon::Unlink.path())
            .disabled(required(other));
        items.push((if at == 0 { item.rule() } else { item }, Pick::Choose(other.clone(), Choice::Unbound)));
    }
    items
}

impl Hotkeys {
    /// The cap that must stay mounted while its menu or capture is open.
    pub fn active_cap(&self) -> Option<&Target> {
        self.menu.as_ref().or_else(|| self.capturing())
    }

    /// `target`'s keys now, its default and its cheat's kind.
    fn keys(&self, target: &Target, cx: &App) -> (Option<Chord>, Option<Chord>, Option<Kind>) {
        let chord = |key: Option<Key>| key.and_then(|key| Chord::from_vks(&key.vks().map(u16::from).collect::<Vec<_>>()));
        let (trainer, cheat) = match target {
            Target::Global(global) => return (chord(self.global(*global)), chord(Some(global.default_key())), None),
            Target::Cheat { trainer, cheat, .. } | Target::Value { trainer, cheat, .. } => (trainer, cheat),
        };
        let trainers = self.trainers.read(cx);
        let sheet = trainers.sheets().find(|sheet| sheet.trainer == *trainer);
        let found = sheet.and_then(|sheet| Some((sheet, sheet.cheats().iter().position(|found| found.id == *cheat)?)));
        let Some((sheet, at)) = found else { return (None, None, None) };
        let cheat = &sheet.cheats()[at];
        let (now, default) = match target {
            Target::Cheat { slot, .. } => {
                let slot = |slots: &[Option<Chord>]| slots.get(*slot).copied().flatten();
                (slot(&sheet.hotkeys[at]), slot(&cheat.hotkeys))
            }
            Target::Value { id, .. } => (sheet.value_keys[at].iter().find(|key| key.id == *id).and_then(|key| key.chord), None),
            Target::Global(_) => (None, None),
        };
        (now, default, Some(cheat.kind))
    }

    /// Opens `target`'s menu, or closes the one open; a capture ends either way.
    fn show_menu(&mut self, target: Option<Target>, cx: &mut Context<Self>) {
        self.cancel(cx);
        self.menu = target;
        cx.notify();
    }
}
