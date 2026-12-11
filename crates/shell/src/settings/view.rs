//! The SETTINGS dialog: its tabs, APPEARANCE (`appearance.rs`), SOURCES and APP here; the others are views of their own slices.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, AnyView, App, Context, Div, Entity, EventEmitter, IntoElement, Render, SharedString, Window,
    component::{h_flex, input::InputState, scroll::ScrollableElement},
    div,
    prelude::*,
    px,
};
use i18n::Key;
use tweak_ui::{
    Role, Text, tokens,
    widgets::{DialogHandle, Shade, WithTip, badge, clipped, dialog, hint, icon, switch, tabs, text, tip},
};

use super::{Folders, Prefs, Settings, Shown, fonts::Face, look_fields::LookFields};
use crate::engines::Engines;
use crate::ui::{
    assets::Icon,
    dialog::{Kept, headed, show},
    key,
    text::t,
};
use client::looks::Refused;

#[derive(Clone, Copy, PartialEq)]
pub enum Tab {
    Appearance,
    Sources,
    Overlay,
    Hotkeys,
    Sounds,
    App,
    Resources,
    Sync,
    Plugins,
    About,
}

const TABS: [(Key, Tab); 10] = [
    (key::SETTINGS_APPEARANCE, Tab::Appearance),
    (key::SETTINGS_SOURCES, Tab::Sources),
    (key::SETTINGS_OVERLAY, Tab::Overlay),
    (key::SETTINGS_HOTKEYS, Tab::Hotkeys),
    (key::SETTINGS_SOUNDS, Tab::Sounds),
    (key::SETTINGS_APP, Tab::App),
    (key::SETTINGS_RESOURCES, Tab::Resources),
    (key::SETTINGS_SYNC, Tab::Sync),
    (key::SETTINGS_PLUGINS, Tab::Plugins),
    (key::SETTINGS_ABOUT, Tab::About),
];

/// The dialog's open list: a folder row's picks, the languages, the stages or a font picker's families.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Menu {
    Folder(usize),
    Language,
    Stage,
    Font(Face),
}

/// Which folds of the APPEARANCE tab are open.
#[derive(Default)]
pub(super) struct Folds {
    pub details: bool,
    pub color: bool,
    pub advanced: bool,
}

/// What opens a dialog of another slice, given from above.
type Opener = dyn Fn(&mut Window, &mut App);

/// The tabs other slices draw.
pub struct Tabs {
    pub overlay: AnyView,
    pub hotkeys: AnyView,
    pub sounds: AnyView,
    pub resources: AnyView,
    pub sync: AnyView,
    pub plugins: AnyView,
    pub about: AnyView,
    /// Under Sources: the tables imported.
    pub tables: AnyView,
}

/// The dialog at most, a narrower or shorter window shrinks it.
const SIZE: (f32, f32) = (1032., 718.);
/// A page's widest: a row's name and its control stay in one glance.
const PAGE: f32 = 760.;

/// The dialog opened or showed another tab: what it shows may be read again.
pub struct Looked;

pub struct SettingsView {
    pub(super) settings: Entity<Settings>,
    pub(super) folders: Entity<Folders>,
    pub(super) engines: Entity<Engines>,
    // The folder rows' path fields, one per row of `folders`.
    pub(super) fields: Vec<Entity<InputState>>,
    pub(super) look_fields: LookFields,
    pub(super) menu: Option<Menu>,
    /// Why the last look was not saved or renamed.
    pub(super) refused: Option<Refused>,
    /// The id of the saved look whose name is being edited.
    pub(super) renaming: Option<u32>,
    pub(super) folds: Folds,
    tabs: Tabs,
    tab: Tab,
    dialog: Option<DialogHandle>,
    /// Opens the components dialog over this one.
    pub(super) setup: Rc<Opener>,
}

impl EventEmitter<Looked> for SettingsView {}

