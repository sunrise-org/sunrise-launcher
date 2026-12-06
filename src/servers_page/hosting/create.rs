//! The dialog a server is created in, framed as the Add server dialog is (`join::dialog`) and
//! laid out as the New profile dialog is: small labels over fields in two columns, and a
//! dropdown wherever there is a choice.
use super::*;
use crate::i18n::tr_key;
use crate::sheets::{modal_frame, title};
use crate::widgets::button::link;
use crate::widgets::check::{checkbox, Tick};
use crate::widgets::dropdown::{Dropdown, Item};
use crate::widgets::feedback::{banner, dismissible, Tone};
use crate::widgets::field::field_box;

mod players;
mod world;

/// Closes the dialog. A server being made carries on in the background (the status bar shows
/// it), and says how it went when it is done.
fn close_create(this: &mut Launcher) {
    this.servers.create = None;
    this.servers.problem = None;
}

/// A small muted label over a control.
fn part(label: &'static str, control: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .text_size(px(tokens::SMALL))
                .text_color(rgb(palette().muted))
                .child(crate::selectable::selectable(tr(label))),
        )
        .child(control)
}

/// A dropdown of the dialog: it opens and closes through `Create::menu`, and `pick` runs with
/// the row chosen.
fn dropdown(
    id: &'static str,
    (which, open): (CreateMenu, bool),
    items: Vec<Item>,
    pick: impl Fn(&mut Launcher, usize, &mut Context<Launcher>) + 'static,
    cx: &mut Context<Launcher>,
) -> Div {
    Dropdown::new(id, items, open)
        .fill()
        .on_toggle({
            let this = cx.entity();
            move |_, cx| {
                this.update(cx, |this, cx| {
                    this.close_menus();
                    let creating = this.servers.creating;
                    if let Some(c) = this.servers.create.as_mut().filter(|_| !creating) {
                        c.menu = (c.menu != Some(which)).then_some(which);
                    }
                    cx.notify();
                })
            }
        })
        .on_close({
            let this = cx.entity();
            move |_, cx| {
                this.update(cx, |this, cx| {
                    if let Some(c) = this
                        .servers
                        .create
                        .as_mut()
                        .filter(|c| c.menu == Some(which))
                    {
                        c.menu = None;
                    }
                    cx.notify();
                })
            }
        })
        .on_pick({
            let this = cx.entity();
            move |n, _, cx| {
                this.update(cx, |this, cx| {
                    pick(this, n, cx);
                    cx.notify();
                })
            }
        })
        .build()
}

/// Two parts side by side, each half the row.
fn pair(left: Div, right: Div) -> Div {
    div()
        .flex()
        .gap(px(12.))
        .child(left.flex_1().min_w_0())
        .child(right.flex_1().min_w_0())
}

/// A dropdown over `options` (value and English label), `current` its value; `set` stores the
/// pick.
fn options_dropdown(
    id: &'static str,
    state: (CreateMenu, bool),
    options: &'static [(&'static str, &'static str)],
    current: &str,
    set: fn(&mut Create, &'static str),
    cx: &mut Context<Launcher>,
) -> Div {
    let items = options
        .iter()
        .map(|&(value, name)| Item::new(tr(name)).current(value == current))
        .collect();
    dropdown(
        id,
        state,
        items,
        move |this, n, _| {
            if let (Some(c), Some(&(value, _))) = (this.servers.create.as_mut(), options.get(n)) {
                set(c, value);
            }
        },
        cx,
    )
}

/// The −/value/+ field of the most players, small enough for the Players heading's line.
fn players_field(max_players: u32, cx: &mut Context<Launcher>) -> Div {
    let step = |id: &'static str, sign: &'static str, delta: i32, cx: &mut Context<Launcher>| {
        div()
            .id(id)
            .tab_index(0)
            .seen()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .w(px(28.))
            .h_full()
            .text_color(rgb(palette().muted))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(palette().hover)).text_color(rgb(palette().text)))
            .child(sign)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if let Some(c) = &mut this.servers.create {
                    c.max_players = (c.max_players as i32 + delta).clamp(1, 100) as u32;
                }
                cx.notify();
            }))
    };
    field_box(false, false)
        .h(px(30.))
        .w(px(92.))
        .px(px(0.))
        .justify_between()
        .child(step("host-create-fewer", "−", -1, cx))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(max_players.to_string()),
        )
        .child(step("host-create-more", "+", 1, cx))
}

