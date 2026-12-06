//! A hosted server's Backups section: Back up now and the schedule in a card, then the saved
//! backups, each with Restore… and a delete, both asked about first in a dialog of their own.
use super::widgets::*;
use super::*;
use crate::i18n::tr_key;
use crate::servers_page::format::made_by_hand;
use crate::sheets::{modal_frame, title};
use crate::widgets::button::{
    button, danger, icon_button_unless, icon_only, secondary, Look, Size, Style,
};
use crate::widgets::chip::{tag, Kind};
use crate::widgets::feedback::empty_state_icon;
use crate::widgets::icons::line as icon;

/// How often automatic backups run: the engine's value (`backups.every`) and its label.
const EVERY: [(&str, &str); 4] = [
    ("1h", tr_key("1 h")),
    ("6h", tr_key("6 h")),
    ("12h", tr_key("12 h")),
    ("1d", tr_key("24 h")),
];

/// The jobs a backup's buttons start, as their labels name them.
const BACKING_UP: &str = tr_key("Backing up");
const RESTORING: &str = tr_key("Restoring");
const DELETING: &str = tr_key("Deleting a backup");

/// The question a backup's row asks before it acts, naming the backup by its file.
pub(crate) enum BackupAsk {
    /// Restoring replaces the world.
    Restore(String),
    /// Deleting can't be undone.
    Delete(String),
}

fn close_backup_ask(this: &mut Launcher) {
    this.servers.backup_ask = None;
}

/// A bordered card around rows, the way the board groups Back up now with the schedule.
fn card(children: Vec<Div>) -> Div {
    let p = palette();
    div()
        .flex()
        .flex_col()
        .px(px(18.))
        .py(px(4.))
        .rounded(crate::tokens::r(crate::tokens::R_CARD))
        .border_1()
        .border_color(rgb(p.line))
        .bg(rgb(p.raised))
        .children(children.into_iter().enumerate().map(|(n, child)| {
            child
                .py(px(14.))
                .when(n > 0, |d| d.border_t_1().border_color(rgb(p.divider)))
        }))
}

/// A small muted label before a control: "Every", "Keep the last".
fn label(text: &'static str) -> Div {
    div()
        .text_size(px(crate::tokens::LABEL))
        .text_color(rgb(palette().muted))
        .child(crate::selectable::selectable(tr(text)))
}

