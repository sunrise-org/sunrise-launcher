//! Settings › Launcher: language, network and this version.
use super::*;
use crate::widgets::button::{primary, secondary};
use crate::widgets::dropdown::{Dropdown, Item};
use crate::widgets::feedback::{dismissible, Tone};

impl Launcher {
    pub(super) fn settings_launcher(&mut self, cx: &mut Context<Self>) -> Div {
        let picking = self.ui.settings.languages;
        let chosen = self.settings.language;
        let system = i18n::Language::system().name();
        // One dropdown with the language on it; 87 languages don't fit on a page as buttons.
        let items: Vec<Item> = std::iter::once(None)
            .chain(i18n::Language::ALL.map(Some))
            .map(|choice| match choice {
                // The first choice stands apart from the languages under it, and says which
                // language it follows.
                None => Item::new(tr("System"))
                    .sub(system)
                    .current(chosen.is_none())
                    .rule_after(),
                Some(l) => Item::new(l.name()).current(chosen == Some(l)),
            })
            .collect();
        let dropdown = Dropdown::new("alt-language", items, picking)
            .on_toggle({
                let this = cx.entity();
                move |_, cx| {
                    this.update(cx, |this, cx| {
                        // One menu at a time: this one replaces whatever else was open.
                        let was = this.ui.settings.languages;
                        this.close_menus();
                        this.ui.settings.languages = !was;
                        cx.notify();
                    })
                }
            })
            .on_close({
                let this = cx.entity();
                move |_, cx| {
                    this.update(cx, |this, cx| {
                        this.ui.settings.languages = false;
                        cx.notify();
                    })
                }
            })
            .on_pick({
                let this = cx.entity();
                move |n, _, cx| {
                    this.update(cx, |this, cx| {
                        this.settings.language = match n {
                            0 => None,
                            n => i18n::Language::ALL.get(n - 1).copied(),
                        };
                        i18n::set(this.settings.language());
                        this.save_settings();
                        cx.notify();
                    })
                }
            })
            .build();
        let language = row(tr("Language"), "", dropdown);
        fit_field(&mut self.proxy_input, self.window_width);
        // The reason the last address wasn't taken, while the box still holds that address.
        let refused = self.ui.settings.proxy_error.clone();
        let field = self.settings_field(
            "alt-proxy",
            self.proxy_focus.clone(),
            self.proxy_focused,
            &self.proxy_input,
            "For example http://127.0.0.1:7890",
            tokens::FIELD,
            |this| &mut this.proxy_input,
            // Saved when the box is left, not per key (see `settings`).
            |this| this.ui.settings.proxy_error = None,
            cx,
        );
        let proxy = self.wide_row(
            tr("Proxy"),
            tr("Leave empty for none."),
            // Out to the row's right edge, in line with the buttons on the other rows.
            field.w(px(360.)).max_w_full(),
        );
        let proxy = match refused {
            Some(why) => div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(proxy)
                .child(dismissible(
                    Tone::Danger,
                    why,
                    None,
                    "settings-proxy-error-dismiss",
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.ui.settings.proxy_error = None;
                        cx.notify();
                    }),
                )),
            None => proxy,
        };
        let version = self.launcher_update_row(cx);
        let mut rows = vec![version];
        // A copy that cannot replace itself never installs on its own, so it does not offer the
        // switch; its update row already says how to get a new launcher.
        if backend::self_update_allowed() && !backend::package_managed_launcher() {
            rows.push(self.launcher_auto_update_row(cx));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(group(vec![language]))
            .child(group(vec![proxy]))
            .child(group(rows))
    }

    /// This launcher's version and its own update: the state of the staged download, and the
    /// action that fits it (Update, or Download again when this copy can't replace itself).
    fn launcher_update_row(&mut self, cx: &mut Context<Self>) -> Div {
        let title = trf(
            "Sunrise Launcher {version}",
            &[("version", backend::VERSION)],
        );
        use crate::updates::Status;
        let recovery = || {
            self.launcher_download_available().then(|| {
                let url = backend::download_page(&self.links.website);
                secondary("alt-launcher-download", tr("Download again"))
                    .on_click(move |_, _, cx| cx.open_url(&url))
            })
        };
        let offer = self.launcher_update_offer();
        let retry_download = offer
            .as_ref()
            .is_some_and(|offer| matches!(offer.status, Status::Failed(_)))
            .then(recovery)
            .flatten();
        let rejected = matches!(
            self.updates.launcher_error,
            Some(backend::LauncherCheckError::Rejected { .. })
        );
        // A derived notice: it has no message field to clear (clearing `launcher_error` would make
        // the row say "Up to date" after a failed check), so it is hidden for its shown text.
        let verification: SharedString = tr("The launcher update could not be verified.").into();
        let show_verification =
            rejected && !self.ui.dismissed.hides("launcher-verify", &verification);
        let verification_dismissed = verification.clone();
        let verification_error = |cx: &mut Context<Self>| {
            dismissible(
                Tone::Danger,
                verification.clone(),
                None,
                "launcher-update-verify-dismiss",
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.ui
                        .dismissed
                        .hide("launcher-verify", verification_dismissed.clone());
                    cx.notify();
                }),
            )
        };
        let (about, action, bad) = if let Some(offer) = &offer {
            let armed = self.restart_for_launcher_update;
            let action = if armed {
                Some(
                    secondary("alt-launcher-cancel", tr("Cancel restart")).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.cancel_launcher_restart();
                            cx.notify();
                        },
                    )),
                )
            } else if let Some(label) = offer.action(self.launcher_update_wait(), armed) {
                Some(primary("alt-launcher-update", label).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.request_launcher_update();
                        cx.notify();
                    },
                )))
            } else if matches!(offer.status, Status::Stuck(_)) {
                recovery()
            } else {
                None
            };
            let available = offer.about(self);
            let about = match offer.status {
                Status::Available | Status::Downloading(_) => available,
                _ => trf(
                    "{version} available · {status}",
                    &[("version", offer.version), ("status", &available)],
                ),
            };
            (
                about,
                action,
                matches!(offer.status, Status::Failed(_) | Status::Stuck(Some(_))),
            )
        } else if let SelfUpdate::Stuck(error) = &self.self_update {
            (
                self.launcher_update_help(error.as_deref()),
                recovery(),
                error.is_some(),
            )
        } else if self.checking_updates {
            (String::new(), Some(check_now_button(true)), false)
        } else {
            let (about, bad) = if rejected {
                (String::new(), true)
            } else {
                launcher_check_line(
                    self.updates
                        .launcher_error
                        .as_ref()
                        .map(backend::LauncherCheckError::message),
                    self.checked.is_some(),
                )
            };
            let check = check_now_button(false).on_click(cx.listener(|this, _, _, cx| {
                this.check_updates(UpdateCheck::ManualLauncher);
                cx.notify();
            }));
            (about, Some(check), bad)
        };
        let mut words = div().flex().flex_col().gap(px(2.));
        words = words.child(div().font_weight(FontWeight::SEMIBOLD).child(title));
        if !about.is_empty() {
            if bad {
                // The danger strip covers an offer that failed or is stuck as well as a check
                // error, so it is derived: hidden for this text, and then nothing is drawn in its
                // place (in particular not "Up to date").
                let text: SharedString = about.into();
                if !self.ui.dismissed.hides("launcher-update", &text) {
                    let dismissed = text.clone();
                    words = words.child(dismissible(
                        Tone::Danger,
                        text,
                        None,
                        "launcher-update-dismiss",
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.ui.dismissed.hide("launcher-update", dismissed.clone());
                            cx.notify();
                        }),
                    ));
                }
            } else {
                words = words.child(hint(about));
            }
        }
        div()
            .flex()
            .items_center()
            .gap(px(16.))
            .child(
                words
                    .flex_1()
                    .min_w_0()
                    .children(show_verification.then(|| verification_error(cx))),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(px(6.))
                    .children(action)
                    .children(retry_download),
            )
    }

    /// The switch for automatic updates: a newer launcher downloads in the background and goes in
    /// as the window closes, so the next start runs it without a boot-time download or restart.
    fn launcher_auto_update_row(&mut self, cx: &mut Context<Self>) -> Div {
        let on = self.settings.auto_updates_launcher();
        row(
            tr("Install updates automatically"),
            tr("Installs when you close the launcher."),
            div().child(switch("alt-auto-update", on).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.settings.auto_update_launcher = Some(!on);
                    this.save_settings();
                    // A release found before the switch was on has no download yet.
                    this.start_auto_update();
                    cx.notify();
                },
            ))),
        )
    }
}

/// Check now, or, `checking`, "Checking…" turning in its place at the same width.
fn check_now_button(checking: bool) -> Stateful<Div> {
    use crate::widgets::button::{button_working, Look, Size, Style};
    let look = Look::new(Style::Secondary, Size::Medium).working(checking);
    button_working("alt-launcher-check", tr("Check now"), tr("Checking…"), look)
}
