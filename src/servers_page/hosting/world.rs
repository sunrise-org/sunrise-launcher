//! A hosted server's World section: the active world's card (its picture, its name and its facts)
//! beside Download to my worlds, Export world…, Replace world… and Reset world…. Each asks in a
//! dialog of its own (`world/dialogs.rs`), or a save dialog for Export, and runs as a job
//! (`world/work.rs`).
use super::pick_world::PickWorld;
use super::*;
use crate::i18n::tr_key;
use crate::widgets::button::{button, link, Look, Size, Style};
use crate::widgets::chip::{tag, Kind};
use std::sync::{Arc, Mutex};
use sunrise_launcher::servers::world::WorldFacts;
use sunrise_launcher::worlds::World;

mod dialogs;
mod work;

/// The world card's picture band, and the world picture in it: twice the game's 64 pixels.
const BAND_H: f32 = 150.;
const PICTURE: f32 = 128.;
/// The facts' name column.
const NAME_W: f32 = 130.;
/// The column of buttons beside the card.
const ACTIONS_W: f32 = 270.;

/// What the World section has open over it.
pub(crate) enum WorldDialog {
    /// Make the world again: with the same seed, or with another (typed, or random).
    Reset { new_seed: bool },
    /// Put another world in its place.
    Replace(Replace),
    /// Copy the world into one of the player's profiles: the profile's id, and whether its
    /// dropdown is open.
    Download { profile: Option<String>, open: bool },
}

/// Where Replace world is: choosing where the world comes from, picking one of the player's,
/// then asked to be sure.
pub(crate) enum Replace {
    Choose(PickWorld),
    Mine(PickWorld),
    /// `mods`: those the picked world was played with that the server may lack.
    Sure {
        source: PathBuf,
        name: String,
        mods: Vec<String>,
    },
}

/// The world's facts as read off the UI thread, for the server in `dir`.
#[derive(Clone)]
pub(crate) struct Shown {
    dir: PathBuf,
    facts: WorldFacts,
    /// The world's own `icon.png`, when it has one.
    icon: Option<PathBuf>,
}

/// The World section's own state, kept while the server stays open.
#[derive(Default)]
pub(crate) struct WorldView {
    pub(crate) dialog: Option<WorldDialog>,
    /// Kept so the world's folder is read once, not every frame.
    pub(crate) facts: Option<Shown>,
    /// Counts the reads asked for: a read that finishes after a newer one was asked is dropped.
    asked: u64,
    loading: bool,
    /// Where the last export went, set by its job once the zip is whole, for Show in folder.
    pub(crate) exported: Arc<Mutex<Option<PathBuf>>>,
}

impl WorldView {
    /// The world may have changed (a job finished): its facts are read again.
    pub(crate) fn forget(&mut self) {
        self.facts = None;
        self.loading = false;
        self.asked += 1;
    }

    /// Escape: from one profile's worlds back to the profiles, else the dialog closes.
    /// Whether there was anything to close.
    pub(crate) fn escape(&mut self) -> bool {
        if let Some(WorldDialog::Replace(Replace::Mine(pick))) = self.dialog.as_mut() {
            if pick.back() {
                return true;
            }
        }
        self.dialog.take().is_some()
    }
}

