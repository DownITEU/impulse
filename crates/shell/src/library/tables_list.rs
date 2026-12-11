//! Settings, Sources: the tables the user imported.

use gpui_kit::{
    AnyElement, App, Context, Entity, IntoElement, Render, SharedString, Window,
    component::{h_flex, v_flex},
    div,
    prelude::*,
};
use i18n::Arg;
use model::Imported;
use tweak_ui::{
    Role, Text, tokens,
    widgets::{DialogHandle, Press, Size, Toasts, Variant, WithTip, button, dialog, hint, icon, icon_button, note, text, tip},
};

use super::Library;
use crate::{
    settings::row,
    ui::{
        assets::Icon,
        dialog::{Kept, card, message, show},
        key,
        text::{day, failed, t, tf},
    },
};

/// The imported tables, newest first, each with what it serves and its actions.
pub struct TablesList {
    library: Entity<Library>,
    dialog: Option<DialogHandle>,
}

impl TablesList {
    pub fn new(library: Entity<Library>, cx: &mut Context<Self>) -> Self {
        cx.observe(&library, |_, _, cx| cx.notify()).detach();
        Self { library, dialog: None }
    }

    /// How many games keep `imported`, and their names joined.
    fn games(&self, imported: &Imported, cx: &App) -> (usize, String) {
        let Some(list) = self.library.read(cx).list() else { return (0, String::new()) };
        let names: Vec<&str> = list.keeping(&imported.offer.id).map(|game| &*game.name).collect();
        (names.len(), names.join(", "))
    }

    /// A row's hint: what it serves, when it came and from which file; absent parts are left out.
    fn about(&self, imported: &Imported, cx: &App) -> SharedString {
        let (count, games) = self.games(imported, cx);
        let serves = match count {
            0 => t(cx, key::SOURCES_TABLE_SERVES_NONE),
            _ => tf(cx, key::SOURCES_TABLE_SERVES, &[("games", Arg::Str(&games))]),
        };
        let when =
            imported.imported.and_then(|secs| day(cx, secs)).map(|day| tf(cx, key::CHEATS_TABLE_IMPORTED, &[("day", Arg::Str(&day))]));
        let file =
            imported.file.as_ref().and_then(|file| file.file_name()).map(|name| SharedString::from(name.to_string_lossy().into_owned()));
        let parts: Vec<SharedString> = [Some(serves), when, file].into_iter().flatten().collect();
        parts.join(" · ").into()
    }

    fn actions(&self, index: usize, imported: &Imported, cx: &Context<Self>) -> Vec<AnyElement> {
        let tk = tokens(cx);
        let square = |id: &'static str, label: &SharedString, glyph: Icon| {
            icon_button((id, index), label.clone(), icon(glyph.path(), 14., tk.color.text_3), 28., cx).tip(tip(label.clone()))
        };
        let trainer = imported.offer.id.clone();
        let mut actions = Vec::new();

        let label = t(cx, key::SOURCES_TABLE_REPLACE);
        let library = self.library.clone();
        actions.push(
            square("sources-table-replace", &label, Icon::FileImport)
                .on_press(move |_, _, cx| crate::library::replace_file(&library, trainer.clone(), cx))
                .into_any_element(),
        );

        if let Some(path) = imported.file.clone() {
            let label = t(cx, key::SOURCES_TABLE_SHOW);
            actions.push(
                square("sources-table-show", &label, Icon::Folder).on_press(move |_, _, cx| cx.reveal_path(&path)).into_any_element(),
            );
        }

