//! A dock's own settings: a cog in its header opens them over the dock, rows of a switch, a few stops on a slider or a
//! hotkey; which are open is `Docks::tweaking`. The HUD's own cog takes the same rows.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, ElementId, Entity, IntoElement, Pixels, SharedString,
    base::Align,
    component::{h_flex, v_flex},
    prelude::*,
    px,
};
use i18n::Key;
use tweak_ui::{
    Text, tokens,
    widgets::{Side, Size, Slider, icon, icon_button, menu_control, popover, switch, text},
};

use super::{Docks, Spec};
use crate::{
    hotkeys::{GlobalCap, caption},
    settings::{Prefs, Settings},
    ui::{assets::Icon, key, menu::menu_title, text::t},
};

/// Wide enough for a row's words beside its control.
pub const WIDTH: Pixels = px(340.);
const SLIDER: f32 = 96.;

type Rows = Rc<dyn Fn(&App) -> Vec<AnyElement>>;

/// A dock's settings: made once per dock, its rows only while they show.
#[derive(Clone)]
pub struct Tweaks(Rows);

impl Tweaks {
    pub fn new(rows: impl Fn(&App) -> Vec<AnyElement> + 'static) -> Self {
        Self(Rc::new(rows))
    }
}

/// The settings' body: `title` over the rows.
pub fn list(title: Key, rows: Vec<AnyElement>, cx: &App) -> impl IntoElement + use<> {
    v_flex().child(menu_title(title, cx)).children(rows)
}

/// The header's cog of a dock that has settings; whether they are open is `Docks`'.
pub(super) fn cog(docks: &Entity<Docks>, spec: &'static Spec, tweaks: Tweaks, cx: &App) -> AnyElement {
    let tk = tokens(cx);
    let (name, open) = (t(cx, key::SETTINGS), docks.read(cx).tweaking(spec));
    let glyph = icon(Icon::Settings.path(), 13., if open { tk.color.accent.ink } else { tk.color.text_3 });
    // Occluding, it keeps its press from the header's drag.
    let trigger = icon_button("cog", name.clone(), glyph, 28., cx).occlude();
    let docks = docks.clone();
    popover(name, trigger, move |_, _, cx| list(spec.title, (tweaks.0)(cx), cx))
        .open(open)
        .on_open_change(move |open, _, cx| docks.update(cx, |docks, cx| docks.set_tweaking(spec, open, cx)))
        .side(Side::Bottom)
        .align(Align::End)
        .width(WIDTH)
        .into_any_element()
}

/// A row's `set` that writes the prefs.
pub fn pref<T: 'static>(settings: &Entity<Settings>, change: impl Fn(&mut Prefs, T) + 'static) -> impl Fn(T, &mut App) + 'static {
    let settings = settings.clone();
    move |value, cx| settings.update(cx, |settings, cx| settings.edit(|prefs| change(prefs, value), cx))
}

/// A setting on or off; `set` is given the new value.
pub fn switch_row(id: &'static str, label: Key, on: bool, set: impl Fn(bool, &mut App) + 'static, cx: &App) -> AnyElement {
    let name = t(cx, label);
    let toggle = switch(id, name.clone(), on, cx).size(Size::Sm).on_press(move |_, window, cx| {
        set(!on, cx);
        // The HUD is drawn cached: the change shows once the window draws anew.
        window.refresh();
    });
    menu_control((ElementId::from(id), "name"), name, toggle, cx).into_any_element()
}

/// One of a few `options` on a slider, the chosen one said beside it as `shown`; `set` is given the one picked.
pub fn stops_row<T: Copy + Into<u32> + 'static>(
    id: &'static str,
    label: Key,
    options: &'static [T],
    now: T,
    shown: SharedString,
    set: impl Fn(T, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let tk = tokens(cx);
    let name = t(cx, label);
    let last = options.len().saturating_sub(1);
    let at = options.iter().enumerate().min_by_key(|(_, option)| (**option).into().abs_diff(now.into())).map_or(0, |(at, _)| at);
    let slider = Slider::new(id, name.clone(), at as f32, (0., last as f32), move |value, window, cx| {
        set(options[(value.round() as usize).min(last)], cx);
        window.refresh();
    })
    .steps(options.len() as u8)
    // Ticks are as wide as they are, so the row's end is theirs; a track takes a width.
    .when(!tk.character.ticks, |slider| slider.w(px(SLIDER)));
    let control = h_flex().flex_none().gap(tk.u(2.)).child(text(Text::Meta, shown, cx).text_color(tk.color.text_3)).child(slider);
    menu_control((ElementId::from(id), "name"), name, control, cx).into_any_element()
}

/// One of the app's hotkeys: its name and its cap, which binds it.
pub fn key_row(cap: &Entity<GlobalCap>, cx: &App) -> AnyElement {
    let global = cap.read(cx).global();
    menu_control((ElementId::from(global.name()), "name"), t(cx, caption(global)), cap.clone(), cx).into_any_element()
}
