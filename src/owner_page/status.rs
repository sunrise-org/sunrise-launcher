//! What the sign-in is doing, under the code: a line with a small turning ring while it waits on
//! Microsoft, and the notice that says what went wrong when it failed.
use super::*;
use crate::widgets::focus::c;

/// The ring's size.
const RING: f32 = 14.;

/// `text` centred beside the turning ring.
pub(super) fn waiting(text: impl Into<SharedString>) -> Div {
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(10.))
        .py(px(2.))
        .text_size(px(crate::tokens::LABEL))
        .text_color(rgb(palette().muted))
        .child(crate::widgets::motion_bits::spinner(
            "owner-sign-in-ring",
            RING,
            c(palette().accent),
        ))
        .child(div().min_w_0().child(text.into()))
}

/// What went wrong, on a danger-tinted card with its mark.
pub(super) fn notice(text: &str) -> Div {
    let p = palette();
    div()
        .w_full()
        .flex()
        .items_start()
        .gap(px(10.))
        .px(px(12.))
        .py(px(11.))
        .rounded(crate::tokens::r(crate::tokens::R_CARD))
        .border_1()
        .border_color(c(p.danger).opacity(0.32))
        .bg(c(p.danger).opacity(0.1))
        .text_size(px(crate::tokens::LABEL))
        .text_color(rgb(p.text))
        .child(div().pt(px(1.)).child(crate::widgets::icons::line(
            "alert-circle",
            16.,
            c(p.danger),
        )))
        .child(div().flex_1().min_w_0().child(text.to_string()))
}

/// [`notice`] with a quiet dismiss button on its right.
pub(super) fn dismissible_notice(
    text: &str,
    id: impl Into<ElementId>,
    on_dismiss: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    use crate::widgets::button::icon_only;
    use crate::widgets::button::{Look, Size, Style};
    use crate::widgets::tooltip::tip;
    notice(text).child(
        div().flex_none().child(
            icon_only(id, Look::new(Style::Ghost, Size::Small).icon("cancel-01"))
                .tooltip(tip(tr("Dismiss")))
                .on_click(on_dismiss),
        ),
    )
}