impl Launcher {
    pub(super) fn host_backups(&mut self, status: &Status, cx: &mut Context<Self>) -> Div {
        let idle = self.servers.busy.is_none();
        let now = row(
            tr("Make a backup"),
            tr(if status.running() {
                "Players stay online: the world is saved, then zipped."
            } else {
                "Zips the world and the server's settings into its backups folder."
            }),
            div().child(self.backup_now_button("host-backup-now", idle, cx)),
        );
        if self.older_sunrise() {
            return div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(card(vec![now]))
                .child(hint(tr(
                    "This server's Sunrise is too old to list its backups here: they're in its backups folder. Update it in Settings.",
                )));
        }
        let top = vec![now, self.backup_schedule(cx)];
        let list = self.servers.backups.clone();
        let total: u64 = list.iter().map(|b| b.bytes).sum();
        let count = if list.len() == 1 {
            trf("1 backup · {size}", &[("size", &bytes(total))])
        } else {
            trf(
                "{count} backups · {size}",
                &[("count", &list.len().to_string()), ("size", &bytes(total))],
            )
        };
        let saved = if list.is_empty() {
            empty_state_icon(
                Some("package-01"),
                tr("No backups yet"),
                "",
                // Back up now sits right above; a second one here would only repeat it.
                None,
            )
        } else {
            let rows: Vec<Div> = (list.iter().enumerate())
                .map(|(i, b)| self.backup_row(i, b, idle, cx))
                .collect();
            div().flex().flex_col().children(rows)
        };
        div()
            .flex()
            .flex_col()
            .child(card(top))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .mt(px(14.))
                    .border_b_1()
                    .border_color(rgb(palette().line))
                    .child(sub_head(tr("Saved backups")))
                    .children((!list.is_empty()).then(|| label_text(count))),
            )
            .child(saved)
            .children(self.backup_dialog(cx))
    }

    fn backup_now_button(
        &self,
        id: &'static str,
        idle: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let working = self.servers.busy.as_deref() == Some(BACKING_UP);
        let look = Look::new(Style::Primary, Size::Medium)
            .disabled(!idle && !working)
            .working(working);
        let b = button(id, tr("Back up now"), look);
        if !idle {
            return b;
        }
        b.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.server_command(BACKING_UP, vec!["backup".into()]);
            cx.notify();
        }))
    }

    /// The switch for automatic backups and, while it is on, how often and how many to keep.
    fn backup_schedule(&self, cx: &mut Context<Self>) -> Div {
        let every = self.servers.shown("backups", "every");
        let auto = !every.is_empty() && every != "0";
        let keep = self.servers.shown("backups", "keep");
        let every_label = EVERY
            .iter()
            .find(|(value, _)| *value == every)
            .map_or_else(|| every.clone(), |(_, name)| tr(name).to_string());
        let automatic = row(
            tr("Back up automatically"),
            if auto {
                trf(
                    "On: every {every} while the server runs, keeping the last {keep}. Backups you make yourself are never deleted.",
                    &[("every", &every_label), ("keep", &keep)],
                )
            } else {
                tr("Off").to_string()
            },
            div().child(switch("host-auto-backup", auto).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.set_setting("backups.every", if auto { "0".into() } else { "6h".into() });
                    cx.notify();
                },
            ))),
        );
        if !auto {
            return automatic;
        }
        let how = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(28.))
            .gap_y(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(label(tr_key("Every")))
                    .child(self.host_choice("backups.every", &EVERY, cx)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(label(tr_key("Keep the last")))
                    .child(
                        self.host_stepper("backups.keep", 1..=50, cx)
                            .flex()
                            .items_center(),
                    ),
            );
        // The choices sit under the switch's row, with no hairline between them.
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(automatic)
            .child(how)
    }

    /// One saved backup: its icon, date over size, kind, Restore… and the delete cross.
    fn backup_row(&self, i: usize, b: &Backup, idle: bool, cx: &mut Context<Self>) -> Div {
        let p = palette();
        let (when, kind) = backup_label(b);
        let (restore, delete) = self.backup_buttons(i, b, idle, cx);
        let kind_tag = (!kind.is_empty()).then(|| {
            tag(
                kind,
                if made_by_hand(&b.name) {
                    Kind::Sunrise
                } else {
                    Kind::Neutral
                },
            )
        });
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .min_h(px(58.))
            .py(px(8.))
            .border_b_1()
            .border_color(rgb(p.divider))
            .child(icon("package-01", 18., rgb(p.muted).into()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child(crate::selectable::selectable(when)),
                    )
                    .children((b.bytes > 0).then(|| label_text(bytes(b.bytes)))),
            )
            .children(kind_tag)
            .child(restore)
            .child(delete)
    }

    /// A backup's Restore… and delete cross. While its restore or delete runs, that button turns
    /// in its place.
    fn backup_buttons(
        &self,
        i: usize,
        b: &Backup,
        idle: bool,
        cx: &mut Context<Self>,
    ) -> (Stateful<Div>, Stateful<Div>) {
        let (restore_name, delete_name) = (b.name.clone(), b.name.clone());
        let restoring = self.servers.job_on(RESTORING, &b.name);
        let restore = if restoring {
            let look = Look::new(Style::Secondary, Size::Medium).working(true);
            button(
                ElementId::named_usize("host-restore", i),
                tr("Restore…"),
                look,
            )
        } else {
            self.host_button(
                ElementId::named_usize("host-restore", i),
                tr("Restore…"),
                idle,
                cx,
                move |this, _| {
                    this.servers.backup_ask = Some(BackupAsk::Restore(restore_name.clone()))
                },
            )
        };
        let deleting = self.servers.job_on(DELETING, &b.name);
        let delete = if deleting {
            let look = Look::new(Style::Ghost, Size::Medium)
                .icon("cancel-01")
                .working(true);
            icon_only(ElementId::named_usize("host-backup-delete", i), look)
                .tooltip(crate::widgets::tooltip::tip(tr("Deleting…")))
        } else {
            icon_button_unless(
                ElementId::named_usize("host-backup-delete", i),
                "cancel-01",
                tr("Delete"),
                Style::Ghost,
                (!idle).then_some(crate::i18n::tr_key(
                    "Wait for the server's current job to finish.",
                )),
            )
            .when(idle, |d| {
                d.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.servers.backup_ask = Some(BackupAsk::Delete(delete_name.clone()));
                    cx.notify();
                }))
            })
        };
        (restore, delete)
    }

    /// The open question about a backup, over the whole window, or None.
    fn backup_dialog(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let ask = self.servers.backup_ask.as_ref()?;
        let (BackupAsk::Restore(name) | BackupAsk::Delete(name)) = ask;
        let b = self.servers.backups.iter().find(|b| &b.name == name)?;
        let (when, _) = backup_label(b);
        let sheet = match ask {
            BackupAsk::Restore(_) => self.backup_restore_sheet(name.clone(), when, cx),
            BackupAsk::Delete(_) => self.backup_delete_sheet(name.clone(), when, cx),
        };
        Some(
            gpui::deferred(
                gpui::anchored()
                    .position(gpui::point(px(0.), px(0.)))
                    .child(
                        div()
                            .relative()
                            .w(px(self.window_width))
                            .h(px(self.window_height))
                            .child(sheet),
                    ),
            )
            .with_priority(20)
            .into_any_element(),
        )
    }

    fn backup_restore_sheet(
        &self,
        name: String,
        when: String,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let restored = trf(
            "The world is back as it was on {when}. The one it replaced is in the backups folder.",
            &[("when", &when)],
        );
        let confirm = danger("host-restore-confirm", tr("Replace the world")).on_click(
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.servers.backup_ask = None;
                if let Some(dir) = this.servers.open.clone() {
                    let (job, restored) = (name.clone(), restored.clone());
                    let started = this.servers.start_job(RESTORING, move |log| {
                        servers::run_streamed(&dir, &["restore", &job, "--yes"], log)
                            .map(|_| restored)
                    });
                    if started {
                        this.servers.job_subject = Some(name.clone());
                    }
                }
                cx.notify();
            }),
        );
        let body = dialog_body(
            trf("Restore the backup from {when}?", &[("when", &when)]),
            tr("Restoring replaces the world with this backup. The world as it is now isn't deleted: it's moved into the backups folder. A running server stops and starts again."),
            "host-restore-cancel",
            confirm,
            cx,
        );
        modal_frame("host-restore-sheet", 480., body, cx, close_backup_ask)
    }

    fn backup_delete_sheet(
        &self,
        name: String,
        when: String,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let confirm = danger("host-backup-delete-confirm", tr("Delete")).on_click(cx.listener(
            move |this, _: &ClickEvent, _, cx| {
                this.servers.backup_ask = None;
                if let Some(dir) = this.servers.open.clone() {
                    let job = name.clone();
                    let started = this.servers.start_job(DELETING, move |_| {
                        servers::delete_backup(&dir, &job).map(|()| String::new())
                    });
                    if started {
                        this.servers.job_subject = Some(name.clone());
                    }
                }
                cx.notify();
            },
        ));
        let body = dialog_body(
            trf("Delete the backup from {when}?", &[("when", &when)]),
            tr("This cannot be undone."),
            "host-backup-delete-cancel",
            confirm,
            cx,
        );
        modal_frame("host-backup-delete-sheet", 440., body, cx, close_backup_ask)
    }
}

/// A small muted line: a backup's size, the list's count.
fn label_text(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(crate::tokens::SMALL))
        .text_color(rgb(palette().muted))
        .child(crate::selectable::selectable(text.into()))
}

/// A backup question's title, what it does, then Cancel and `confirm` at the right.
fn dialog_body(
    heading: String,
    about: impl Into<SharedString>,
    cancel_id: &'static str,
    confirm: Stateful<Div>,
    cx: &mut Context<Launcher>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(title(heading))
        .child(
            div()
                .text_color(rgb(palette().muted))
                .child(crate::selectable::selectable(about.into())),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .justify_end()
                .gap(px(8.))
                .mt(px(8.))
                .child(secondary(cancel_id, tr("Cancel")).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        close_backup_ask(this);
                        cx.notify();
                    },
                )))
                .child(confirm),
        )
}
