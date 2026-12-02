//! The hosted server's banner, built as the profile's is: the theme's banner design behind it,
//! the way back to the profile's Servers in its top-left corner, and in its middle the server's
//! picture and name, how it is doing, its main actions and the game build it runs.
use super::widgets::*;
use super::*;
use crate::widgets::button::{button, icon_button_unless, Look, Size, Style};

/// As tall as the profile's banner: the blocky designs' 50 rows of 6 px.
const BANNER_HEIGHT: f32 = 300.;
/// The main action's width, as Play's on the profile banner; narrower at a small window.
const PRIMARY_WIDTH: f32 = 196.;
const PRIMARY_WIDTH_COMPACT: f32 = 132.;

impl Launcher {
    /// The banner across the top of the server's page.
    pub(super) fn host_banner(
        &mut self,
        dir: &Path,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = palette();
        let compact = self.host_compact();
        let name = self.hosted_title();
        let identity = div()
            .min_w_0()
            .max_w_full()
            .flex()
            .items_center()
            .gap(px(16.))
            .child(crate::mod_icons::tile(
                None::<std::sync::Arc<gpui::Image>>,
                &dir.to_string_lossy(),
                &name,
                60.,
            ))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(tokens::HERO))
                    .line_height(px(tokens::HERO * 1.2))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.text))
                    .child(crate::selectable::selectable(name)),
            );
        let line = self.host_banner_line(dir, status);
        let actions = self.host_banner_actions(status, cx);
        let build = host_build_line(self.servers.update.as_ref(), status);
        let middle = div()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .items_center()
            .px(px(if compact { 16. } else { 24. }))
            .pt(px(if compact { 40. } else { 44. }))
            .child(identity)
            .child(line.mt(px(14.)))
            .child(actions.mt(px(16.)))
            .children(build.map(|build| build.mt(px(18.))));
        div()
            .debug_selector(|| "host-banner".into())
            .relative()
            .flex_none()
            .w_full()
            .h(px(BANNER_HEIGHT))
            .overflow_hidden()
            // The theme's design, or the plain page where it has none.
            .children(self.banner_design())
            .child(middle)
            .child(self.host_back_link(cx))
    }

    /// "‹ Sunrise · Servers" in the banner's top-left corner: back to the profile's Servers
    /// section, where the server's card is.
    fn host_back_link(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette();
        let said = match self.selected_instance() {
            Some(instance) => trf("{profile} · Servers", &[("profile", &instance.name)]),
            None => tr("Servers").to_string(),
        };
        div()
            .id("host-back-home")
            .reach()
            .absolute()
            .left(px(18.))
            .top(px(12.))
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(4.))
            .h(px(24.))
            .text_size(px(tokens::LABEL))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(p.muted))
            .cursor_pointer()
            .hover(move |s| s.text_color(rgb(p.text)))
            .child(crate::widgets::icons::line(
                "arrow-left-01",
                14.,
                crate::widgets::focus::c(p.muted),
            ))
            .child(said)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.leave_hosted();
                cx.notify();
            }))
    }

    /// "Running · up 2 h 05 min · Survival · Friends only": the state (with a dot while it runs
    /// or is on its way), the game mode, and who may join once the settings are read.
    fn host_banner_line(&mut self, dir: &Path, status: &Status) -> Div {
        let p = palette();
        let running = status.running();
        let mut said = phase_label(status);
        if let Some(up) = status.uptime.filter(|_| running) {
            said = trf(
                "{phase} · up {time}",
                &[("phase", &said), ("time", &uptime(up))],
            );
        }
        let mut parts = vec![said];
        parts.extend(self.servers.mode_label(dir));
        // Friends only once the server's settings are read; until then nothing is claimed.
        let friends_only = if self.servers.config.is_some() {
            self.servers
                .shown("server", "whitelist")
                .parse::<bool>()
                .unwrap_or(true)
        } else {
            false
        };
        if friends_only {
            parts.push(tr("Friends only").to_string());
        }
        let moving = matches!(
            status.phase.as_str(),
            "starting" | "restarting" | "stopping"
        ) || self.servers.busy.is_some();
        let tone = if moving {
            Some(p.warning)
        } else if running {
            Some(p.success)
        } else {
            None
        };
        div()
            .max_w_full()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(tokens::BODY))
            .text_color(rgb(p.muted))
            .children(tone.map(dot))
            .child(div().min_w_0().truncate().child(parts.join(" · ")))
    }

    /// The banner's buttons. Running: Copy address (the accent), Stop and Restart. Stopped:
    /// Start (the accent) and Restart, which is off. Start is off, with the reason as its
    /// tooltip, for a server whose status isn't known (see `start_off_reason`).
    fn host_banner_actions(&mut self, status: &Status, cx: &mut Context<Self>) -> Div {
        let running = status.running();
        let idle = self.servers.busy.is_none();
        let width = if self.host_compact() {
            PRIMARY_WIDTH_COMPACT
        } else {
            PRIMARY_WIDTH
        };
        let main = if running {
            let (listener, _) = self.servers.share_address(status);
            copy_address(self.share_text(listener))
        } else {
            let why = start_off_reason(status, idle);
            let look = Look::new(Style::Primary, Size::Medium)
                .icon("play")
                .disabled(why.is_some());
            let start = button("host-start", tr("Start"), look);
            match why {
                Some(why) => start.tooltip(crate::widgets::tooltip::tip(tr(why))),
                None => start.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.start_server();
                    cx.notify();
                })),
            }
        };
        let main = main
            .h(px(tokens::PLAY))
            .min_w(px(width))
            .px(px(20.))
            .text_size(px(tokens::LEAD))
            .font_weight(FontWeight::SEMIBOLD);
        let stop = running.then(|| {
            let look = Look::new(Style::Secondary, Size::Medium)
                .icon("stop")
                .disabled(!idle);
            let stop = button("host-stop", tr("Stop"), look)
                .h(px(tokens::PLAY))
                .px(px(16.));
            if idle {
                stop.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.stop_server();
                    cx.notify();
                }))
            } else {
                stop
            }
        });
        let why = if !running {
            Some(tr("The server is stopped."))
        } else if !idle {
            Some(tr("Wait for the current operation to finish."))
        } else {
            None
        };
        let restart = icon_button_unless(
            "host-restart",
            "refresh",
            tr("Restart"),
            Style::Secondary,
            why,
        )
        .when(why.is_none(), |b| {
            b.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.restart_server();
                cx.notify();
            }))
        })
        .size(px(tokens::PLAY));
        div()
            .flex()
            .flex_wrap()
            .justify_center()
            .items_center()
            .gap(px(8.))
            .child(main)
            .children(stop)
            .child(restart)
    }
}

