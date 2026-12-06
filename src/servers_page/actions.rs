//! The Servers page's actions: start, stop and restart, fix a problem, and the commands that drive
//! them. Creating a server is in `creating.rs`.

use super::*;

impl Launcher {
    /// Opens the hosted server called `name` on its section `tab` (Overview when it names none),
    /// as `SUNRISE_LAUNCHER_PAGE=server:<name>:<section>` asks at startup.
    pub(crate) fn open_server_named(&mut self, name: &str, tab: &str) {
        if self.servers.list.is_empty() {
            self.servers.list = servers::list();
        }
        let Some(entry) = self.servers.list.iter().find(|e| e.name == name).cloned() else {
            return;
        };
        let tab = TABS
            .iter()
            .find(|(_, label)| label.eq_ignore_ascii_case(tab))
            .map_or(Tab::Overview, |(tab, _)| *tab);
        self.navigate(crate::frame::Page::Hosting);
        self.show_server(entry.dir, tab);
    }

    /// `sunrise-server <args>` on the open server, as a job.
    pub(super) fn server_command(&mut self, label: &str, args: Vec<String>) {
        let Some(dir) = self.servers.open.clone() else {
            return;
        };
        let tx = self.tx.clone();
        self.servers.start_job(label.to_string(), move |log| {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let result = match args.first().copied() {
                Some("start" | "restart") => run_managed_server(&tx, &dir, &args, log),
                _ => servers::run_streamed(&dir, &args, log),
            };
            result.map(|_| String::new())
        });
    }

    pub(super) fn open_server(&mut self, dir: PathBuf) {
        if self.servers.open.as_ref() == Some(&dir) {
            return;
        }
        let s = &mut self.servers;
        s.statuses.remove(&dir);
        s.open = Some(dir);
        s.internet_address = false;
        s.reset_public_lookup();
        // Its settings may have changed while it was open.
        s.modes.clear();
        s.tab = Tab::Overview;
        s.config = None;
        s.backups.clear();
        s.service = None;
        s.update = None;
        s.pvp = None;
        s.problem = None;
        s.note = None;
        s.console = hosting::ConsoleView::default();
        s.players = hosting::PlayersView::default();
        s.world = hosting::WorldView::default();
        s.backup_ask = None;
        s.confirm_delete = false;
        s.texts.remove(&Field::DeleteServer);
        s.texts.remove(&Field::Motd);
        s.texts.remove(&Field::Port);
        s.invalid = None;
        s.polled = None;
        self.load_details();
    }

    /// A command for the running game, through the control API; its answer shows in the console.
    pub(super) fn api_command(&mut self, line: String) {
        let Some(dir) = self.servers.open.clone() else {
            return;
        };
        let tx = self.servers.tx.clone();
        self.servers.log.push_back(format!("> {line}"));
        self.servers.console_scroll.handle.scroll_to_bottom();
        std::thread::spawn(move || {
            let result = servers::Api::open(&dir)
                .ok_or_else(|| tr("The server isn't running.").to_string())
                .and_then(|a| a.command(&line));
            if let Err(e) = result {
                let _ = tx.send(Event::Failed(e));
            }
        });
    }

    pub(super) fn start_server(&mut self) {
        if let Some(dir) = self.servers.open.clone() {
            self.start_server_in(dir);
        }
    }

    /// Starts the server in `dir`, open or not: its card on the list shows how it goes.
    pub(super) fn start_server_in(&mut self, dir: PathBuf) {
        if self.servers.busy.is_some() {
            return;
        }
        // The game refuses to run without the EULA agreed: ask for it before starting.
        if !backend::eula_agreed(&dir) {
            self.servers.menu = None;
            self.servers.dialog = Some(state::HostDialog::Eula { dir });
            return;
        }
        let tx = self.tx.clone();
        let job = dir.clone();
        self.start_stoppable(dir, move |log| {
            // A supervisor still up with the game stopped starts it itself.
            if servers::resume(&job)? {
                return Ok(());
            }
            log(tr("A new world takes a minute the first time").into());
            run_managed_server(&tx, &job, &["start"], log)
        });
    }

    /// Runs `job`, which brings the server in `dir` up, as the "Starting" job. Stop may end it
    /// (`stop_starting_server`): its failure is then no problem.
    fn start_stoppable(
        &mut self,
        dir: PathBuf,
        job: impl FnOnce(&dyn Fn(String)) -> Result<(), Problem> + Send + 'static,
    ) {
        recover(&STARTED_HERE).push(dir.clone());
        if let Some(outcome) = self.servers.settings_outcomes.get_mut(&dir) {
            outcome.restart.clear();
        }
        let asked = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stopped = asked.clone();
        let started = self
            .servers
            .start_job("Starting", move |log| match job(log) {
                Err(_) if stopped.load(std::sync::atomic::Ordering::Relaxed) => Ok(String::new()),
                result => result.map(|()| String::new()),
            });
        if started {
            self.servers.job_dir = Some(dir.clone());
            self.servers
                .press(dir.clone(), state::pressed::Press::Start);
            self.servers.start_stop = Some((dir, asked));
        }
    }

    /// Whether Stop was pressed while the start under way on the server in `dir` runs.
    pub(super) fn stop_asked(&self, dir: &Path) -> bool {
        self.servers.busy.is_some()
            && self.servers.start_stop.as_ref().is_some_and(|(at, asked)| {
                at == dir && asked.load(std::sync::atomic::Ordering::Relaxed)
            })
    }

