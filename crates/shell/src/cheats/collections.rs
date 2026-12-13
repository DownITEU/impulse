//! Collections: named sets of mods with their values, a chip each over the cheat list. A click sets the
//! running trainer to one, or turns its mods off when all are on; a right click edits or deletes it.

use client::{
    library::GameId,
    profile::{COLLECTIONS_LIMIT, Collection, NAME_LENGTH, Values},
    trainer::Sheet,
};
use gpui_kit::{
    App, Context, Div, Entity, EventEmitter, IntoElement, Render, Role as Aria, SharedString, Subscription, Toggled, Window,
    component::{
        h_flex,
        input::{InputEvent, InputState},
        scroll::ScrollableElement,
        v_flex,
    },
    prelude::*,
    px,
};

use i18n::{Arg, Key};
use tweak_ui::{
    Role, Text, tokens,
    widgets::{
        DialogHandle, Item, Press, Size, Variant, WithTip, button, context_menu, dialog, eyebrow, icon, icon_button, pressable, text,
        text_field, tip,
    },
};

use super::{CheatList, EditorClosed, Menu};
use crate::{
    trainer::Trainers,
    ui::{
        assets::Icon,
        dialog::{Kept, headed, show},
        input::input,
        key,
        text::{t, tf},
    },
};

/// By the key `games.json` keeps; an unknown key shows the first.
const ICONS: [(&str, Icon); 12] = [
    ("swords", Icon::Swords),
    ("shield", Icon::Shield),
    ("heart", Icon::Heart),
    ("zap", Icon::Zap),
    ("skull", Icon::Skull),
    ("crosshair", Icon::Crosshair),
    ("flame", Icon::Flame),
    ("gem", Icon::Gem),
    ("coins", Icon::Coins),
    ("rocket", Icon::Rocket),
    ("ghost", Icon::Ghost),
    ("crown", Icon::Crown),
];
pub const DEFAULT_ICON: &str = ICONS[0].0;
const TILE: f32 = 44.;

fn listed(key: &str) -> (&'static str, Icon) {
    *ICONS.iter().find(|(known, _)| *known == key).unwrap_or(&ICONS[0])
}

impl CheatList {
    pub(super) fn collections_bar(&self, game: &GameId, sheet: &Sheet, running: bool, cx: &Context<Self>) -> Div {
        let tk = tokens(cx);
        let collections = &self.trainers.read(cx).trainer_profile(game).collections;
        // A new one is made of the mods that are on.
        let addable = running && sheet.active() > 0 && collections.len() < COLLECTIONS_LIMIT;
        let add_tip = t(cx, key::CHEATS_COLLECT_TIP);
        let chips = collections
            .iter()
            .enumerate()
            .map(|(at, collection)| self.chip(at, collection, running, running && sheet.holds(&collection.mods), cx));
        h_flex()
            .h(px(40.))
            .flex_none()
            .pl(tk.u(3.5))
            .pr(tk.u(1.5))
            .gap(tk.u(2.))
            .child(
                h_flex()
                    .id("collections")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .gap(tk.u(1.5))
                    .when(collections.is_empty(), |bar| {
                        bar.child(text(Text::Meta, t(cx, key::CHEATS_COLLECTIONS_EMPTY), cx).text_color(tk.color.text_4))
                    })
                    .children(chips)
                    // The kit's scroller: inside the pane's, a plain one never gets the wheel.
                    .overflow_x_scrollbar(),
            )
            .child(
                icon_button("collection-add", t(cx, key::CHEATS_NEW_COLLECTION), icon(Icon::Plus.path(), 13., tk.color.text_3), 28., cx)
                    .on_press_unless(!addable, cx.listener(|list, _, window, cx| list.edit_collection(None, window, cx)))
                    .tip(tip(add_tip)),
            )
    }

