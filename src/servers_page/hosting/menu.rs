//! What opens over Hosting: a card's "…" menu (Start or Stop, Open, Open console, Settings, Open
//! folder, Copy address, Rename…, Delete…), the server page's "⋯" menu (Rename…, Open folder, Web
//! panel, Delete server…), the name field Rename… opens, the question before Delete… moves a
//! server to the trash, the Minecraft EULA before a first start, the question before Force stop
//! and the one before a world opens without the mods it was saved with.
use super::widgets::start_off_reason;
use super::*;
use crate::servers_page::state::{HostDialog, HostMenu};
use crate::sheets::{modal_frame, title};
use crate::widgets::button::{danger, primary, secondary};
use crate::widgets::menu::{self, Row};

fn close_host_menu(this: &mut Launcher) {
    this.servers.menu = None;
}

fn close_host_dialog(this: &mut Launcher) {
    this.servers.dialog = None;
}

impl Launcher {
    /// The layer over the page for the open menu or dialog, if any.
    pub(crate) fn host_sheet(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        match self.servers.dialog.as_ref() {
            Some(HostDialog::Rename { focus, .. }) => {
                Some(self.host_rename_sheet(focus, window, cx))
            }
            Some(HostDialog::Delete { dir, name }) => Some(self.host_delete_sheet(dir, name, cx)),
            Some(HostDialog::Eula { dir }) => Some(self.host_eula_sheet(dir, cx)),
            Some(HostDialog::ForceStop { dir }) => Some(self.host_force_stop_sheet(dir, cx)),
            Some(HostDialog::OpenWithoutMods { dir }) => {
                Some(self.host_open_without_mods_sheet(dir, cx))
            }
            None => self.host_menu_sheet(self.servers.menu.as_ref()?, cx),
        }
    }

    /// Opens the server in `dir` on its own page, at `tab`.
    pub(crate) fn show_server(&mut self, dir: PathBuf, tab: Tab) {
        self.open_server(dir);
        self.servers.tab = tab;
        self.navigate(crate::frame::Page::Hosting);
    }

    /// The "…" menu of the card of the server in `open.dir`.
    fn host_menu_sheet(&self, open: &HostMenu, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let entry = self.servers.list.iter().find(|e| e.dir == open.dir)?;
        let status = self
            .servers
            .statuses
            .get(&open.dir)
            .cloned()
            .unwrap_or_else(Status::stopped);
        // The open server's own page has the header's menu; the list has the card's.
        let (rows, hairlines) = if self.servers.open.as_ref() == Some(&open.dir) {
            (self.host_page_rows(entry, &status, cx), 1)
        } else {
            let mut rows = self.host_go_rows(&open.dir, &status, cx);
            rows.extend(self.host_manage_rows(entry, &status, cx));
            // Open, Open folder, Rename… and Delete… each start a group.
            (rows, 4)
        };
        let height = menu::height(rows.len(), hairlines);
        Some(menu::layer(
            "host-menu",
            rows,
            height,
            open.button,
            (self.window_width, self.window_height),
            cx,
            close_host_menu,
        ))
    }