impl SettingsView {
    pub fn new(
        settings: Entity<Settings>,
        folders: Entity<Folders>,
        engines: Entity<Engines>,
        tabs: Tabs,
        setup: impl Fn(&mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        cx.observe(&folders, |_, _, cx| cx.notify()).detach();
        cx.observe(&engines, |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(&folders, window, |view, folders, &Shown(at), window, cx| view.folder_shown(folders, at, window, cx)).detach();
        let look_fields = LookFields::new(window, cx);
        let view = Self {
            settings,
            folders,
            engines,
            fields: Vec::new(),
            look_fields,
            menu: None,
            refused: None,
            renaming: None,
            folds: Folds::default(),
            tabs,
            tab: Tab::Appearance,
            dialog: None,
            setup: Rc::new(setup),
        };
        view.fields_follow(window, cx);
        view
    }

    pub fn is_open(&self, cx: &App) -> bool {
        self.dialog.is_open(cx)
    }

    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_open(cx) {
            return;
        }
        // What the last look left open or refused is cleared as the next opens: the card drew it through its exit.
        (self.menu, self.refused, self.renaming) = (None, None, None);
        let view = cx.entity();
        let card = move |handle: &DialogHandle, _: &mut Window, cx: &mut App| {
            headed(t(cx, key::SETTINGS), SIZE.0, Some(handle), view.clone(), cx).h(px(SIZE.1)).max_h_full()
        };
        self.dialog = show(dialog(t(cx, key::SETTINGS), card), window, cx);
        // An update may have installed a newer version since the last look.
        self.folders.update(cx, |folders, cx| folders.scan(cx));
        self.fields_follow(window, cx);
        cx.emit(Looked);
        cx.notify();
    }

    pub fn open_at(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        self.tab = tab;
        self.open(window, cx);
        cx.notify();
    }

    pub fn close(&self, window: &mut Window, cx: &mut App) {
        self.dialog.close(window, cx);
    }

    pub(super) fn edit_prefs(&self, change: impl FnOnce(&mut Prefs), cx: &mut App) {
        self.settings.update(cx, |settings, cx| settings.edit(change, cx));
    }

    fn tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let at = TABS.iter().position(|&(_, tab)| tab == self.tab).unwrap_or_default();
        let plugins = TABS.iter().position(|&(_, tab)| tab == Tab::Plugins).unwrap_or_default();
        let (alpha, view) = (t(cx, key::ALPHA), cx.weak_entity());
        let strip = tabs("settings-tabs", t(cx, key::SETTINGS), TABS.map(|(name, _)| t(cx, name)), at, move |at, _, cx| {
            view.update(cx, |view, cx| {
                view.tab = TABS[at].1;
                cx.emit(Looked);
                cx.notify();
            })
            .ok();
        })
        .compact()
        .badge(plugins, alpha.clone(), badge(alpha, Role::Warning));
        div().flex_none().px(tokens(cx).u(2.)).child(strip)
    }

    /// Where each source's files are, and the components the catalog's trainers need.
    fn sources(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .child(self.engine_rows(cx))
            .children(self.folder_rows(cx))
            .child(self.setup_row(cx).border_b_0())
            .child(self.tabs.tables.clone())
    }

    fn app(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let language = self.language_row(cx);
        let prefs = self.settings.read(cx).prefs();
        let (close_to_tray, hidden, ask_unconfirmed) = (!prefs.quit_on_close, prefs.hide_from_capture, !prefs.skip_unconfirmed_warning);
        let in_game = prefs.overlay_in_game() || client::wine();
        let toggle = |id: &'static str, name: Key, about: Key, note: Option<Key>, on: bool, set: fn(&mut Prefs, bool)| {
            noted(t(cx, name), t(cx, about), note.map(|note| t(cx, note)), cx).child(
                switch(id, t(cx, name), on, cx).on_press(cx.listener(move |view, _, _, cx| view.edit_prefs(|prefs| set(prefs, !on), cx))),
            )
        };
        // The in-game overlay is drawn in the game's own picture, which a capture takes whole.
        let inside = in_game.then_some(key::HIDE_FROM_CAPTURE_INSIDE);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(language)
            .child(toggle("close-to-tray", key::CLOSE_TO_TRAY, key::CLOSE_TO_TRAY_HINT, None, close_to_tray, |p, on| p.quit_on_close = !on))
            // On until ALWAYS PLAY was pressed in the question itself.
            .child(toggle("unconfirmed-ask", key::RUN_UNCONFIRMED_ASK, key::RUN_UNCONFIRMED_ASK_HINT, None, ask_unconfirmed, |p, on| {
                p.skip_unconfirmed_warning = !on
            }))
            .child(
                toggle("hide-from-capture", key::HIDE_FROM_CAPTURE, key::HIDE_FROM_CAPTURE_HINT, inside, hidden, |p, on| {
                    p.hide_from_capture = on
                })
                .border_b_0(),
            )
    }
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let page = div().flex().flex_col().w_full().max_w(px(PAGE)).px(tk.u(9.)).pt(tk.u(3.)).pb(tk.u(7.));
        div().flex().flex_col().flex_1().min_h_0().child(self.tabs(cx)).child(
            div().id("settings-page").flex_1().min_h_0().overflow_y_scrollbar().child(page.child(match self.tab {
                Tab::Appearance => self.appearance(cx).into_any_element(),
                Tab::Sources => self.sources(cx).into_any_element(),
                Tab::Overlay => self.tabs.overlay.clone().into_any_element(),
                Tab::Hotkeys => self.tabs.hotkeys.clone().into_any_element(),
                Tab::Sounds => self.tabs.sounds.clone().into_any_element(),
                Tab::App => self.app(cx).into_any_element(),
                Tab::Resources => self.tabs.resources.clone().into_any_element(),
                Tab::Sync => self.tabs.sync.clone().into_any_element(),
                Tab::Plugins => self.tabs.plugins.clone().into_any_element(),
                Tab::About => self.tabs.about.clone().into_any_element(),
            })),
        )
    }
}

