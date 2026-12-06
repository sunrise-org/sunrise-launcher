//! The World section's jobs: copying the world to a profile, exporting it as a zip, and resetting
//! or replacing it. A world can only be reset or replaced while the server is stopped, so a
//! running server is stopped first and started again after, whether or not the change worked.
use super::*;
use sunrise_launcher::instances::Instance;
use sunrise_launcher::servers::world::Seed;

/// How long a stopping server is waited for before the job gives up.
const STOP_WAIT: Duration = Duration::from_secs(120);

impl Launcher {
    /// Copies the open server's world into `profile`'s worlds, as a job.
    pub(super) fn download_world(&mut self, profile: Instance, world: String) {
        let Some(dir) = self.servers.open.clone() else {
            return;
        };
        self.servers
            .start_job(tr_key("Copying the world to your profile"), move |log| {
                servers::world::download(&dir, &profile, log).map(|_| {
                    trf(
                        "{world} was added to your worlds in {profile}",
                        &[("world", &world), ("profile", &profile.name)],
                    )
                })
            });
    }

    /// Saves the open server's world as a zip at `to`, as a job; where it went is kept for Show
    /// in folder.
    pub(super) fn export_world(&mut self, to: PathBuf) {
        let Some(dir) = self.servers.open.clone() else {
            return;
        };
        let exported = self.servers.world.exported.clone();
        self.servers
            .start_job(tr_key("Exporting the world"), move |log| {
                let path = servers::world::export(&dir, &to, log)?;
                if let Ok(mut last) = exported.lock() {
                    *last = Some(path.clone());
                }
                Ok(trf(
                    "World exported to {path}",
                    &[("path", &path.display().to_string())],
                ))
            });
    }

    /// Makes the open server's world again with `seed`, as a job.
    pub(super) fn reset_world(&mut self, seed: Seed) {
        self.host_world_job(
            tr_key("Resetting the world"),
            tr("World reset. The old one is in Backups.").to_string(),
            move |dir, log| servers::world::reset(dir, seed, log),
        );
    }

    /// Puts the world at `source` in place of the open server's, as a job.
    pub(super) fn replace_world(&mut self, source: PathBuf) {
        self.host_world_job(
            tr_key("Replacing the world"),
            tr("World replaced. The old one is in Backups.").to_string(),
            move |dir, log| servers::world::replace(dir, &source, log),
        );
    }

    /// Runs `change` on the open server's world as a job, the server stopped around it when it
    /// runs. `done` is the note it leaves when it worked.
    fn host_world_job(
        &mut self,
        label: &'static str,
        done: String,
        change: impl FnOnce(&Path, &dyn Fn(String)) -> Result<(), Problem> + Send + 'static,
    ) {
        let Some(dir) = self.servers.open.clone() else {
            return;
        };
        let was_running = self.servers.status().running();
        let tx = self.tx.clone();
        let job = dir.clone();
        let started = self.servers.start_job(label, move |log| {
            if was_running {
                stop_and_wait(&job, log)?;
            }
            let changed = change(&job, log);
            let started = if was_running {
                start_again(&tx, &job, log)
            } else {
                Ok(())
            };
            changed?;
            started.map(|()| done)
        });
        if started {
            self.servers.job_dir = Some(dir);
        }
    }
}

/// Stops the server in `dir` (its API first, else the command line) and waits until it has.
fn stop_and_wait(dir: &Path, log: &dyn Fn(String)) -> Result<(), Problem> {
    log(tr("Stopping the server").into());
    let via_api =
        servers::Api::open(dir).is_some_and(|api| api.call("POST", "/api/v1/stop", None).is_ok());
    if !via_api {
        servers::run_streamed(dir, &["stop"], log)?;
    }
    let since = Instant::now();
    while servers::status(dir).running() {
        if since.elapsed() > STOP_WAIT {
            return Err(Problem::plain(tr("The server didn't stop in time.")));
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Ok(())
}

/// Starts the server in `dir` again: through its supervisor when that is still up, else as Start
/// does.
fn start_again(
    tx: &std::sync::mpsc::Sender<backend::Msg>,
    dir: &Path,
    log: &dyn Fn(String),
) -> Result<(), Problem> {
    log(tr("Starting the server again").into());
    if let Some(api) = servers::Api::open(dir) {
        let stopped = api
            .call("GET", "/api/v1/status", None)
            .is_ok_and(|status| status["phase"] == "stopped");
        if stopped && api.call("POST", "/api/v1/start", None).is_ok() {
            return Ok(());
        }
    }
    crate::servers_page::run_managed_server(tx, dir, &["start"], log)
}
