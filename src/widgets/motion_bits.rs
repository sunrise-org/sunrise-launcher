//! Small shared animations: the icon-only copy button (its tick is `copies::tick`), the
//! chevron that turns as a menu or section opens, and the ring that turns while work goes on.
use super::*;

use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use gpui::{px, AnimationExt, AnyElement, ElementId, Hsla, InteractiveElement, IntoElement};
use sunrise_launcher_theme::{Motion, MOVE};

use super::focus::{c, Reach};
use crate::paint::palette;

/// A chevron's turn between closed and open.
const TURN: Motion = Motion {
    name: "turn",
    ms: 180,
    curve: MOVE.curve,
};

thread_local! {
    /// Each chevron's last state (open or not) and how often it has changed, so it turns only
    /// when its menu opens or closes, never as a page is first drawn.
    static FOLDS: RefCell<HashMap<SharedString, (bool, usize)>> = RefCell::new(HashMap::new());
}

/// How often the chevron `id` has turned, drawn now with `open`: the first time it is drawn it
/// hasn't turned, whatever the state; each change after that is one more turn.
fn turns_after(
    folds: &mut HashMap<SharedString, (bool, usize)>,
    id: SharedString,
    open: bool,
) -> usize {
    let (was, turns) = folds.entry(id).or_insert((open, 0));
    if *was != open {
        *was = open;
        *turns += 1;
    }
    *turns
}

/// An icon-only copy button: copies `text` and turns into the tick for a moment, with no toast.
/// The click goes no further, so a card it sits on (a toast) doesn't take it as its own.
pub(crate) fn copy_icon(id: impl Into<SharedString>, text: String) -> Stateful<Div> {
    let name: SharedString = id.into();
    let key = super::copies::copy_key(&name, &text);
    let fill = hover_fade(
        &name,
        || {
            div()
                .absolute()
                .inset_0()
                .rounded(crate::tokens::r(crate::tokens::R_CONTROL))
        },
        |d, a| {
            let hover: Hsla = c(palette().hover);
            d.bg(hover.opacity(hover.a * a))
        },
    );
    let glyph = match super::copies::copied(&key) {
        Some(n) => super::copies::tick(&name, n, 16., c(palette().success)),
        None => crate::widgets::icons::line("copy-01", 16., c(palette().muted)).into_any_element(),
    };
    let face = div()
        .id(name.clone())
        .tab_index(0)
        .relative()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(px(26.))
        // As tall as the line it sits on: the card keeps its height.
        .my(px(-4.))
        .rounded(crate::tokens::r(crate::tokens::R_CONTROL))
        .border_1()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .focus_visible(|s| s.border_color(c(palette().focus)))
        .seen()
        .child(fill)
        .child(glyph)
        .tooltip(crate::widgets::tooltip::tip(tr("Copy")))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            super::copies::copy_now(key.clone(), text.clone(), window, cx);
        });
    track_hover(face, name)
}

/// A menu's chevron: pointing down while closed and up while open, turning a half turn between
/// the two as it opens and closes. `id` names it among the others.
pub(crate) fn chevron(
    id: impl Into<SharedString>,
    open: bool,
    size: f32,
    color: Hsla,
) -> AnyElement {
    turning(id.into(), open, "arrow-down-01", PI, size, color)
}

/// A section's chevron: pointing right while folded and down while open, turning a quarter
/// between the two, as [`chevron`] turns.
pub(crate) fn disclosure(
    id: impl Into<SharedString>,
    open: bool,
    size: f32,
    color: Hsla,
) -> AnyElement {
    turning(id.into(), open, "arrow-right-01", FRAC_PI_2, size, color)
}

/// `glyph` turned by `turn` (radians, clockwise) while open, easing between closed and open each
/// time `open` changes after its first frame. Under reduced motion it jumps to its end.
fn turning(
    id: SharedString,
    open: bool,
    glyph: &'static str,
    turn: f32,
    size: f32,
    color: Hsla,
) -> AnyElement {
    let turns = FOLDS.with_borrow_mut(|folds| turns_after(folds, id.clone(), open));
    let at = move |t: f32| gpui::Transformation::rotate(gpui::radians(turn * t));
    let chevron = crate::widgets::icons::line(glyph, size, color);
    if turns == 0 || crate::motion::still() {
        return chevron
            .with_transformation(at(if open { 1. } else { 0. }))
            .into_any_element();
    }
    chevron
        .with_animation(
            ElementId::Name(format!("{id}-turn-{turns}").into()),
            crate::motion::eased(TURN),
            move |d, t| d.with_transformation(at(if open { t } else { 1. - t })),
        )
        .into_any_element()
}

/// One turn of the working ring.
const SPIN: std::time::Duration = std::time::Duration::from_millis(900);

/// A small ring `size` across: a faint circle with a quarter of it in `ink`, turning for as long
/// as it is shown (held back while the system saves power), and still under reduced motion. It
/// says that something is under way: a sign-in waiting, a button's work.
pub(crate) fn spinner(id: impl Into<ElementId>, size: f32, ink: Hsla) -> AnyElement {
    let track = ink.opacity(ink.a * 0.25);
    let stroke = ring_stroke(size);
    let frame = div().flex_none().size(px(size));
    if crate::motion::still() {
        return frame
            .child(ring(0.125, size, stroke, ink, track))
            .into_any_element();
    }
    frame
        .with_animation(
            id,
            crate::motion::endless(gpui::Animation::new(SPIN).repeat()),
            move |d, t| d.child(ring(t, size, stroke, ink, track)),
        )
        .into_any_element()
}

/// The ring's stroke for its size: 2 px at the sizes buttons and lines use, never under 1.5.
fn ring_stroke(size: f32) -> f32 {
    (size / 8.).clamp(1.5, 2.5)
}

/// The ring turned `turn` of the way round (0 to 1).
fn ring(turn: f32, size: f32, stroke: f32, ink: Hsla, track: Hsla) -> gpui::Canvas<()> {
    gpui::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let side = f32::from(bounds.size.width).min(f32::from(bounds.size.height));
            let radius = (side - stroke) / 2.;
            let middle = (
                f32::from(bounds.origin.x) + side / 2.,
                f32::from(bounds.origin.y) + side / 2.,
            );
            let at = |angle: f32| {
                gpui::point(
                    px(middle.0 + radius * angle.cos()),
                    px(middle.1 + radius * angle.sin()),
                )
            };
            let radii = gpui::point(px(radius), px(radius));
            let mut circle = gpui::PathBuilder::stroke(px(stroke));
            circle.move_to(at(0.));
            circle.arc_to(radii, px(0.), false, true, at(PI));
            circle.arc_to(radii, px(0.), false, true, at(0.));
            if let Ok(path) = circle.build() {
                window.paint_path(path, track);
            }
            let from = turn * TAU - FRAC_PI_2;
            let mut arc = gpui::PathBuilder::stroke(px(stroke));
            arc.move_to(at(from));
            arc.arc_to(radii, px(0.), false, true, at(from + FRAC_PI_2));
            if let Ok(path) = arc.build() {
                window.paint_path(path, ink);
            }
        },
    )
    .size(px(size))
}

#[cfg(test)]
mod tests;
