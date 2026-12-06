//! The Servers page's background work: jobs, the status and log polls, and the events they send
//! back.

use super::state::SettingsBatch;
use super::*;

impl Servers {
    /// Runs `job` on a thread with the page busy; its lines and result arrive as events. While
    /// another job runs it is refused, said on the page, and `false` is returned.
    pub(super) fn start_job(
        &mut self,
        label: impl Into<String>,
        job: impl FnOnce(&dyn Fn(String)) -> Result<String, Problem> + Send + 'static,
    ) -> bool {
        if self.busy.is_some() {
            self.problem = Some(Problem::plain(tr(
                "Wait for the current operation to finish.",
            )));
            return false;
        }
        self.busy = Some(label.into());
        self.job_log.clear();
        self.problem = None;
        self.note = None;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let lines = tx.clone();
            let log = move |l: String| {
                let _ = lines.send(Event::Line(l));
            };
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&log)))
                .unwrap_or_else(|panic| {
                    let error = (panic.downcast_ref::<&str>().map(|s| s.to_string()))
                        .or_else(|| panic.downcast_ref::<String>().cloned())
                        .unwrap_or_default();
                    Err(Problem::plain(trf(
                        "Could not run {program}: {error}",
                        &[("program", "sunrise-server"), ("error", &error)],
                    )))
                });
            let _ = tx.send(Event::Done(result));
        });
        true
    }

    pub(super) fn finish_job(&mut self, result: Result<String, Problem>) {
        self.busy = None;
        self.job_dir = None;
        self.polled = None;
        match result {
            Ok(note) if !note.is_empty() => self.note = Some(note),
            Ok(_) => {}
            Err(problem) => self.problem = Some(problem),
        }
    }
}

impl Launcher {
    /// Reads the open server's settings, backups and service state again.
    pub(super) fn load_details(&mut self) {
        let Some(dir) = self.servers.open.clone() else {
            return;
        };
        self.servers.details_request += 1;
        let request = self.servers.details_request;
        let tx = self.servers.tx.clone();
        std::thread::spawn(move || {
            let config = servers::config(&dir);
            let backups = servers::backups(&dir).unwrap_or_default();
            let service = servers::service_installed(&dir);
            let _ = tx.send(Event::Details {
                dir,
                request,
                config,
                backups,
                service,
            });
        });
    }

    /// Called with the launcher's other work: what the background sent, and the next status poll.
    pub(crate) fn servers_tick(&mut self) -> bool {
        // Hosting polls every server in the list or just the server whose details are open.
        let on_page = self.ui.page == crate::frame::Page::Hosting;
        let overview = on_page && self.servers.open.is_some() && self.servers.tab == Tab::Overview;
        let mut changed = self.internet_tick(overview);
        if !overview && self.servers.public_lookup != PublicLookup::Idle {
            self.servers.reset_public_lookup();
            changed = true;
        }
        while let Ok(event) = self.servers.rx.try_recv() {
            changed |= self.servers_event(event);
        }
        if !on_page || self.servers.polling || !self.servers.loaded {
            return changed;
        }
        let open = self.servers.open.clone();
        let every = if open.is_some() { POLL_OPEN } else { POLL_LIST };
        if self.servers.polled.is_some_and(|at| at.elapsed() < every) {
            return changed;
        }
        self.servers.polled = Some(Instant::now());
        self.servers.polling = true;
        let tx = self.servers.tx.clone();
        match open {
            Some(dir) => {
                let since = if self.servers.log_dir.as_ref() == Some(&dir) {
                    self.servers.log_next
                } else {
                    0
                };
                let previous = self.servers.statuses.get(&dir).cloned();
                std::thread::spawn(move || {
                    let (status, logs) = servers::poll_hosting(&dir, previous.as_ref(), since);
                    let _ = tx.send(Event::Polled {
                        dir,
                        status: Box::new(status),
                        logs,
                    });
                });
            }
            None => {
                let dirs: Vec<(PathBuf, Option<Status>)> = (self.servers.list.iter())
                    .map(|e| (e.dir.clone(), self.servers.statuses.get(&e.dir).cloned()))
                    .collect();
                std::thread::spawn(move || {
                    let all = dirs
                        .into_iter()
                        .map(|(d, previous)| {
                            let s = tile_status(&d, previous.as_ref());
                            (d, s)
                        })
                        .collect();
                    let _ = tx.send(Event::Statuses(all));
                });
            }
        }
        changed
    }

