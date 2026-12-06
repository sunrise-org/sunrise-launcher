//! Where a new server's world comes from. The dialog opens on this choice, three cards (a new
//! world, a copy of one of the player's worlds, or a world file); the form after it starts with
//! what was chosen and what it needs: a seed, which world, or which file.
use super::*;
use crate::sheets::title;
use crate::widgets::start_card::start_card;
use gpui::{AnyElement, ElementId};

/// How tall the list of the player's worlds grows before it scrolls.
const WORLDS_MAX_H: f32 = 232.;

impl Launcher {
    /// The first step: the question and the three ways to start. One of my worlds is left out
    /// when there are none to copy.
    pub(super) fn create_start(&mut self, cx: &mut Context<Self>) -> Div {
        let has_worlds = self
            .servers
            .create
            .as_ref()
            .is_some_and(|c| !c.worlds.is_empty());
        let card = |start: Start, cx: &mut Context<Self>| {
            let (id, icon, title, line) = match start {
                Start::New => (
                    "host-start-new",
                    "burst",
                    tr("New world"),
                    tr("A fresh world from a seed"),
                ),
                Start::Copy => (
                    "host-start-copy",
                    "folder-plain",
                    tr("One of my worlds"),
                    tr("A copy; yours stays as it is"),
                ),
                Start::Import => (
                    "host-start-file",
                    "tray-upload",
                    tr("A world file"),
                    tr("A .zip, a world or a server folder"),
                ),
            };
            start_card(id, icon, title, line).on_click(cx.listener(
                move |this, _: &ClickEvent, _, cx| {
                    this.create_pick_start(start, cx);
                    cx.notify();
                },
            ))
        };
        let mut cards = div().flex().gap(px(12.)).child(card(Start::New, cx));
        if has_worlds {
            cards = cards.child(card(Start::Copy, cx));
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
            .child(cards.child(card(Start::Import, cx)))
    }

    /// Goes on with `start`: a new world or the last played of the player's worlds at once, a
    /// file once one is picked.
    fn create_pick_start(&mut self, start: Start, cx: &mut Context<Self>) {
        let Some(c) = self.servers.create.as_mut() else {
            return;
        };
        match start {
            Start::New => c.world = WorldChoice::New,
            Start::Copy => match c.worlds.first() {
                Some(w) => c.world = WorldChoice::Copy(w.path.clone()),
                None => return,
            },
            Start::Import => return self.pick_create_world(cx),
        }
        c.details = true;
    }

    /// The form's first line: what the world starts from, and Change, back to the cards.
    pub(super) fn create_started(&self, cx: &mut Context<Self>) -> Div {
        let p = palette();
        let Some(c) = self.servers.create.as_ref() else {
            return div();
        };
        let (icon, what) = match &c.world {
            WorldChoice::New => ("burst", tr("New world")),
            WorldChoice::Copy(_) => ("folder-plain", tr("One of my worlds")),
            WorldChoice::Import(_) => ("tray-upload", tr("A world file")),
        };
        field_box(false, false)
            .h(px(44.))
            .gap(px(10.))
            .bg(rgb(p.raised))
            .child(crate::widgets::icons::line(
                icon,
                18.,
                rgb(p.accent_ink).into(),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(trf("Starting from {start}", &[("start", what)])),
            )
            .child(
                link("host-create-change-start", tr("Change")).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        if let Some(c) = this.servers.create.as_mut() {
                            c.details = false;
                            c.menu = None;
                        }
                        cx.notify();
                    },
                )),
            )
    }

    /// What the chosen start needs: the seed of a new world, which of the player's worlds, or
    /// the file picked.
    pub(super) fn create_world_detail(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(c) = self.servers.create.as_ref() else {
            return div().into_any_element();
        };
        match c.world.clone() {
            WorldChoice::New => part(
                tr_key("Seed"),
                self.create_field(Field::Seed, tr("Leave empty for a random one"), WIDTH, cx),
            )
            .into_any_element(),
            WorldChoice::Copy(chosen) => {
                let mut rows = div()
                    .id("host-create-worlds")
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .max_h(px(WORLDS_MAX_H))
                    .overflow_y_scroll();
                for (n, w) in c.worlds.iter().enumerate() {
                    rows = rows.child(world_row(n, w, w.path == chosen, cx));
                }
                part(tr_key("World"), rows).into_any_element()
            }
            WorldChoice::Import(path) => {
                part(tr_key("World file"), picked_file(&path, cx)).into_any_element()
            }
        }
    }
}

/// One of the player's worlds as a row to pick: its tile, its name over where it is and when
/// it was played, and a radio mark.
fn world_row(n: usize, w: &CreateWorld, on: bool, cx: &mut Context<Launcher>) -> Stateful<Div> {
    let p = palette();
    let about = if w.profile.is_empty() {
        w.hint.clone()
    } else {
        format!("{} · {}", w.profile, w.hint)
    };
    let path = w.path.clone();
    choice_box(ElementId::named_usize("host-create-world", n), on)
        .h(px(52.))
        .child(crate::mod_icons::tile(
            None::<std::sync::Arc<gpui::Image>>,
            &w.path.to_string_lossy(),
            &w.name,
            32.,
        ))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .truncate()
                        .text_size(px(tokens::BODY))
                        .font_weight(FontWeight::MEDIUM)
                        .child(w.name.clone()),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(tokens::SMALL))
                        .text_color(rgb(p.muted))
                        .child(about),
                ),
        )
        .child(radio_mark(on))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            if let Some(c) = this.servers.create.as_mut() {
                c.world = WorldChoice::Copy(path.clone());
            }
            cx.notify();
        }))
}

/// The world file picked: its name, and Change to pick another.
fn picked_file(path: &Path, cx: &mut Context<Launcher>) -> Div {
    let p = palette();
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    field_box(false, false)
        .h(px(52.))
        .gap(px(10.))
        .child(crate::widgets::icons::line(
            "folder-plain",
            18.,
            rgb(p.accent_ink).into(),
        ))
        .child(div().flex_1().min_w_0().truncate().child(name))
        .child(
            link("host-create-change-file", tr("Change…")).on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    this.pick_create_world(cx);
                    cx.notify();
                },
            )),
        )
}