/// The EULA line: its checkbox, the words and a link to read it.
fn create_eula_line(eula: bool, eula_missing: bool, cx: &mut Context<Launcher>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(
            checkbox("host-create-eula", if eula { Tick::On } else { Tick::Off }).on_click(
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    if let Some(c) = &mut this.servers.create {
                        c.eula = !c.eula;
                        c.eula_missing = false;
                    }
                    cx.notify();
                }),
            ),
        )
        .child(
            div()
                .when(eula_missing, |d| d.text_color(rgb(palette().danger)))
                .child(crate::selectable::selectable(tr(
                    "I agree to the Minecraft EULA",
                ))),
        )
        .child(
            div()
                .id("host-create-eula-read")
                .tab_index(0)
                .seen()
                .px(px(4.))
                .rounded(crate::tokens::r(crate::tokens::R_SMALL))
                .border_1()
                .border_color(gpui::transparent_black())
                .focus_visible(|s| s.border_color(rgb(palette().focus)))
                .text_color(rgb(palette().accent_ink))
                .cursor_pointer()
                .child(tr("Read it"))
                .on_click(|_, _, cx| cx.open_url(servers::EULA_URL)),
        )
}

/// A box that is one of a choice: outlined, in the accent's ring and tint while chosen.
fn choice_box(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    let p = palette();
    div()
        .id(id)
        .tab_index(0)
        .seen()
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(12.))
        .rounded(tokens::r(tokens::R_CONTROL))
        .border_1()
        .border_color(if on {
            rgb(p.accent)
        } else {
            p.input_edge().into()
        })
        .bg(rgb(if on { p.selected } else { p.field }))
        .when(!on, |d| d.hover(|s| s.border_color(rgb(palette().muted))))
        .focus_visible(|s| s.border_color(rgb(palette().focus)))
        .cursor_pointer()
}

/// The radio mark at a choice's end: a ring, filled while chosen.
fn radio_mark(on: bool) -> Div {
    let p = palette();
    div()
        .flex_none()
        .size(px(16.))
        .rounded_full()
        .border_2()
        .border_color(if on {
            rgb(p.accent)
        } else {
            p.input_edge().into()
        })
        .flex()
        .items_center()
        .justify_center()
        .when(on, |d| {
            d.child(div().size(px(8.)).rounded_full().bg(rgb(p.accent)))
        })
}

/// One of the Who can join choices: its icon, its words and a radio mark; choosing it sets
/// whether only friends may join.
fn who_row(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    on: bool,
    cx: &mut Context<Launcher>,
) -> Stateful<Div> {
    let p = palette();
    let ink = rgb(if on { p.accent_ink } else { p.muted });
    choice_box(id, on)
        .flex_1()
        .min_w_0()
        .h(px(44.))
        .child(crate::widgets::icons::line(icon, 18., ink.into()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(tokens::BODY))
                .font_weight(FontWeight::MEDIUM)
                .child(tr(label)),
        )
        .child(radio_mark(on))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            if let Some(c) = this.servers.create.as_mut() {
                c.friends_only = id == "host-create-friends";
            }
            cx.notify();
        }))
}

impl Launcher {
    /// A text field of the dialog, in the New profile dialog's field style, as wide as its
    /// column.
    fn create_field(
        &mut self,
        f: Field,
        placeholder: &'static str,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let focused = self.servers.has_focus(f);
        let invalid = self.servers.invalid.is_some_and(|(g, _)| g == f);
        self.field_on(f, placeholder, width, field_box(focused, invalid), cx)
            .w_full()
            .min_w_0()
    }

    /// Who can join: friends only or anyone with the address, side by side with a radio mark.
    fn create_who(&self, friends_only: bool, cx: &mut Context<Self>) -> Div {
        part(
            tr_key("Who can join"),
            div()
                .flex()
                .gap(px(8.))
                .child(who_row(
                    "host-create-friends",
                    "user-multiple-02",
                    tr_key("Friends only"),
                    friends_only,
                    cx,
                ))
                .child(who_row(
                    "host-create-anyone",
                    "globe-02",
                    tr_key("Anyone with the address"),
                    !friends_only,
                    cx,
                )),
        )
    }

