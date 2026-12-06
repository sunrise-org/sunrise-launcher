//! The dialog a server is created in. It opens on where the world comes from (three cards); each
//! way has its own short screen with a back arrow: a new world's name, seed and rules, one of the
//! player's worlds, or a world file. Create asks for the Minecraft EULA first, in the dialog; then
//! the dialog closes and the Hosting page shows the server being made (`cards.rs`).
use super::pick_world::PickFor;
use super::*;
use crate::servers_page::creating::Go;
use crate::servers_page::dialog::Step;
use crate::sheets::{modal_frame, title};
use crate::widgets::button::{icon_button, Style};
use crate::widgets::feedback::{dismissible, Tone};
use crate::widgets::field::field_box;

mod file;
mod world;

/// The dialog's width on the first step, where the three cards sit side by side.
const START_W: f32 = 720.;
/// The dialog's width on the other screens.
const SCREEN_W: f32 = 600.;
/// The width of the fields: the screen's inside.
const WIDTH: f32 = SCREEN_W - 48.;

/// A new world's game modes. Hardcore is survival that ends with a death, always on Hard.
const MODES: [(&str, &str); 3] = [
    ("survival", "Survival"),
    ("creative", "Creative"),
    ("hardcore", "Hardcore"),
];

/// Closes the dialog.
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
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(palette().muted))
                .child(crate::selectable::selectable(label)),
        )
        .child(control)
}

