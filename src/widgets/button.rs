//! Buttons: Primary, Secondary, Ghost, Accent and Danger, in Small, Medium and Large, with an
//! optional leading icon, and the square icon button. Every page draws its buttons from here.
//!
//! One look for all of them: a 1 px edge draws every style but Primary and Ghost, hover fades in
//! and press sinks 1 px, focus is the same 2 px ring on every style, and a disabled button is
//! faded with no hover, press or Tab stop.
use super::focus::{c, focus_ring, mix, Reach};
use super::*;
use crate::paint::palette;
use crate::tokens;

/// What a button says it does: the fill and edge it wears.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Style {
    /// The one main action of a view: a fill in the accent.
    Primary,
    /// An outlined control: a hairline edge, no fill.
    Secondary,
    /// Text only, until the pointer is over it.
    Ghost,
    /// A toggle that is on (logs Follow, Shared links): the accent ink as edge and text.
    Accent,
    /// A destructive action (delete, discard, replace): the danger colour as edge and text,
    /// so it never reads as the view's main way forward.
    Danger,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Size {
    Medium,
    Small,
    /// A page's main action: Play, Start, Install.
    Large,
}

/// A button's look: its style and size, an optional leading icon, and whether it is disabled or
/// working.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    pub style: Style,
    pub size: Size,
    pub icon: Option<&'static str>,
    pub disabled: bool,
    /// What the button started is under way: see [`Look::working`].
    pub working: bool,
}

impl Look {
    pub(crate) const fn new(style: Style, size: Size) -> Self {
        Self {
            style,
            size,
            icon: None,
            disabled: false,
            working: false,
        }
    }

    /// The same look with `name` (a line icon, see [`crate::widgets::icons::line`]) before the label.
    pub(crate) const fn icon(self, name: &'static str) -> Self {
        Self {
            icon: Some(name),
            ..self
        }
    }

    pub(crate) const fn disabled(self, yes: bool) -> Self {
        Self {
            disabled: yes,
            ..self
        }
    }

    /// The same look while what it started is under way (a server stopping after Stop): a
    /// turning ring takes the icon's place, or, on a button with no icon, sits over its label,
    /// so the button keeps its size. It keeps its colours, as it hasn't been refused, but takes
    /// no hover, press or focus; the caller leaves the click off meanwhile, so a second press
    /// can't start the work again. A disabled look stays disabled.
    pub(crate) const fn working(self, yes: bool) -> Self {
        Self {
            working: yes,
            ..self
        }
    }
}

/// Which of a button's two labels it shows: the working one while it works.
fn shown_label<T>(working: bool, label: T, working_label: T) -> (T, T) {
    if working {
        (working_label, label)
    } else {
        (label, working_label)
    }
}

/// Medium is the page's control height; Small sits beside dense rows; Large is a page's main
/// action.
impl Size {
    pub(crate) fn height(self) -> f32 {
        match self {
            Size::Medium => tokens::CONTROL,
            Size::Small => tokens::CONTROL_SMALL,
            Size::Large => tokens::ACTION,
        }
    }

    fn pad(self) -> f32 {
        match self {
            Size::Medium => 14.,
            Size::Small => 10.,
            Size::Large => 20.,
        }
    }

    fn gap(self) -> f32 {
        match self {
            Size::Medium | Size::Large => 8.,
            Size::Small => 6.,
        }
    }

    pub(crate) fn icon(self) -> f32 {
        match self {
            Size::Medium | Size::Large => 18.,
            Size::Small => 16.,
        }
    }

    fn text(self) -> f32 {
        match self {
            Size::Medium => tokens::BODY,
            Size::Small => tokens::LABEL,
            Size::Large => tokens::LEAD,
        }
    }

    fn weight(self) -> FontWeight {
        match self {
            Size::Large => FontWeight::SEMIBOLD,
            Size::Medium | Size::Small => FontWeight::MEDIUM,
        }
    }
}

