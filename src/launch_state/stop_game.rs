//! "Stop the game?": the question before a running game is killed, from Play's Stop and the
//! status strip's.

use super::*;
use crate::widgets::button::{danger, secondary};
use gpui::rgb;

impl Launcher {
    /// Asks before killing the selected profile's game; with none running there is nothing to
    /// ask.
    pub(crate) fn ask_to_stop_game(&mut self) {
        if self.selected_running() {
            self.open_sheet(Sheet::StopGame);
        }
    }

    fn confirm_stop_game(&mut self) {
        self.close_sheet();
        if let Some(game) = self.selected_game() {
            game.running.kill();
        }
    }

    /// The dialog, or nothing once the game has ended by itself.
    pub(crate) fn stop_game_sheet(&mut self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        self.selected_game()?;
        let body = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(crate::sheets::title(tr("Stop the game?").into()))
            .child(
                div()
                    .text_color(rgb(crate::paint::palette().muted))
                    .child(tr("Anything not saved in the game is lost.")),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        secondary("stop-game-cancel", tr("Cancel")).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.close_sheet();
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        danger("stop-game-confirm", tr("Stop game")).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.confirm_stop_game();
                                cx.notify();
                            },
                        )),
                    ),
            );
        Some(crate::sheets::frame("stop-game", 420., body, cx))
    }
}
