//! One hosted server's page within Hosting: its banner
//! (`banner.rs`), then its sections down the left (`sections.rs`) beside the open one: Overview
//! (`overview.rs`), Players, Settings and Backups. It is built as the profile page is, so the two
//! read as one family.
use super::widgets::*;
use super::*;

impl Launcher {
    /// Escape closes the card menu or its dialog, the Create dialog, or takes back a delete that
    /// was being confirmed.
    pub(crate) fn hosting_escape(&mut self) -> bool {
        if self.servers.menu.take().is_some() {
            crate::widgets::tooltip::menus_changed();
            return true;
        }
        if self.servers.dialog.take().is_some() {
            return true;
        }
        if self.servers.confirm_delete {
            self.servers.confirm_delete = false;
            return true;
        }
        if self.servers.create.is_none() {
            return false;
        }
        // An open dropdown of the Create dialog goes first.
        if self
            .servers
            .create
            .as_mut()
            .is_some_and(|c| c.menu.take().is_some())
        {
            return true;
        }
        self.servers.create = None;
        self.servers.problem = None;
        true
    }

    /// Whether Hosting has an open server to show.
    pub(crate) fn hosted_open(&self) -> bool {
        self.servers
            .open
            .as_ref()
            .is_some_and(|dir| self.servers.list.iter().any(|e| &e.dir == dir))
    }

    /// The open server's name, for the page's title.
    pub(crate) fn hosted_title(&self) -> String {
        let open = self.servers.open.as_ref();
        self.servers
            .list
            .iter()
            .find(|e| Some(&e.dir) == open)
            .map(|e| e.name.clone())
            .unwrap_or_default()
    }

    /// Opens Hosting at the list of servers.
    pub(crate) fn show_hosting_list(&mut self) {
        if self.servers.open.is_some() {
            self.leave_hosted();
        }
        self.navigate(crate::frame::Page::Hosting);
    }

    /// Back to the Hosting list, where the server's card is.
    pub(crate) fn leave_hosted(&mut self) {
        self.servers.open = None;
        self.servers.close_layers();
        self.servers.reset_public_lookup();
        self.servers.polled = None;
        self.servers.problem = None;
        self.servers.note = None;
    }

    /// The whole page: the banner across the top, and under it the sections beside the open
    /// one's content, which alone scrolls.
    pub(crate) fn hosting(&mut self, cx: &mut Context<Self>) -> AnyElement {
        self.load_hosted();
        let open = self
            .servers
            .open
            .clone()
            .filter(|dir| self.servers.list.iter().any(|e| &e.dir == dir));
        let Some(dir) = open else {
            return self.hosting_list(cx).into_any_element();
        };
        let status = self.servers.status();
        let banner = self.host_banner(&dir, &status, cx);
        let sections = self.host_sections(&status, cx);
        let content = self.host_server(&dir, &status, cx);
        let inset = if self.host_compact() { 20. } else { 32. };
        let column = crate::scrollbar::Scrollbar::page("host")
            .wrap(
                div()
                    .id("alt-hosting-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(inset))
                    .pt(px(6.))
                    .pb(px(24.))
                    .child(content.max_w(px(1180.))),
                &self.theme,
            )
            .flex_1()
            .min_w_0()
            .min_h_0();
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .text_color(rgb(palette().text))
            .child(banner)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(sections)
                    .child(column),
            )
            .into_any_element()
    }

    /// The page at a small window (800 × 600): tighter margins and a narrower name column.
    pub(super) fn host_compact(&self) -> bool {
        self.window_width < 1000.
    }

