//! The bar under a list while rows are ticked: how many (a chip that clears them), Select all
//! while some are left, and quiet buttons for what applies to them. A borderless card as wide as
//! the list's cards, lifted off the panel's edge, its corners as the player set them; it rises in on the quick curve, and is simply there under reduced
//! motion.
use crate::paint::palette;
use crate::tokens;
use crate::widgets::button::{button, Look, Size, Style};
use crate::widgets::focus::{c, mix, Reach as _};
use gpui::{
    div, prelude::*, px, rgb, AnimationExt, AnyElement, App, ClickEvent, Div, ElementId,
    FontWeight, SharedString, Stateful, Window,
};
use sunrise_launcher::i18n::{tr, trf};

/// The bar's Select all, shown while some rows of the list are still unticked. The caller adds
/// its click.
pub(crate) fn select_all(id: impl Into<ElementId>) -> Stateful<Div> {
    button(id, tr("Select all"), Look::new(Style::Ghost, Size::Small))
}

/// One of the bar's buttons. Not `usable`, it is drawn dim and takes no Tab stop: the caller
/// adds a click only to a usable one.
pub(crate) fn action(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    usable: bool,
    destructive: bool,
) -> Stateful<Div> {
    action_with(id, label, None, usable, destructive)
}

/// [`action`] with a line icon before its label. A destructive one always wears the bin.
pub(crate) fn action_with(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon: Option<&'static str>,
    usable: bool,
    destructive: bool,
) -> Stateful<Div> {
    let look = Look::new(Style::Ghost, Size::Small);
    let look = match (destructive, icon) {
        (true, _) => look.icon("delete-02"),
        (false, Some(icon)) => look.icon(icon),
        (false, None) => look,
    };
    let button = button(id, label, look);
    // A quiet red word that fills faintly under the pointer: the bar offers it, never urges it.
    let button = if destructive {
        let danger = c(palette().danger);
        button
            .text_color(danger)
            .hover(move |s| s.bg(danger.opacity(0.14)))
    } else {
        button
    };
    if usable {
        button
    } else {
        button.opacity(0.45).cursor_default().tab_stop(false)
    }
}

/// How many are ticked, as one chip that clears them all, with a × to say so.
fn count_chip(
    count: usize,
    clear: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let p = palette();
    div()
        .id("selection-clear")
        .reach()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .h(px(28.))
        .pl(px(12.))
        .pr(px(8.))
        .rounded(tokens::r(tokens::R_CONTROL))
        .bg(c(p.hover))
        .hover(move |s| s.bg(mix(c(p.hover), c(p.text), 0.08)))
        .cursor_pointer()
        .text_size(px(tokens::LABEL))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(c(p.text))
        .child(crate::selectable::selectable(trf(
            "{count} selected",
            &[("count", &count.to_string())],
        )))
        .child(crate::widgets::icons::line("cancel-01", 14., c(p.muted)))
        .tooltip(crate::widgets::tooltip::tip(tr("Clear")))
        .on_click(clear)
}

/// The bar: the count (a click clears it), Select all while some rows are left, then `actions`
/// on the right.
pub(crate) fn bar(
    count: usize,
    clear: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    select_all: Option<Stateful<Div>>,
    actions: Vec<AnyElement>,
) -> AnyElement {
    div()
        .id("selection-bar")
        .flex_none()
        .overflow_hidden()
        // Room for the card's shadow, and a gap under it to the panel's edge.
        .pt(px(8.))
        .pb(px(12.))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .px(px(8.))
                .py(px(8.))
                .min_h(px(48.))
                .rounded(tokens::r(tokens::R_CARD))
                .bg(rgb(palette().raised))
                .shadow_md()
                .child(count_chip(count, clear))
                .children(select_all)
                .child(div().flex_1())
                .children(actions),
        )
        .with_animation(
            "selection-bar-in",
            crate::motion::eased(sunrise_launcher_theme::QUICK),
            |bar, progress| {
                if progress < 1. {
                    bar.max_h(px(180. * progress)).opacity(progress)
                } else {
                    bar.opacity(1.)
                }
            },
        )
        .into_any_element()
}
