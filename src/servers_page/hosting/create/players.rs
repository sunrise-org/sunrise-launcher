//! The Players part of the Create a server dialog: a name field with Add, what the name typed so
//! far would do, and the players let in so far, each with its role and a menu to make it an
//! operator or take it off the list.
use super::*;
use crate::i18n::trf;
use crate::servers_page::dialog::valid_name;
use crate::widgets::button::{icon_button_opening, primary, Style};
use crate::widgets::dropdown::{self, row, with_keys, Close};
use gpui::{AnyElement, App, ElementId};
use std::rc::Rc;

/// The width of a player's menu.
const MENU_W: f32 = 210.;
/// The Add button beside the name field, and the gap before it.
const ADD_W: f32 = 72.;

impl Launcher {
    /// The players part: its label and count, the field, and the list.
    pub(super) fn create_players(
        &mut self,
        friends: Vec<String>,
        operators: Vec<String>,
        max_players: u32,
        menu: Option<CreateMenu>,
        cx: &mut Context<Self>,
    ) -> Div {
        // How many are on the list, of the most at once (which the stepper sets).
        let count = trf("{count} of", &[("count", &friends.len().to_string())]);
        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .text_size(px(tokens::SMALL))
            .text_color(rgb(palette().muted))
            .child(crate::selectable::selectable(tr("Players")))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(crate::selectable::selectable(count))
                    .child(players_field(max_players, cx)),
            );
        let field = self.create_field(Field::Players, tr("Minecraft name"), WIDTH - ADD_W, cx);
        let add = primary("host-create-add-player", tr("Add"))
            .flex_none()
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.add_create_friend();
                cx.notify();
            }));
        let mut list = div().flex().flex_col();
        if friends.is_empty() {
            list = list.child(hint(tr("Only the players you add can join.")));
        }
        for (i, name) in friends.iter().enumerate() {
            let op = operators.contains(name);
            let open = menu == Some(CreateMenu::Player(i));
            list = list.child(self.create_player_row(i, name, op, open, cx));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(head)
            .child(div().flex().gap(px(8.)).child(field).child(add))
            .children(self.typed_player(&friends, cx))
            .child(list)
    }

    /// What the name typed so far would do: a row that adds it, or why it can't be added.
    fn typed_player(&self, friends: &[String], cx: &mut Context<Self>) -> Option<AnyElement> {
        let typed = self.servers.value(Field::Players).trim().to_string();
        if typed.is_empty() {
            return None;
        }
        let p = palette();
        let line = |text: &'static str, colour: u32| {
            div()
                .px(px(8.))
                .text_size(px(tokens::SMALL))
                .text_color(rgb(colour))
                .child(text)
                .into_any_element()
        };
        if friends.iter().any(|f| f.eq_ignore_ascii_case(&typed)) {
            return Some(line(tr("Already on the list."), p.muted));
        }
        if !valid_name(&typed) {
            return Some(line(
                tr("Minecraft names are 3 to 16 letters, digits or _."),
                p.danger,
            ));
        }
        let label = trf("Add {name}", &[("name", &typed)]);
        Some(
            row("host-create-typed-player", label, None, false)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.add_create_friend();
                    cx.notify();
                }))
                .into_any_element(),
        )
    }

    /// One player on the list: a tile with their initial, their name and role, and the menu.
    fn create_player_row(
        &mut self,
        i: usize,
        name: &str,
        op: bool,
        open: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = palette();
        let initial: String = name.chars().next().into_iter().collect();
        let tile = div()
            .flex_none()
            .size(px(28.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(tokens::r(tokens::R_CONTROL))
            .bg(rgb(p.field))
            .text_size(px(tokens::LABEL))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(p.muted))
            .child(initial.to_uppercase());
        let role = if op { tr("Operator") } else { tr("Player") };
        let about = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .truncate()
                    .text_size(px(tokens::BODY))
                    .text_color(rgb(p.text))
                    .child(crate::selectable::selectable(name.to_string())),
            )
            .child(
                div()
                    .text_size(px(tokens::SMALL))
                    .text_color(rgb(if op { p.accent_ink } else { p.muted }))
                    .child(role),
            );
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .min_h(px(44.))
            .pl(px(8.))
            .pr(px(4.))
            .rounded(tokens::r(tokens::R_CONTROL))
            .hover(|s| s.bg(rgb(p.hover)))
            .child(tile)
            .child(about)
            .child(self.player_menu(i, name, op, open, cx))
    }

    /// The "…" button of player `i` and, while it is open, its menu: make them an operator (or
    /// a player again), or take them off the list.
    fn player_menu(
        &mut self,
        i: usize,
        name: &str,
        op: bool,
        open: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let (toggler, closer) = (cx.entity(), cx.entity());
        let toggle: Close = Rc::new(move |_: &mut Window, cx: &mut App| {
            toggler.update(cx, |this, cx| {
                this.close_menus();
                if let Some(c) = this.servers.create.as_mut() {
                    let which = CreateMenu::Player(i);
                    c.menu = (c.menu != Some(which)).then_some(which);
                }
                cx.notify();
            })
        });
        let close: Close = Rc::new(move |_: &mut Window, cx: &mut App| {
            closer.update(cx, |this, cx| {
                if let Some(c) = this.servers.create.as_mut() {
                    c.menu = None;
                }
                cx.notify();
            })
        });
        let press = toggle.clone();
        let button = icon_button_opening(
            ElementId::named_usize("host-create-player-more", i),
            "more-horizontal",
            trf("More for {name}", &[("name", name)]),
            Style::Ghost,
            open,
        )
        .on_click(move |_, window, cx| press(window, cx));
        let wrap =
            div()
                .relative()
                .flex_none()
                .child(with_keys(button, open, toggle, close.clone()));
        if !open {
            return wrap;
        }
        let flip = if op {
            tr("Make a player")
        } else {
            tr("Make operator")
        };
        let (flipped, gone) = (name.to_string(), name.to_string());
        let rows = vec![
            row("host-create-player-flip", flip, None, false)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.flip_create_operator(&flipped);
                    cx.notify();
                }))
                .into_any_element(),
            row(
                "host-create-player-remove",
                tr("Remove from the list"),
                None,
                false,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.remove_create_friend(&gone);
                cx.notify();
            }))
            .into_any_element(),
        ];
        wrap.children(menu_layer(rows, close))
    }
}