    fn chip(&self, at: usize, collection: &Collection, running: bool, on: bool, cx: &Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let (variant, role) = if on { (Variant::Soft, Role::Accent) } else { (Variant::Outline, Role::Neutral) };
        let ink = match (on, running) {
            (true, _) => tk.color.accent.ink,
            (false, true) => tk.color.text_2,
            (false, false) => tk.color.text_3,
        };
        let menu = Menu::Collection(at);
        let chip = pressable(("collection", at), collection.name.clone(), variant, role, Size::Sm, cx)
            .px(tk.u(2.25))
            .gap(tk.u(1.75))
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .text_color(ink)
            .when(!running, |chip| chip.cursor_default().no_hover())
            .when(running, |chip| chip.on_press(cx.listener(move |list, _, _, cx| list.toggle_collection(at, cx))))
            .child(icon(listed(&collection.icon).1.path(), 13., ink))
            .child(text(Text::Tag, collection.name.clone(), cx));
        let (list, opened) = (cx.weak_entity(), cx.weak_entity());
        let pick = move |item: usize, window: &mut Window, cx: &mut App| {
            list.update(cx, |list, cx| match item {
                0 => list.edit_collection(Some(at), window, cx),
                _ => list.delete_collection(at, cx),
            })
            .ok();
        };
        let on_open = move |open: bool, _: &mut Window, cx: &mut App| {
            opened
                .update(cx, |list, cx| {
                    // A close that comes after another chip's menu opened must not take that one down.
                    if open || list.menu == Some(menu) {
                        list.menu = open.then_some(menu);
                        cx.notify();
                    }
                })
                .ok();
        };
        let items = [
            Item::new(t(cx, key::CHEATS_EDIT)).icon(Icon::Edit.path()),
            Item::new(t(cx, key::CHEATS_DELETE)).icon(Icon::Trash.path()).danger(),
        ];
        context_menu(collection.name.clone(), chip, items, pick).open(self.menu == Some(menu), on_open)
    }

    fn toggle_collection(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(game) = self.selected(cx) else { return };
        self.runs.update(cx, |runs, cx| runs.toggle_collection(&game, at, cx));
    }

    fn delete_collection(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(game) = self.selected(cx) else { return };
        self.trainers.update(cx, |trainers, cx| trainers.delete_collection(&game, at, cx));
    }

    /// Opens the editor on the collection at `at`, or on a new one of the mods that are on.
    fn edit_collection(&mut self, at: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(game) = self.selected(cx) else { return };
        let trainers = self.trainers.read(cx);
        let changed = at.and_then(|at| trainers.trainer_profile(&game).collections.get(at));
        let was = changed.cloned();
        let (title, key, mods) = match (changed, at) {
            (Some(collection), _) => (collection.name.clone(), listed(&collection.icon).0, collection.mods.clone()),
            (None, None) => (String::new(), DEFAULT_ICON, trainers.sheet(&game).map(Sheet::live_values).unwrap_or_default()),
            (None, Some(_)) => return,
        };
        if mods.is_empty() {
            return;
        }
        let trainers = self.trainers.clone();
        let editor = cx.new(|cx| CollectionEditor::new(trainers, game, was, mods, key, title, window, cx));
        cx.subscribe(&editor, |list, _, _: &EditorClosed, cx| {
            list.editor = None;
            cx.emit(EditorClosed);
            cx.notify();
        })
        .detach();
        editor.update(cx, |editor, cx| editor.open(window, cx));
        self.editor = Some(editor);
        cx.notify();
    }
}

/// The dialog that names a collection and picks its icon.
pub struct CollectionEditor {
    trainers: Entity<Trainers>,
    game: GameId,
    /// The collection being changed; `None` makes one of `mods`.
    was: Option<Collection>,
    mods: Values,
    icon: &'static str,
    name: Entity<InputState>,
    dialog: Option<DialogHandle>,
    // Typing, and the placeholder's language.
    _typed: Subscription,
}

impl EventEmitter<EditorClosed> for CollectionEditor {}

