//! A hosted server's Console section: its log as it runs, a command line, and beside them the
//! numbers worth watching while it runs (its address, uptime, players, tick rate and memory).
use super::*;
use crate::widgets::button::{button, link, Look, Size, Style};

/// What a line of the server's log is, for its colour and the filter.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum LineKind {
    Info,
    Warning,
    Error,
    /// A command typed here, echoed as "> say Hello".
    Command,
}

/// The levels a log line's header can name, worst first, with what each one means here.
const LEVELS: [(&str, LineKind); 5] = [
    ("FATAL", LineKind::Error),
    ("SEVERE", LineKind::Error),
    ("ERROR", LineKind::Error),
    ("WARNING", LineKind::Warning),
    ("WARN", LineKind::Warning),
];

/// What `line` is, read from its header: "[14:28:47] [Worker-Main-3/ERROR]: …" (vanilla),
/// "[14:28:47 WARN]: …" (Paper and other log4j layouts) or "[WARN] …". Only the header counts,
/// so a player saying "ERROR" in chat stays an ordinary line.
pub(super) fn line_kind(line: &str) -> LineKind {
    if line.starts_with("> ") {
        return LineKind::Command;
    }
    // The header ends where the message starts: at the first "]: ", or after the leading
    // bracketed groups when there is no colon.
    let header = match line.find("]: ") {
        Some(end) => &line[..=end],
        None => leading_groups(line),
    };
    LEVELS
        .iter()
        .find(|(level, _)| {
            [
                format!("/{level}]"),
                format!(" {level}]"),
                format!("[{level}]"),
            ]
            .iter()
            .any(|mark| header.contains(mark.as_str()))
        })
        .map_or(LineKind::Info, |&(_, kind)| kind)
}

/// The bracketed groups `line` starts with ("[12:00:01] [main/WARN]"), or nothing.
fn leading_groups(line: &str) -> &str {
    let mut rest = line;
    while let Some(after) = rest.strip_prefix('[') {
        let Some(close) = after.find(']') else { break };
        rest = after[close + 1..].trim_start_matches(' ');
    }
    &line[..line.len() - rest.len()]
}

/// Where `line`'s leading time ("[14:28:40] ") ends, when it has one: the time stays quiet when
/// the rest of the line is coloured.
fn time_end(line: &str) -> Option<usize> {
    let close = line.strip_prefix('[')?.find(']')? + 1;
    let time = &line[1..close];
    let clock = |c: char| c.is_ascii_digit() || c == ':' || c == '.';
    if time.is_empty() || time.len() > 12 || !time.chars().all(clock) {
        return None;
    }
    let after = close + 1;
    Some(after + usize::from(line[after..].starts_with(' ')))
}

/// Which of the log's lines the console shows.
#[derive(Clone, Copy, PartialEq, Default)]
pub(crate) enum ConsoleFilter {
    #[default]
    All,
    Warnings,
    Errors,
}

impl ConsoleFilter {
    /// Whether `line` shows under this filter: warnings show errors too, and the commands typed
    /// here always show.
    fn shows(self, line: &str) -> bool {
        matches!(
            (self, line_kind(line)),
            (Self::All, _)
                | (_, LineKind::Command | LineKind::Error)
                | (Self::Warnings, LineKind::Warning)
        )
    }
}

/// The Console section's own state, kept while the server stays open.
pub(crate) struct ConsoleView {
    pub(crate) filter: ConsoleFilter,
    /// Follow the newest line as it comes in.
    pub(crate) auto_scroll: bool,
    /// The log's line count (`Servers::log_next`) when the console last followed it.
    seen: u64,
}

impl Default for ConsoleView {
    fn default() -> Self {
        Self {
            filter: ConsoleFilter::All,
            auto_scroll: true,
            seen: 0,
        }
    }
}

/// One line of the log, coloured by what it is.
fn console_line(n: usize, line: &str) -> Div {
    let p = palette();
    let kind = line_kind(line);
    let colour = match kind {
        LineKind::Info => p.text,
        LineKind::Warning => p.warning,
        LineKind::Error => p.danger,
        LineKind::Command => p.accent_ink,
    };
    let mut text = gpui::StyledText::new(line.to_string());
    if matches!(kind, LineKind::Warning | LineKind::Error) {
        if let Some(end) = time_end(line) {
            let quiet = gpui::HighlightStyle {
                color: Some(rgb(p.muted).into()),
                ..Default::default()
            };
            text = text.with_highlights([(0..end, quiet)]);
        }
    }
    div()
        .text_color(rgb(colour))
        .child(crate::selectable::Selectable::styled(
            ("host-console-line", n),
            text,
        ))
}

