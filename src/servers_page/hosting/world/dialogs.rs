//! The World section's dialogs: Download to my worlds (which profile), Replace world (one of the
//! player's worlds or a world file, then asked to be sure) and Reset world (the same seed or
//! another). Each is drawn over the whole window, as the Backups section's questions are.
use super::super::pick_world::PickFor;
use super::*;
use crate::sheets::{modal_frame, title};
use crate::widgets::button::{danger, secondary};
use crate::widgets::choice::choices;
use crate::widgets::dropdown::{Dropdown, Item};
use crate::widgets::start_card::start_card;
use sunrise_launcher::servers::world::Seed;

/// The dialogs' widths, as the board draws them.
const NARROW: f32 = 480.;
const WIDE: f32 = 560.;

fn close_world_dialog(this: &mut Launcher) {
    this.servers.world.dialog = None;
}

/// A muted line in a dialog.
fn muted(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(tokens::LABEL))
        .text_color(rgb(palette().muted))
        .child(crate::selectable::selectable(text.into()))
}

/// A dialog's paragraph.
fn words(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(tokens::BODY))
        .child(crate::selectable::selectable(text.into()))
}

/// Cancel and, when there is one, the dialog's own button, at the right.
fn foot(cancel_id: &'static str, go: Option<Stateful<Div>>, cx: &mut Context<Launcher>) -> Div {
    div()
        .flex()
        .flex_wrap()
        .justify_end()
        .gap(px(10.))
        .child(secondary(cancel_id, tr("Cancel")).on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| {
                close_world_dialog(this);
                cx.notify();
            },
        )))
        .children(go)
}

impl Launcher {
    pub(super) fn open_world_download(&mut self) {
        let profile = self
            .selected_instance()
            .or_else(|| self.instances.list.first())
            .map(|i| i.id.clone());
        self.servers.world.dialog = Some(WorldDialog::Download {
            profile,
            open: false,
        });
    }

    pub(super) fn open_world_replace(&mut self) {
        let pick = PickWorld::load(&self.instances.list);
        self.servers.world.dialog = Some(WorldDialog::Replace(Replace::Choose(pick)));
    }

    pub(super) fn open_world_reset(&mut self) {
        self.servers.text(Field::ResetSeed).set(String::new());
        self.servers.world.dialog = Some(WorldDialog::Reset { new_seed: false });
    }

