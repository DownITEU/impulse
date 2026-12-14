//! The open game's hero: its art and title (`banner`), and the bar of the run's button and the game's actions, which
//! stays over the pane while the page scrolls (`pinned`).

use client::library::sources::Entry;
use client::{
    library::{Game, GameId, Support},
    profile::OverlayMode,
};
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, Hsla, IntoElement, ObjectFit, Render, ScrollHandle, SharedString, Stateful, Window, base::Align,
    component::h_flex, div, image_cache, img, linear_color_stop, linear_gradient, prelude::*, px, retain_all,
};
use i18n::{Arg, Key};
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Dropdown, Edge, MenuEvent, Press, Size, Variant, WithTip, bar, icon, pressable, pressable_on_media, tabs, text, tip},
};

use crate::{
    engines::Engines,
    hotkeys::Hotkeys,
    library::{GamePicker, Library, LibraryEvent, pick_source, source_options, version_rows},
    overlay::{InGame, Layer, overlay_hotkey},
    run::{Ask, RunEvent, Runs, run_button},
    settings::Settings,
    trainer::{Trainers, title},
    ui::{
        art,
        assets::Icon,
        key,
        text::{t, text as said, tf},
    },
};
use model::Image;

/// The bar over the banner: the run's button and the game's actions.
pub struct Hero {
    library: Entity<Library>,
    trainers: Entity<Trainers>,
    runs: Entity<Runs>,
    ask: Entity<Ask>,
    layer: Entity<Layer>,
    picker: Entity<GamePicker>,
    settings: Entity<Settings>,
    engines: Entity<Engines>,
    hotkeys: Entity<Hotkeys>,
    /// The sources menu is open.
    menu: bool,
    /// The bar's sideways scroll, once it is wider than the pane.
    scroll: ScrollHandle,
}

