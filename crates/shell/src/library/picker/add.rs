//! The end of an add, when there is a choice: the program, and the trainer the game starts with (the catalog's match,
//! the catalog by name, a file to import, none).

use gpui_kit::{AnyElement, App, Context, Div, IntoElement, SharedString, Window, component::v_flex, prelude::*};
use i18n::Arg;
use model::SourceId;
use tweak_ui::{
    Role, tokens,
    widgets::{Press, RadioLook, Size, Variant, button, icon, radio_group},
};

use super::{GamePicker, Shown};
use crate::{
    library::{Found, Library, import},
    ui::{
        assets::Icon,
        dialog::{Kept, group, message, row},
        key,
        text::{t, text as said, tf},
    },
};
use client::library::GameId;

/// What a trainer row does.
#[derive(Clone, Debug, PartialEq)]
enum Pick {
    /// Adds it as the catalog's match, into `games`, its trainer with it.
    Match(usize),
    /// The catalog by name: none matched.
    Find,
    /// Adds it, then imports a file of this source's kind for it.
    Import(SourceId),
    /// Adds it as a game of its own.
    None,
}

pub(super) struct Adding {
    found: Found,
    picks: Vec<Pick>,
    /// Each pick's label and hint, made once.
    labels: Vec<SharedString>,
    hints: Vec<SharedString>,
    picked: usize,
    path: SharedString,
    /// The name it takes and from where; not shown while Find is picked.
    named: Option<SharedString>,
}

impl Adding {
    fn new(found: Found, picks: Vec<Pick>, library: &Library, cx: &App) -> Self {
        let (labels, hints) = picks.iter().map(|pick| words(pick, &found, library, cx)).unzip();
        let named = match found.owners.first() {
            Some(&at) => Some(tf(cx, key::ADD_NAMED_CATALOG, &[("name", Arg::Str(&found.games[at].name))])),
            None if found.named.is_empty() => None,
            None => Some(tf(cx, key::ADD_NAMED_FOLDER, &[("name", Arg::Str(&found.named))])),
        };
        let path = found.exe.display().to_string().into();
        Self { found, picks, labels, hints, picked: 0, path, named }
    }
}

impl GamePicker {
    /// Opens a game added from `found`'s executable before; asks which game it is when several match, then its
    /// trainer when there is a choice; else adds it at once. Whatever shows now gives way.
    pub(super) fn offer(&mut self, found: Found, window: &mut Window, cx: &mut Context<Self>) {
        let added = GameId::exe(&found.exe);
        if self.library.read(cx).game(&added).is_some() {
            self.dialog.close(window, cx);
            return self.library.update(cx, |library, cx| library.open(added, cx));
        }
        if found.owners.len() > 1 {
            return self.which(found, window, cx);
        }
        let imports = self.library.read(cx).import_kinds().iter().map(|(source, _)| source);
        let picks = picks(&found.owners, !found.games.is_empty(), imports);
        if let [pick] = &picks[..] {
            self.dialog.close(window, cx);
            return self.go(&found, pick, window, cx);
        }
        let adding = Adding::new(found, picks, self.library.read(cx), cx);
        self.open(Shown::Add(adding), window, cx);
    }

    /// ADD: what the picked row says, the dialog closed first.
    pub(super) fn confirm_add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Shown::Add(adding)) = self.shown.as_ref().filter(|_| self.is_open(cx)) else { return };
        let (found, pick) = (adding.found.clone(), adding.picks[adding.picked].clone());
        self.dialog.close(window, cx);
        self.go(&found, &pick, window, cx);
    }

    fn go(&mut self, found: &Found, pick: &Pick, window: &mut Window, cx: &mut Context<Self>) {
        let (exe, games, matched) = (found.exe.clone(), found.games.clone(), found.owners.first().copied());
        let at = match pick {
            Pick::Find => return self.by_name(exe, games, window, cx),
            Pick::Match(at) => Some(*at),
            Pick::Import(_) => matched,
            Pick::None => None,
        };
        let added = self.library.update(cx, |library, cx| library.add(exe, games, at, cx));
        let Pick::Import(source) = pick else { return added.detach() };
        let (library, source) = (self.library.clone(), source.clone());
        cx.spawn(async move |_, cx| {
            let Some(id) = added.await else { return };
            cx.update(|cx| import(&library, Some(id), source, None, cx));
        })
        .detach();
    }

    pub(super) fn add_body(&self, adding: &Adding, cx: &mut Context<Self>) -> AnyElement {
        let tk = tokens(cx);
        let named = adding.named.clone().filter(|_| !matches!(adding.picks[adding.picked], Pick::Find));
        let change = button("add-change", t(cx, key::ADD_CHANGE), Variant::Outline, Role::Neutral, Size::Sm, cx).on_press(cx.listener(
            |view, _, window, cx| {
                // Its card's CHANGE: looked up only while that card is open.
                let card = view.dialog.clone();
                view.ask_exe(window, cx, move |view, exe, window, cx| view.look_up(exe, card, window, cx));
            },
        ));
        let lead = icon(Icon::File.path(), 14., tk.color.text_3).into_any_element();
        let program = row(lead, adding.path.clone(), named, None, cx).child(change);
        let view = cx.weak_entity();
        let trainers = radio_group("add-trainer", t(cx, key::ADD_TRAINER), adding.labels.clone(), adding.picked, move |at, _, cx| {
            view.update(cx, |view, cx| {
                if let Some(Shown::Add(adding)) = &mut view.shown {
                    adding.picked = at;
                    cx.notify();
                }
            })
            .ok();
        })
        .look(RadioLook::Rows)
        .hints(adding.hints.clone());
        let body = v_flex()
            .gap(tk.u(4.))
            .child(group(t(cx, key::ADD_PROGRAM), [program], cx))
            .child(group(t(cx, key::ADD_TRAINER), None::<Div>, cx).child(trainers));
        let buttons = [
            button("add-cancel", t(cx, key::CANCEL), Variant::Outline, Role::Neutral, Size::Md, cx)
                .on_press(cx.listener(|view, _, window, cx| view.dismiss(window, cx))),
            button("add-yes", t(cx, key::ADD_YES), Variant::Solid, Role::Accent, Size::Md, cx)
                .on_press(cx.listener(|view, _, window, cx| view.confirm_add(window, cx))),
        ];
        message(body, buttons, cx).into_any_element()
    }
}

