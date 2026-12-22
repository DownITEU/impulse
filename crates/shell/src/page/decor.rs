use std::sync::{Arc, LazyLock};

use gpui_kit::{App, Image, ImageFormat, IntoElement, img, prelude::*};
use tweak_theme::Decor;
use tweak_ui::tokens;

/// On the last letter of the title, past its tracking.
pub(super) fn title(cx: &App) -> Option<impl IntoElement> {
    let tk = tokens(cx);
    match tk.decor {
        Decor::None => None,
        Decor::NewYear => {
            static HAT: LazyLock<Arc<Image>> =
                LazyLock::new(|| Arc::new(Image::from_bytes(ImageFormat::Svg, include_bytes!("../../assets/winter/hat.svg").to_vec())));
            Some(img(HAT.clone()).absolute().right(tk.text(-6.4)).top(tk.text(-10.5)).w(tk.text(20.4)).h(tk.text(17.)))
        }
    }
}
