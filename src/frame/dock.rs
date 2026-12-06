//! The dock: what the launcher has to say while the player works, floating over the page's
//! foot. The work under way (the status strip), Play's word off Home, a setting that wasn't
//! saved and the open page's own notices (a hosted server's problem, a Save's outcome) all go
//! here, never into the page's flow: a notice that comes and goes with a press must not push
//! the page down and pull it back up.
use super::*;

/// How far the dock floats from the panel's sides and foot.
const EDGE: f32 = 16.;
/// The widest the dock grows: a line to read, not a page.
const WIDTH: f32 = 720.;

impl Launcher {
    /// The dock for the frame to lay over the page, or None while nothing has anything to say.
    pub(super) fn dock(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let mut said: Vec<Div> = Vec::new();
        // A banner brings its own ground; the strips' plates their own shadow (`lift`).
        said.extend(self.settings_save_notice(cx).map(lift));
        said.extend(self.registry_notice_strip(cx));
        said.extend(self.page_notices(cx));
        said.extend(self.status_strip(cx));
        if said.is_empty() {
            self.ui.dock_since = None;
            self.ui.dock_height.set(0.);
            return None;
        }
        let since = *self.ui.dock_since.get_or_insert_with(Instant::now);
        static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        let start = *START.get_or_init(Instant::now);
        let id = since.saturating_duration_since(start).as_micros() as usize;
        let seen = self.ui.dock_height.clone();
        let entity = cx.entity().downgrade();
        let measure = gpui::canvas(
            move |bounds, _, cx| {
                let tall = f32::from(bounds.size.height) + EDGE;
                if (seen.get() - tall).abs() >= 1. {
                    seen.set(tall);
                    // The page's room after its end follows on the next frame.
                    let entity = entity.clone();
                    cx.defer(move |cx| {
                        entity.update(cx, |_, cx| cx.notify()).ok();
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();
        Some(
            div()
                .id("page-dock")
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(EDGE))
                .px(px(EDGE))
                .flex()
                .justify_center()
                .child(
                    div()
                        .id("page-dock-plates")
                        // Presses on the dock are its own, never the page's under it; beside
                        // it the page takes them as ever.
                        .occlude()
                        .w_full()
                        .max_w(px(WIDTH))
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .relative()
                        .children(said)
                        .child(measure),
                )
                // It rises into place once as it appears; under reduced motion it is simply there.
                .with_animation(
                    ElementId::named_usize("page-dock-enter", id),
                    crate::motion::eased(sunrise_launcher_theme::QUICK),
                    |d, p| d.opacity(p).bottom(px(EDGE - tokens::RISE * (1. - p))),
                )
                .into_any_element(),
        )
    }

    /// The open page's own notices, each on its plate.
    fn page_notices(&mut self, cx: &mut Context<Self>) -> Vec<Div> {
        match self.ui.page {
            Page::Hosting => self.hosting_notices(cx).into_iter().map(grounded).collect(),
            Page::Skins => self.look_notices(cx).map(framed).into_iter().collect(),
            Page::Discover | Page::Packs | Page::PackFind | Page::Project | Page::PackProject => {
                self.mods_result_line(cx).map(framed).into_iter().collect()
            }
            _ => Vec::new(),
        }
    }
}

/// A notice on a plate of its own: the page's card colour under it, so it reads over whatever
/// the page shows beneath, its edge and a shadow lifting it off the page.
fn framed(notice: Div) -> Div {
    lift(
        notice
            .px(px(14.))
            .py(px(10.))
            .rounded(crate::tokens::r(crate::tokens::R_CARD))
            .border_1()
            .border_color(palette().rule())
            .bg(palette().card()),
    )
}

/// A notice drawn with its own edge (and maybe a see-through tint), set on the card colour so
/// the page doesn't show through it.
fn grounded(notice: Div) -> Div {
    lift(
        div()
            .rounded(crate::tokens::r(crate::tokens::R_CONTROL))
            .bg(palette().card())
            .child(notice),
    )
}

impl Launcher {
    /// The room a page that scrolls leaves after its end: its own `pad`, and the dock's height
    /// while the dock floats over the page's foot. Only the end grows, so nothing on screen moves
    /// as the dock comes and goes.
    pub(crate) fn room_under(&self, pad: f32) -> f32 {
        pad + self.ui.dock_height.get()
    }
}

/// The shadow that lifts a plate of the dock off the page under it.
pub(crate) fn lift(plate: Div) -> Div {
    plate.shadow(vec![gpui::BoxShadow {
        color: gpui::hsla(0., 0., 0., 0.28),
        offset: gpui::point(px(0.), px(6.)),
        blur_radius: px(20.),
        spread_radius: px(0.),
        inset: false,
    }])
}
