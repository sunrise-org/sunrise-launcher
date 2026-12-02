//! The launcher frame owns navigation and the single launch transaction. Backends still
//! own the on-disk formats, Microsoft device flow, preparation and process lifecycle.
use super::*;
use crate::paint::{palette, HomePhoto};
use crate::sheets::Sheet;
use gpui::{rgb, AnimationExt};

mod page;
mod play;
pub(crate) use crate::widgets::focus::Reach;
use crate::widgets::scrolls::scrolls_begin;
pub(crate) use page::{Page, ProfileRows, State};

/// The strip along the page's top that drags the window, as tall as its controls.
const DRAG_STRIP: f32 = 36.;

impl Launcher {
    /// Shows `page`, remembering the one left so Back returns to it.
    pub(super) fn navigate(&mut self, page: Page) {
        if page != self.ui.page {
            let from = self.ui.page;
            self.ui.remember(from);
        }
        self.open_page(page);
    }

    /// Back: shows the page navigated away from last. Returns whether there was one.
    pub(super) fn go_back(&mut self) -> bool {
        // A mod's or pack's page has its own way back (a dependency returns to the mod it was
        // opened from); the rest of the time Back is the history.
        if self.ui.page.is_details() && self.details_go_back() {
            return true;
        }
        let Some(page) = self.ui.back.pop() else {
            return false;
        };
        self.open_page(page);
        true
    }

    /// Shows `page` without remembering the one left (`navigate` and Back do that).
    fn open_page(&mut self, page: Page) {
        let before = self.ui.page;
        match page {
            Page::Discover => self.open_mods(),
            // The profile's resource packs are Home's Packs tab; the shelf of the data packs
            // opens from Discover's "Installed" link for that kind.
            Page::Packs => {
                self.select_home_tab(crate::home::tabs::Collection::Resource);
                self.ui.page = Page::Home;
            }
            Page::Skins => {
                self.skins_open();
                self.ui.page = page;
            }
            // A hosted server's page needs a server: with none open, its list is Home's tab.
            Page::Hosting if !self.hosted_open() => self.show_saved_servers(),
            _ => self.ui.page = page,
        }
        self.finish_page_change(before);
    }

    pub(crate) fn finish_page_change(&mut self, before: Page) {
        if self.ui.page != before {
            // "Your data" stays open while the player is on Settings, and closes once they leave.
            if before == Page::Settings {
                self.collection.view = None;
            }
            if before == Page::Hosting {
                self.servers.reset_public_lookup();
            }
            self.close_server_layers();
            self.storage_builds.confirm = None;
            self.storage_confirm = None;
            if self.ui.page == Page::Settings
                && self.ui.settings.section == settings::Section::Storage
            {
                self.refresh_storage(None, false);
            }
            self.refresh_open_storage_builds();
        }
    }

    fn begin_frame(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Option<HomePhoto>, std::time::Instant) {
        crate::clock::set_preference(
            self.settings.reduce_motion,
            self.settings.reduced_graphics(),
        );
        cx.set_reduce_motion(crate::motion::still());
        crate::motion::note_power(cx);
        crate::motion::note_benchmark(self.bench.is_some());
        crate::widgets::dropdown::new_frame(&self.theme);
        let size = window.viewport_size();
        self.window_width = f32::from(size.width);
        self.window_height = f32::from(size.height);
        self.scale = window.scale_factor();
        self.scale_factor = self.scale;
        self.window_long_side = self.window_width.max(self.window_height);
        // Tint the frame from the very same decoded picture that will be drawn behind the page.
        // The picture is behind every page, not Home's alone, so leaving Home keeps it.
        let photo = self.home_photo(window, cx);
        crate::paint::begin(&self.theme);
        scrolls_begin();
        // Records start-up and UI frame times, and lets a benchmark window begin once the
        // window has drawn. Nothing on screen is read here: a benchmark reads where the build
        // list was left, and moves it, between frames (`bench_wheel`).
        let now = std::time::Instant::now();
        self.ui.rail_drawn = Some(self.rail_open_at(now));
        #[cfg(test)]
        if let Some(open) = self.ui.rail_pin {
            self.ui.rail_drawn = Some(open);
        }
        let gap = self.perf.frame(now);
        if let Some(bench) = &mut self.bench {
            bench.frame(now, gap);
        }
        (photo, now)
    }

    fn home_banner_art(&mut self, page: Page, photo: &Option<HomePhoto>, window: &mut Window) {
        // The scenery (or the player's picture) stands in the profile banner, not behind the
        // window: the window is the flat chrome and the page one solid panel.
        self.ui.home.art = (page == Page::Home && self.settings.scenery()).then(|| {
            // A built-in theme draws its blocky banner (Sunrise's by night or by day); a picture
            // or a theme of the player's own stands its scene.
            let design = photo
                .is_none()
                .then(|| self.banner_design_id().and_then(crate::home::banner_art));
            match design.flatten() {
                Some(art) => crate::home::Art::Fading(art),
                None => crate::home::Art::Scene(self.ui.backdrop.render(
                    &self.settings,
                    &self.theme,
                    photo.clone(),
                    window,
                )),
            }
        });
    }

    fn begin_page_state(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        crate::selectable::begin();
        crate::tokens::set_roundness(self.corner_roundness());
        // The plates drawn with `glass::backdrop` (the title bar, dialogs' backdrops) take the
        // theme's own plate colour, not the Outline look's default.
        crate::glass::set_panel(self.theme.look.plate);
        self.modal_before(window, cx);
        self.servers.note_focus(window, cx);
        if window.focused(cx).is_none() {
            window.focus(&self.root_focus, cx);
        }
        // Tooltips made from here to the layers belong to the page (`tooltip::tip`).
        crate::widgets::tooltip::tips_page(self.layer_open());
    }