/// The accent "Copy address": copies the address friends join at and says Copied for a moment,
/// as the other copy buttons do. Off while there is no address to copy.
fn copy_address(address: Option<String>) -> Stateful<Div> {
    let look = Look::new(Style::Primary, Size::Medium).icon("copy-01");
    let Some(address) = address else {
        return button("host-copy-address", tr("Copy address"), look.disabled(true));
    };
    let key: SharedString = format!("host-copy-address:{address}").into();
    let copied = crate::widgets::copies::copied(&key).is_some();
    let (look, said) = if copied {
        (look.icon("tick-02"), tr("Copied"))
    } else {
        (look, tr("Copy address"))
    };
    button("host-copy-address", said, look).on_click(move |_, window, cx| {
        crate::selectable::clipboard::copy_quietly(
            cx,
            gpui::ClipboardItem::new_string(address.clone()),
        );
        crate::widgets::copies::note_copy(key.clone(), window, cx);
    })
}

/// The game build the server runs, as the build chooser names builds ("Sunrise Nightly 26.3"),
/// under the banner's buttons. None while nothing says which.
fn host_build_line(check: Option<&serde_json::Value>, status: &Status) -> Option<Div> {
    let release = status
        .release
        .clone()
        .or_else(|| check.and_then(|u| u["installed"].as_str().map(str::to_string)))
        .or_else(servers::runtime_release)?;
    Some(
        div()
            .max_w_full()
            .truncate()
            .text_size(px(tokens::BODY))
            .text_color(rgb(palette().text))
            .child(crate::sheets::build_name(&release)),
    )
}
