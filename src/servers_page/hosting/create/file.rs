//! A world file: a place to drop a .zip or a folder, with Choose file…; once one is chosen, a card
//! with its name, what it is and its size, and Change…, then what was found in it and the
//! server's name. A server's folder is added as it is.
use super::*;
use crate::selectable::selectable;
use crate::servers_page::dialog::Found;
use crate::servers_page::format::bytes;
use crate::widgets::button::{button, Look, Size};
use gpui::ExternalPaths;

/// The drop zone's height.
const DROP_H: f32 = 220.;

/// A small secondary button that asks for the file.
fn choose_button(
    id: &'static str,
    label: &'static str,
    cx: &mut Context<Launcher>,
) -> Stateful<Div> {
    button(id, label, Look::new(Style::Secondary, Size::Small)).on_click(cx.listener(
        |this, _: &ClickEvent, _, cx| {
            this.pick_create_world(cx);
            cx.notify();
        },
    ))
}

/// What the file is, in a few words, and its size.
fn about(found: Option<&Found>) -> String {
    let (what, size) = match found {
        None => return tr("Looking through it…").to_string(),
        Some(Found::Zip { size }) => (tr("A world in a .zip"), *size),
        Some(Found::World { size, .. }) => (tr("A world folder"), *size),
        Some(Found::Server { size, .. }) => (tr("A server folder"), *size),
        Some(Found::Nothing) => return tr("No world or server was found in it.").to_string(),
    };
    format!("{what} · {}", bytes(size))
}

/// What was found, as label and value rows.
fn facts(found: Option<&Found>) -> Vec<(&'static str, String)> {
    match found {
        Some(Found::World {
            name,
            mode,
            version,
            ..
        }) => {
            let mut rows = vec![
                (tr("World"), name.clone()),
                (tr("Game mode"), tr(mode).to_string()),
            ];
            if let Some(version) = version {
                rows.push((tr("Last played in"), format!("Minecraft {version}")));
            }
            rows
        }
        Some(Found::Server {
            world,
            players,
            operators,
            port,
            ..
        }) => {
            let mut rows = vec![
                (
                    tr("Kind"),
                    tr("A server: its world, settings and players").to_string(),
                ),
                (tr("World"), world.clone()),
                (
                    tr("Players on the list"),
                    trf(
                        "{players}, of them {operators} operators",
                        &[
                            ("players", &players.to_string()),
                            ("operators", &operators.to_string()),
                        ],
                    ),
                ),
            ];
            if let Some(port) = port {
                rows.push((tr("Port"), port.to_string()));
            }
            rows
        }
        _ => Vec::new(),
    }
}

impl Launcher {
    /// The world file screen's body: the drop zone, or the file chosen.
    pub(super) fn create_file(&mut self, cx: &mut Context<Self>) -> Div {
        let chosen = self
            .servers
            .create
            .as_ref()
            .and_then(|c| c.file.as_ref())
            .map(|f| (f.path.clone(), f.found.clone()));
        let Some((path, found)) = chosen else {
            return self.create_drop(cx);
        };
        let p = palette();
        let icon = match found {
            Some(Found::Server { .. }) => "server-stack",
            _ => "folder-plain",
        };
        let card = field_box(false, false)
            .h(px(64.))
            .gap(px(12.))
            .child(crate::widgets::icons::line(
                icon,
                22.,
                rgb(p.accent_ink).into(),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(selectable(crate::servers_page::dialog::folder_name(&path))),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(tokens::SMALL))
                            .text_color(rgb(p.muted))
                            .child(selectable(about(found.as_ref()))),
                    ),
            )
            .child(choose_button("host-create-change-file", tr("Change…"), cx));
        let mut rows = div().flex().flex_col().gap(px(8.));
        for (label, value) in facts(found.as_ref()) {
            rows = rows.child(
                div()
                    .flex()
                    .gap(px(12.))
                    .text_size(px(tokens::BODY))
                    .child(
                        div()
                            .w(px(150.))
                            .flex_none()
                            .text_color(rgb(p.muted))
                            .child(selectable(label)),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(selectable(value))),
            );
        }
        let named = found.as_ref().is_some_and(|f| *f != Found::Nothing);
        let mods = match &found {
            Some(Found::World { mods, .. }) => mods.clone(),
            _ => Vec::new(),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(card)
            .child(rows)
            .children(super::super::pick_world::mods_warning(&mods))
            .when(named, |d| d.child(self.create_name(cx)))
    }

    /// The place to drop a .zip or a folder, dashed, brighter while something is dragged over
    /// it; Choose file… asks for one.
    fn create_drop(&mut self, cx: &mut Context<Self>) -> Div {
        let p = palette();
        div().child(
            div()
                .id("host-create-drop")
                .h(px(DROP_H))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .rounded(tokens::r(tokens::R_PANEL))
                .border_1()
                .border_dashed()
                .border_color(p.input_edge())
                .drag_over::<ExternalPaths>(|s, _, _, _| {
                    s.border_color(rgb(palette().accent))
                        .bg(rgb(palette().hover))
                })
                .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                    if let Some(path) = paths.paths().first() {
                        this.choose_create_file(path.clone(), cx);
                    }
                    cx.stop_propagation();
                    cx.notify();
                }))
                .child(crate::widgets::icons::line(
                    "tray-upload",
                    30.,
                    rgb(p.accent_ink).into(),
                ))
                .child(
                    div()
                        .mt(px(4.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(selectable(tr("Drop a .zip or a folder here"))),
                )
                .child(
                    div()
                        .text_size(px(tokens::SMALL))
                        .text_color(rgb(p.muted))
                        .child(selectable(tr("A .zip, a world or a server folder"))),
                )
                .child(div().mt(px(8.)).child(choose_button(
                    "host-create-choose-file",
                    tr("Choose file…"),
                    cx,
                ))),
        )
    }
}
