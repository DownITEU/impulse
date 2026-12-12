//! Component rows shared by the first run, Sources and the missing-components notice.

use gpui_kit::{
    App, Context, Div, Entity, SharedString, Stateful, Window,
    component::{h_flex, v_flex},
    prelude::*,
};
use i18n::Arg;
use model::{Part, Ref};
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Press, Size, Variant, button, progress, text},
};

use super::{Check, Getting, Setup};
use crate::ui::{
    dialog::link,
    key,
    text::{self as words, failed, t, tf},
};

/// The rows of the parts `keep` takes, ids by their place in every part.
pub fn rows(setup: &Entity<Setup>, keep: impl Fn(&Part) -> bool, cx: &App) -> Vec<Div> {
    let parts = setup.read(cx).parts();
    parts.iter().enumerate().filter(|(_, part)| keep(part)).map(|(at, part)| row(setup, at, part, cx)).collect()
}

/// Only installed components can be checked for updates.
pub fn updates(entity: &Entity<Setup>, cx: &App) -> Option<Div> {
    let setup = entity.read(cx);
    if setup.missing() || !setup.parts().iter().any(|part| part.found.is_some()) {
        return None;
    }
    let tk = tokens(cx);
    let note = match &setup.check {
        Check::Failed(failure) => Some((failed(cx, key::SETUP_WHY, failure), tk.color.warning.ink)),
        Check::Done if !setup.newer() => Some((t(cx, key::SETUP_CURRENT), tk.color.text_3)),
        _ => None,
    };
    let running = matches!(setup.check, Check::Running);
    let label = if running { key::SETUP_CHECKING } else { key::SETUP_CHECK };
    let entity = entity.clone();
    let check = button("setup-check", t(cx, label), Variant::Outline, Role::Neutral, Size::Sm, cx)
        .on_press_unless(running || setup.probing(), move |_, _, cx| entity.update(cx, |setup, cx| setup.check(cx)));
    let note = note.map(|(line, color)| text(Text::Meta, line, cx).text_color(color).min_w_0());
    Some(h_flex().gap(tk.u(3.)).min_w_0().children(note).child(check))
}

/// A button that runs `run` on `part`.
fn act(
    setup: &Entity<Setup>,
    id: (&'static str, usize),
    label: SharedString,
    solid: bool,
    part: &Ref,
    run: fn(&mut Setup, &Ref, &mut Context<Setup>),
    cx: &App,
) -> Stateful<Div> {
    let (setup, part) = (setup.clone(), part.clone());
    let (variant, role) = if solid { (Variant::Solid, Role::Accent) } else { (Variant::Outline, Role::Neutral) };
    button(id, label, variant, role, Size::Sm, cx)
        .on_press(move |_, _: &mut Window, cx: &mut App| setup.update(cx, |setup, cx| run(setup, &part, cx)))
}

fn row(entity: &Entity<Setup>, at: usize, part: &Part, cx: &App) -> Div {
    let tk = tokens(cx);
    let setup = entity.read(cx);
    let (getting, failure) = (setup.getting(&part.id), setup.failure(&part.id));
    let state = match &part.found {
        Some(found) => text(Text::Meta, words::text(cx, found), cx).text_color(tk.color.text_3),
        None => text(Text::Meta, t(cx, key::SETUP_MISSING), cx).text_color(tk.color.warning.ink),
    };
    let label = match (&part.found, &part.newer) {
        (None, _) if part.get => Some(t(cx, key::SETUP_DOWNLOAD)),
        (Some(_), Some(newer)) if part.get => {
            let version = words::text(cx, newer);
            Some(tf(cx, key::SETUP_UPDATE, &[("version", Arg::Str(&version))]))
        }
        _ => None,
    };
    let action = label
        .filter(|_| getting.is_none() && failure.is_none())
        .map(|label| act(entity, ("setup-get", at), label, true, &part.id, Setup::get, cx));
    let names = v_flex()
        .flex_1()
        .min_w_0()
        .child(text(Text::Name, words::text(cx, &part.name), cx).text_color(tk.color.text_1))
        .child(text(Text::Hint, words::text(cx, &part.about), cx).text_color(tk.color.text_3));
    let head = h_flex().items_center().gap(tk.u(3.)).child(names).child(state).children(action);
    let under = match (getting, failure) {
        (Some(getting), _) => Some(progress_line(entity, at, part, getting, cx)),
        (None, Some(failure)) => Some(
            h_flex()
                .items_center()
                .gap(tk.u(3.))
                .child(text(Text::Meta, failed(cx, key::SETUP_WHY, failure), cx).text_color(tk.color.warning.ink).flex_1().min_w_0())
                .child(act(entity, ("setup-retry", at), t(cx, key::SETUP_RETRY), false, &part.id, Setup::get, cx)),
        ),
        (None, None) => None,
    };
    // On a line of its own: a long text would not fit beside the button.
    let elsewhere = part
        .elsewhere
        .as_ref()
        .filter(|_| part.found.is_none() && getting.is_none())
        .map(|page| h_flex().child(link(("setup-elsewhere", at), words::text(cx, &page.text), Role::Accent, &page.url, cx)));
    v_flex().gap(tk.u(2.)).py(tk.u(2.5)).child(head).children(elsewhere).children(under)
}

/// The bar waits while the size is unknown and while installing; only a download not yet installing can be cancelled.
fn progress_line(setup: &Entity<Setup>, at: usize, part: &Part, getting: Getting, cx: &App) -> Div {
    let tk = tokens(cx);
    let done = Arg::Num(getting.done_mb() as f64);
    let caption = match (getting.installing, getting.total_mb()) {
        (true, _) => t(cx, key::SETUP_INSTALLING),
        (false, Some(total)) => tf(cx, key::SETUP_PROGRESS, &[("done", done), ("total", Arg::Num(total as f64))]),
        (false, None) => tf(cx, key::SETUP_PROGRESS_OPEN, &[("done", done)]),
    };
    let bar = progress(("setup-progress", at), words::text(cx, &part.name), getting.fraction().unwrap_or_default());
    let bar = if getting.installing || getting.fraction().is_none() { bar.indeterminate() } else { bar };
    let cancel =
        (!getting.installing).then(|| act(setup, ("setup-cancel", at), t(cx, key::SETUP_CANCEL), false, &part.id, Setup::cancel, cx));
    h_flex()
        .items_center()
        .gap(tk.u(3.))
        .child(bar.flex_1().min_w_0())
        .child(text(Text::Meta, caption, cx).text_color(tk.color.text_3))
        .children(cancel)
}