impl CollectionEditor {
    #[expect(clippy::too_many_arguments, reason = "the collection's game, old self, mods, icon and name")]
    fn new(
        trainers: Entity<Trainers>,
        game: GameId,
        was: Option<Collection>,
        mods: Values,
        icon: &'static str,
        title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (name, relabel) = input(key::CHEATS_NAME_FIELD, window, cx);
        name.update(cx, |name, cx| {
            name.set_value(title, window, cx);
            name.set_validator(|text, _| text.chars().count() <= NAME_LENGTH, cx);
        });
        let typed = cx.subscribe_in(&name, window, |editor, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => editor.keep(window, cx),
            _ => cx.notify(),
        });
        let typed = Subscription::join(typed, relabel);
        Self { trainers, game, was, mods, icon, name, dialog: None, _typed: typed }
    }

    /// Opens the dialog; `EditorClosed` is sent however it ends.
    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (view, closed) = (cx.entity(), cx.weak_entity());
        let editor = dialog(t(cx, self.title()), move |handle, _, cx| {
            let title = view.read(cx).title();
            // Six tiles across, inside the padding and the borders.
            let tk = tokens(cx);
            let (gap, pad) = (f32::from(tk.u(2.)), f32::from(tk.u(4.)) * 2. + 2.);
            headed(t(cx, title), 6. * TILE + 5. * gap + pad, Some(handle), view.clone(), cx)
        })
        .on_close(move |_, cx| {
            closed.update(cx, |_, cx| cx.emit(EditorClosed)).ok();
        });
        self.dialog = show(editor, window, cx);
        // After the dialog took the focus for its card.
        self.name.update(cx, |name, cx| {
            name.focus(window, cx);
            name.select_all(window, cx);
        });
    }

    fn title(&self) -> Key {
        if self.was.is_some() { key::CHEATS_EDIT_COLLECTION } else { key::CHEATS_NEW_COLLECTION }
    }

    fn keep(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(collection) = Collection::new(&self.name.read(cx).value(), self.icon, self.mods.clone()) else { return };
        let (game, was) = (self.game.clone(), self.was.clone());
        self.trainers.update(cx, |trainers, cx| trainers.keep_collection(&game, was.as_ref(), collection, cx));
        self.close(window, cx);
    }

    pub(super) fn close(&self, window: &mut Window, cx: &mut App) {
        self.dialog.close(window, cx);
    }
}

impl Render for CollectionEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let named = !self.name.read(cx).value().trim().is_empty();
        let tiles = ICONS.map(|(key, glyph)| {
            let current = key == self.icon;
            let (variant, role, glyph_color) = match current {
                true => (Variant::Soft, Role::Accent, tk.color.accent.ink),
                false => (Variant::Outline, Role::Neutral, tk.color.text_3),
            };
            pressable(key, key, variant, role, Size::Lg, cx)
                .role(Aria::RadioButton)
                .aria_toggled(if current { Toggled::True } else { Toggled::False })
                .size(px(TILE))
                .px_0()
                .child(icon(glyph.path(), 18., glyph_color))
                .on_press(cx.listener(move |editor, _, window, cx| {
                    editor.icon = key;
                    // Enter keeps saving from the field.
                    editor.name.update(cx, |name, cx| name.focus(window, cx));
                    cx.notify();
                }))
        });
        let field = text_field(&self.name, t(cx, key::CHEATS_NAME));
        let buttons = h_flex()
            .gap(tk.u(2.))
            .child(
                button("collection-cancel", t(cx, key::CHEATS_CANCEL), Variant::Outline, Role::Neutral, Size::Md, cx)
                    .on_press(cx.listener(|editor, _, window, cx| editor.close(window, cx))),
            )
            .child(
                button("collection-save", t(cx, key::CHEATS_SAVE), Variant::Solid, Role::Accent, Size::Md, cx)
                    .on_press_unless(!named, cx.listener(|editor, _, window, cx| editor.keep(window, cx))),
            );
        let count = self.mods.len();
        let padded = format!("{count:02}");
        let mods = tf(cx, key::CHEATS_COLLECTION_MODS, &[("mods", Arg::Str(&padded)), ("count", Arg::Num(count as f64))]);
        v_flex()
            .p(tk.u(4.))
            .gap(tk.u(4.))
            .child(part(t(cx, key::CHEATS_NAME), cx).child(field))
            .child(part(t(cx, key::CHEATS_ICON), cx).child(h_flex().flex_wrap().gap(tk.u(2.)).children(tiles)))
            .child(h_flex().justify_between().child(text(Text::Meta, mods, cx).text_color(tk.color.text_4)).child(buttons))
    }
}

fn part(caption: SharedString, cx: &App) -> Div {
    v_flex().gap(tokens(cx).u(2.)).child(eyebrow(caption, cx))
}