/// `options` (value and English label) as a segmented choice, `current` on; `set` stores a pick.
fn rule_choices(
    id: &'static str,
    options: &'static [(&'static str, &'static str)],
    current: &'static str,
    locked: bool,
    set: fn(&mut crate::servers_page::dialog::Create, &'static str),
    cx: &mut Context<Launcher>,
) -> Stateful<Div> {
    let labelled: Vec<(&'static str, SharedString)> = options
        .iter()
        .map(|&(value, name)| (value, tr(name).into()))
        .collect();
    let this = cx.entity();
    choices(id, &labelled, current, move |value, _, cx| {
        this.update(cx, |this, cx| {
            if let Some(c) = this.servers.create.as_mut().filter(|_| !locked) {
                set(c, value);
            }
            cx.notify();
        })
    })
    .when(locked, |d| d.opacity(0.55))
}

impl Launcher {
    /// The one dialog a server is created in, over the page.
    pub(crate) fn hosting_create(&mut self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let c = self.servers.create.as_ref()?;
        let (step, asking) = (c.step, c.eula_missing);
        let body = if asking {
            self.create_eula(cx)
        } else {
            match step {
                Step::Start => div()
                    .flex()
                    .flex_col()
                    .gap(px(20.))
                    .child(self.create_start(cx))
                    .child(self.create_foot(cx)),
                Step::New => {
                    let body = self.create_new_world(cx);
                    self.create_screen(tr("New world"), tr("A fresh world from a seed"), body, cx)
                }
                Step::Mine => {
                    let body = self.create_mine(cx);
                    self.create_screen(
                        tr("One of my worlds"),
                        tr("A copy; yours stays as it is"),
                        body,
                        cx,
                    )
                }
                Step::File => {
                    let body = self.create_file(cx);
                    self.create_screen(
                        tr("A world file"),
                        tr("A .zip, a world or a server folder"),
                        body,
                        cx,
                    )
                }
            }
        };
        let width = if step == Step::Start && !asking {
            START_W
        } else {
            SCREEN_W
        };
        Some(modal_frame("host-create", width, body, cx, close_create))
    }

    /// A way's screen: the back arrow by its title and line, its body, and the foot.
    fn create_screen(
        &mut self,
        heading: &'static str,
        line: &'static str,
        body: Div,
        cx: &mut Context<Self>,
    ) -> Div {
        let back = icon_button(
            "host-create-back",
            "arrow-left-01",
            tr("Back"),
            Style::Ghost,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.create_back();
            cx.notify();
        }));
        let head = div().flex().items_center().gap(px(8.)).child(back).child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(title(heading.to_string()))
                .child(
                    div()
                        .text_size(px(tokens::SMALL))
                        .text_color(rgb(palette().muted))
                        .child(crate::selectable::selectable(line)),
                ),
        );
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(head)
            .child(body)
            .child(self.create_foot(cx))
    }

    /// Back: from a profile's worlds to the profiles, else to the three ways.
    pub(super) fn create_back(&mut self) {
        let Some(c) = self.servers.create.as_mut() else {
            return;
        };
        if c.step == Step::Mine && c.pick.back() {
            return;
        }
        if self.servers.creating {
            return;
        }
        c.step = Step::Start;
        c.file = None;
        c.pick.picked = None;
    }

    /// The server's name field, under its label.
    fn create_name(&mut self, cx: &mut Context<Self>) -> Div {
        let focused = self.servers.has_focus(Field::Name);
        let field = self
            .field_on(
                Field::Name,
                tr("My server"),
                WIDTH,
                field_box(focused, false),
                cx,
            )
            .w_full()
            .min_w_0();
        part(tr("Server name"), field)
    }

    /// A new world: its server's name, the seed and the rules. Hardcore holds the difficulty on
    /// Hard.
    fn create_new_world(&mut self, cx: &mut Context<Self>) -> Div {
        let Some(c) = self.servers.create.as_ref() else {
            return div();
        };
        let (mode, difficulty) = (c.mode, c.difficulty);
        let hardcore = mode == "hardcore";
        let focused = self.servers.has_focus(Field::Seed);
        let seed = self
            .field_on(
                Field::Seed,
                tr("Leave empty for a random seed"),
                WIDTH,
                field_box(focused, false),
                cx,
            )
            .w_full()
            .min_w_0();
        // Each rule on its own row, its segments across the dialog: side by side, Difficulty's
        // four ran past the dialog's edge.
        let mode_row = part(
            tr("Game mode"),
            rule_choices(
                "host-create-mode",
                &MODES,
                mode,
                false,
                |c, v| c.mode = v,
                cx,
            )
            .w_full(),
        );
        let difficulty_row = part(
            tr("Difficulty"),
            rule_choices(
                "host-create-difficulty",
                &DIFFICULTIES,
                if hardcore { "hard" } else { difficulty },
                hardcore,
                |c, v| c.difficulty = v,
                cx,
            )
            .w_full(),
        );
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(self.create_name(cx))
            .child(part(tr("Seed (optional)"), seed))
            .child(mode_row)
            .child(difficulty_row)
    }

    /// One of my worlds: the picker, and the server's name once a world is picked.
    fn create_mine(&mut self, cx: &mut Context<Self>) -> Div {
        let (picked, mods) = self
            .servers
            .create
            .as_ref()
            .map_or((false, Vec::new()), |c| {
                (c.pick.picked.is_some(), c.pick.picked_mods())
            });
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(self.pick_world(PickFor::Create, WIDTH, cx))
            .children(super::pick_world::mods_warning(&mods))
            .when(picked, |d| d.child(self.create_name(cx)))
    }

    /// The Minecraft EULA, asked in the dialog the first time Create is pressed. I accept
    /// creates the server.
    fn create_eula(&mut self, cx: &mut Context<Self>) -> Div {
        let link =
            crate::widgets::button::link("host-create-eula-read", tr("Read the Minecraft EULA"))
                .text_size(px(tokens::BODY))
                .on_click(|_, _, cx| cx.open_url(servers::EULA_URL));
        let cancel = self.host_button(
            "host-create-eula-cancel",
            tr("Cancel"),
            true,
            cx,
            |this, _| {
                if let Some(c) = this.servers.create.as_mut() {
                    c.eula_missing = false;
                }
            },
        );
        let accept = self.host_primary(
            "host-create-eula-accept",
            tr("I accept"),
            true,
            cx,
            |this, _| {
                if let Some(c) = this.servers.create.as_mut() {
                    c.eula = true;
                    c.eula_missing = false;
                }
                this.create_server();
            },
        );
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(title(tr("Accept Minecraft EULA").to_string()))
            .child(crate::selectable::selectable(tr(
                "By pressing “I accept” below you are indicating your agreement to the Minecraft EULA.",
            )))
            .child(div().flex().child(link))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .pt(px(8.))
                    .child(cancel)
                    .child(accept),
            )
    }

    /// The problem, if there is one, then Cancel and Create (Add server for a server folder).
    /// Create is dimmed while there is no build to make the server with, no world, or no name,
    /// the reason as its tooltip.
    fn create_foot(&mut self, cx: &mut Context<Self>) -> Div {
        let Some(step) = self.servers.create.as_ref().map(|c| c.step) else {
            return div();
        };
        // Only without a selected build can there be nothing to make a server with.
        let blocked = self
            .selected()
            .is_none()
            .then(|| servers::create_blocked(None))
            .flatten();
        let said = self.create_said(cx);
        let mut buttons = div().flex().items_center().gap(px(8.));
        if let Some(fix) = self
            .servers
            .problem
            .as_ref()
            .and_then(|p| p.fix.clone())
            .filter(|fix| matches!(fix, Fix::Prepare))
        {
            buttons = buttons.child(self.host_button(
                "host-create-fix",
                tr("Prepare the game files"),
                true,
                cx,
                move |this, cx| this.host_fix(fix.clone(), cx),
            ));
        }
        // No build installed: the chooser is the way on, so it is one press away.
        if blocked.is_some() {
            buttons = buttons.child(self.host_button(
                "host-create-build",
                tr("Choose a build"),
                true,
                cx,
                |this, _| {
                    close_create(this);
                    this.navigate(crate::frame::Page::Home);
                    this.open_sheet(crate::sheets::Sheet::Build);
                },
            ));
        }
        buttons = buttons.child(self.host_button(
            "host-create-cancel",
            tr("Cancel"),
            true,
            cx,
            |this, _| close_create(this),
        ));
        if step != Step::Start {
            buttons = buttons.child(self.create_go_button(blocked.is_some(), cx));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .pt(px(16.))
            .border_t_1()
            .border_color(rgb(palette().divider))
            .children(said)
            .child(div().flex().justify_end().child(buttons))
    }

    /// Create, or Add server for a server folder: dimmed, with why as its tooltip, while it
    /// can't be pressed. Pressed, the dialog closes and the Hosting page shows the server being
    /// made.
    fn create_go_button(&mut self, no_build: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let go = self.create_go();
        let adding = self.servers.create.as_ref().is_some_and(|c| {
            c.step == Step::File
                && c.file.as_ref().is_some_and(|f| {
                    matches!(
                        f.found,
                        Some(crate::servers_page::dialog::Found::Server { .. })
                    )
                })
        });
        let why: Option<SharedString> = if no_build {
            servers::create_blocked(None).map(|p| p.message.to_string().into())
        } else if go == Go::NoName {
            Some(tr("A server needs a name.").into())
        } else {
            None
        };
        let button = self.host_primary(
            "host-create-go",
            if adding {
                tr("Add server")
            } else {
                tr("Create")
            },
            !no_build && go == Go::Ready,
            cx,
            |this, _| this.create_server(),
        );
        match why {
            Some(why) => button.tooltip(crate::widgets::tooltip::tip(why)),
            None => button,
        }
    }

    /// The problem over the foot's buttons, if there is one.
    fn create_said(&self, cx: &mut Context<Self>) -> Option<Div> {
        let p = self.servers.problem.as_ref()?;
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
    }
}
