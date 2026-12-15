//! The ABOUT tab's update rows: what is known, CHECK NOW and CHANGELOG, the channel and the auto-check.

use gpui_kit::{
    App, Context, Entity, IntoElement, Render, SharedString, Window,
    component::{h_flex, v_flex},
    prelude::*,
};
use i18n::Arg;
use tweak_ui::{
    Role, tokens,
    widgets::{Press, Size, Variant, anchor, button, segmented, switch},
};
use updater::{Channel, Version};

use super::{Mode, Status, Updates};
use crate::{
    about::{stacked_row, tab_row},
    settings::{Setting, Settings},
    ui::{
        assets::Icon,
        key,
        text::{t, tf},
    },
};

const CHANGELOG: Setting = Setting::new(key::UPDATE_CHANGELOG, key::UPDATE_CHANGELOG_HINT);
const CHANNEL: Setting = Setting::new(key::UPDATE_CHANNEL, key::UPDATE_CHANNEL_HINT);
const AUTO: Setting = Setting::new(key::UPDATE_AUTO, key::UPDATE_AUTO_HINT);

pub struct UpdatePanel {
    updates: Entity<Updates>,
    settings: Entity<Settings>,
}

impl UpdatePanel {
    /// Its settings for the search, in the order drawn.
    pub fn listed() -> Vec<Setting> {
        vec![CHANGELOG, CHANNEL, AUTO]
    }

    pub fn new(updates: Entity<Updates>, settings: Entity<Settings>, cx: &mut Context<Self>) -> Self {
        cx.observe(&updates, |_, _, cx| cx.notify()).detach();
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        Self { updates, settings }
    }
}

impl Render for UpdatePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let updates = self.updates.read(cx);
        let (status, current, can_restart) = (updates.status(), updates.version().clone(), updates.can_restart(cx));
        let unreached = updates.unreached();
        let prefs = self.settings.read(cx).prefs();
        let (channel, auto) = (prefs.update_channel, !prefs.no_update_check);
        let tk = tokens(cx);
        let check = button("update-check", t(cx, key::UPDATE_CHECK), Variant::Outline, Role::Neutral, Size::Sm, cx).on_press_unless(
            matches!(status, Status::Checking | Status::Downloading(_)),
            cx.listener(|view, _, _, cx| view.updates.update(cx, |updates, cx| updates.check(cx))),
        );
        let changelog = button("update-changelog", t(cx, key::UPDATE_OPEN), Variant::Outline, Role::Neutral, Size::Sm, cx)
            .on_press(cx.listener(|view, _, _, cx| view.updates.update(cx, |updates, cx| updates.present(Mode::Changelog, cx))));
        let restart = button("update-restart", t(cx, key::UPDATE_RESTART), Variant::Outline, Role::Accent, Size::Sm, cx)
            .on_press(cx.listener(|view, _, _, cx| view.updates.update(cx, |updates, cx| updates.restart(cx))));
        let ready = matches!(status, Status::Ready(_));
        let buttons = h_flex().gap(tk.u(2.)).when(ready && can_restart, |buttons| buttons.child(restart)).child(check);
        let state = state_text(&status, &current, unreached, cx);
        let version = stacked_row(cx, Icon::Download, ready, t(cx, key::UPDATE_TITLE), state, buttons);
        let (name, about) = CHANGELOG.texts(cx);
        let changelog = anchor(CHANGELOG.anchor(), tab_row(cx, Icon::Info, false, name, about).child(changelog));
        let (channel_name, channel_about) = CHANNEL.texts(cx);
        let settings = self.settings.clone();
        let channels = stacked_row(
            cx,
            Icon::Layers,
            false,
            channel_name.clone(),
            channel_about,
            segmented(
                "update-channel",
                channel_name,
                [t(cx, key::UPDATE_CHANNEL_STABLE), t(cx, key::UPDATE_CHANNEL_PRE)],
                usize::from(channel == Channel::Pre),
                move |at, _, cx| {
                    let next = if at == 0 { Channel::Stable } else { Channel::Pre };
                    settings.update(cx, |settings, cx| settings.edit(|prefs| prefs.update_channel = next, cx));
                },
            )
            .size(Size::Md)
            .self_start(),
        );
        let (auto_name, auto_about) = AUTO.texts(cx);
        let automatic = tab_row(cx, Icon::Clock, false, auto_name.clone(), auto_about).child(
            switch("update-auto", auto_name, auto, cx).on_press(cx.listener(move |view, _, _, cx| {
                view.settings.update(cx, |settings, cx| settings.edit(|prefs| prefs.no_update_check = auto, cx));
            })),
        );
        v_flex().child(version).child(changelog).child(anchor(CHANNEL.anchor(), channels)).child(anchor(AUTO.anchor(), automatic))
    }
}

/// `unreached`: an offer known from before is shown with the feed's failure, as it is not fetched meanwhile.
fn state_text(status: &Status, current: &Version, unreached: bool, cx: &App) -> SharedString {
    let with = |key, version: &Version| tf(cx, key, &[("version", Arg::Str(&version.to_string()))]);
    match status {
        Status::Available(version) if unreached => with(key::UPDATE_STATE_AVAILABLE_UNREACHED, version),
        Status::Idle => with(key::UPDATE_STATE_IDLE, current),
        Status::Current => with(key::UPDATE_STATE_CURRENT, current),
        Status::Skipped(version) => with(key::UPDATE_STATE_SKIPPED, version),
        Status::Checking => t(cx, key::UPDATE_STATE_CHECKING),
        Status::Available(version) => with(key::UPDATE_STATE_AVAILABLE, version),
        Status::Downloading(version) => with(key::UPDATE_STATE_DOWNLOADING, version),
        Status::Ready(version) => with(key::UPDATE_STATE_READY, version),
        Status::CheckFailed => t(cx, key::UPDATE_CHECK_FAILED),
        Status::InstallFailed => t(cx, key::UPDATE_INSTALL_FAILED),
    }
}