/// A setting's name over what it does (none: no line).
pub fn label(title: impl Into<SharedString>, about: impl Into<SharedString>, cx: &App) -> Div {
    described(title, about.into(), None, false, None, cx)
}

/// `note`: a yellow (i) after the name, the text in its tip.
/// `cut`: the hint stays on one line, cut where the box ends, its whole in a tip.
/// `after`: a mark of the caller's after the name and the note.
fn described(
    title: impl Into<SharedString>,
    about: SharedString,
    note: Option<SharedString>,
    cut: bool,
    after: Option<AnyElement>,
    cx: &App,
) -> Div {
    let tk = tokens(cx);
    // Ids of their own: a tab's rows share one id scope, and a tip is keyed by its id.
    let note = note.map(|note| div().id(note.clone()).child(icon(Icon::Info.path(), 13., tk.color.warning.ink)).tip(tip(note)));
    let title = text(Text::Label, title, cx).text_color(tk.color.text_1);
    let label = div().flex().flex_col().gap(px(3.)).child(h_flex().gap(tk.u(1.5)).child(title).children(note).children(after));
    if about.is_empty() {
        return label;
    }
    let about = match cut {
        true => clipped(about.clone(), Text::Hint, about).text_color(tk.color.text_3).into_any_element(),
        false => hint(about, cx).into_any_element(),
    };
    label.child(about)
}

/// A setting's row: the control the caller adds keeps its width; the hint takes one line. Without one the row is tighter.
pub fn row(title: impl Into<SharedString>, about: impl Into<SharedString>, cx: &App) -> Div {
    noted(title, about, None, cx)
}

/// A `row` whose name carries a note: what matters to some of its users only.
pub fn noted(title: impl Into<SharedString>, about: impl Into<SharedString>, note: Option<SharedString>, cx: &App) -> Div {
    let tk = tokens(cx);
    let about = about.into();
    let (least, pad) = if about.is_empty() { (0., 1.) } else { (56., 2.5) };
    div()
        .flex()
        .items_center()
        .min_h(px(least))
        .py(tk.u(pad))
        .gap(tk.u(4.))
        .border_b_1()
        .border_color(tk.color.stroke_1)
        .child(described(title, about, note, true, None, cx).flex_1().min_w_0())
}

/// A store's row: its mark, name, what it holds and its size; the caller adds the action.
pub fn entry(mark: Option<Shade>, title: SharedString, about: SharedString, size: SharedString, cx: &App) -> Div {
    entry_with(mark, title, about, size, None, cx)
}

/// `entry` with a tag after the name: what the store's content is in.
pub fn entry_with(
    mark: Option<Shade>,
    title: SharedString,
    about: SharedString,
    size: SharedString,
    tag: Option<AnyElement>,
    cx: &App,
) -> Div {
    let tk = tokens(cx);
    h_flex()
        .min_h(px(52.))
        .gap(tk.u(3.))
        .border_b_1()
        .border_color(tk.color.stroke_1)
        .children(mark.map(|mark| mark.square(10.)))
        .child(described(title, about, None, false, tag, cx).flex_1().min_w_0())
        .child(text(Text::Code, size, cx).text_color(tk.color.text_1))
}