impl Hero {
    #[expect(clippy::too_many_arguments, reason = "the slices the hero draws")]
    pub fn new(
        library: Entity<Library>,
        trainers: Entity<Trainers>,
        runs: Entity<Runs>,
        ask: Entity<Ask>,
        layer: Entity<Layer>,
        picker: Entity<GamePicker>,
        settings: Entity<Settings>,
        engines: Entity<Engines>,
        hotkeys: Entity<Hotkeys>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&engines, |_, _, cx| cx.notify()).detach();
        cx.observe(&library, |_, _, cx| cx.notify()).detach();
        // A menu is the open game's: another game (the panel may open one) closes it.
        cx.subscribe(&library, |hero, _, event: &LibraryEvent, cx| {
            if matches!(event, LibraryEvent::Opened) {
                hero.close(cx);
            }
        })
        .detach();
        cx.observe(&trainers, |_, _, cx| cx.notify()).detach();
        cx.observe(&runs, |_, _, cx| cx.notify()).detach();
        cx.observe(&layer, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&runs, |hero, _, event: &RunEvent, cx| {
            if !hero.menu || !matches!(event, RunEvent::Ended | RunEvent::Failed) {
                return;
            }
            let library = hero.library.read(cx);
            if let Some(game) = library.opened().filter(|game| game.location().is_some())
                && source_options(library, game, false).at(&Entry::Version).is_some()
            {
                hero.trainers.update(cx, |trainers, cx| trainers.load_releases(cx));
            }
        })
        .detach();
        Self { library, trainers, runs, ask, layer, picker, settings, engines, hotkeys, menu: false, scroll: ScrollHandle::new() }
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.menu = false;
        cx.notify();
    }

    /// ADD GAME: GET ON each store of the title, then the executable by hand, as the catalog record open.
    fn add_game(&self, game: &Game, cx: &Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let get = game.stores.iter().map(|(store, _)| tf(cx, key::PAGE_GET_ON, &[("store", Arg::Str(store))]));
        let options: Vec<SharedString> = get.chain([t(cx, key::PAGE_ADD_MANUALLY)]).collect();
        let caption = t(cx, key::PAGE_ADD_GAME);
        let trigger = pressable("add-game", caption.clone(), Variant::Solid, Role::Accent, Size::Lg, cx)
            .child(icon(Icon::Plus.path(), 13., tk.color.accent.fg))
            .child(caption.clone());
        let hero = cx.weak_entity();
        let on_event = move |event, window: &mut Window, cx: &mut App| {
            hero.update(cx, |hero, cx| {
                match event {
                    MenuEvent::Pick(at) => {
                        hero.menu = false;
                        if let Some(game) = hero.library.read(cx).opened().cloned() {
                            // Only a game not installed, with its record, has this menu.
                            match (game.stores.get(at), game.record_id().cloned()) {
                                (Some((_, link)), _) => cx.open_url(link),
                                (None, Some(record)) => hero.picker.update(cx, |picker, cx| picker.add_to(record, window, cx)),
                                (None, None) => {}
                            }
                        }
                    }
                    MenuEvent::Open(open) => hero.menu = open,
                    MenuEvent::PickIn(..) => {}
                }
                cx.notify();
            })
            .ok();
        };
        let mut menu = Dropdown::new(move |_| trigger, caption, options, usize::MAX, on_event).commands().align(Align::End).width(px(MENU));
        for at in 0..game.stores.len() {
            menu = menu.icon(at, Icon::External.path());
        }
        menu.icon(game.stores.len(), Icon::FilePlus.path()).open(self.menu)
    }

    /// The art lies behind the actions: an outline needs the page under it.
    fn covered(&self, game: &Game, cx: &App) -> bool {
        game.hero.is_some() && !self.settings.read(cx).prefs().no_banner
    }

    /// A catalog game has ADD GAME and the star only: no run, folder or source.
    fn actions(&self, game: &Game, cx: &Context<Self>) -> Div {
        let tk = tokens(cx);
        let covered = self.covered(game, cx);
        let running = self.runs.read(cx).is_live(&game.id);
        let favorite = self.trainers.read(cx).game_profile(&game.id).favorite;
        let id = game.id.clone();
        let star_label = t(cx, if favorite { key::PAGE_UNSTAR } else { key::PAGE_STAR });
        let star = action_icon(
            "favorite",
            star_label.clone(),
            if favorite { Icon::StarFill } else { Icon::Star },
            16.,
            if favorite { tk.color.accent.ink } else { tk.color.text_3 },
            covered,
            cx,
        )
        .on_press(cx.listener(move |hero, _, _, cx| {
            hero.trainers.update(cx, |trainers, cx| trainers.toggle_favorite(&id, cx));
        }))
        .tip(tip(star_label));
        let bar = h_flex().relative().justify_end().gap(tk.u(2.));
        let Some(location) = game.location().map(std::path::Path::to_owned) else {
            return bar.child(self.add_game(game, cx)).child(star);
        };
        let layer = self.layer.clone();
        let overlay_label = t(cx, key::PAGE_OVERLAY);
        let folder_label = t(cx, key::PAGE_FOLDER);
        bar.child(run_button(&self.runs, &self.ask, game, covered, cx))
            // Over the running game; the mode and the hotkey are in Settings.
            .when(running && !self.layer.read(cx).off(cx), |bar| {
                bar.child(
                    pressable_on_media(covered, "overlay", overlay_label.clone(), Variant::Outline, Role::Neutral, Size::Lg, cx)
                        .on_press(move |_, _, cx| layer.read(cx).toggle())
                        .child(icon(Icon::Layers.path(), 14., tk.color.text_1))
                        .child(overlay_label)
                        .child(text(Text::Label, overlay_hotkey(self.layer.read(cx)), cx).text_color(tk.color.text_4)),
                )
            })
            .child(star)
            .child(
                action_icon("folder", folder_label.clone(), Icon::Folder, 15., tk.color.text_3, covered, cx)
                    .on_press(move |_, _, cx| cx.open_with_system(&location))
                    .tip(tip(folder_label)),
            )
            .when_some(game.page.clone(), |bar, (launcher, uri)| {
                let label = tf(cx, key::PAGE_LAUNCHER, &[("launcher", Arg::Str(launcher))]);
                bar.child(
                    action_icon("launcher", label.clone(), Icon::External, 15., tk.color.text_3, covered, cx)
                        .on_press(move |_, _, cx| cx.open_url(&uri))
                        .tip(tip(label)),
                )
            })
            .child(self.more(game, covered, cx))
    }

    /// `⋯`: the game's group (its sources, its overlay mode and hotkeys) then the engine in use's, unless a run holds its
    /// install: then its overlay mode and hotkeys alone.
    fn more(&self, game: &Game, covered: bool, cx: &Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let trainers = self.trainers.read(cx);
        let held = self.runs.read(cx).holds(&game.id);
        let source = source_options(self.library.read(cx), game, held);
        let (overlay, version, hotkeys) = (source.at(&Entry::Overlay), source.at(&Entry::Version), source.at(&Entry::Hotkeys));
        let (options, current, engine) = (source.options(cx), source.current, source.engine);
        let releases_of = match trainers.releases(game) {
            Some(client::Load::Ready(_)) if self.menu && version.is_some() => game.offer().map(|offer| offer.id.clone()),
            _ => None,
        };
        let label = t(cx, key::PAGE_SOURCE);
        let more = action_icon("source", label.clone(), Icon::More, 15., tk.color.text_3, covered, cx);
        // The rows drawn are this game's, as they were then: a run may have started or another game opened since.
        let id = game.id.clone();
        let hero = cx.weak_entity();
        let on_event = move |event, window: &mut Window, cx: &mut App| {
            hero.update(cx, |hero, cx| {
                match event {
                    MenuEvent::Pick(_) | MenuEvent::PickIn(..) if !hero.menu || hero.library.read(cx).open_id() != Some(&id) => return,
                    MenuEvent::Pick(at) => {
                        hero.menu = false;
                        if !hero.runs.read(cx).holds(&id)
                            && let Some(entry) = source.action(at)
                        {
                            pick_source(&hero.library, &hero.picker, id.clone(), entry.clone(), window, cx);
                        }
                    }
                    MenuEvent::PickIn(row, at) => {
                        hero.menu = false;
                        match source.action(row) {
                            Some(Entry::Overlay) => hero.set_overlay(&id, at, cx),
                            Some(Entry::Hotkeys) => hero.set_hotkeys(&id, at, cx),
                            Some(Entry::Version) => {
                                if let Some(trainer) = &releases_of {
                                    hero.trainers.update(cx, |trainers, cx| trainers.choose_release(&id, trainer, at, cx));
                                }
                            }
                            _ => {}
                        }
                    }
                    MenuEvent::Open(open) => {
                        hero.menu = open;
                        if open && version.is_some() {
                            hero.trainers.update(cx, |trainers, cx| trainers.load_releases(cx));
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        };
        let labels = options.iter().map(|(label, _)| label.clone());
        let mut menu = Dropdown::new(move |_| more, label.clone(), labels, current, on_event)
            .commands()
            .align(Align::End)
            .width(px(MENU))
            .open(self.menu);
        if !self.menu {
            return menu.tip(tip(label));
        }
        for (at, (_, icon)) in options.into_iter().enumerate() {
            menu = menu.icon(at, icon);
        }
        menu = menu.group(0, t(cx, key::PAGE_MENU_GAME), None);
        if !held && let Some((active, _)) = self.engines.read(cx).list().iter().find(|(on, _)| Some(&on.id) == game.engine.as_ref()) {
            menu = menu.group(engine, said(cx, &active.name), None);
        }
        if let Some(at) = version {
            let shown = trainers.sheet(&game.id).and_then(|sheet| sheet.version.as_deref());
            let (rows, current, caption) = version_rows(trainers.releases(game), shown, cx);
            menu = menu.branch_metas(at, rows, current).when_some(caption, |menu, value| menu.meta(at, value));
        }
        let profile = trainers.game_profile(&game.id);
        let summary = |caption, inherited| {
            let value = t(cx, caption);
            if inherited { tf(cx, key::PAGE_INHERITED, &[("value", Arg::Str(&value))]) } else { value }
        };
        if let Some(at) = overlay {
            let own = profile.overlay();
            let mode = InGame::preferred(own, self.settings.read(cx));
            let selected = overlay_modes().position(|(choice, _)| *choice == own);
            if let Some((_, caption)) = overlay_modes().find(|(choice, _)| *choice == Some(mode)) {
                menu = menu.meta(at, summary(*caption, own.is_none()));
            }
            menu = menu.branch(at, overlay_modes().map(|(_, caption)| t(cx, *caption)), selected);
        }
        if let Some(at) = hotkeys {
            let selected = HOTKEYS.iter().position(|(on, _)| *on == profile.hotkeys);
            let enabled = self.hotkeys.read(cx).enabled_for(&game.id, cx);
            let value = summary(if enabled { key::ON } else { key::OFF }, profile.hotkeys.is_none());
            menu = menu.meta(at, value).branch(at, HOTKEYS.iter().map(|(_, caption)| t(cx, *caption)), selected);
        }
        menu.tip(tip(label))
    }

    /// The `at`th of the menu's overlay modes for `game`.
    fn set_overlay(&self, game: &GameId, at: usize, cx: &mut App) {
        if let Some(&(mode, _)) = overlay_modes().nth(at) {
            self.trainers.update(cx, |trainers, cx| trainers.set_overlay(game, mode, cx));
        }
    }

    fn set_hotkeys(&self, game: &GameId, at: usize, cx: &mut App) {
        if let Some(&(on, _)) = HOTKEYS.get(at) {
            self.trainers.update(cx, |trainers, cx| trainers.set_hotkeys(game, on, cx));
        }
    }
}

/// The `⋯` menu's least width.
const MENU: f32 = 300.;
/// The bar's room above and below its controls, in units: the pinned strip's height counts it.
const BAR_PAD: f32 = 4.;

/// The game's own overlay mode: the OVERLAY tab's, IN-GAME, OVER THE GAME, OFF.
const OVERLAY_MODES: [(Option<OverlayMode>, Key); 4] = [
    (None, key::PAGE_AS_SETTINGS),
    (Some(OverlayMode::InGame), key::OVERLAY_MODE_IN_GAME),
    (Some(OverlayMode::Over), key::OVERLAY_MODE_OVER),
    (Some(OverlayMode::Off), key::OFF),
];

/// The game's own hotkeys switch: the app's, on, off.
const HOTKEYS: [(Option<bool>, Key); 3] = [(None, key::PAGE_AS_SETTINGS), (Some(true), key::ON), (Some(false), key::OFF)];

/// The modes the menu lists: never OVER THE GAME under Wine, where it does not work.
fn overlay_modes() -> impl Iterator<Item = &'static (Option<OverlayMode>, Key)> {
    let wine = client::wine();
    OVERLAY_MODES.iter().filter(move |(mode, _)| !(wine && *mode == Some(OverlayMode::Over)))
}

impl Render for Hero {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(game) = self.library.read(cx).opened().cloned() else { return div().id("hero") };
        let tk = tokens(cx);
        let actions = self.actions(&game, cx).flex_none().ml_auto();
        let scroll = self.scroll.clone();
        h_flex()
            .id("hero")
            .px(tk.u(6.))
            .py(tk.u(BAR_PAD))
            .items_center()
            .gap(tk.u(4.))
            .overflow_x_scroll()
            .track_scroll(&self.scroll)
            // Wider than the pane, the wheel moves the bar alone: its own scroll runs before this stops the page's.
            .on_scroll(move |_, _, cx| {
                if scroll.max_offset().x > px(0.) {
                    cx.stop_propagation();
                }
            })
            .children(self.tabs(&game, cx))
            .child(actions)
    }
}

impl Hero {
    /// The engines on, as tabs, with two or more for an installed game: each with its trainer's mods, the live one
    /// dotted, the others locked while a run holds the game.
    fn tabs(&self, game: &Game, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let tk = tokens(cx);
        let (on, current) = self.engines.read(cx).choices(game)?;
        let runs = self.runs.read(cx);
        let (held, live) = (runs.holds(&game.id), runs.is_live(&game.id));
        let (library, id, ids) = (self.library.clone(), game.id.clone(), on.iter().map(|engine| engine.id.clone()).collect::<Vec<_>>());
        let pick = move |at: usize, _: &mut Window, cx: &mut App| {
            if let Some(engine) = ids.get(at) {
                library.update(cx, |library, cx| library.activate(&id, engine, cx));
            }
        };
        let mut strip = tabs("engines", t(cx, key::PAGE_ENGINES), on.iter().map(|engine| said(cx, &engine.name)), current, pick)
            .boxed()
            .on_media(self.covered(game, cx))
            .flex_none();
        for (at, engine) in on.iter().enumerate() {
            let mods = game
                .tabs
                .iter()
                .find(|tab| tab.engine == engine.id)
                .and_then(|tab| tab.current.as_ref())
                .map(|current| current.offer.cheats);
            let (badge, description) = match mods {
                Some(count) => (count.to_string().into(), tf(cx, key::PAGE_TAB_MODS, &[("count", Arg::Num(count.into()))])),
                None => (t(cx, key::PAGE_TAB_NONE), t(cx, key::PAGE_TAB_NONE)),
            };
            strip = strip.badge(at, description, text(Text::Tag, badge, cx).text_color(tk.color.text_3));
            if held && at != current {
                strip = strip.locked(at, Icon::Lock.path(), t(cx, key::PAGE_TABS_LOCKED));
            }
        }
        Some(if live { strip.live(current) } else { strip })
    }
}

/// The open game's art (with the `no_banner` pref on, the stage under an accent glow instead) and title, with room at
/// the top for the bar the page pins over it.
/// `meta`: the line under the title, instead of the trainer's own.
pub fn banner(game: &Game, trainers: &Trainers, art_shown: bool, meta: Option<AnyElement>, cx: &App) -> Div {
    let tk = tokens(cx);
    let base = tk.stage.base;
    let has_trainer = game.support != Support::NoTrainer;
    let cover = || div().absolute().top_0().left_0().size_full();
    let art = move |image: &Image| img(art::source(image)).size_full().object_fit(ObjectFit::Cover).grayscale(!has_trainer);
    div()
        .relative()
        .min_h(px(230.))
        .flex_none()
        .flex()
        .flex_col()
        .justify_between()
        .gap(tk.u(5.))
        .px(tk.u(6.))
        .pt(tk.u(4.))
        .pb(tk.u(5.5))
        .overflow_hidden()
        .border_b_1()
        .border_color(tk.color.stroke_1)
        .when(art_shown, |hero| {
            hero.when_some(game.hero.as_ref(), |hero, image| {
                // The first load of a hero the server lacks; later lists leave it out.
                let spare = game.spare.clone();
                // A cache per game: `img`'s global one keeps every banner decoded until quit.
                let cache = image_cache(retain_all(SharedString::from(game.id.to_string()))).size_full();
                hero.child(cover().child(cache.child(art(image).with_fallback(move || match &spare {
                    Some(image) => art(image).into_any_element(),
                    None => div().into_any_element(),
                }))))
            })
            .child(cover().bg(linear_gradient(
                90.,
                linear_color_stop(Hsla { a: 0.94, ..base }, 0.),
                linear_color_stop(Hsla { a: 0.15, ..base }, 0.8),
            )))
            .child(cover().bg(linear_gradient(
                180.,
                linear_color_stop(Hsla { a: 0., ..base }, 0.4),
                linear_color_stop(base, 1.),
            )))
        })
        // No art: the stage shows through the accent's glow.
        .when(!art_shown, |hero| {
            hero.child(cover().bg(linear_gradient(
                120.,
                linear_color_stop(Hsla { a: 0., ..base }, 0.35),
                linear_color_stop(tk.color.accent.soft, 1.),
            )))
        })
        .child(div().h(px(tk.character.controls[Size::Lg as usize].height)))
        .child(title(trainers, game, Text::Display, meta, cx).relative())
}

/// The banner has gone from under the hero's bar, by the last layout of the pane `scroll` scrolls (`banner` is its first
/// child).
pub fn alone(scroll: &ScrollHandle, cx: &App) -> bool {
    let tk = tokens(cx);
    let strip = tk.u(BAR_PAD) * 2. + px(tk.character.controls[Size::Lg as usize].height);
    scroll.bounds_for_item(0).is_some_and(|banner| banner.size.height + scroll.offset().y < strip)
}

/// `hero`'s bar over the pane, where the banner leaves it room; once the banner has gone from under it (`alone`), a strip
/// of its own that the pane scrolls beneath.
pub fn pinned(hero: &Entity<Hero>, alone: bool, cx: &App) -> Div {
    let face = if alone { bar(Edge::Bottom, cx).block_mouse_except_scroll() } else { div() };
    face.absolute().top_0().left_0().right_0().child(hero.clone())
}

fn action_icon(id: &'static str, name: SharedString, glyph: Icon, size: f32, color: Hsla, covered: bool, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    let side = tk.character.controls[Size::Lg as usize].height;
    pressable_on_media(covered, id, name, Variant::Outline, Role::Neutral, Size::Lg, cx).w(px(side)).px_0().child(icon(
        glyph.path(),
        size,
        color,
    ))
}