/// The rows, in order: the match, else the catalog by name (with a `catalog`); each importing source's; none, without
/// a match.
fn picks<'a>(owners: &[usize], catalog: bool, imports: impl Iterator<Item = &'a SourceId>) -> Vec<Pick> {
    let mut picks = Vec::new();
    match owners.first() {
        Some(&at) => picks.push(Pick::Match(at)),
        None if catalog => picks.push(Pick::Find),
        None => {}
    }
    picks.extend(imports.cloned().map(Pick::Import));
    if owners.is_empty() {
        picks.push(Pick::None);
    }
    picks
}

/// A row's label and the line under it.
fn words(pick: &Pick, found: &Found, library: &Library, cx: &App) -> (SharedString, SharedString) {
    match pick {
        Pick::Match(at) => {
            let record = &found.games[*at];
            let listed = library.row_of(&record.id).is_some().then(|| t(cx, key::ADD_IN_LIBRARY));
            let Some(offer) = &record.trainer else {
                return (record.name.clone().into(), meta([t(cx, key::ADD_MATCH), t(cx, key::ADD_NO_TRAINER)].into_iter().chain(listed)));
            };
            let engine = library.engines(cx).list().iter().find(|(engine, _)| engine.id == offer.engine);
            let name = match engine {
                Some((engine, _)) => {
                    tf(cx, key::ADD_MATCH_NAME, &[("engine", Arg::Str(&said(cx, &engine.name))), ("name", Arg::Str(&record.name))])
                }
                None => record.name.clone().into(),
            };
            let mods = tf(cx, key::TRAINER_MODS, &[("count", Arg::Num(offer.cheats.into()))]);
            (name, meta([t(cx, key::ADD_MATCH), mods].into_iter().chain(listed)))
        }
        Pick::Find => (t(cx, key::ADD_FIND), t(cx, key::ADD_FIND_HINT)),
        Pick::Import(source) => {
            let kind = library.import_kinds().iter().find(|(kind, _)| kind == source).map(|(_, kind)| kind);
            let name = kind.map(|kind| said(cx, &kind.name)).unwrap_or_default();
            let files =
                kind.map(|kind| kind.extensions.iter().map(|extension| format!(".{}", extension.to_uppercase())).collect::<Vec<_>>());
            let label = tf(cx, key::LIBRARY_SOURCE_IMPORT, &[("name", Arg::Str(&name))]);
            (label, tf(cx, key::ADD_IMPORT_HINT, &[("files", Arg::Str(&files.unwrap_or_default().join(" ")))]))
        }
        Pick::None => (t(cx, key::ADD_NONE), t(cx, key::ADD_NONE_HINT)),
    }
}

fn meta(parts: impl Iterator<Item = SharedString>) -> SharedString {
    parts.collect::<Vec<_>>().join(" · ").into()
}

#[cfg(test)]
mod tests {
    use model::SourceId;

    use super::{Pick, picks};

    #[test]
    fn a_lone_match_is_the_only_row_until_a_file_can_be_imported() {
        let tables = SourceId::new("tables").unwrap();
        assert_eq!(picks(&[4], true, [].iter()), [Pick::Match(4)]);
        assert_eq!(picks(&[4], true, [&tables].into_iter()), [Pick::Match(4), Pick::Import(tables.clone())]);
    }

    #[test]
    fn without_a_match_the_catalog_by_name_and_none_frame_the_imports() {
        let tables = SourceId::new("tables").unwrap();
        assert_eq!(picks(&[], true, [&tables].into_iter()), [Pick::Find, Pick::Import(tables.clone()), Pick::None]);
        assert_eq!(picks(&[], false, [&tables].into_iter()), [Pick::Import(tables), Pick::None]);
        assert_eq!(picks(&[], false, [].iter()), [Pick::None], "no catalog, nothing to import: its own game at once");
    }
}
