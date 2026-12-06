//! The card a dialog's first step offers a way to start with: a picture band with the way's icon
//! in the accent, then its name and a short line. The Create a server and New profile dialogs
//! open with a row of these.
use crate::paint::palette;
use crate::tokens;
use crate::widgets::focus::Reach as _;
use gpui::prelude::*;
use gpui::{div, px, rgb, FontWeight, SharedString, Stateful};

/// How tall the picture band at a card's top is.
const BAND_H: f32 = 110.;

/// A start card: `icon` over `title` and `line` (none when empty). The caller adds the press.
pub(crate) fn start_card(
    id: impl Into<SharedString>,
    icon: &'static str,
    title: impl Into<SharedString>,
    line: impl Into<SharedString>,
) -> Stateful<gpui::Div> {
    let p = palette();
    let line: SharedString = line.into();
    div()
        .id(id.into())
        .reach()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(tokens::r(tokens::R_PANEL))
        .border_1()
        .border_color(p.input_edge())
        .bg(rgb(p.field))
        .cursor_pointer()
        .hover(move |s| s.border_color(rgb(p.muted)))
        .child(
            div()
                .h(px(BAND_H))
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(p.hover))
                .child(crate::widgets::icons::line(
                    icon,
                    34.,
                    rgb(soft_accent(p.accent)).into(),
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .px(px(14.))
                .pt(px(12.))
                .pb(px(14.))
                .child(
                    div()
                        .truncate()
                        .text_size(px(tokens::BODY))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title.into()),
                )
                .when(!line.is_empty(), |d| {
                    d.child(
                        div()
                            .truncate()
                            .text_size(px(tokens::SMALL))
                            .text_color(rgb(p.muted))
                            .child(line),
                    )
                }),
        )
}

/// The icon's ink: the accent lightened, so it glows softly on the band rather than shouting.
fn soft_accent(accent: u32) -> u32 {
    sunrise_launcher_theme::glass::mix_oklab(accent, 0xffffff, 0.72)
}