/// The label and icon colour: white on the accent, the accent ink on a toggle that is on, the
/// danger colour on a destructive action, the text colour everywhere else.
pub(crate) fn ink(style: Style) -> u32 {
    match style {
        Style::Primary => palette().accent_on,
        Style::Accent => palette().accent_ink,
        Style::Danger => palette().danger,
        Style::Secondary | Style::Ghost => palette().text,
    }
}

/// The edge: a hairline in `line`, or in the accent ink for the accent outline.
fn edge(style: Style) -> Option<u32> {
    match style {
        Style::Secondary => Some(palette().line),
        Style::Accent => Some(palette().accent_ink),
        Style::Danger => Some(palette().danger),
        Style::Primary | Style::Ghost => None,
    }
}

/// The colour the hover fades in over the face. Primary lightens its accent a little toward
/// the hover tint, so it still reads as the accent.
fn hover_colour(style: Style) -> gpui::Hsla {
    match style {
        Style::Primary => mix(c(palette().accent), c(palette().hover), 0.25),
        Style::Danger => c(palette().danger).opacity(0.14),
        Style::Secondary | Style::Ghost | Style::Accent => c(palette().hover),
    }
}

/// A button with `label` (already translated by the caller) in `look`. The caller attaches the
/// click handler; a disabled button takes no hover, press or keyboard focus, so the caller
/// should not attach one either.
pub(crate) fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    look: Look,
) -> Stateful<Div> {
    make(
        id.into(),
        look,
        false,
        Some(label_box(label.into())),
        None,
        false,
    )
}

/// A [`button`] that says `label` at rest and `working_label` ("Stopping…") while `look` is
/// [working](Look::working), the ring turning in its icon's place, or before the words on a
/// button with no icon. It is as wide as the wider of the two either way, so its row doesn't
/// move as it starts or stops working.
pub(crate) fn button_working(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    working_label: impl Into<SharedString>,
    look: Look,
) -> Stateful<Div> {
    let working = look.working && !look.disabled;
    let ring_in_text = look.icon.is_none();
    let mut busy = label_box(working_label.into());
    if ring_in_text {
        // The ring's box is there at rest too, unseen, so the width doesn't change.
        let ring = div()
            .flex_none()
            .size(px(look.size.icon()))
            .flex()
            .items_center()
            .justify_center()
            .when(working, |d| d.child(ring(look)));
        busy = div()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(look.size.gap()))
            .child(ring)
            .child(busy);
    }
    let (shown, kept) = shown_label(working, label_box(label.into()), busy);
    // The words not shown keep their width in a line of no height: the column is as wide as the
    // wider of the two.
    let text = div()
        .min_w_0()
        .flex()
        .flex_col()
        .items_center()
        .child(shown)
        .child(kept.h_0().overflow_hidden().invisible());
    make(id.into(), look, false, Some(text), None, ring_in_text)
}

/// A label in a button: it ends in an ellipsis rather than running out of a button narrower
/// than it.
fn label_box(text: SharedString) -> Div {
    div().min_w_0().truncate().child(text)
}

/// A [`button`] (or, with no `label`, an icon-only one) whose leading glyph is `lead`, drawn
/// in place of `look`'s icon: for a glyph with its own colour or motion, such as a copy's tick.
pub(crate) fn button_led(
    id: impl Into<ElementId>,
    label: Option<SharedString>,
    look: Look,
    lead: gpui::AnyElement,
) -> Stateful<Div> {
    let square = label.is_none();
    make(
        id.into(),
        Look { icon: None, ..look },
        square,
        label.map(label_box),
        Some(lead),
        false,
    )
}

/// The everyday button: [`Style::Secondary`] at [`Size::Medium`].
pub(crate) fn secondary(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    button(id, label, Look::new(Style::Secondary, Size::Medium))
}

/// A view's main action: [`Style::Primary`] at [`Size::Medium`].
pub(crate) fn primary(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    button(id, label, Look::new(Style::Primary, Size::Medium))
}

/// A destructive action: [`Style::Danger`] at [`Size::Medium`].
pub(crate) fn danger(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    button(id, label, Look::new(Style::Danger, Size::Medium))
}