    pub(super) fn host_problem(&self, cx: &mut Context<Self>) -> Option<Div> {
        let (p, settings_for) = if let Some(problem) = &self.servers.problem {
            (problem.clone(), None)
        } else {
            let dir = self.servers.open.as_ref()?;
            let problem = self.servers.settings_outcomes.get(dir)?.problem.clone()?;
            (problem, Some(dir.clone()))
        };
        let mut actions = div();
        if let Some(fix) = p.fix.clone() {
            let name = match &fix {
                Fix::UsePort(port) => trf("Use port {port}", &[("port", &port.to_string())]),
                Fix::Prepare => tr("Prepare the game files").into(),
                Fix::AgreeEula => tr("I agree to the EULA").into(),
                Fix::ShowLog => tr("Open the logs").into(),
            };
            let settings_for = settings_for.clone();
            actions =
                actions.child(
                    self.host_button("host-fix", name, true, cx, move |this, cx| {
                        this.servers.dismiss_problem(settings_for.as_deref());
                        this.host_fix(fix.clone(), cx);
                    }),
                );
        }
        actions = actions.child(self.host_button(
            "host-problem-dismiss",
            tr("Dismiss"),
            true,
            cx,
            move |this, _| this.servers.dismiss_problem(settings_for.as_deref()),
        ));
        Some(notice(palette().danger, p.message, actions))
    }

    /// The Servers page's fixes; preparing the game files is Play's work in this look.
    pub(super) fn host_fix(&mut self, fix: Fix, cx: &mut Context<Self>) {
        match fix {
            Fix::Prepare if !self.selected().is_some_and(|tag| backend::is_prepared(tag)) => {
                self.servers.problem = None;
                self.servers.create = None;
                self.navigate(crate::frame::Page::Home);
                self.play_from_home();
            }
            fix => self.fix(fix, cx),
        }
    }

    /// The open section under its title, with what the server has to say between them.
    fn host_server(&mut self, dir: &Path, status: &Status, cx: &mut Context<Self>) -> Div {
        let head = self.host_section_head(dir, status, cx);
        let notices = self.host_notices(dir, status, cx);
        let body = match self.servers.tab {
            Tab::Overview => self.host_overview(dir, status, cx),
            Tab::Players => self.host_players(dir, status, cx),
            Tab::Settings => self.host_settings(status, cx),
            Tab::Backups => self.host_backups(status, cx),
        };
        div()
            .flex()
            .flex_col()
            .child(head)
            .child(notices)
            .child(body)
    }

    /// What the server has to say over its section: a crash, a status that can't be read, a job
    /// under way, a problem, a note and settings waiting for a restart. Nothing takes no room.
    fn host_notices(&mut self, dir: &Path, status: &Status, cx: &mut Context<Self>) -> Div {
        let running = status.running();
        let idle = self.servers.busy.is_none();
        let mut page: Vec<Div> = Vec::new();
        if status.crashes > 0 {
            let last = status
                .last_crash
                .as_ref()
                .map(|c| trf(" Last: {crash}.", &[("crash", c)]))
                .unwrap_or_default();
            let said = hint(format!(
                "{}{last}",
                trf(
                    "The game crashed {count} times and was restarted by itself.",
                    &[("count", &status.crashes.to_string())],
                )
            ));
            // A server that is down after a crash can be started again, and its log says why.
            page.push(if running {
                said
            } else {
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(said)
                    .child(self.host_button(
                        "host-crash-log",
                        tr("Open the logs"),
                        true,
                        cx,
                        |this, cx| this.host_fix(Fix::ShowLog, cx),
                    ))
            });
        }
        if status.phase == "unknown" {
            let text = tr("The server's status can't be read right now, so Start stays off in case it is already running.");
            let key_text: SharedString = format!("{}: {text}", dir.display()).into();
            if !self.ui.dismissed.hides("host-status-unknown", &key_text) {
                page.push(notice(
                    palette().warning,
                    text,
                    div()
                        .child(self.host_button(
                            "host-status-retry",
                            tr("Check again"),
                            true,
                            cx,
                            |this, _| this.refresh_hosted(),
                        ))
                        .child(self.host_button(
                            "host-status-dismiss",
                            tr("Dismiss"),
                            true,
                            cx,
                            move |this, _| {
                                this.ui
                                    .dismissed
                                    .hide("host-status-unknown", key_text.clone());
                            },
                        )),
                ));
            }
        }
        if let Some(doing) = &self.servers.busy {
            let last = self.servers.job_log.back().cloned().unwrap_or_default();
            page.push(notice(
                palette().warning,
                format!("{}… {last}", tr(doing)),
                div(),
            ));
        }
        page.extend(self.host_problem(cx));
        if let Some(note) = self.servers.note.clone() {
            page.push(notice(
                palette().success,
                note,
                div().child(self.host_button(
                    "host-note-dismiss",
                    tr("Dismiss"),
                    true,
                    cx,
                    |this, _| this.servers.note = None,
                )),
            ));
        }
        if let Some(outcome) = self
            .servers
            .settings_outcomes
            .get(dir)
            .filter(|outcome| running && !outcome.restart.is_empty())
        {
            let names: Vec<String> = outcome
                .restart
                .iter()
                .map(|k| tr(setting_name(k)).to_string())
                .collect();
            let text = trf(
                "Saved. Restart to apply: {settings}.",
                &[("settings", &names.join(", "))],
            );
            let key_text: SharedString = format!("{}: {text}", dir.display()).into();
            if !self.ui.dismissed.hides("host-restart-to-apply", &key_text) {
                page.push(notice(
                    palette().warning,
                    text,
                    div()
                        .child(self.host_button(
                            "host-restart-apply",
                            tr("Restart now"),
                            idle,
                            cx,
                            |this, _| this.restart_server(),
                        ))
                        .child(self.host_button(
                            "host-restart-dismiss",
                            tr("Dismiss"),
                            true,
                            cx,
                            move |this, _| {
                                this.ui
                                    .dismissed
                                    .hide("host-restart-to-apply", key_text.clone());
                            },
                        )),
                ));
            }
        }
        // Room under the notices before the section, only when there are some.
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .when(!page.is_empty(), |d| d.pb(px(14.)))
            .children(page)
    }

