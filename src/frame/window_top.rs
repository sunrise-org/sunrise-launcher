use super::*;

/// The strip along the page's top that drags the window, as tall as its controls.
const DRAG_STRIP: f32 = 36.;

impl Launcher {
    pub(super) fn window_top(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Div, Option<Div>) {
        let drag = titlebar::drag_area(window, cx);
        let controls = titlebar::controls(&self.theme, window, cx);
        let strip = div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(DRAG_STRIP))
            .flex()
            .child(drag);
        let plate = controls.map(|controls| self.window_controls_plate(controls));
        (strip, plate)
    }

    fn window_controls_plate(&self, controls: Div) -> Div {
        let seen = self.ui.window_controls.clone();
        // On a plate of the page's colour, so the buttons read over a banner's art
        // (stars, a moon) as on a plain page, where the plate doesn't show.
        div()
            .absolute()
            .top_0()
            .right_0()
            .h(px(DRAG_STRIP))
            .bg(rgb(palette().background))
            .rounded_bl(crate::tokens::r(crate::tokens::R_CONTROL))
            .overflow_hidden()
            .child(controls)
            .child(
                gpui::canvas(
                    move |bounds, _, _| seen.set(f32::from(bounds.size.width)),
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
    }
}