/// A text link: small text in the accent ink, underlined, with the pointer cursor, brightening
/// toward the text colour under the pointer. For a quiet action inside a line of text or a
/// header (Select all), where a button's box would be too much. The caller attaches `on_click`.
pub(crate) fn link(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    let p = palette();
    let bright = mix(c(p.accent_ink), c(p.text), 0.5);
    div()
        .id(id)
        .reach()
        .flex_none()
        .px(px(2.))
        .text_size(px(tokens::SMALL))
        .text_color(c(p.accent_ink))
        .underline()
        .cursor_pointer()
        .hover(move |s| s.text_color(bright))
        .child(label.into())
}

/// A square icon button (as tall as a Medium button) showing `icon` centred, with `tooltip`
/// (translated by the caller) on hover. Its look is a Medium `style` button with the icon alone.
pub(crate) fn icon_button(
    id: impl Into<ElementId>,
    icon: &'static str,
    tooltip: impl Into<SharedString>,
    style: Style,
) -> Stateful<Div> {
    icon_button_opening(id, icon, tooltip, style, false)
}

/// An [`icon_button`] that can't be pressed now: faded, with `why` as its tooltip in place of
/// what it does. The caller leaves off the click while it is `Some`.
pub(crate) fn icon_button_unless(
    id: impl Into<ElementId>,
    icon: &'static str,
    tooltip: impl Into<SharedString>,
    style: Style,
    why: Option<&'static str>,
) -> Stateful<Div> {
    match why {
        Some(why) => icon_only(id, Look::new(style, Size::Medium).icon(icon).disabled(true))
            .tooltip(crate::widgets::tooltip::tip(crate::i18n::tr(why))),
        None => icon_button(id, icon, tooltip, style),
    }
}

/// An [`icon_button`] that opens a menu, popover or dialog: while that is `open` its tooltip
/// stays away, so it never covers what the button opened.
pub(crate) fn icon_button_opening(
    id: impl Into<ElementId>,
    icon: &'static str,
    tooltip: impl Into<SharedString>,
    style: Style,
    open: bool,
) -> Stateful<Div> {
    let tip: SharedString = tooltip.into();
    // No tooltip at all while it is open: one already up only goes once the element stops
    // asking for it, as GPUI keeps a shown tooltip until the pointer leaves.
    icon_only(id, Look::new(style, Size::Medium).icon(icon)).when(!open, |d| {
        d.tooltip(crate::widgets::tooltip::tip_unless(false, tip))
    })
}

/// A square button showing only `look`'s icon, with no tooltip: for a caller that names it in a
/// tooltip of its own (one read when it shows, or a reason it is disabled). GPUI takes one
/// tooltip per element, so an [`icon_button`] can't take a second.
pub(crate) fn icon_only(id: impl Into<ElementId>, look: Look) -> Stateful<Div> {
    make(id.into(), look, true, None, None, false)
}