/// A pane of the console: the log's frame and each number beside it.
fn pane() -> Div {
    div()
        .rounded(crate::tokens::r(crate::tokens::R_CONTROL))
        .border_1()
        .border_color(rgb(palette().divider))
        .bg(rgb(palette().field))
}

/// A number beside the log: its name over its value. `extra` sits at the name's right.
fn stat(name: &'static str, value: impl IntoElement, extra: Option<Stateful<Div>>) -> Div {
    pane()
        .flex()
        .flex_col()
        .gap(px(6.))
        .px(px(16.))
        .py(px(14.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(px(20.))
                .text_size(px(tokens::SMALL))
                .text_color(rgb(palette().muted))
                .child(crate::selectable::selectable(tr(name)))
                .children(extra),
        )
        .child(
            div()
                .text_size(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(palette().text))
                .child(value),
        )
}

impl Launcher {
    pub(super) fn host_console(&mut self, running: bool, cx: &mut Context<Self>) -> Div {
        let view = &mut self.servers.console;
        if view.auto_scroll && view.seen != self.servers.log_next {
            view.seen = self.servers.log_next;
            self.servers.console_scroll.handle.scroll_to_bottom();
        }
        let well = pane()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(self.host_console_bar(cx))
            .child(self.host_console_log(running))
            .child(self.host_console_command(running, cx));
        let compact = self.host_compact();
        let stats = self.host_console_stats(compact);
        div()
            .flex()
            .when(compact, |d| d.flex_col())
            .gap(px(16.))
            .child(well)
            .child(stats)
    }

    /// The log itself, filtered, with a copy button for all of it.
    fn host_console_log(&self, running: bool) -> Div {
        let filter = self.servers.console.filter;
        let lines: Vec<Div> = self
            .servers
            .log
            .iter()
            .filter(|l| filter.shows(l))
            .enumerate()
            .map(|(n, l)| console_line(n, l))
            .collect();
        let whole = self
            .servers
            .log
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join("\n");
        // As tall as the window allows, under the server's header and over the command line.
        let height = (self.window_height - 330.).clamp(220., 900.);
        let log = div()
            .id("host-console")
            .track_scroll(&self.servers.console_scroll.handle)
            .h(px(height))
            .pl(px(14.))
            // Room for the copy button.
            .pr(px(44.))
            .py(px(12.))
            .overflow_y_scroll()
            .font_family(theme::MONO)
            .text_size(px(tokens::SMALL))
            .line_height(px(22.))
            .text_color(rgb(palette().muted))
            .when(lines.is_empty(), |d| {
                d.child(crate::selectable::selectable(tr(if running {
                    "Waiting for the server's log…"
                } else {
                    "The server's log shows here while it runs."
                })))
            })
            .children(lines);
        div()
            .relative()
            .border_t_1()
            .border_b_1()
            .border_color(rgb(palette().divider))
            .child(log)
            .when(!whole.is_empty(), |d| {
                d.child(crate::code_box::copy_button("host-console".into(), whole))
            })
    }

    /// Under the log: the command line and Send, or why there is none.
    fn host_console_command(&mut self, running: bool, cx: &mut Context<Self>) -> Div {
        let input = if running {
            self.field(
                Field::Command,
                crate::i18n::tr_key("Type a command: say Hello, time set day…"),
                400.,
                cx,
            )
            .flex_1()
            .text_color(rgb(palette().text))
            .into_any_element()
        } else {
            div()
                .flex_1()
                .text_color(rgb(palette().muted))
                .child(crate::selectable::selectable(tr(
                    "Start the server to type commands",
                )))
                .into_any_element()
        };
        let box_ = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .h(px(tokens::FIELD))
            .px(px(12.))
            .rounded(crate::tokens::r(crate::tokens::R_CONTROL))
            .border_1()
            .border_color(rgb(palette().divider))
            .bg(rgb(palette().raised))
            .font_family(theme::MONO)
            .text_size(px(tokens::SMALL))
            .child(input);
        let look = Look::new(Style::Secondary, Size::Medium)
            .icon("arrow-right-01")
            .disabled(!running);
        let send = button("host-console-send", tr("Send"), look).when(running, |b| {
            b.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.field_enter(Field::Command);
                cx.notify();
            }))
        });
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .p(px(10.))
            .child(box_)
            .child(send)
    }

    /// Over the log: which lines it shows, whether it follows the newest, and the log files.
    fn host_console_bar(&mut self, cx: &mut Context<Self>) -> Div {
        let filters = [
            (ConsoleFilter::All, tr("All").into()),
            (ConsoleFilter::Warnings, tr("Warnings").into()),
            (ConsoleFilter::Errors, tr("Errors").into()),
        ];
        let this = cx.entity();
        let pick = choices(
            "host-console-filter",
            &filters,
            self.servers.console.filter,
            move |filter, _, cx| {
                this.update(cx, |this, cx| {
                    this.servers.console.filter = filter;
                    cx.notify();
                })
            },
        );
        let follow = self.servers.console.auto_scroll;
        let toggle = switch("host-console-follow", follow).on_click(cx.listener(
            move |this, _: &ClickEvent, _, cx| {
                let view = &mut this.servers.console;
                view.auto_scroll = !follow;
                // Turning it on goes to the newest line now.
                view.seen = 0;
                cx.notify();
            },
        ));
        let logs = link("host-console-logs", tr("Open the logs")).on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| {
                this.host_fix(Fix::ShowLog, cx);
                cx.notify();
            },
        ));
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .p(px(10.))
            .child(pick)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .text_size(px(tokens::SMALL))
                    .text_color(rgb(palette().muted))
                    .child(crate::selectable::selectable(tr("Auto-scroll")))
                    .child(toggle)
                    .child(logs),
            )
    }

    /// Beside the log: the address to share (click to copy), uptime, players, TPS and memory,
    /// as the Overview reads them; a dash while the server is stopped.
    /// In a narrow window they wrap in a row under the log.
    fn host_console_stats(&mut self, compact: bool) -> Div {
        let status = self.servers.status();
        let on = status.running();
        let dash = || "–".to_string();
        let (listener, _) = self.servers.share_address(&status);
        let address = self.share_text(listener);
        let copy = address
            .clone()
            .map(|a| crate::widgets::motion_bits::copy_icon("host-console-address", a));
        // An address in the console's face; the dash, while there is none, as the stats below
        // show theirs, so the five cards line up.
        let shown = match address {
            Some(address) => div()
                .font_family(theme::MONO)
                .text_size(px(tokens::SMALL))
                .font_weight(FontWeight::NORMAL)
                .child(crate::selectable::selectable(address)),
            None => div().child(crate::selectable::selectable(dash())),
        };
        let up = status.uptime.filter(|_| on).map_or_else(dash, uptime);
        let players = if on {
            let max = status.max_players.unwrap_or(0);
            format!("{}/{max}", status.players.len())
        } else {
            dash()
        };
        let tps = status
            .tps
            .filter(|_| on)
            .map_or_else(dash, |v| format!("{v:.1}"));
        let memory = status.ram_bytes.filter(|_| on).map_or_else(dash, |b| {
            trf(
                "{value} GB",
                &[("value", &format!("{:.1}", b as f64 / 1e9))],
            )
        });
        let address = stat(crate::i18n::tr_key("Address"), shown, copy);
        let numbers = [
            (crate::i18n::tr_key("Uptime"), up),
            (crate::i18n::tr_key("Players"), players),
            (crate::i18n::tr_key("TPS"), tps),
            (crate::i18n::tr_key("Memory"), memory),
        ]
        .map(|(name, value)| stat(name, crate::selectable::selectable(value), None));
        let all = std::iter::once(address)
            .chain(numbers)
            .map(|s| s.when(compact, |s| s.flex_1().min_w(px(150.))));
        div()
            .flex()
            .gap(px(10.))
            .map(|d| match compact {
                true => d.flex_wrap(),
                false => d.flex_col().flex_none().w(px(220.)),
            })
            .children(all)
    }
}

#[cfg(test)]
mod tests;
