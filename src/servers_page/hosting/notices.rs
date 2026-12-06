//! What Hosting has to say, in the dock over the page's foot (`frame::dock`): a problem and its
//! fix (a world refused for its missing mods among them), the game's crashes, a note and
//! settings waiting for a restart. None of it sits in the page's flow, so a press that brings a
//! notice or takes one away never moves the server's page. A job under way is the status
//! strip's, in the same dock, and its button's (`banner.rs`).
use super::widgets::*;
use super::*;

/// "The game crashed 3 times and was restarted by itself. Last: exit status: 2.", or None while
/// it hasn't crashed.
fn crashes(status: &Status) -> Option<String> {
    (status.crashes > 0).then(|| {
        let last = status
            .last_crash
            .as_ref()
            .map(|c| trf(" Last: {crash}.", &[("crash", c)]))
            .unwrap_or_default();
        format!(
            "{}{last}",
            trf(
                "The game crashed {count} times and was restarted by itself.",
                &[("count", &status.crashes.to_string())],
            )
        )
    })
}

impl Launcher {
    /// The world the supervisor keeps starting again is refused for its missing mods, as its log
    /// in the console says: a problem of its own, which lasts while it does.
    fn host_refusal(&self, dir: &Path, status: &Status) -> Option<Problem> {
        if status.crashes == 0 || status.phase == "running" {
            return None;
        }
        if self.servers.log_dir.as_deref() != Some(dir) {
            return None;
        }
        let mods = servers::missing_mods::refused(self.servers.log.iter().map(String::as_str))?;
        Some(servers::missing_mods::problem(&mods))
    }

    /// The page's problem and its fix: the last job's, else the open server's settings'.
    pub(super) fn host_problem(&self, cx: &mut Context<Self>) -> Option<Div> {
        let open = self.servers.open.clone();
        self.problem_notice(open.as_deref(), None, None, cx)
    }

    /// The problem to show on the server in `dir`, with what the game's crashes add to it.
    fn host_server_problem(
        &self,
        dir: &Path,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        self.problem_notice(
            Some(dir),
            self.host_refusal(dir, status),
            crashes(status),
            cx,
        )
    }

    /// `refusal`, else the last job's problem, else the settings' of the server in `dir`, with its
    /// fix and `crashed` after its message.
    fn problem_notice(
        &self,
        dir: Option<&Path>,
        refusal: Option<Problem>,
        crashed: Option<String>,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let lasting = refusal.is_some();
        let (p, settings_for) = if let Some(problem) = refusal {
            (problem, None)
        } else if let Some(problem) = &self.servers.problem {
            (problem.clone(), None)
        } else {
            let dir = dir?;
            let problem = self.servers.settings_outcomes.get(dir)?.problem.clone()?;
            (problem, Some(dir.to_path_buf()))
        };
        let mut actions = div();
        if let Some(fix) = p.fix.clone() {
            let name = match &fix {
                Fix::UsePort(port) => trf("Use port {port}", &[("port", &port.to_string())]),
                Fix::Prepare => tr("Prepare the game files").into(),
                Fix::AgreeEula => tr("I agree to the EULA").into(),
                Fix::ShowLog => tr("Open the logs").into(),
                Fix::OpenWithoutMods => tr("Open it anyway…").into(),
            };
            let settings_for = settings_for.clone();
            actions =
                actions.child(
                    self.host_button("host-fix", name, true, cx, move |this, cx| {
                        // Its question keeps the problem until the world opens.
                        if fix != Fix::OpenWithoutMods {
                            this.servers.dismiss_problem(settings_for.as_deref());
                        }
                        this.host_fix(fix.clone(), cx);
                    }),
                );
        }
        // A refusal read from the log lasts while the server is in it: nothing to dismiss.
        if !lasting {
            actions = actions.child(self.host_button(
                "host-problem-dismiss",
                tr("Dismiss"),
                true,
                cx,
                move |this, _| this.servers.dismiss_problem(settings_for.as_deref()),
            ));
        }
        let text = match crashed {
            Some(crashed) => format!("{} {crashed}", p.message),
            None => p.message,
        };
        Some(notice(palette().danger, text, actions))
    }