    /// Start or Stop, then the ways into the server's own page.
    fn host_go_rows(&self, dir: &Path, status: &Status, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let running = status.running();
        let idle = self.servers.busy.is_none();
        // Start only for a server the engine reported stopped (see `host_power_button`).
        let off: Option<SharedString> = if running {
            (!idle).then(|| SharedString::from(tr("Wait for the current operation to finish.")))
        } else {
            start_off_reason(status, idle).map(|why| SharedString::from(tr(why)))
        };
        let power = if running {
            Row::new("host-menu-power", "stop", tr("Stop"))
        } else {
            Row::new("host-menu-power", "play", tr("Start"))
        };
        let (power_dir, open_dir, console_dir, settings_dir) = (
            dir.to_path_buf(),
            dir.to_path_buf(),
            dir.to_path_buf(),
            dir.to_path_buf(),
        );
        vec![
            menu::row(
                power.off(off),
                cx.listener(move |this, _, _, cx| {
                    this.servers.menu = None;
                    if running {
                        this.stop_server_in(power_dir.clone());
                    } else {
                        this.start_server_in(power_dir.clone());
                    }
                    cx.notify();
                }),
            ),
            menu::row(
                Row::new("host-menu-open", "arrow-right-01", tr("Open")).divided(),
                cx.listener(move |this, _, _, cx| {
                    this.servers.menu = None;
                    this.show_server(open_dir.clone(), Tab::Overview);
                    cx.notify();
                }),
            ),
            menu::row(
                Row::new(
                    "host-menu-console",
                    "computer-terminal-01",
                    tr("Open console"),
                ),
                cx.listener(move |this, _, _, cx| {
                    this.servers.menu = None;
                    this.show_server(console_dir.clone(), Tab::Console);
                    // Open is the overview; this one lands in the console: its newest line, and
                    // the command field when the server runs to take one.
                    this.servers.console_scroll.handle.scroll_to_bottom();
                    if running {
                        let _ = this.focus_handle(Field::Command, cx);
                        this.servers.focus_soon = Some(Field::Command);
                    }
                    cx.notify();
                }),
            ),
            menu::row(
                Row::new("host-menu-settings", "settings-01", tr("Settings")),
                cx.listener(move |this, _, _, cx| {
                    this.servers.menu = None;
                    this.show_server(settings_dir.clone(), Tab::Settings);
                    cx.notify();
                }),
            ),
        ]
    }

    /// Open folder, Copy address, Rename… and Delete server…, as on the server's page.
    fn host_manage_rows(
        &self,
        entry: &Entry,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let running = status.running();
        let address = running.then(|| self.share_text(status.listener)).flatten();
        let blocked = self.delete_blocked(status);
        let (folder, renamed, doomed) = (entry.dir.clone(), entry.clone(), entry.clone());
        vec![
            menu::row(
                Row::new("host-menu-folder", "folder-01", tr("Open folder")).divided(),
                cx.listener(move |this, _, _, cx| {
                    this.servers.menu = None;
                    crate::toast::open(cx, &folder);
                    cx.notify();
                }),
            ),
            menu::row(
                Row::new("host-menu-copy", "copy-01", tr("Copy address")).off(
                    address
                        .is_none()
                        .then(|| tr("Start the server to get its address.").into()),
                ),
                cx.listener(move |this, _, _, cx| {
                    this.servers.menu = None;
                    if let Some(address) = &address {
                        crate::selectable::clipboard::copy_to_clipboard(
                            cx,
                            gpui::ClipboardItem::new_string(address.clone()),
                        );
                    }
                    cx.notify();
                }),
            ),
            menu::row(
                Row::new("host-menu-rename", "pencil-edit-02", tr("Rename…")).divided(),
                cx.listener(move |this, _, window, cx| {
                    this.start_host_rename(renamed.clone(), window, cx);
                    cx.notify();
                }),
            ),
            menu::row(
                Row::new("host-menu-delete", "delete-02", tr("Delete server…"))
                    .danger()
                    .off(blocked),
                cx.listener(move |this, _, _, cx| {
                    this.servers.menu = None;
                    this.servers.dialog = Some(HostDialog::Delete {
                        dir: doomed.dir.clone(),
                        name: doomed.name.clone(),
                    });
                    cx.notify();
                }),
            ),
        ]
    }

    /// Why Delete server… can't be chosen now, or None when it can.
    fn delete_blocked(&self, status: &Status) -> Option<SharedString> {
        if status.running() {
            Some(tr("Stop the server before deleting it.").into())
        } else if self.servers.busy.is_some() {
            Some(tr("Wait for the current operation to finish.").into())
        } else {
            None
        }
    }

