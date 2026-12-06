//! A box of text to read and take away: a JSON preview, a code block, a rule to paste
//! elsewhere. Its text can be selected like any page text ([`crate::selectable`]), and a copy
//! button sits in the box's top-right corner, on the box itself rather than on the text, so it
//! stays put while the text scrolls under it. A copy turns it into a tick that pops in, then it
//! eases back to the copy glyph.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    div, px, rgb, Div, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, StyledText,
};

use crate::paint::palette;
use crate::selectable::Selectable;

/// A box of `blocks` (paragraphs, shown with a little space between; one block keeps its own
/// line breaks). Copy takes them all, a blank line between blocks. `max_h` makes the text
/// scroll inside the box past that height. The box comes in the field look; style the
/// returned element (fill, corners, type) to suit where it sits.
pub fn code_box(id: impl Into<SharedString>, blocks: Vec<SharedString>, max_h: Option<f32>) -> Div {
    let id: SharedString = id.into();
    let whole: String = blocks
        .iter()
        .map(|b| b.trim_end())
        .collect::<Vec<_>>()
        .join("\n\n");
    let text = div()
        .id(SharedString::from(format!("{id}-text")))
        .flex()
        .flex_col()
        .gap(px(6.))
        .p(px(12.))
        // Room for the button, so it never sits over the end of the first line.
        .pr(px(44.))
        .when_some(max_h, |d, h| {
            d.max_h(px(h))
                .overflow_y_scroll()
                .on_scroll(|_, _, cx| cx.stop_propagation())
        })
        .children(blocks.into_iter().enumerate().map(|(n, b)| {
            let b: SharedString = b.trim_end().to_string().into();
            Selectable::styled(("code-box-block", n), StyledText::new(b))
        }));
    div()
        .relative()
        .min_w_0()
        .rounded(crate::tokens::r(crate::tokens::R_CONTROL))
        .bg(rgb(palette().field))
        .border_1()
        .border_color(rgb(palette().divider))
        .font_family(crate::theme::MONO)
        .text_size(px(crate::tokens::SMALL))
        .text_color(rgb(palette().muted))
        .child(text)
        .child(copy_button(id, whole))
}

/// The copy button for a box's corner: put it in a `relative` box, after the text.
pub(crate) fn copy_button(id: SharedString, whole: String) -> impl IntoElement {
    div().occlude().absolute().top(px(10.)).right(px(6.)).child(
        crate::widgets::motion_bits::copy_icon(
            SharedString::from(format!("{id}-copy-button")),
            whole,
        ),
    )
}