    fn servers_event(&mut self, event: Event) -> bool {
        // The Hosting list shows a server being made, and so where its problem is said.
        let on_list = self.ui.page == crate::frame::Page::Hosting && self.servers.open.is_none();
        let s = &mut self.servers;
        match event {
            Event::PublicAddress { request, result } => s.finish_public_lookup(request, result),
            Event::Polled { dir, status, logs } => {
                s.polling = false;
                let mut changed = false;
                if let Some((next, lines)) = logs {
                    if s.log_dir.as_ref() != Some(&dir) {
                        s.log.clear();
                        s.log_dir = Some(dir.clone());
                        changed = true;
                    }
                    if !lines.is_empty() {
                        s.log.extend(lines);
                        while s.log.len() > CONSOLE_KEEP {
                            s.log.pop_front();
                        }
                        // The console follows the newest line only while its Auto-scroll is on.
                        if s.console.auto_scroll {
                            s.console_scroll.handle.scroll_to_bottom();
                        }
                        changed = true;
                    }
                    s.log_next = next;
                }
                let running = status.phase == "running";
                changed |= s.note_status(dir.clone(), *status);
                if running && s.open.as_ref() == Some(&dir) && s.pvp.is_none() {
                    self.read_pvp();
                    changed = true;
                }
                changed
            }
            Event::Statuses(all) => {
                s.polling = false;
                let mut changed = false;
                for (dir, status) in all {
                    // The open server's own poll reads its status, while its page is up.
                    if s.open.as_ref() != Some(&dir) || self.ui.page != crate::frame::Page::Hosting
                    {
                        changed |= s.note_status(dir, status);
                    }
                }
                changed
            }
            Event::Line(line) => {
                s.job_log.push_back(line);
                while s.job_log.len() > 6 {
                    s.job_log.pop_front();
                }
                true
            }
            Event::Done(result) => {
                s.finish_job(result);
                // A job may have changed the world: the World section reads it again.
                s.world.forget();
                self.load_details();
                true
            }
            Event::Created(result) => {
                s.creating = false;
                match result {
                    Ok(entry) => {
                        s.create = None;
                        s.list = servers::list();
                        s.modes.clear();
                        self.open_server(entry.dir.clone());
                        self.servers.note = Some(trf(
                            "{name} is ready. Press Start, then give your friends the address below.",
                            &[("name", &entry.name)],
                        ));
                    }
                    Err(p) => {
                        // The Hosting list shows the problem where the server was being made;
                        // anywhere else a toast says it where the player is.
                        if !on_list {
                            crate::toast::fail(p.message.to_string());
                        }
                        s.problem = Some(p);
                    }
                }
                true
            }
            Event::Details {
                dir,
                request,
                config,
                backups,
                service,
            } => {
                if s.open.as_ref() == Some(&dir) && s.details_request == request {
                    s.config = config;
                    let pending_for_dir = s.applying.as_ref().is_some_and(|b| b.dir == dir)
                        || s.queued.iter().any(|b| b.dir == dir);
                    if !pending_for_dir {
                        if let Some(outcome) = s.settings_outcomes.get_mut(&dir) {
                            outcome.saved.clear();
                        }
                    }
                    s.backups = backups;
                    s.service = Some(service);
                    true
                } else {
                    false
                }
            }
            Event::Deleted { dir, result, since } => {
                let name = s
                    .list
                    .iter()
                    .find(|entry| entry.host.is_none() && entry.dir == dir)
                    .map(|entry| entry.name.clone());
                s.busy = None;
                s.confirm_delete = false;
                s.list = servers::list();
                s.modes.clear();
                s.statuses.remove(&dir);
                STARTED_HERE
                    .lock()
                    .unwrap()
                    .retain(|started| started != &dir);
                if !s.list.iter().any(|entry| entry.dir == dir) {
                    s.settings_outcomes.remove(&dir);
                    if s.open.as_ref() == Some(&dir) {
                        s.open = None;
                        s.polled = None;
                        s.reset_public_lookup();
                    }
                    self.side_servers = s.list.clone();
                }
                match result {
                    Ok(()) => {
                        s.note = Some(tr("Server moved to the trash.").into());
                        say_server_trashed(dir, name, since);
                    }
                    Err(e) => s.problem = Some(Problem::plain(e)),
                }
                true
            }
            Event::Applied { dir, result } => {
                if result.is_ok()
                    && s.open.as_ref() == Some(&dir)
                    && s.applying.as_ref().is_some_and(SettingsBatch::changes_port)
                {
                    s.details_request += 1;
                    if let Some(server) = s
                        .config
                        .as_mut()
                        .and_then(|c| c.get_mut("server")?.as_object_mut())
                    {
                        server.remove("port");
                    }
                }
                let refresh = s.finish_settings(&dir, result);
                self.apply_settings();
                if refresh {
                    self.load_details();
                }
                true
            }
            Event::Pvp(on) => {
                s.pvp = on;
                true
            }
            Event::UpdateCheck(result) => {
                s.checking = false;
                match result {
                    Ok(v) => s.update = Some(v),
                    Err(p) => s.problem = Some(p),
                }
                true
            }
            Event::Failed(e) => {
                s.problem = Some(Problem::plain(e));
                true
            }
        }
    }

