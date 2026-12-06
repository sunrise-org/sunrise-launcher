//! The toasts' own view, drawn over the launcher's. A card's slide, fade and timer bar draw
//! frames for this column alone: inside the launcher's view each of those frames rebuilt the
//! whole window (banner, lists, sidebar), which is what made several toasts at once stutter.
use super::*;
use gpui::{Context, Render, WeakEntity, Window};

/// The column of toasts, over every page and dialog.
pub(crate) struct Layer;

impl Render for Layer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.entity().downgrade();
        // Under the strip along the page's top that holds the window's controls (36 px). The
        // status strip floats at the page's foot, so nothing else is in the way.
        let top = 36. + 8.;
        div().size_full().children(toast_stack(top, Some(me)))
    }
}

/// Draws the column again: a card was said, held, let go or clicked away.
pub(crate) fn redraw(layer: Option<&WeakEntity<Layer>>, cx: &mut gpui::App) {
    if let Some(layer) = layer.and_then(WeakEntity::upgrade) {
        layer.update(cx, |_, cx| cx.notify());
    }
}
