//! The status strip, in the dock over the page's foot on every tab (`frame::dock`): the work
//! under way (`jobs`), each job in the same row (`list`), and, off Home, what went wrong with
//! Play or waits on it, with its one action; Home's Play bar says that part itself. It floats
//! over the page rather than sitting above it, so starting or stopping work never moves the page.
//! It is not drawn at all while there is nothing to tell (`launch_state::View::strip`).
use super::*;
use crate::launch_state::{Act, Main, StripAct};
use crate::mods_page::install::stage_fraction;
use crate::paint::palette;
use crate::widgets::button::secondary;
use gpui::rgb;

mod jobs;
mod list;
pub(crate) use jobs::Jobs;
#[cfg(test)]
mod tests;

impl Launcher {
    /// A registry warning can coexist with progress, Stop, or a separate launch error.
    pub(super) fn registry_notice_strip(&self, cx: &mut Context<Self>) -> Option<Div> {
        let line = self.play_registry_notices.first()?.clone();
        Some(
            strip()
                .child(
                    div()
                        .flex_none()
                        .size(px(8.))
                        .rounded_full()
                        .bg(rgb(palette().warning)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(crate::selectable::selectable(line)),
                )
                .when(self.play_registry_notices.len() > 1, |d| {
                    d.child(secondary("play-registry-details", tr("Details…")).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.open_notice(this.play_registry_notices.join("\n"), None);
                            cx.notify();
                        }),
                    ))
                })
                .child(
                    secondary("play-registry-dismiss", tr("Dismiss")).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.play_registry_notices.clear();
                            cx.notify();
                        },
                    )),
                ),
        )
    }

    /// The strip, for the dock over the page's foot, as wide as it is given: the work under way
    /// on every page, Home included, then (off Home) what failed or waits on Play.
    pub(crate) fn status_strip(&mut self, cx: &mut Context<Self>) -> Option<Div> {
        let jobs = self.jobs();
        let said = self.said_strip(!jobs.is_empty(), cx);
        let work = (!jobs.is_empty()).then(|| self.jobs_strip(&jobs, cx));
        if work.is_none() && said.is_none() {
            return None;
        }
        Some(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(6.))
                .children(work)
                .children(said),
        )
    }

    /// Play's own line off Home: what failed, a held update or the game running, with its one
    /// action. Work under way is the job list's (`covered`); this says it only for work no job
    /// describes.
    fn said_strip(&mut self, covered: bool, cx: &mut Context<Self>) -> Option<Div> {
        if self.ui.page == crate::frame::Page::Home {
            return None;
        }
        self.refresh_home_inventory(cx);
        let view = self.launch_facts().view();
        // A hidden "The game is running" stays hidden for that run only.
        if view.main != Main::Stop {
            self.ui.dismissed.forget(GAME_RUNNING);
        }
        if covered && view.main.under_way() {
            return None;
        }
        let Some((says, act)) = view.strip() else {
            // Nothing runs or failed. A build that just ended in the background is said here
            // for a moment, with nothing to press.
            return self.build_said().map(|said| {
                strip()
                    .child(
                        div()
                            .flex_none()
                            .size(px(8.))
                            .rounded_full()
                            .bg(rgb(palette().success)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(crate::selectable::selectable(said)),
                    )
            });
        };
        let held = !view.failed && act == StripAct::Act(Act::Resolve);
        if held && self.ui.dismissed.hides("home-state", &says) {
            return Some(div().flex().justify_end().child(strip_action(act, cx)));
        }
        if act == StripAct::StopGame && self.ui.dismissed.hides(GAME_RUNNING, &says) {
            return None;
        }
        let dismiss = if held {
            Some(held_update_dismiss(says.clone(), cx))
        } else if view.failed && !view.main.under_way() {
            Some(play_failure_dismiss(cx))
        } else if act == StripAct::StopGame {
            Some(game_running_hide(says.clone(), cx))
        } else {
            None
        };
        let stopping_install = (act == StripAct::StopInstall && self.registry_install_stopping())
            || (matches!(act, StripAct::Stop(_)) && view.stopping);
        let line = if stopping_install {
            div()
                .truncate()
                .child(crate::selectable::selectable(tr("Stopping…")))
                .into_any_element()
        } else {
            match self.build_line(cx).filter(|_| view.main == Main::Building) {
                Some(build) => build.into_any_element(),
                None => div()
                    .truncate()
                    .child(crate::selectable::selectable(says))
                    .into_any_element(),
            }
        };
        let mark = if view.failed {
            palette().warning
        } else {
            palette().accent
        };
        // A download says how far it is in the label; its bar shows it too.
        let fraction = match view.main {
            Main::Installing(phase) => stage_fraction(phase.into()),
            Main::RegistryInstall(stage, _) => stage_fraction(stage),
            _ => None,
        };
        let bar = fraction.map(|progress| {
            div()
                .flex_none()
                .w(px(120.))
                .child(crate::widgets::feedback::progress_bar(Some(progress)))
        });
        Some(
            strip()
                .child(div().flex_none().size(px(8.)).rounded_full().bg(rgb(mark)))
                .child(div().flex_1().min_w_0().child(line))
                .children(bar)
                .children((!stopping_install).then(|| strip_action(act, cx)))
                .children(dismiss),
        )
    }
}