    /// Stop on a server on its way up. With no job of this launcher's under way it is the usual
    /// stop; while this launcher starts it, the running supervisor is asked to stop as soon as it
    /// answers, and the start ends with it.
    pub(super) fn stop_starting_server(&mut self, dir: PathBuf) {
        if self.servers.busy.is_none() {
            return self.stop_server_in(dir);
        }
        if let Some((_, asked)) = self
            .servers
            .start_stop
            .as_ref()
            .filter(|(at, _)| *at == dir)
        {
            if asked.swap(true, std::sync::atomic::Ordering::Relaxed) {
                return;
            }
        }
        let tx = self.servers.tx.clone();
        std::thread::spawn(move || {
            // The supervisor writes its endpoint a moment after it starts.
            for _ in 0..120 {
                let api = servers::Api::open(&dir);
                if api.is_some_and(|api| api.call("POST", "/api/v1/stop", None).is_ok()) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
            let _ = tx.send(Event::Failed(
                tr("The server didn't answer, so it couldn't be stopped.").into(),
            ));
        });
    }

    /// Backs the world of the server in `dir` up, lets the game open it without the mods it was
    /// saved with, and starts it: the server is stopped first if it still runs.
    pub(super) fn open_without_mods(&mut self, dir: PathBuf) {
        if self.servers.busy.is_some() {
            return;
        }
        let tx = self.tx.clone();
        let job = dir.clone();
        self.start_stoppable(dir, move |log| {
            if servers::status(&job).running() {
                servers::run_streamed(&job, &["stop"], log)?;
            }
            servers::missing_mods::open_anyway(&job, log)?;
            if servers::resume(&job)? {
                return Ok(());
            }
            run_managed_server(&tx, &job, &["start"], log)
        });
    }

    pub(super) fn stop_server(&mut self) {
        if let Some(dir) = self.servers.open.clone() {
            self.stop_server_in(dir);
        }
    }

    /// Stops the server in `dir`, open or not.
    pub(super) fn stop_server_in(&mut self, dir: PathBuf) {
        if self.servers.busy.is_some() {
            return;
        }
        let job = dir.clone();
        let started = self.servers.start_job("Stopping", move |log| {
            // The running server's API first; when it can't be reached or refuses, the CLI,
            // whose error is the job's.
            let via_api = servers::Api::open(&job)
                .is_some_and(|api| api.call("POST", "/api/v1/stop", None).is_ok());
            if via_api {
                return Ok(String::new());
            }
            servers::run_streamed(&job, &["stop"], log).map(|_| String::new())
        });
        if started {
            self.servers.press(dir.clone(), state::pressed::Press::Stop);
            self.servers.job_dir = Some(dir);
        }
    }

    pub(super) fn restart_server(&mut self) {
        let Some(dir) = self.servers.open.clone() else {
            return;
        };
        if let Some(outcome) = self.servers.settings_outcomes.get_mut(&dir) {
            outcome.restart.clear();
        }
        let tx = self.tx.clone();
        let job = dir.clone();
        let started = self.servers.start_job("Restarting", move |log| {
            let dir = job;
            // The running server's API first; when it can't be reached or refuses, the CLI,
            // whose error is the job's.
            let via_api = servers::Api::open(&dir)
                .is_some_and(|api| api.call("POST", "/api/v1/restart", None).is_ok());
            if via_api {
                return Ok(String::new());
            }
            run_managed_server(&tx, &dir, &["restart"], log).map(|_| String::new())
        });
        if started {
            self.servers.press(dir, state::pressed::Press::Restart);
        }
    }

    pub(super) fn fix(&mut self, fix: Fix, cx: &mut Context<Self>) {
        // The question comes first: the problem stays until the world is opened.
        if fix == Fix::OpenWithoutMods {
            if let Some(dir) = self.servers.open.clone() {
                self.servers.dialog = Some(state::HostDialog::OpenWithoutMods { dir });
            }
            return;
        }
        self.servers.problem = None;
        match fix {
            Fix::UsePort(port) => {
                self.set_setting("server.port", port.to_string());
                self.servers.texts.remove(&Field::Port);
                self.servers.note = Some(trf(
                    "The server now uses port {port}. Press Start again.",
                    &[("port", &port.to_string())],
                ));
            }
            Fix::Prepare => match self.selected().cloned() {
                Some(tag) if backend::is_prepared(&tag) => {
                    self.servers.start_job(
                        crate::i18n::tr_key("Copying the game files"),
                        move |log| {
                            log(trf(
                                "Copying the game files prepared for Sunrise {tag}",
                                &[("tag", &tag)],
                            ));
                            servers::set_up(&tag)
                                .map(|_| {
                                    tr("The game files are ready. Press Start again.").to_string()
                                })
                                .map_err(Problem::plain)
                        },
                    );
                }
                _ => {
                    self.servers.create = None;
                    self.go(Page::Play);
                    if !self.preparing {
                        self.prepare();
                    }
                }
            },
            Fix::AgreeEula => {
                if let Some(c) = &mut self.servers.create {
                    c.eula = true;
                    c.eula_missing = false;
                } else if let Some(dir) = &self.servers.open {
                    if let Err(e) = backend::agree_eula(dir) {
                        self.servers.problem = Some(Problem::plain(e));
                    }
                }
            }
            Fix::OpenWithoutMods => {}
            Fix::ShowLog => {
                self.servers.tab = Tab::Console;
                if let Some(dir) = &self.servers.open {
                    crate::toast::open(cx, &dir.join("logs"));
                }
            }
        }
    }
}