    pub(super) fn frame(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let page = self.ui.page;
        let (photo, now) = self.begin_frame(window, cx);
        self.home_banner_art(page, &photo, window);
        self.begin_page_state(window, cx);
        let rail = self.sidebar(cx);
        if self.ui.rail.is_some_and(|fade| fade.moving(now)) {
            window.request_animation_frame();
        }
        // No title bar: the window's controls and its drag strip lie along the page's top edge.
        let drag = titlebar::drag_area(window, cx);
        let controls = titlebar::controls(&self.theme, window, cx);
        let content = match page {
            Page::Settings => self.settings(window, cx),
            Page::Skins => self.skins_page(window, cx).into_any_element(),
            Page::Home => self.home(window, cx),
            // The hosted server's page draws its whole self: banner, back link, sections.
            Page::Hosting => self.hosting(cx),
            _ => self.mods(window, cx),
        };
        let content = if let Some(at) = self.ui.page_transition(page, now, crate::motion::still()) {
            static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
            let start = *START.get_or_init(Instant::now);
            let id = at.saturating_duration_since(start).as_micros() as usize;
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .child(content)
                .with_animation(
                    ElementId::named_usize("page-turn", id),
                    crate::motion::eased(crate::motion::PAGE),
                    |d, p| d.opacity(p).top(px(tokens::RISE * (1. - p))),
                )
                .into_any_element()
        } else {
            content
        };
        let status = self.status_strip(cx);
        let status = if let Some(strip) = status {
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
            Some(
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
                    .child(measure),
            )
        } else {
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
        };
        // The page panel sits flush against the sidebar, a hairline between them, and runs to the
        // window's edges. A strip along its top drags the window; whatever is drawn over it
        // (a banner's buttons) takes its own presses first.
        let pane = div()
            .relative()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(rgb(palette().background))
            .border_l_1()
            .border_color(rgb(palette().divider))
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(DRAG_STRIP))
                    .flex()
                    .child(drag),
            )
            .children(status)
            .children(self.registry_notice_strip(cx))
            .child(content)
            .children(controls.map(|controls| {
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
            }));
        let mut frame = div()
            .id("launcher-frame")
            .track_focus(&self.root_focus)
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .text_color(rgb(palette().text))
            .font_family(sunrise_launcher_theme::glass::FONT)
            .text_size(px(tokens::BODY))
            .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                // An open menu that filters as it is typed in takes the keys first.
                if crate::widgets::dropdown::type_key(ev, window, cx) {
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                let k = &ev.keystroke;
                // Alt+Left goes back, unless a layer (a dialog, a sheet, the search) has the keys.
                if k.modifiers.alt && k.key == "left" && !this.layer_open() && this.go_back() {
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                let command = if cfg!(target_os = "macos") {
                    k.modifiers.platform
                } else {
                    k.modifiers.control
                };
                if !command || k.modifiers.shift || k.modifiers.alt {
                    return;
                }
                match k.key.as_str() {
                    "k" if this.toggle_search() => {}
                    "b" if !this.layer_open() => this.toggle_sidebar(),
                    "f" if this.focus_browse_search(window, cx) => {}
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                match ev.keystroke.key.as_str() {
                    "tab" => {
                        if ev.keystroke.modifiers.shift {
                            window.focus_prev(cx)
                        } else {
                            window.focus_next(cx)
                        }
                    }
                    "escape" if this.viewer_close(cx) => {}
                    "left" if this.viewer_step(-1, cx) => {}
                    "right" if this.viewer_step(1, cx) => {}
                    "escape" if this.sign_in_screen.open && this.close_sign_in_menu() => {}
                    "escape" if this.sign_in_screen.open => {
                        this.cancel_sign_in();
                        this.sign_in_screen.open = false;
                    }
                    "escape" if this.sheet_escape() => {}
                    "escape" if this.instances.dialog.is_some() => {
                        this.instance_escape();
                    }
                    "escape" if this.ui.page == Page::Hosting && this.hosting_escape() => {}
                    "escape" if this.servers_escape() => {}
                    // Ticked mods or packs: Escape clears them, Ctrl/Cmd+A ticks every row shown.
                    "escape" | "a" if this.selection_key(ev, window) => {}
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .children(self.settings_save_notice(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .when_some(titlebar::inset(window), |d, inset| d.p(px(inset)))
                    .child(rail)
                    .child(pane),
            );
        // What lies over the page, bottom to top. The top one has the keyboard (`modal`).
        crate::widgets::tooltip::tips_layers();
        self.versions_focus(window);
        let create = (page == Page::Home && self.home_on_servers())
            .then(|| self.hosting_create(cx))
            .flatten();
        let sheet = self.live_sheet(window, cx);
        let sign_in = self.sign_in_screen.open.then(|| self.owner_screen(cx));
        let profile = self.profile_dialog(cx);
        let mut layers: Vec<_> = [create, profile, sheet, sign_in]
            .into_iter()
            .flatten()
            .collect();
        let top = self.modal(layers.pop(), window, cx);
        frame = frame.children(layers).children(top);
        frame = frame.children(self.viewer(window, cx));
        self.pictures.free_retired(window);
        div()
            .relative()
            .size_full()
            .bg(rgb(palette().chrome))
            .child(frame)
            .children(titlebar::resize_handles(window))
    }
}

#[cfg(test)]
mod tests;
