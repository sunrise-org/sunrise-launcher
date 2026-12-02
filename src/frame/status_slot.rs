use super::*;

impl Launcher {
    pub(super) fn status_slot(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnimationElement<gpui::Stateful<gpui::Div>>> {
        match self.status_strip(cx) {
            Some(strip) => Some(self.status_strip_enter(strip)),
            None => self.status_strip_exit(cx),
        }
    }

    fn status_strip_enter(
        &mut self,
        strip: Div,
    ) -> gpui::AnimationElement<gpui::Stateful<gpui::Div>> {
        let since = *self.ui.status_strip_since.get_or_insert_with(Instant::now);
        static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        let start = *START.get_or_init(Instant::now);
        let id = since.saturating_duration_since(start).as_micros() as usize;
        let toast_layer = self.toast_layer.clone();
        let measure = gpui::canvas(
            move |bounds, _, cx| {
                let h = f32::from(bounds.size.height);
                if h > 0. {
                    let toast_layer = toast_layer.clone();
                    cx.defer(move |cx| {
                        crate::toast::set_top_extra(h + 8., toast_layer.as_ref(), cx);
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();
        div()
            .id("status-strip-wrapper")
            .relative()
            .flex_none()
            .overflow_hidden()
            // The window's buttons stand at the panel's top right: the strip stops short.
            .mr(px(self.ui.window_controls.get()))
            .with_animation(
                ElementId::named_usize("status-strip-enter", id),
                crate::motion::eased(sunrise_launcher_theme::QUICK),
                |d, p| {
                    if p < 1. {
                        d.max_h(px(64. * p)).opacity(p)
                    } else {
                        d.opacity(1.)
                    }
                },
            )
            .child(strip)
            .child(measure)
    }

    fn status_strip_exit(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnimationElement<gpui::Stateful<gpui::Div>>> {
        crate::toast::set_top_extra(0., self.toast_layer.as_ref(), cx);
        if self.ui.status_strip_since.take().is_some() {
            self.ui.status_strip_gone = Some(Instant::now());
        }
        let quick = sunrise_launcher_theme::QUICK;
        self.ui
            .status_strip_gone
            .filter(|gone| gone.elapsed() < quick.duration())
            .map(|gone| {
                static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
                let start = *START.get_or_init(Instant::now);
                let id = gone.saturating_duration_since(start).as_micros() as usize;
                div().id("status-strip-closing").flex_none().with_animation(
                    ElementId::named_usize("status-strip-exit", id),
                    crate::motion::eased(quick),
                    |d, p| d.h(px((tokens::ACTION + 2.) * (1. - p))),
                )
            })
    }
}