    /// The server page's "⋯" menu: Rename…, Open folder, Web panel (while it runs), then
    /// Delete server….
    fn host_page_rows(
        &self,
        entry: &Entry,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let blocked = self.delete_blocked(status);
        let (renamed, folder, panel, doomed) = (
            entry.clone(),
            entry.dir.clone(),
            entry.dir.clone(),
            entry.clone(),
        );
        let mut rows = vec![
            menu::row(
                Row::new("host-menu-rename", "pencil-edit-02", tr("Rename…")),
                cx.listener(move |this, _, window, cx| {
                    this.start_host_rename(renamed.clone(), window, cx);
                    cx.notify();
                }),
            ),
            menu::row(
                Row::new("host-menu-folder", "folder-01", tr("Open folder")),
                cx.listener(move |this, _, _, cx| {
                    this.servers.menu = None;
                    crate::toast::open(cx, &folder);
                    cx.notify();
                }),
            ),
        ];
        if status.running() {
            rows.push(menu::row(
                Row::new("host-menu-panel", "link-01", tr("Web panel")),
                cx.listener(move |this, _, _, cx| {
                    this.servers.menu = None;
                    match servers::Api::open(&panel).map(|a| a.panel_link()) {
                        Some(Ok(url)) => cx.open_url(&url),
                        Some(Err(e)) => this.servers.problem = Some(Problem::plain(e)),
                        None => {}
                    }
                    cx.notify();
                }),
            ));
        }
        rows.push(menu::row(
            Row::new("host-menu-delete", "delete-02", tr("Delete server…"))
                .divided()
                .danger()
                .off(blocked),
            cx.listener(move |this, _, _, cx| {
                this.servers.menu = None;
                this.servers.dialog = Some(HostDialog::Delete {
                    dir: doomed.dir.clone(),
                    name: doomed.name.clone(),
                });
                cx.notify();
            }),
        ));
        rows
    }

    /// Opens the name field for `entry`, with its name in it, selected.
    fn start_host_rename(&mut self, entry: Entry, window: &mut Window, cx: &mut Context<Self>) {
        let focus = cx.focus_handle().tab_index(0).tab_stop(true);
        self.servers.rename.set(entry.name);
        self.servers.rename.select_all();
        window.focus(&focus, cx);
        self.servers.menu = None;
        self.servers.dialog = Some(HostDialog::Rename {
            dir: entry.dir,
            focus,
        });
    }

    /// Gives the server the typed name, in the list (its folder keeps its own).
    fn apply_host_rename(&mut self) {
        let Some(HostDialog::Rename { dir, .. }) = self.servers.dialog.take() else {
            return;
        };
        let name = self.servers.rename.text().trim().to_string();
        if name.is_empty() {
            return;
        }
        match servers::rename(&dir, &name) {
            Ok(()) => {
                self.servers.list = servers::list();
                self.side_servers = self.servers.list.clone();
            }
            Err(e) => self.servers.problem = Some(Problem::plain(e)),
        }
    }

