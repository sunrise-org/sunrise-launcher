//! Where a new server's world comes from. The dialog opens on this choice, three cards: a new
//! world, a copy of one of the player's worlds, or a world file. Each opens its own screen.
use super::*;
use crate::widgets::start_card::start_card;

impl Launcher {
    /// The first step: the question and the three ways to start. One of my worlds is left out
    /// when there are none to copy.
    pub(super) fn create_start(&mut self, cx: &mut Context<Self>) -> Div {
        let has_worlds = self.servers.create.as_ref().is_some_and(|c| c.pick.any());
        let card = |step: Step, cx: &mut Context<Self>| {
            let (id, icon, title, line) = match step {
                Step::Mine => (
                    "host-start-copy",
                    "folder-plain",
                    tr("One of my worlds"),
                    tr("A copy; yours stays as it is"),
                ),
                Step::File => (
                    "host-start-file",
                    "tray-upload",
                    tr("A world file"),
                    tr("A .zip, a world or a server folder"),
                ),
                Step::New | Step::Start => (
                    "host-start-new",
                    "burst",
                    tr("New world"),
                    tr("A fresh world from a seed"),
                ),
            };
            start_card(id, icon, title, line).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.create_open_step(step);
                    cx.notify();
                },
            ))
        };
        let mut cards = div().flex().gap(px(12.)).child(card(Step::New, cx));
        if has_worlds {
            cards = cards.child(card(Step::Mine, cx));
        }
        let head = div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(title(tr("Create a server").to_string()))
            .child(
                div()
                    .text_size(px(tokens::BODY))
                    .text_color(rgb(palette().muted))
                    .child(crate::selectable::selectable(tr(
                        "Where does the world come from?",
                    ))),
            );
        div()
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(head)
            .child(cards.child(card(Step::File, cx)))
    }

    /// Opens `step`'s screen. A new world starts with the default name, in the name field.
    fn create_open_step(&mut self, step: Step) {
        let Some(c) = self.servers.create.as_mut() else {
            return;
        };
        c.step = step;
        let name = match step {
            Step::New if self.servers.list.is_empty() => tr("My server").to_string(),
            Step::New => trf(
                "Server {number}",
                &[("number", &(self.servers.list.len() + 1).to_string())],
            ),
            _ => String::new(),
        };
        self.servers.text(Field::Name).set(name);
        self.servers.focus_soon = Some(match step {
            Step::Mine => Field::WorldSearch,
            _ => Field::Name,
        });
    }
}