/// The shared body of [`button`] and [`icon_button`]: the box, its fill and edge, its hover and
/// press, its icon and label, and the keyboard ring. `square` makes it as wide as it is tall, with
/// no side padding. `lead`, when given, comes before the label in place of the look's icon.
/// `ring_in_text` says `text` draws its own working ring.
fn make(
    id: ElementId,
    look: Look,
    square: bool,
    text: Option<Div>,
    lead: Option<gpui::AnyElement>,
    ring_in_text: bool,
) -> Stateful<Div> {
    // The hover and press state is keyed by the id's text, as the other shared controls key it.
    let key = SharedString::from(id.to_string());
    let (style, size) = (look.style, look.size);
    let text_ink = c(ink(style));
    let edge_colour = edge(style).map_or(gpui::transparent_black(), c);
    let el = div()
        .id(id)
        .relative()
        .tab_index(0)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(size.gap()))
        .h(px(size.height()))
        .px(px(if square { 0. } else { size.pad() }))
        .when(square, |d| d.w(px(size.height())))
        .rounded(tokens::r(tokens::R_CONTROL))
        .border_1()
        .border_color(edge_colour)
        .text_color(text_ink)
        .text_size(px(size.text()))
        .font_weight(size.weight())
        .when(style == Style::Primary, |d| d.bg(c(palette().accent)))
        // An enabled Primary stands off the page: a faint edge toward its ink and a soft
        // shadow, so a pale accent still reads as a live button and not a dimmed one.
        .when(style == Style::Primary && !look.disabled, |d| {
            let p = palette();
            d.border_color(mix(c(p.accent), c(p.accent_on), 0.3))
                .shadow(vec![gpui::BoxShadow {
                    color: gpui::hsla(0., 0., 0., 0.35),
                    offset: gpui::point(px(0.), px(2.)),
                    blur_radius: px(8.),
                    spread_radius: px(0.),
                    inset: false,
                }])
        })
        // Every style shows focus the same way: the ring outside the edge.
        .focus_visible(|s| s.shadow(focus_ring(palette().focus)));
    if look.disabled {
        // A disabled Primary sinks into the page: its fill leans toward the background as well
        // as being faded, so it can't be taken for the accent at rest.
        let sunk = (style == Style::Primary)
            .then(|| mix(c(palette().accent), c(palette().background), 0.6));
        return el
            .when_some(sunk, |d, fill| d.bg(fill))
            .opacity(crate::theme::DISABLED)
            .cursor_default()
            .tab_stop(false)
            .children(
                look.icon
                    .map(|name| crate::widgets::icons::line(name, size.icon(), text_ink)),
            )
            .children(lead)
            .children(text);
    }
    if look.working {
        return working(el, look, lead, text, ring_in_text);
    }
    let hover = hover_colour(style);
    let layer = hover_fade(
        &key,
        || {
            div()
                .absolute()
                .inset_0()
                .rounded(tokens::r(tokens::R_CONTROL))
        },
        move |d, a| {
            d.bg(gpui::Hsla {
                a: hover.a * a,
                ..hover
            })
        },
    );
    let el = track_hover(el.cursor_pointer(), key.clone())
        .child(layer)
        .children(
            look.icon
                .map(|name| crate::widgets::icons::line(name, size.icon(), text_ink)),
        )
        .children(lead)
        .children(text);
    press(el, &key, |d| d.top(px(1.)))
}

/// A working button's face (see [`Look::working`]): its colours at rest, no hover or press, and
/// the turning ring in place of its icon, or over its hidden label when it has none, unless
/// `ring_in_text` (the text draws it).
fn working(
    el: Stateful<Div>,
    look: Look,
    lead: Option<gpui::AnyElement>,
    text: Option<Div>,
    ring_in_text: bool,
) -> Stateful<Div> {
    let el = el.cursor_default().tab_stop(false);
    if ring_in_text {
        return el.children(text);
    }
    if look.icon.is_some() || lead.is_some() || text.is_none() {
        // The ring in the icon's box, so the label stays where it was.
        let slot = div()
            .flex_none()
            .size(px(look.size.icon()))
            .flex()
            .items_center()
            .justify_center()
            .child(ring(look));
        return el.child(slot).children(text);
    }
    el.children(text.map(|t| t.invisible())).child(
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(ring(look)),
    )
}

/// The working ring for a button in `look`, in its label's ink.
fn ring(look: Look) -> gpui::AnyElement {
    crate::widgets::motion_bits::spinner("working", ring_size(look.size), c(ink(look.style)))
}

/// The working ring's size in a button: a little inside the icon's box, as the line icons sit.
fn ring_size(size: Size) -> f32 {
    size.icon() - 4.
}

#[cfg(test)]
mod tests;

/// A tab-row action: a Secondary Medium button with `icon` and `label`, or, when `compact`, the
/// icon alone with `label` as its tooltip. The caller attaches the click.
pub(crate) fn tab_action(
    id: impl Into<ElementId>,
    label: &'static str,
    icon: &'static str,
    compact: bool,
) -> Stateful<Div> {
    let look = Look::new(Style::Secondary, Size::Medium).icon(icon);
    if compact {
        icon_only(id, look).tooltip(crate::widgets::tooltip::tip(label))
    } else {
        button(id, label, look)
    }
}