    fn host_rename_sheet(
        &self,
        focus: &FocusHandle,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let focused = focus.is_focused(window);
        let field = crate::widgets::field::field_box(focused, false)
            .id("host-rename-field")
            .track_focus(focus)
            .seen()
            .flex_1()
            .min_w(px(0.))
            .h(px(tokens::FIELD))
            .px(px(12.))
            .text_size(px(tokens::BODY))
            .text_color(rgb(palette().text))
            .cursor_text()
            .child(line_edit::content(
                &self.servers.rename,
                &self.theme,
                focused,
                false,
                false,
                crate::i18n::tr_key("Server name"),
            ))
            .on_click({
                let focus = focus.clone();
                cx.listener(move |_, _: &ClickEvent, window, cx| {
                    window.focus(&focus, cx);
                    cx.notify();
                })
            })
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                match line_edit::handle(&mut this.servers.rename, ev, cx) {
                    Key::Pass => return,
                    Key::Enter => this.apply_host_rename(),
                    Key::Escape => this.servers.dialog = None,
                    _ => {}
                }
                cx.stop_propagation();
                cx.notify();
            }));
        let field = line_edit::mouse(field, cx, |this: &mut Launcher| &mut this.servers.rename);
        let body = div()
            .flex()
            .flex_col()
            .child(title(tr("Rename server").to_string()))
            .child(div().flex().child(field))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        secondary("host-rename-cancel", tr("Cancel")).on_click(cx.listener(
                            |this, _: &ClickEvent, _, cx| {
                                this.servers.dialog = None;
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        primary("host-rename-confirm", tr("Rename")).on_click(cx.listener(
                            |this, _: &ClickEvent, _, cx| {
                                this.apply_host_rename();
                                cx.notify();
                            },
                        )),
                    ),
            );
        modal_frame("host-rename-sheet", 450., body, cx, close_host_dialog)
    }

    /// The question before the server in `dir` goes: to the trash, with its worlds, settings and
    /// backups, or only off the list, its folder kept as it is.
    fn host_delete_sheet(&self, dir: &Path, name: &str, cx: &mut Context<Self>) -> Stateful<Div> {
        let (trashed, forgotten) = (dir.to_path_buf(), dir.to_path_buf());
        let body = div()
            .flex()
            .flex_col()
            .child(title(trf("Delete {name}?", &[("name", name)])))
            .child(div().text_color(rgb(palette().muted)).child(crate::selectable::selectable(tr(
                "Remove this server from Sunrise and move its worlds, settings and backups to the trash.",
            ))))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap(px(8.))
                    .child(secondary("host-delete-cancel", tr("Cancel")).on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.servers.dialog = None;
                            cx.notify();
                        }),
                    ))
                    .child(secondary("host-delete-forget", tr("Remove from the list")).on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.servers.dialog = None;
                            this.forget_hosted(&forgotten);
                            cx.notify();
                        }),
                    ))
                    .child(danger("host-delete-confirm", tr("Move to trash")).on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.servers.dialog = None;
                            this.trash_hosted(trashed.clone());
                            cx.notify();
                        }),
                    )),
            );
        modal_frame("host-delete-sheet", 480., body, cx, close_host_dialog)
    }

    /// Moves the server in `dir` to the trash, on its own thread; the list hears back.
    fn trash_hosted(&mut self, dir: PathBuf) {
        self.servers.busy = Some(crate::i18n::tr_key("Moving server to trash").into());
        let tx = self.servers.tx.clone();
        let since = sunrise_launcher::desktop_seams::restore::clock();
        std::thread::spawn(move || {
            let result = servers::delete(&dir).map_err(String::from);
            let _ = tx.send(Event::Deleted { dir, result, since });
        });
    }

    /// Takes the server in `dir` off the list, leaving its folder as it is, and goes back to
    /// the list if its page was open.
    fn forget_hosted(&mut self, dir: &Path) {
        if let Err(e) = servers::forget(dir) {
            self.servers.problem = Some(Problem::plain(String::from(e)));
            return;
        }
        if self.servers.open.as_deref() == Some(dir) {
            self.leave_hosted();
        }
        self.servers.list = servers::list();
        self.servers.statuses.remove(dir);
        self.servers.settings_outcomes.remove(dir);
        self.side_servers = self.servers.list.clone();
    }

    /// The Minecraft EULA, which the server in `dir` needs agreed before it starts. I accept
    /// agrees and starts it.
    fn host_eula_sheet(&self, dir: &Path, cx: &mut Context<Self>) -> Stateful<Div> {
        let dir = dir.to_path_buf();
        let body = div()
            .flex()
            .flex_col()
            .child(title(tr("Accept Minecraft EULA").to_string()))
            .child(crate::selectable::selectable(tr(
                "By pressing “I accept” below you are indicating your agreement to the Minecraft EULA.",
            )))
            .child(
                div().flex().child(
                    crate::widgets::button::link("host-eula-read", tr("Read the Minecraft EULA"))
                        .text_size(px(tokens::BODY))
                        .on_click(|_, _, cx| cx.open_url(servers::EULA_URL)),
                ),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(secondary("host-eula-cancel", tr("Cancel")).on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.servers.dialog = None;
                            cx.notify();
                        }),
                    ))
                    .child(primary("host-eula-accept", tr("I accept")).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.servers.dialog = None;
                            match backend::agree_eula(&dir) {
                                Ok(()) => this.start_server_in(dir.clone()),
                                Err(e) => this.servers.problem = Some(Problem::plain(e)),
                            }
                            cx.notify();
                        },
                    ))),
            );
        modal_frame("host-eula-sheet", 500., body, cx, close_host_dialog)
    }

    /// The question before the server in `dir` is made to stop: its processes are ended as the
    /// last status named them, which can leave the world half saved.
    fn host_force_stop_sheet(&self, dir: &Path, cx: &mut Context<Self>) -> Stateful<Div> {
        let dir = dir.to_path_buf();
        let body =
            div()
                .flex()
                .flex_col()
                .child(title(tr("Force stop?").to_string()))
                .child(crate::selectable::selectable(tr(
                    "Forcing it to stop can damage the world.",
                )))
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.))
                        .child(
                            secondary("host-force-cancel", tr("Cancel")).on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| {
                                    this.servers.dialog = None;
                                    cx.notify();
                                },
                            )),
                        )
                        .child(danger("host-force-confirm", tr("Force stop")).on_click(
                            cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.servers.dialog = None;
                                this.force_stop_hosted(dir.clone());
                                cx.notify();
                            }),
                        )),
                );
        modal_frame("host-force-stop-sheet", 440., body, cx, close_host_dialog)
    }

    /// The question before the world of the server in `dir` opens without the mods it was saved
    /// with: a backup first, then their blocks and items are gone from it.
    fn host_open_without_mods_sheet(&self, dir: &Path, cx: &mut Context<Self>) -> Stateful<Div> {
        let dir = dir.to_path_buf();
        let buttons = div()
            .flex()
            .justify_end()
            .gap(px(8.))
            .child(
                secondary("host-missing-mods-cancel", tr("Cancel")).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.servers.dialog = None;
                        cx.notify();
                    },
                )),
            )
            .child(
                danger("host-missing-mods-open", tr("Back up and open")).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.servers.dialog = None;
                        this.open_without_mods(dir.clone());
                        cx.notify();
                    },
                )),
            );
        let body = div()
            .flex()
            .flex_col()
            .child(title(tr("Open it anyway?").to_string()))
            .child(crate::selectable::selectable(tr(
                "A backup is made first. Blocks and items from those mods are removed from the world for good.",
            )))
            .child(buttons);
        modal_frame("host-missing-mods-sheet", 460., body, cx, close_host_dialog)
    }

    /// Ends the processes of the server in `dir` named by its last status, on their own thread.
    /// The status poll shows it stopped; a refusal shows as the page's problem.
    fn force_stop_hosted(&mut self, dir: PathBuf) {
        let Some(pids) = self.servers.statuses.get(&dir).and_then(|s| s.processes) else {
            self.servers.problem = Some(Problem::plain(tr(
                "The server's processes aren't known, so it can't be forced to stop.",
            )));
            return;
        };
        let tx = self.servers.tx.clone();
        self.servers.press(
            dir.clone(),
            crate::servers_page::state::pressed::Press::ForceStop,
        );
        std::thread::spawn(move || {
            if let Err(problem) = servers::force_stop(&dir, pids) {
                let _ = tx.send(Event::Failed(problem.message));
            }
        });
    }
}