    /// Hosting's notices for the dock: the open server's, else the list's problem (which the
    /// Create dialog says itself while it is open).
    pub(crate) fn hosting_notices(&mut self, cx: &mut Context<Self>) -> Vec<Div> {
        let open = self
            .servers
            .open
            .clone()
            .filter(|dir| self.servers.list.iter().any(|e| &e.dir == dir));
        match open {
            Some(dir) => {
                let status = self.servers.status();
                self.host_notices(&dir, &status, cx)
            }
            None => self
                .host_problem(cx)
                .filter(|_| self.servers.create.is_none())
                .into_iter()
                .collect(),
        }
    }

    /// What the server has to say: a status that can't be read, a problem (with the game's
    /// crashes), the crashes alone, a note and settings waiting for a restart.
    fn host_notices(&mut self, dir: &Path, status: &Status, cx: &mut Context<Self>) -> Vec<Div> {
        let running = status.running();
        let mut page: Vec<Div> = Vec::new();
        if status.phase == "unknown" {
            page.extend(self.host_status_unknown(dir, cx));
        }
        match self.host_server_problem(dir, status, cx) {
            Some(problem) => page.push(problem),
            // The crashes alone; a server that is down after them can be started again, and
            // its log says why.
            None => page.extend(crashes(status).map(|crashed| {
                let logs = (!running).then(|| {
                    self.host_button(
                        "host-crash-log",
                        tr("Open the logs"),
                        true,
                        cx,
                        |this, cx| this.host_fix(Fix::ShowLog, cx),
                    )
                });
                notice(palette().warning, crashed, div().children(logs))
            })),
        }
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
        page.extend(self.restart_banner(dir, running, cx));
        page
    }
}

impl Launcher {
    /// The server's status can't be read: Check again, or Dismiss for this server.
    fn host_status_unknown(&self, dir: &Path, cx: &mut Context<Self>) -> Option<Div> {
        let text = tr("The server's status can't be read right now, so Start stays off in case it is already running.");
        let key_text: SharedString = format!("{}: {text}", dir.display()).into();
        if self.ui.dismissed.hides("host-status-unknown", &key_text) {
            return None;
        }
        let actions = div()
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
            ));
        Some(notice(palette().warning, text, actions))
    }

    /// Settings saved while the server runs that it takes only when it starts again: one line
    /// with Restart now, the settings it means in its tooltip.
    fn restart_banner(&self, dir: &Path, running: bool, cx: &mut Context<Self>) -> Option<Div> {
        let outcome = self
            .servers
            .settings_outcomes
            .get(dir)
            .filter(|outcome| running && !outcome.restart.is_empty())?;
        let names: Vec<String> = outcome
            .restart
            .iter()
            .map(|k| tr(setting_name(k)).to_string())
            .collect();
        let which = trf(
            "Saved. Restart to apply: {settings}.",
            &[("settings", &names.join(", "))],
        );
        let p = palette();
        let idle = self.servers.busy.is_none();
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .h(px(52.))
                .pl(px(16.))
                .pr(px(8.))
                .rounded(crate::tokens::r(crate::tokens::R_CONTROL))
                .bg(gpui::rgba((p.accent << 8) | 0x1a))
                .border_1()
                .border_color(gpui::rgba((p.accent << 8) | 0x55))
                .child(crate::widgets::icons::line(
                    "refresh",
                    18.,
                    rgb(p.accent_ink).into(),
                ))
                .child(
                    div()
                        .id("host-restart-what")
                        .flex_1()
                        .min_w_0()
                        .tooltip(crate::widgets::tooltip::tip(which))
                        .child(crate::selectable::selectable(tr(
                            "Changes apply when the server restarts.",
                        ))),
                )
                .child(self.host_primary(
                    "host-restart-apply",
                    tr("Restart now"),
                    idle,
                    cx,
                    |this, _| this.restart_server(),
                )),
        )
    }
}

/// A setting's name for people.
fn setting_name(key: &str) -> &str {
    match key {
        "server.motd" => crate::i18n::tr_key("the message in the server list"),
        "server.port" => crate::i18n::tr_key("the port"),
        "server.max_players" => crate::i18n::tr_key("most players"),
        "server.view_distance" => crate::i18n::tr_key("view distance"),
        "server.simulation_distance" => crate::i18n::tr_key("simulation distance"),
        "server.online_mode" => crate::i18n::tr_key("account checks"),
        "properties.force-gamemode" => crate::i18n::tr_key("force game mode"),
        "properties.enable-command-block" => crate::i18n::tr_key("command blocks"),
        "properties.spawn-protection" => crate::i18n::tr_key("spawn protection"),
        "engine.restart_on_crash" => crate::i18n::tr_key("restarting after a crash"),
        other => other,
    }
}