/// A player's open menu, hanging from the right edge of its button, over a backdrop whose press
/// closes it.
fn menu_layer(rows: Vec<AnyElement>, close: Close) -> [gpui::Deferred; 2] {
    use gpui::AnimationExt as _;
    let p = palette();
    let backdrop = {
        let close = close.clone();
        div()
            .absolute()
            .top(px(-4000.))
            .left(px(-4000.))
            .w(px(8000.))
            .h(px(8000.))
            .occlude()
            .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                close(window, cx)
            })
    };
    let below = tokens::CONTROL + dropdown::GAP;
    let menu = div()
        .id("host-create-player-menu")
        .absolute()
        .right_0()
        .w(px(MENU_W))
        .flex()
        .flex_col()
        .gap(px(1.))
        .p(px(4.))
        .rounded(tokens::r(tokens::R_CONTROL))
        .border_1()
        .border_color(p.input_edge())
        .bg(rgb(p.raised))
        .shadow_lg()
        .occlude()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .children(rows);
    let menu = with_keys(menu, true, close.clone(), close).with_animation(
        "host-create-player-menu-in",
        crate::motion::eased(sunrise_launcher_theme::QUICK),
        move |d, t| d.opacity(t).top(px(below - dropdown::GAP * (1. - t))),
    );
    [
        gpui::deferred(backdrop).with_priority(9),
        gpui::deferred(menu).with_priority(10),
    ]
}