/// The label of `value` among a setting's `options`, else the value itself.
fn option_label(options: &[(&str, &'static str)], value: &str) -> String {
    // Unread (the settings haven't come back), it shows the dash the other unknown facts show.
    if value.is_empty() {
        return "–".to_string();
    }
    options
        .iter()
        .find(|(v, _)| *v == value)
        .map_or_else(|| value.to_string(), |(_, name)| tr(name).to_string())
}

/// The newest of `backups` by its name, which starts with when it was made.
fn newest(backups: &[Backup]) -> Option<&Backup> {
    backups.iter().max_by(|a, b| a.name.cmp(&b.name))
}

/// A file name for the world's zip: its title, without the characters file systems refuse.
fn zip_name(title: &str) -> String {
    let plain: String = (title.chars())
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .collect();
    let plain = plain.trim().trim_matches('.');
    format!("{}.zip", if plain.is_empty() { "world" } else { plain })
}

/// One fact of the card: its name in a muted column, the value, and something at the end.
fn fact_row(name: &str, value: impl IntoElement, end: Option<AnyElement>, first: bool) -> Div {
    let p = palette();
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .min_h(px(52.))
        .text_size(px(tokens::BODY))
        .when(first, |d| d.border_t_1().border_color(rgb(p.divider)))
        .child(
            div()
                .flex_none()
                .w(px(NAME_W))
                .text_color(rgb(p.muted))
                .child(crate::selectable::selectable(name.to_string())),
        )
        .child(div().flex_1().min_w_0().child(value))
        .children(end)
}

impl Launcher {
    pub(super) fn host_world(
        &mut self,
        dir: &Path,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Div {
        self.want_world_facts(dir, cx);
        let card = match self.servers.world.facts.clone() {
            Some(shown) => self.world_card(&shown, cx),
            None => div().flex_1().min_w(px(320.)),
        };
        div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap(px(20.))
            .child(card)
            .child(self.world_actions(cx))
            .children(self.world_dialog(status, cx))
    }

    /// Reads the world's facts for the server in `dir` unless they are read already (or being
    /// read) for the folder its settings name.
    fn want_world_facts(&mut self, dir: &Path, cx: &mut Context<Self>) {
        let mut folder = self.servers.shown("world", "name");
        if folder.trim().is_empty() {
            folder = "world".to_string();
        }
        let view = &mut self.servers.world;
        let stale = view
            .facts
            .as_ref()
            .is_some_and(|s| s.dir != dir || s.facts.folder != folder);
        if stale {
            view.forget();
        }
        if view.facts.is_none() && !view.loading {
            self.load_host_world_facts(dir.to_path_buf(), cx);
        }
    }

    /// The world's name as the World section titles it, once its facts are read; None until
    /// then.
    pub(super) fn host_world_name(&mut self, dir: &Path, cx: &mut Context<Self>) -> Option<String> {
        self.want_world_facts(dir, cx);
        let shown = self.servers.world.facts.as_ref()?;
        Some(self.world_title(&shown.facts))
    }

    /// The world's title: its own name, else (when that is only its folder's, as a server's
    /// world is called "world") the server's name.
    pub(super) fn world_title(&self, f: &WorldFacts) -> String {
        if f.name != f.folder {
            return f.name.clone();
        }
        (self.servers.list.iter())
            .find(|entry| Some(&entry.dir) == self.servers.open.as_ref())
            .map(|entry| entry.name.clone())
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| f.name.clone())
    }

    /// Reads the world's facts on a thread; the section draws them when they come.
    fn load_host_world_facts(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        let view = &mut self.servers.world;
        view.loading = true;
        let asked = view.asked;
        let task = cx.background_executor().spawn(async move {
            let facts = servers::world::facts(&dir);
            let icon = Some(dir.join(&facts.folder).join("icon.png")).filter(|p| p.is_file());
            Shown { dir, facts, icon }
        });
        cx.spawn(async move |this, cx| {
            let shown = task.await;
            let _ = this.update(cx, |this, cx| {
                let view = &mut this.servers.world;
                if view.asked == asked {
                    view.facts = Some(shown);
                    view.loading = false;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The card: the world's picture across the top, its name with "Active world", then its facts.
    fn world_card(&mut self, shown: &Shown, cx: &mut Context<Self>) -> Div {
        let p = palette();
        let f = &shown.facts;
        let world = World {
            folder: f.folder.clone(),
            path: shown.dir.join(&f.folder),
            name: f.name.clone(),
            mode: "Survival",
            last_played: f.created.unwrap_or(std::time::UNIX_EPOCH),
            version: None,
            size: f.size_bytes,
            icon: shown.icon.clone(),
            mods: Vec::new(),
        };
        let band = div()
            .h(px(BAND_H))
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(p.hover))
            .child(self.world_icon(&world, PICTURE));
        let heading = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(20.))
                    .font_weight(FontWeight::BOLD)
                    .child(crate::selectable::selectable(self.world_title(f))),
            )
            .child(tag(tr("Active world"), Kind::Neutral).text_color(rgb(p.success)));
        let folder = div()
            .text_size(px(tokens::LABEL))
            .text_color(rgb(p.muted))
            .child(crate::selectable::selectable(trf(
                "Folder: {folder}",
                &[("folder", &f.folder)],
            )));
        let name = div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .py(px(12.))
            .child(heading)
            .child(folder);
        div()
            .flex_1()
            .min_w(px(320.))
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(tokens::r(tokens::R_CARD))
            .border_1()
            .border_color(rgb(p.line))
            .bg(rgb(p.raised))
            .child(band)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .px(px(20.))
                    .pt(px(4.))
                    .pb(px(8.))
                    .child(name)
                    .children(self.host_world_facts(f, cx)),
            )
    }

    /// Seed (with its copy button), game mode, difficulty, size, when it was made, and the last
    /// backup with a link to Backups.
    fn host_world_facts(&self, f: &WorldFacts, cx: &mut Context<Self>) -> Vec<Div> {
        let p = palette();
        let seed = match &f.seed {
            Some(seed) => fact_row(
                tr("Seed"),
                div()
                    .font_family(theme::MONO)
                    .text_size(px(13.))
                    .child(crate::selectable::selectable(seed.clone())),
                Some(
                    crate::widgets::motion_bits::copy_icon("host-world-seed", seed.clone())
                        .into_any_element(),
                ),
                true,
            ),
            None => fact_row(
                tr("Seed"),
                crate::selectable::selectable(tr("Unknown")),
                None,
                true,
            ),
        };
        let mode = if self.servers.shown("world", "hardcore") == "true" {
            tr("Hardcore").to_string()
        } else {
            option_label(&MODES, &self.servers.shown("world", "game_mode"))
        };
        let difficulty = option_label(&DIFFICULTIES, &self.servers.shown("world", "difficulty"));
        let created = f.created.map_or_else(
            || tr("Unknown").to_string(),
            |t| crate::home::sentence(&crate::worlds_page::ago(t)),
        );
        let last = newest(&self.servers.backups).map_or_else(
            || tr("No backups yet").to_string(),
            |b| match backup_label(b) {
                (when, kind) if kind.is_empty() => when,
                (when, kind) => format!("{when} · {kind}"),
            },
        );
        let to_backups = link("host-world-backups", tr("Backups"))
            .text_size(px(tokens::LABEL))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.servers.tab = Tab::Backups;
                this.servers.world.dialog = None;
                cx.notify();
            }));
        let rows = [
            (tr("Game mode"), mode),
            (tr("Difficulty"), difficulty),
            (tr("Size"), bytes(f.size_bytes)),
            (tr("Created"), created),
        ];
        let mut out = vec![seed];
        for (name, value) in rows {
            out.push(fact_row(
                name,
                crate::selectable::selectable(value),
                None,
                false,
            ));
        }
        out.push(fact_row(
            tr("Last backup"),
            crate::selectable::selectable(last),
            Some(to_backups.into_any_element()),
            false,
        ));
        // A hairline between rows, none under the last.
        let last_row = out.len() - 1;
        out.into_iter()
            .enumerate()
            .map(|(n, row)| {
                row.when(n < last_row, |d| {
                    d.border_b_1().border_color(rgb(p.divider))
                })
            })
            .collect()
    }

    /// The four buttons beside the card, idle only while no job runs, and where the last export
    /// went. The one whose job (`job`, its label) runs works meanwhile.
    fn world_actions(&self, cx: &mut Context<Self>) -> Div {
        let busy = self.servers.busy.clone();
        let idle = busy.is_none();
        let action = |id: &'static str,
                      icon: &'static str,
                      text: &str,
                      job: &str,
                      cx: &mut Context<Self>,
                      open: fn(&mut Launcher, &mut Context<Launcher>)| {
            let working = busy.as_deref() == Some(job);
            let look = Look::new(Style::Secondary, Size::Medium)
                .icon(icon)
                .disabled(!idle && !working)
                .working(working);
            let b = button(id, text.to_string(), look).w_full().justify_start();
            if !idle {
                return b;
            }
            b.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                open(this, cx);
                cx.notify();
            }))
        };
        div()
            .w(px(ACTIONS_W))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(action(
                "host-world-download",
                "download-04",
                tr("Download to my worlds"),
                tr_key("Copying the world to your profile"),
                cx,
                |this, _| this.open_world_download(),
            ))
            .child(action(
                "host-world-export",
                "package-01",
                tr("Export world…"),
                tr_key("Exporting the world"),
                cx,
                Launcher::ask_where_to_export,
            ))
            .child(action(
                "host-world-replace",
                "upload-04",
                tr("Replace world…"),
                tr_key("Replacing the world"),
                cx,
                |this, _| this.open_world_replace(),
            ))
            .child(action(
                "host-world-reset",
                "refresh",
                tr("Reset world…"),
                tr_key("Resetting the world"),
                cx,
                |this, _| this.open_world_reset(),
            ))
            .children(idle.then(|| self.world_exported()).flatten())
    }

    /// The zip the last export wrote, with Show in folder.
    fn world_exported(&self) -> Option<Div> {
        let path = (self.servers.world.exported.lock().ok())?.clone()?;
        let p = palette();
        let reveal = path.clone();
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .pt(px(4.))
                .text_size(px(tokens::LABEL))
                .child(
                    div()
                        .text_color(rgb(p.muted))
                        .truncate()
                        .child(crate::selectable::selectable(path.display().to_string())),
                )
                .child(
                    link("host-world-exported-folder", tr("Show in folder"))
                        .text_size(px(tokens::LABEL))
                        .on_click(move |_, _, cx| cx.reveal_path(&reveal)),
                ),
        )
    }

    /// Asks where the world's zip goes, suggesting the Downloads folder and the world's title;
    /// once chosen, the export runs as a job.
    fn ask_where_to_export(&mut self, cx: &mut Context<Self>) {
        let Some(shown) = self.servers.world.facts.as_ref() else {
            return;
        };
        let name = zip_name(&self.world_title(&shown.facts));
        let directory = dirs::download_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(backend::data_dir);
        let save = cx.prompt_for_new_path(&directory, Some(&name));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = save.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.export_world(path);
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests;