    /// What the dialog says (the job's last line, a problem, the EULA reminder), then the foot:
    /// the existing-folder link, and Cancel and Create. Create is dimmed, with the reason as its
    /// tooltip, while there is no build to make the server with, and dimmed while the EULA is
    /// unticked.
    fn create_footer(&mut self, eula: bool, eula_missing: bool, cx: &mut Context<Self>) -> Div {
        let creating = self.servers.creating;
        // Only without a selected build can there be nothing to make a server with.
        let blocked = self
            .selected()
            .is_none()
            .then(|| servers::create_blocked(None))
            .flatten();
        let said = if creating {
            let last = self.servers.job_log.back().cloned().unwrap_or_default();
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(hint(format!("{} {last}", tr("Creating…"))))
                    .child(hint(tr(
                        "You can close this window: the server keeps being made in the background.",
                    ))),
            )
        } else if let Some(p) = &self.servers.problem {
            Some(div().child(dismissible(
                Tone::Danger,
                p.message.clone(),
                None,
                "host-create-problem-dismiss",
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.servers.dismiss_problem(None);
                    cx.notify();
                }),
            )))
        } else if eula_missing {
            Some(div().child(banner(
                Tone::Danger,
                tr("Tick the EULA box to create the server."),
                None,
            )))
        } else {
            None
        };
        let prepare = self
            .servers
            .problem
            .as_ref()
            .and_then(|p| p.fix.clone())
            .filter(|fix| !creating && matches!(fix, Fix::Prepare))
            .map(|fix| {
                self.host_button(
                    "host-create-fix",
                    tr("Prepare the game files"),
                    true,
                    cx,
                    move |this, cx| this.host_fix(fix.clone(), cx),
                )
            });
        // No build installed: the chooser is the way on, so it is one press away.
        let choose = blocked.is_some().then(|| {
            self.host_button(
                "host-create-build",
                tr("Choose a build"),
                !creating,
                cx,
                |this, _| {
                    close_create(this);
                    this.navigate(crate::frame::Page::Home);
                    this.open_sheet(crate::sheets::Sheet::Build);
                },
            )
        });
        let why_not: Option<String> = if creating {
            None
        } else {
            blocked.as_ref().map(|p| p.message.to_string())
        };
        let go = self.host_primary(
            "host-create-go",
            tr("Create"),
            !creating && blocked.is_none() && eula,
            cx,
            |this, _| this.create_server(),
        );
        let go = match why_not {
            Some(why) => go.tooltip(crate::widgets::tooltip::tip(why)),
            None => go,
        };
        let buttons = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .children(prepare)
            .children(choose)
            .child(self.host_button(
                "host-create-cancel",
                if creating { tr("Close") } else { tr("Cancel") },
                true,
                cx,
                |this, _| close_create(this),
            ))
            .child(go);
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(create_eula_line(eula, eula_missing, cx))
            .children(said)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(div())
                    .child(buttons),
            )
    }

    /// The one dialog a server is created in, over the page. It opens on where the world comes
    /// from; the form comes after.
    pub(crate) fn hosting_create(&mut self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let details = self.servers.create.as_ref()?.details;
        let body = if details {
            self.create_form(cx)
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(20.))
                .child(self.create_start(cx))
                .child(self.create_start_foot(cx))
        };
        Some(modal_frame("host-create", 720., body, cx, close_create))
    }

    /// The first step's foot: Cancel.
    fn create_start_foot(&mut self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .justify_end()
            .pt(px(18.))
            .border_t_1()
            .border_color(rgb(palette().divider))
            .child(
                self.host_button("host-create-cancel", tr("Cancel"), true, cx, |this, _| {
                    close_create(this)
                }),
            )
    }

    /// The form: what the world starts from, its name and what the start needs, the rules,
    /// who can join and the players; the EULA and the buttons under it all.
    fn create_form(&mut self, cx: &mut Context<Self>) -> Div {
        let Some(c) = self.servers.create.as_ref() else {
            return div();
        };
        let (mode, difficulty, max_players) = (c.mode, c.difficulty, c.max_players);
        let (friends_only, eula, eula_missing) = (c.friends_only, c.eula, c.eula_missing);
        let (friends, operators, menu) = (c.friends.clone(), c.operators.clone(), c.menu);
        let open = |which: CreateMenu| (which, menu == Some(which));
        let back = crate::widgets::button::icon_button(
            "host-create-back",
            "arrow-left-01",
            tr("Back"),
            crate::widgets::button::Style::Ghost,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            if let Some(c) = this.servers.create.as_mut() {
                c.details = false;
                c.menu = None;
            }
            cx.notify();
        }));
        let head = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(back)
            .child(title(tr("Create a server").to_string()));
        let name = self.create_field(Field::Name, tr("My server"), WIDTH, cx);
        let rules = pair(
            part(
                tr_key("Game mode"),
                options_dropdown(
                    "host-create-mode",
                    open(CreateMenu::Mode),
                    &MODES,
                    mode,
                    |c, v| c.mode = v,
                    cx,
                ),
            ),
            part(
                tr_key("Difficulty"),
                options_dropdown(
                    "host-create-difficulty",
                    open(CreateMenu::Difficulty),
                    &DIFFICULTIES,
                    difficulty,
                    |c, v| c.difficulty = v,
                    cx,
                ),
            ),
        );
        // The form scrolls and the EULA + buttons stay: in a short window they are never clipped.
        let form = div()
            .id("host-create-body")
            .flex()
            .flex_col()
            .gap(px(18.))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&crate::widgets::scrolls::scrolls("host-create-body"))
            .child(head)
            .child(self.create_started(cx))
            .child(part(tr_key("Name"), name))
            .child(self.create_world_detail(cx))
            .child(rules)
            .child(self.create_who(friends_only, cx))
            .child(self.create_players(friends, operators, max_players, menu, cx));
        div().flex().flex_col().child(form).child(
            div()
                .mt(px(18.))
                .pt(px(18.))
                .border_t_1()
                .border_color(rgb(palette().divider))
                .child(self.create_footer(eula, eula_missing, cx)),
        )
    }
}

/// Where a new server's world comes from, as the first step's cards name it.
#[derive(Clone, Copy, PartialEq)]
enum Start {
    New,
    Copy,
    Import,
}

/// The width of the dialog's fields: its inside.
const WIDTH: f32 = 670.;
