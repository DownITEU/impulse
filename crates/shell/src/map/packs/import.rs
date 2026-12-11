//! IMPORT PACK: a pack file picked and read, what taking it in would do, then taken in on the map it opened on.

use client::map::{
    pack::SUFFIX,
    state::{PackFile, PackFit},
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FileFilter, IntoElement, PathPromptOptions, Render, SharedString, Window, component::v_flex,
    prelude::*,
};
use i18n::Arg;
use model::Ref;
use tweak_ui::{
    Role, Text, tokens,
    widgets::{DialogHandle, checkbox, note, text, toast},
};

use super::{counts, say};
use crate::{
    map::board::Board,
    ui::{
        dialog::{Kept, captioned, form, form_buttons, show, titled},
        key,
        text::{failed, t, tf},
    },
};

const WIDTH: f32 = 380.;

pub struct PackImport {
    board: Entity<Board>,
    // The map it opened on.
    map: Ref,
    // Until it is taken in.
    offer: Option<PackFile>,
    // Its words, made once.
    name: SharedString,
    description: SharedString,
    by: SharedString,
    fit: PackFit,
    progress: bool,
    dialog: Option<DialogHandle>,
}

impl PackImport {
    /// Asks for a pack file, reads it, then shows what it would do on the map `board` shows.
    pub fn pick(board: Entity<Board>, window: &mut Window, cx: &mut App) {
        let prompt = Some(t(cx, key::MAP_PACK_PICK));
        let filter = Some(FileFilter { name: t(cx, key::MAP_PACK_FILE), extensions: vec![SUFFIX.into()] });
        let picked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt, filter });
        window
            .spawn(cx, async move |cx| {
                let Ok(Ok(Some(mut files))) = picked.await else { return };
                let Some(file) = files.pop() else { return };
                let read = Board::read_pack(file).await;
                cx.update(|window, cx| match read {
                    Ok(offer) => Self::open(board, offer, window, cx),
                    Err(failure) => {
                        log::warn!("a pack not read: {failure}");
                        say(note(t(cx, key::MAP_PACK_UNREADABLE)).role(Role::Danger), window, cx);
                    }
                })
                .ok();
            })
            .detach();
    }

    fn open(board: Entity<Board>, offer: PackFile, window: &mut Window, cx: &mut App) {
        let shown = board.read(cx);
        let (Some(fit), Some(map)) = (shown.fit(&offer), shown.id().cloned()) else { return };
        let about = &offer.about;
        let revision = ("revision", Arg::Num(about.revision as f64));
        let by = match about.author.is_empty() {
            true => tf(cx, key::MAP_PACK_REVISION, &[revision]),
            false => tf(cx, key::MAP_PACK_BY, &[("author", Arg::Str(&about.author)), revision]),
        };
        let (name, description) = (about.name.clone().into(), about.description.clone().into());
        let progress = offer.has_progress();
        let import = cx.new(|_| Self { board, map, offer: Some(offer), name, description, by, fit, progress, dialog: None });
        import.update(cx, |import, cx| import.dialog = show(titled(key::MAP_PACK_IMPORT_TITLE, Some(WIDTH), cx.entity(), cx), window, cx));
    }

    fn takes(&self) -> bool {
        self.offer.is_some() && self.fit.takes()
    }

    /// A fit changed since it was shown (another import landed meanwhile) is shown first.
    fn take(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let fit = self.offer.as_ref().and_then(|offer| self.board.read(cx).fit(offer));
        if fit != Some(self.fit) {
            self.fit = fit.unwrap_or(PackFit::Elsewhere);
            cx.notify();
            return;
        }
        let Some(offer) = self.offer.take().filter(|_| self.fit.takes()) else { return };
        let (map, progress) = (self.map.clone(), self.progress);
        let taken = self.board.update(cx, |board, cx| board.import_pack(map, offer, progress, cx));
        let done = if self.fit == PackFit::Own { key::MAP_PACK_RESTORED } else { key::MAP_PACK_TAKEN };
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let taken = taken.await;
            this.update_in(cx, |this, window, cx| {
                let said = match taken {
                    Ok(()) => toast(t(cx, done)).role(Role::Success),
                    Err(failure) => note(failed(cx, key::MAP_IMPORT_FAILED, &failure)).role(Role::Danger),
                };
                say(said, window, cx);
                this.dialog.close(window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// What taking it in would do to the one kept, if anything.
    fn fit_line(&self, offer: &PackFile, cx: &App) -> Option<(SharedString, Role)> {
        let revision = |revision: u64| [("revision", Arg::Num(revision as f64))];
        Some(match self.fit {
            PackFit::New => return None,
            PackFit::Elsewhere => (tf(cx, key::MAP_PACK_ELSEWHERE, &[("map", Arg::Str(&offer.title))]), Role::Danger),
            PackFit::Own => (t(cx, key::MAP_PACK_OWN), Role::Warning),
            PackFit::Newer(kept) => (tf(cx, key::MAP_PACK_NEWER, &revision(kept)), Role::Neutral),
            PackFit::Older(kept) => (tf(cx, key::MAP_PACK_OLDER, &revision(kept)), Role::Warning),
            PackFit::Same => (t(cx, key::MAP_PACK_SAME), Role::Neutral),
        })
    }
}

impl Render for PackImport {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let body = form(cx);
        let Some(offer) = &self.offer else { return body };
        let head = v_flex()
            .gap(tk.u(1.))
            .child(text(Text::Title, self.name.clone(), cx))
            .child(text(Text::Meta, self.by.clone(), cx).text_color(tk.color.text_3))
            .when(!self.description.is_empty(), |head| {
                head.child(text(Text::Body, self.description.clone(), cx).pt(tk.u(1.)).text_color(tk.color.text_2))
            });
        let fit = self.fit_line(offer, cx).map(|(line, role)| {
            let color = match role {
                Role::Danger => tk.color.danger.ink,
                Role::Warning => tk.color.warning.ink,
                _ => tk.color.text_3,
            };
            text(Text::Body, line, cx).text_color(color)
        });
        let holds = captioned(key::MAP_PACK_HOLDS, cx)
            .child(text(Text::Body, counts(offer.counts, cx), cx))
            .when(offer.counts.views > 0, |holds| {
                let views = tf(cx, key::MAP_PACK_VIEWS, &[("count", Arg::Num(offer.counts.views as f64))]);
                holds.child(text(Text::Body, views, cx).text_color(tk.color.text_2))
            })
            .when(offer.has_progress() && self.takes(), |holds| {
                holds.child(checkbox("map-pack-take-progress", t(cx, key::MAP_PACK_TAKE_PROGRESS), self.progress, cx).labelled().on_press(
                    cx.listener(|import, _, _, cx| {
                        import.progress ^= true;
                        cx.notify();
                    }),
                ))
            });
        let take = if self.fit == PackFit::Own { key::MAP_PACK_RESTORE } else { key::MAP_PACK_TAKE };
        body.child(head).child(holds).children(fit).child(form_buttons(
            &self.dialog,
            key::MAP_PACK_CANCEL,
            take,
            Self::take,
            self.takes(),
            cx,
        ))
    }
}