    /// The open dialog, over the whole window, or None.
    pub(super) fn world_dialog(
        &mut self,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let world = self.world_title(&self.servers.world.facts.as_ref()?.facts);
        let running = status.running();
        let sheet = match self.servers.world.dialog.as_ref()? {
            WorldDialog::Download { profile, open } => {
                let (profile, open) = (profile.clone(), *open);
                self.world_download_sheet(world, profile, open, cx)
            }
            WorldDialog::Reset { new_seed } => {
                let new_seed = *new_seed;
                self.world_reset_sheet(new_seed, running, cx)
            }
            WorldDialog::Replace(_) => self.world_replace_sheet(world, running, cx),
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

    /// Which profile the copy goes to, in a dropdown, and Download.
    fn world_download_sheet(
        &mut self,
        world: String,
        profile: Option<String>,
        open: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let list = self.instances.list.clone();
        let items: Vec<Item> = (list.iter())
            .map(|i| Item::new(i.name.clone()).current(profile.as_ref() == Some(&i.id)))
            .collect();
        let set_open = |this: &mut Launcher, to: Option<bool>| {
            if let Some(WorldDialog::Download { open, .. }) = this.servers.world.dialog.as_mut() {
                *open = to.unwrap_or(!*open);
            }
        };
        let ids: Vec<String> = list.iter().map(|i| i.id.clone()).collect();
        let (toggle, close, pick) = (cx.entity(), cx.entity(), cx.entity());
        let dropdown = Dropdown::new("host-world-profile", items, open)
            .fill()
            .on_toggle(move |_, cx| {
                toggle.update(cx, |this, cx| {
                    set_open(this, None);
                    cx.notify();
                })
            })
            .on_close(move |_, cx| {
                close.update(cx, |this, cx| {
                    set_open(this, Some(false));
                    cx.notify();
                })
            })
            .on_pick(move |n, _, cx| {
                let id = ids.get(n).cloned();
                pick.update(cx, |this, cx| {
                    this.servers.world.dialog = Some(WorldDialog::Download {
                        profile: id.clone(),
                        open: false,
                    });
                    cx.notify();
                })
            })
            .build();
        let chosen = list.into_iter().find(|i| profile.as_ref() == Some(&i.id));
        let go = Look::new(Style::Primary, Size::Medium)
            .icon("download-04")
            .disabled(chosen.is_none());
        let go = button("host-world-download-go", tr("Download"), go);
        let named = world.clone();
        let go = match chosen {
            Some(instance) => go.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                close_world_dialog(this);
                this.download_world(instance.clone(), named.clone());
                cx.notify();
            })),
            None => go,
        };
        let body = div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(title(tr("Download to my worlds").to_string()))
            .child(words(trf(
                "A copy of {world} is added to your worlds in:",
                &[("world", &world)],
            )))
            .child(dropdown)
            .child(foot("host-world-download-cancel", Some(go), cx));
        modal_frame(
            "host-world-download-sheet",
            NARROW,
            body,
            cx,
            close_world_dialog,
        )
    }

    /// The seed the new world is made with, the same or another, and Reset world.
    fn world_reset_sheet(
        &mut self,
        new_seed: bool,
        running: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let options = [
            (false, SharedString::from(tr("Same seed"))),
            (true, SharedString::from(tr("New seed"))),
        ];
        let this = cx.entity();
        let seed_choice = choices(
            "host-world-seed-mode",
            &options,
            new_seed,
            move |on, _, cx| {
                this.update(cx, |this, cx| {
                    this.servers.world.dialog = Some(WorldDialog::Reset { new_seed: on });
                    if on {
                        this.servers.focus_soon = Some(Field::ResetSeed);
                    }
                    cx.notify();
                })
            },
        );
        let seed_field = new_seed.then(|| {
            self.host_field(
                Field::ResetSeed,
                tr("Leave empty for a random seed"),
                WIDE - 48.,
                cx,
            )
            .w_full()
        });
        let go = danger("host-world-reset-go", tr("Reset world")).on_click(cx.listener(
            move |this, _: &ClickEvent, _, cx| {
                let typed = this.servers.value(Field::ResetSeed).trim().to_string();
                let seed = if new_seed {
                    Seed::New(Some(typed).filter(|s| !s.is_empty()))
                } else {
                    Seed::Same
                };
                close_world_dialog(this);
                this.reset_world(seed);
                cx.notify();
            },
        ));
        let seed = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(muted(tr("Seed")))
            .child(div().flex().child(seed_choice))
            .children(seed_field);
        let body = div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(title(tr("Reset world?").to_string()))
            .child(words(tr(
                "The world is replaced by a new one. The current world is kept in Backups.",
            )))
            .child(seed)
            .children(running.then(|| muted(tr("A running server stops and starts again."))))
            .child(foot("host-world-reset-cancel", Some(go), cx));
        modal_frame(
            "host-world-reset-sheet",
            NARROW,
            body,
            cx,
            close_world_dialog,
        )
    }

    /// Replace world's steps: where the world comes from, the player's worlds, then sure.
    fn world_replace_sheet(
        &mut self,
        world: String,
        running: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let step = match self.servers.world.dialog.as_ref() {
            Some(WorldDialog::Replace(Replace::Choose(pick))) => Some(pick.any()),
            Some(WorldDialog::Replace(Replace::Mine(_))) => None,
            _ => Some(false),
        };
        let sure = match self.servers.world.dialog.as_ref() {
            Some(WorldDialog::Replace(Replace::Sure { source, name, mods })) => {
                Some((source.clone(), name.clone(), mods.clone()))
            }
            _ => None,
        };
        let (content, go) = match (sure, step) {
            (Some((source, other, mods)), _) => {
                let go = danger("host-world-replace-go", tr("Replace world")).on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        close_world_dialog(this);
                        this.replace_world(source.clone());
                        cx.notify();
                    }),
                );
                let text = trf(
                    "Replace {world} with {other}? The current world is kept in Backups.",
                    &[("world", &world), ("other", &other)],
                );
                let content = div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(words(text))
                    .children(super::super::pick_world::mods_warning(&mods))
                    .children(
                        running.then(|| muted(tr("A running server stops and starts again."))),
                    );
                (content, Some(go))
            }
            (None, Some(mine)) => (self.world_replace_choose(mine, cx), None),
            (None, None) => (self.pick_world(PickFor::World, WIDE - 48., cx), None),
        };
        let body = div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(title(tr("Replace world").to_string()))
            .child(content)
            .child(foot("host-world-replace-cancel", go, cx));
        modal_frame(
            "host-world-replace-sheet",
            WIDE,
            body,
            cx,
            close_world_dialog,
        )
    }

    /// Two cards: One of my worlds (when the player has any) and A world file.
    fn world_replace_choose(&mut self, mine: bool, cx: &mut Context<Self>) -> Div {
        let mut cards = div().flex().gap(px(12.));
        if mine {
            cards = cards.child(
                start_card(
                    "host-world-from-mine",
                    "folder-plain",
                    tr("One of my worlds"),
                    "",
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    if let Some(WorldDialog::Replace(step)) = this.servers.world.dialog.as_mut() {
                        if let Replace::Choose(pick) = step {
                            *step = Replace::Mine(std::mem::take(pick));
                        }
                    }
                    this.servers.text(Field::WorldSearch).set(String::new());
                    cx.notify();
                })),
            );
        }
        cards.child(
            start_card(
                "host-world-from-file",
                "tray-upload",
                tr("A world file"),
                "",
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.pick_replacing_file(cx))),
        )
    }

    /// Asks for a world file or folder; once chosen, Replace asks to be sure.
    fn pick_replacing_file(&mut self, cx: &mut Context<Self>) {
        let pick = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: true,
            multiple: false,
            prompt: Some(tr("Replace world").into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = pick.await else {
                return;
            };
            let Some(source) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                if !matches!(this.servers.world.dialog, Some(WorldDialog::Replace(_))) {
                    return;
                }
                let name = source.file_name().map_or_else(
                    || source.display().to_string(),
                    |n| n.to_string_lossy().into_owned(),
                );
                this.servers.world.dialog = Some(WorldDialog::Replace(Replace::Sure {
                    source,
                    name,
                    mods: Vec::new(),
                }));
                cx.notify();
            });
        })
        .detach();
    }
}
