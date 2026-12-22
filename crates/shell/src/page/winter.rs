//! What the New Year look hangs on the page: lights along the title bar, a drift on the status bar, flakes in front of it
//! all, and a hat on the title.

use std::sync::{Arc, LazyLock};

use gpui_kit::{App, Image, ImageFormat, IntoElement, div, img, prelude::*, px};
use tweak_ui::{garland, snowfall, snowy, tokens};

use super::{header, status};

/// Over the page, last in it; no flakes over the text of a view that covers it.
pub fn decor(covered: bool, cx: &App) -> Option<impl IntoElement> {
    let hooks = header::HEIGHT - 9.;
    snowy(cx).then(|| {
        div()
            .absolute()
            .inset_0()
            .child(div().absolute().top(px(hooks)).left_0().w_full().h(px(1.)).child(garland()))
            // Past both sides, where a drift thins out.
            .child(div().absolute().bottom_0().left(px(-40.)).right(px(-40.)).h(px(status::HEIGHT)).snow(px(17.)))
            .when(!covered, |decor| decor.child(snowfall(px(hooks + 21.))))
    })
}

/// On the last letter of the title it is a child of, past its tracking.
pub fn hat(cx: &App) -> Option<impl IntoElement> {
    static HAT: LazyLock<Arc<Image>> =
        LazyLock::new(|| Arc::new(Image::from_bytes(ImageFormat::Svg, include_bytes!("../../assets/winter/hat.svg").to_vec())));
    let tk = tokens(cx);
    snowy(cx).then(|| img(HAT.clone()).absolute().right(tk.text(-6.4)).top(tk.text(-10.5)).w(tk.text(20.4)).h(tk.text(17.)))
}