fn strip_action(act: StripAct, cx: &mut Context<Launcher>) -> Stateful<Div> {
    let id = match act {
        StripAct::Act(Act::StopBuild) => "alt-strip-stop-build",
        StripAct::StopGame => "alt-strip-stop",
        StripAct::StopInstall => "alt-strip-stop-install",
        StripAct::Stop(_) => "alt-strip-stop-work",
        StripAct::Act(_) => "alt-strip-fix",
        StripAct::Home => "alt-strip-home",
    };
    secondary(id, act.label()).on_click(cx.listener(move |this, _, _, cx| {
        this.strip_act(&act);
        cx.notify();
    }))
}

fn held_update_dismiss(said: SharedString, cx: &mut Context<Launcher>) -> Stateful<Div> {
    secondary("held-update-dismiss", tr("Dismiss")).on_click(cx.listener(move |this, _, _, cx| {
        this.ui.dismissed.hide("home-state", said.clone());
        cx.notify();
    }))
}

/// The key a hidden "The game is running" is kept under until the game stops.
const GAME_RUNNING: &str = "game-running";

/// A quiet × that hides the running game's line until the game stops; Stop is on Home too.
fn game_running_hide(said: SharedString, cx: &mut Context<Launcher>) -> Stateful<Div> {
    use crate::widgets::button::{icon_only, Look, Size, Style};
    icon_only(
        "alt-strip-hide",
        Look::new(Style::Ghost, Size::Small).icon("cancel-01"),
    )
    .tooltip(crate::widgets::tooltip::tip(tr("Hide")))
    .on_click(cx.listener(move |this, _, _, cx| {
        this.ui.dismissed.hide(GAME_RUNNING, said.clone());
        cx.notify();
    }))
}

fn play_failure_dismiss(cx: &mut Context<Launcher>) -> Stateful<Div> {
    secondary("alt-strip-dismiss", tr("Dismiss")).on_click(cx.listener(|this, _, _, cx| {
        this.dismiss_play_failure();
        cx.notify();
    }))
}

/// The strip's own plate: one row, as wide as it is given.
fn strip() -> Div {
    plate().flex().items_center().gap(px(12.))
}

/// The plate every strip is drawn on, lifted off the page it floats over.
fn plate() -> Div {
    crate::frame::lift(div())
        .flex_none()
        .min_h(px(tokens::ACTION))
        .px(px(14.))
        .py(px(6.))
        .rounded(crate::tokens::r(crate::tokens::R_CARD))
        .bg(palette().card())
        .border_1()
        .border_color(palette().rule())
        .text_size(px(tokens::LABEL))
        .text_color(rgb(palette().text))
}
