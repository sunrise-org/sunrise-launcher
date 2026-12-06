//! A hosted server's updates: checking for a newer server and installing it.
use super::settings::rows::{group, setting_row};
use super::*;

impl Launcher {
    pub(super) fn host_updates(&mut self, status: &Status, cx: &mut Context<Self>) -> Div {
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
                "Sunrise {tag} is available. Updating backs up the world first, and goes back by itself if the new version doesn't start.",
                &[("tag", tag)],
            ),
            (None, Some(_), _) => tr("Up to date.").to_string(),
            (None, None, Some((last, _))) => last.clone(),
            (None, None, None) => String::new(),
        };
        let checked = check.is_some();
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
                    } else if checked {
                        "Check again"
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
        let mut list = vec![setting_row(
            trf("Sunrise {release}", &[("release", &release)]),
            false,
            about,
            div().child(control),
        )];
        if self.servers.setting("updates", "keep").is_some() {
            list.push(setting_row(
                tr("Older versions kept"),
                false,
                "",
                self.stepper_or("updates.keep", 1, 0..=5, cx),
            ));
        }
        group(list)
    }
}