    /// A restored server is back in the list (`toast::Then::Server`): the page and the
    /// sidebar read it again.
    pub(crate) fn servers_restored(&mut self) {
        self.servers.list = servers::list();
        self.servers.modes.clear();
        self.side_servers = self.servers.list.clone();
    }

    pub(super) fn find_server_public_address(&mut self) {
        if self.ui.page != crate::frame::Page::Hosting
            || self.servers.open.is_none()
            || self.servers.tab != Tab::Overview
        {
            return;
        }
        let Some(request) = self.servers.begin_public_lookup() else {
            return;
        };
        let tx = self.servers.tx.clone();
        std::thread::spawn(move || {
            let result = servers::network::public_ipv4();
            let _ = tx.send(Event::PublicAddress { request, result });
        });
    }

    /// The `pvp` game rule, asked of the running game (it's a rule of the world, not a setting).
    fn read_pvp(&self) {
        let Some(dir) = self.servers.open.clone() else {
            return;
        };
        let tx = self.servers.tx.clone();
        std::thread::spawn(move || {
            let on = servers::Api::open(&dir)
                .and_then(|a| a.command("gamerule pvp").ok())
                .and_then(|out| {
                    let text = out.join(" ");
                    let text = text.trim_end();
                    if text.ends_with("true") {
                        Some(true)
                    } else if text.ends_with("false") {
                        Some(false)
                    } else {
                        None
                    }
                });
            let _ = tx.send(Event::Pvp(on));
        });
    }
}

/// A server's status for its tile on the Hosting list. The supervisor's status leaves out the
/// address the game bound, which the tile's Copy address needs: it is kept from the last poll
/// while the same engine runs, else read from the game's startup in its log, as the open
/// server's own poll does.
fn tile_status(dir: &Path, previous: Option<&Status>) -> Status {
    let status = servers::status(dir);
    if status.phase != "running" {
        return status;
    }
    let kept = previous
        .filter(|p| {
            p.phase == "running" && p.processes == status.processes && status.uptime >= p.uptime
        })
        .and_then(|p| p.listener);
    match kept {
        Some(listener) => Status {
            listener: Some(listener),
            ..status
        },
        None => servers::poll_hosting(dir, previous, 0).0,
    }
}

/// Says the server in `dir` is in the trash, with an Undo that puts its folder back and lists it
/// again under `name` (its folder's name when the list didn't have one).
fn say_server_trashed(dir: PathBuf, name: Option<String>, since: i64) {
    let name = name.unwrap_or_else(|| {
        dir.file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    });
    let undo = crate::toast::Undo {
        items: vec![sunrise_launcher::desktop_seams::restore::Trashed::at(
            dir.clone(),
            since,
        )],
        name: name.clone(),
        then: crate::toast::Then::Server { name, dir },
    };
    crate::toast::say_trashed(tr("Server moved to the trash.").to_string(), undo);
}