        let label = t(cx, key::SOURCES_TABLE_DELETE);
        let imported = imported.clone();
        actions.push(
            square("sources-table-delete", &label, Icon::Trash)
                .on_press(cx.listener(move |view, _, window, cx| view.confirm(&imported, window, cx)))
                .into_any_element(),
        );
        actions
    }

    /// Asks before `imported` and what the user kept of it go.
    fn confirm(&mut self, imported: &Imported, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.is_open(cx) {
            return;
        }
        let (count, games) = self.games(imported, cx);
        let title = tf(cx, key::SOURCES_TABLE_DELETE_TITLE, &[("name", Arg::Str(&imported.name))]);
        let serves = match count {
            0 => t(cx, key::SOURCES_TABLE_DELETE_SERVES_NONE),
            _ => tf(cx, key::SOURCES_TABLE_DELETE_SERVES, &[("count", Arg::Num(count as f64)), ("games", Arg::Str(&games))]),
        };
        let (goes, yes, no) = (t(cx, key::SOURCES_TABLE_DELETE_GOES), t(cx, key::SOURCES_TABLE_DELETE), t(cx, key::CANCEL));
        let (library, trainer, name) = (self.library.clone(), imported.offer.id.clone(), title.clone());
        let asked = dialog(title.clone(), move |handle, _, cx| {
            let (cancel, sure) = (handle.clone(), handle.clone());
            let (library, trainer) = (library.clone(), trainer.clone());
            let buttons = [
                button("sources-table-delete-no", no.clone(), Variant::Outline, Role::Neutral, Size::Md, cx)
                    .on_press(move |_, window, cx| cancel.close(window, cx)),
                button("sources-table-delete-yes", yes.clone(), Variant::Solid, Role::Danger, Size::Md, cx).on_press(
                    move |_, window, cx| {
                        sure.close(window, cx);
                        let deleted = library.update(cx, |library, cx| library.delete(trainer.clone(), cx));
                        window
                            .spawn(cx, async move |cx| {
                                let Err(failure) = deleted.await else { return };
                                cx.update(|window, cx| {
                                    if let Some(toasts) = Toasts::of(window, cx) {
                                        toasts.push(note(failed(cx, key::SOURCES_TABLE_NOT_DELETED, &failure)).role(Role::Danger), cx);
                                    }
                                })
                                .ok();
                            })
                            .detach();
                    },
                ),
            ];
            let body = v_flex().gap(tokens(cx).u(2.)).child(serves.clone()).child(goes.clone());
            card(name.clone(), Some(handle), message(body, buttons, cx), cx).tile(Icon::Trash.path(), Role::Danger)
        });
        self.dialog = show(asked, window, cx);
    }
}

impl Render for TablesList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let library = self.library.clone();
        let Some((source, _)) = library.read(cx).import_kinds().first().cloned() else { return div().into_any_element() };
        let tk = tokens(cx);
        let imports = self.library.read(cx).imports();

        let import = button("sources-tables-import", t(cx, key::PAGE_TABLE_IMPORT), Variant::Outline, Role::Neutral, Size::Sm, cx)
            .on_press(move |_, _, cx| crate::library::import(&library, None, source.clone(), None, cx));
        let header = h_flex()
            .gap(tk.u(2.))
            .items_center()
            .child(text(Text::Heading, t(cx, key::PAGE_TABLES), cx).text_color(tk.color.text_1))
            .child(text(Text::Meta, imports.len().to_string(), cx).text_color(tk.color.text_3))
            .child(div().flex_1())
            .child(import);

        let body = if imports.is_empty() {
            v_flex()
                .items_center()
                .gap(tk.u(1.))
                .py(tk.u(8.))
                .child(text(Text::Name, t(cx, key::SOURCES_TABLES_EMPTY), cx).text_color(tk.color.text_2))
                .child(hint(t(cx, key::SOURCES_TABLES_EMPTY_HINT), cx))
                .into_any_element()
        } else {
            let rows: Vec<AnyElement> = imports
                .iter()
                .enumerate()
                .map(|(index, imported)| {
                    let controls = h_flex().gap(tk.u(1.)).flex_none().children(self.actions(index, imported, cx));
                    row(imported.name.clone(), self.about(imported, cx), cx).child(controls).into_any_element()
                })
                .collect();
            v_flex().children(rows).into_any_element()
        };
        v_flex().gap(tk.u(2.)).child(header).child(body).into_any_element()
    }
}