    fn host_backups(&mut self, status: &Status, cx: &mut Context<Self>) -> Div {
        let idle = self.servers.busy.is_none();
        let every = self.servers.shown("backups", "every");
        let auto = !every.is_empty() && every != "0";
        let keep = self.servers.shown("backups", "keep");
        let now = row(
            tr("Back up now"),
            tr(if status.running() {
                "Players stay online: the world is saved, then zipped."
            } else {
                "Zips the world and the server's settings into its backups folder."
            }),
            div().child(self.host_primary(
                "host-backup-now",
                tr("Back up now"),
                idle,
                cx,
                |this, _| {
                    this.server_command(crate::i18n::tr_key("Backing up"), vec!["backup".into()])
                },
            )),
        );
        if self.older_sunrise() {
            return div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(rows(vec![now]))
                .child(hint(tr(
                    "This server's Sunrise is too old to list its backups here: they're in its backups folder. Update it below.",
                )))
                .child(self.host_updates(status, cx));
        }
        let automatic = row(
            tr("Back up automatically"),
            if auto {
                trf(
                    "On: every {every} while the server runs, keeping the last {keep}. Backups you make yourself are never deleted.",
                    &[("every", &every), ("keep", &keep)],
                )
            } else {
                String::new()
            },
            div().child(switch("host-auto-backup", auto).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.set_setting("backups.every", if auto { "0".into() } else { "6h".into() });
                    cx.notify();
                },
            ))),
        );
        let mut list = Vec::new();
        for (i, b) in self.servers.backups.clone().into_iter().enumerate() {
            let (when, kind) = backup_label(&b);
            let confirming = self.servers.confirm_restore.as_deref() == Some(b.name.as_str());
            let name = b.name.clone();
            let restored = trf(
                "The world is back as it was on {when}. The one it replaced is in the backups folder.",
                &[("when", &when)],
            );
            let restore = self.host_action(
                if confirming {
                    crate::widgets::button::Style::Danger
                } else {
                    crate::widgets::button::Style::Secondary
                },
                ElementId::named_usize("host-restore", i),
                tr(if confirming {
                    "Replace the world"
                } else {
                    "Restore…"
                }),
                idle,
                cx,
                move |this, _| {
                    if this.servers.confirm_restore.as_ref() != Some(&name) {
                        this.servers.confirm_restore = Some(name.clone());
                        return;
                    }
                    this.servers.confirm_restore = None;
                    if let Some(dir) = this.servers.open.clone() {
                        let (name, restored) = (name.clone(), restored.clone());
                        this.servers
                            .start_job(crate::i18n::tr_key("Restoring"), move |log| {
                                servers::run_streamed(&dir, &["restore", &name, "--yes"], log)
                                    .map(|_| restored)
                            });
                    }
                },
            );
            let mut actions = div();
            if confirming {
                actions = actions.child(self.host_button(
                    "host-restore-no",
                    tr("Keep the world"),
                    true,
                    cx,
                    |this, _| this.servers.confirm_restore = None,
                ));
            }
            let detail = if kind.is_empty() {
                bytes(b.bytes)
            } else {
                format!("{kind} · {}", bytes(b.bytes))
            };
            list.push(row(
                when,
                if confirming {
                    tr("Restoring replaces the world with this backup. The world as it is now isn't deleted: it's moved into the backups folder. A running server stops and starts again.").to_string()
                } else {
                    detail
                },
                actions.child(restore),
            ));
        }
        div()
            .flex()
            .flex_col()
            .child(rows(vec![now, automatic]))
            .child(sub_head(tr("Saved backups")))
            .child(if list.is_empty() {
                flat_note(tr("No backup yet."))
            } else {
                rows(list)
            })
            .child(sub_head(tr("Updates")))
            .child(self.host_updates(status, cx))
    }

    fn host_updates(&mut self, status: &Status, cx: &mut Context<Self>) -> Div {
        let idle = self.servers.busy.is_none();
        let check = self.servers.update.clone();
        let release = status
            .release
            .clone()
            .or_else(|| {
                check
                    .as_ref()
                    .and_then(|u| u["installed"].as_str().map(str::to_string))
            })
            .or_else(servers::runtime_release)
            .unwrap_or_else(|| "?".into());
        let available = status.update_available.clone().or_else(|| {
            check
                .as_ref()
                .filter(|u| u["available"] == true)
                .and_then(|u| u["newest"].as_str().map(str::to_string))
        });
        let about = match (&available, &check, &status.update_last) {
            (Some(tag), _, _) => trf(
                "Update available: Sunrise {tag} (this server runs {release}). Updating backs up the world first, and goes back by itself if the new version doesn't start.",
                &[("tag", tag), ("release", &release)],
            ),
            (None, Some(_), _) => trf("Up to date: Sunrise {release}.", &[("release", &release)]),
            (None, None, Some((last, _))) => {
                trf("Sunrise {release}. {last}", &[("release", &release), ("last", last)])
            }
            (None, None, None) => trf("Sunrise {release}.", &[("release", &release)]),
        };
        let control = match available {
            Some(tag) => self.host_primary(
                "host-update-now",
                tr("Update now"),
                idle,
                cx,
                move |this, _| {
                    this.servers.update = None;
                    if let Some(dir) = this.servers.open.clone() {
                        let done = trf(
                            "Updated to Sunrise {tag}. The world was backed up first (Backups).",
                            &[("tag", &tag)],
                        );
                        this.servers
                            .start_job(trf("Updating to {tag}", &[("tag", &tag)]), move |log| {
                                servers::run_streamed(&dir, &["update"], log).map(|_| done)
                            });
                    }
                },
            ),
            None => {
                let checking = self.servers.checking;
                self.host_button(
                    "host-update-check",
                    tr(if checking {
                        "Checking…"
                    } else {
                        "Check for updates"
                    }),
                    idle && !checking,
                    cx,
                    |this, _| {
                        let Some(dir) = this.servers.open.clone() else {
                            return;
                        };
                        this.servers.checking = true;
                        let tx = this.servers.tx.clone();
                        std::thread::spawn(move || {
                            let result = servers::run(&dir, &["update", "--check", "--json"])
                                .and_then(|out| {
                                    serde_json::from_str(out.trim())
                                        .map_err(|e| Problem::plain(e.to_string()))
                                });
                            let _ = tx.send(Event::UpdateCheck(result));
                        });
                    },
                )
            }
        };
        let mut list = vec![row(
            tr("This server's Sunrise"),
            about,
            div().child(control),
        )];
        if self.servers.setting("updates", "keep").is_some() {
            list.push(row(
                tr("Older versions kept"),
                tr("Extra versions to keep"),
                self.host_stepper("updates.keep", 0..=5, cx),
            ));
        }
        rows(list)
    }
}
