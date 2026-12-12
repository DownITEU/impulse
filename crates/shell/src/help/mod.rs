//! HELP: the tours the kit's runner plays over the window and the answers, found in one dialog; the onboarding tour
//! runs by itself once on a fresh install, the map's from the map.

mod guide;
mod tours;
mod view;

use gpui_kit::{App, AppContext, Context, Deferred, Entity, Subscription, Window, component::input::InputState};
use tweak_ui::{
    tour::{Tour, Tours},
    widgets::{DialogHandle, Dialogs},
};

use crate::{
    settings::Settings,
    ui::{
        dialog::{Kept, listed, show},
        input::filter_input,
        key,
    },
};
pub use guide::Bridge;

pub struct Help {
    tours: Entity<Tours>,
    settings: Entity<Settings>,
    /// A fresh install whose onboarding has not run.
    onboard: bool,
    open: Option<Open>,
    dialog: Option<DialogHandle>,
}

/// The dialog's state while it is up.
struct Open {
    filter: Entity<InputState>,
    /// The answer unfolded, by its place in `ANSWERS`.
    unfolded: Option<usize>,
    _typed: Subscription,
}

impl Help {
    pub fn new(bridge: Bridge, settings: Entity<Settings>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let tours = cx.new(|cx| Tours::new(bridge, window, cx));
        // Whoever reads `touring` observes HELP.
        cx.observe(&tours, |_, _, cx| cx.notify()).detach();
        let onboard = settings.read(cx).first_start();
        Self { tours, settings, onboard, open: None, dialog: None }
    }

    /// The runner, over everything the window draws.
    pub fn layer(help: &Entity<Self>, cx: &App) -> Deferred {
        Tours::layer(&help.read(cx).tours)
    }

    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.is_open(cx) {
            return;
        }
        let (filter, typed) = filter_input(key::HELP_FILTER, window, cx);
        self.open = Some(Open { filter, unfolded: None, _typed: typed });
        self.dialog = show(listed(key::HELP, 560., cx.entity(), cx), window, cx);
    }

    /// The startup notices are gone: a fresh install's onboarding runs, once, with no way out but its end.
    pub fn onboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.onboard) {
            self.close(window, cx);
            self.tours.update(cx, |runner, cx| runner.start_required(&tours::ONBOARDING, cx));
        }
    }

    /// The map's tour, over the big map shown. Not `asked`, it runs once (`Prefs::map_tour_seen`) and waits while the
    /// onboarding is due, a tour runs or a dialog is up.
    pub fn map_tour(&mut self, asked: bool, window: &mut Window, cx: &mut Context<Self>) {
        let seen = self.settings.read(cx).prefs().map_tour_seen;
        let busy = self.onboard || self.touring(cx) || Dialogs::of(window, cx).is_some_and(|dialogs| dialogs.any_open(cx));
        if !asked && (seen || busy) {
            return;
        }
        self.start(&tours::MAP_TOUR, window, cx);
        if !seen {
            self.settings.update(cx, |settings, cx| settings.edit(|prefs| prefs.map_tour_seen = true, cx));
        }
    }

    pub fn close(&self, window: &mut Window, cx: &mut App) {
        if let Some(dialog) = &self.dialog {
            dialog.close(window, cx);
        }
    }

    /// A tour covers the page: the page's shortcuts stay shut.
    pub fn touring(&self, cx: &App) -> bool {
        self.tours.read(cx).is_running()
    }

    /// The user went where no tour follows: over the game.
    pub fn exit(&mut self, cx: &mut Context<Self>) {
        self.tours.update(cx, |tours, cx| tours.exit(cx));
    }

    fn start(&mut self, tour: &'static Tour, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
        self.tours.update(cx, |tours, cx| tours.start(tour, cx));
    }
}
