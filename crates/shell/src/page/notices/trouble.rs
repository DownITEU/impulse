//! A known trouble of this PC (`model::trouble`) as it is first reported, wherever it showed: what to do about it, one
//! dialog at a time, over whatever is up.

use std::cell::Cell;

use futures::{StreamExt, channel::oneshot};
use gpui_kit::{App, Window};
use model::trouble::{self, Trouble};
use tweak_ui::{
    Role,
    widgets::{Press, Size, Variant, button, dialog},
};

use crate::ui::{
    dialog::{card, message, show},
    key,
    text::t,
};

pub fn listen(window: &mut Window, cx: &mut App) {
    let Some(mut troubles) = trouble::heard() else { return };
    window
        .spawn(cx, async move |cx| {
            while let Some(trouble) = troubles.next().await {
                let (closed, gone) = oneshot::channel();
                if cx.update(|window, cx| tell(trouble, closed, window, cx)).is_err() {
                    break;
                }
                let _ = gone.await;
            }
        })
        .detach();
}

/// Its dialog; `closed` goes as it closes.
fn tell(trouble: Trouble, closed: oneshot::Sender<()>, window: &mut Window, cx: &mut App) {
    let (title, words) = match trouble {
        Trouble::NetworkBlocked => (key::TROUBLE_NETWORK_BLOCKED_TITLE, key::TROUBLE_NETWORK_BLOCKED),
    };
    let closed = Cell::new(Some(closed));
    let told = dialog(t(cx, title), move |handle, _, cx| {
        let close = handle.clone();
        let ok = button("trouble-close", t(cx, key::CLOSE), Variant::Solid, Role::Accent, Size::Md, cx)
            .on_press(move |_, window, cx| close.close(window, cx));
        card(t(cx, title), Some(handle), message(t(cx, words), [ok], cx), cx)
    })
    .on_close(move |_, _| drop(closed.take()));
    show(told, window, cx);
}
