//! The HELP dialog's body: a search over the tours' and the answers' titles and keywords, a tour's START, an answer
//! unfolded in place.

use gpui_kit::{App, Context, IntoElement, Render, Window, component::v_flex, div, prelude::*, px};
use i18n::Key;
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Press, Size, Variant, badge, button, collapsible, text, text_field},
};

use super::{
    Help,
    tours::{ANSWERS, Answer, Guided, TOURS},
};
use crate::ui::{input::slash, key, text::t};

/// `words` all in the title or the keywords, as the user's language says them.
fn found(words: &[&str], title: Key, keywords: Key, cx: &App) -> bool {
    let said = format!("{} {}", t(cx, title), t(cx, keywords)).to_lowercase();
    words.iter().all(|word| said.contains(word))
}

impl Help {
    fn tour_row(&self, at: usize, guided: &'static Guided, cx: &Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        div()
            .flex()
            .items_center()
            .gap(tk.u(3.))
            .py(tk.u(2.5))
            .child(badge(t(cx, key::HELP_TOUR), Role::Accent))
            .child(text(Text::Name, t(cx, guided.title), cx).flex_1().min_w_0())
            .child(
                button(("help-start", at), t(cx, key::HELP_START), Variant::Solid, Role::Accent, Size::Sm, cx)
                    .on_press(cx.listener(move |help, _, window, cx| help.start(guided.tour, window, cx))),
            )
    }

    fn answer_row(&self, at: usize, answer: &Answer, unfolded: bool, cx: &Context<Self>) -> impl IntoElement {
        let (tk, title) = (tokens(cx), t(cx, answer.title));
        let help = cx.weak_entity();
        collapsible(text(Text::Name, title.clone(), cx))
            .fold(("help-answer", at), title, unfolded, move |open, _, cx| {
                help.update(cx, |help, cx| {
                    if let Some(shown) = &mut help.open {
                        shown.unfolded = open.then_some(at);
                    }
                    cx.notify();
                })
                .ok();
            })
            .py(tk.u(2.5))
            .when(unfolded, |fold| fold.child(text(Text::Body, t(cx, answer.body), cx).pt(tk.u(2.)).text_color(tk.color.text_2)))
    }
}

impl Render for Help {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(open) = &self.open else { return div() };
        let tk = tokens(cx);
        let query = open.filter.read(cx).value().to_lowercase();
        let words: Vec<_> = query.split_whitespace().collect();
        let tours = TOURS
            .iter()
            .enumerate()
            .filter(|(_, guided)| guided.keywords.is_some_and(|keywords| found(&words, guided.title, keywords, cx)));
        let tours: Vec<_> = tours.map(|(at, guided)| self.tour_row(at, guided, cx).into_any_element()).collect();
        let answers = ANSWERS.iter().enumerate().filter(|(_, answer)| found(&words, answer.title, answer.keywords, cx));
        let answers: Vec<_> =
            answers.map(|(at, answer)| self.answer_row(at, answer, open.unfolded == Some(at), cx).into_any_element()).collect();
        let none = tours.is_empty() && answers.is_empty();
        div()
            .flex()
            .flex_col()
            .gap(tk.u(3.))
            .p(tk.u(5.))
            .child(text_field(&open.filter, t(cx, key::HELP_FILTER)).leading(slash(cx)))
            .child(v_flex().id("help-entries").max_h(px(440.)).overflow_y_scroll().children(tours).children(answers))
            .when(none, |body| body.child(text(Text::Meta, t(cx, key::HELP_NO_MATCH), cx).text_color(tk.color.text_4)))
    }
}
