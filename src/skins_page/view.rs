//! Drawing the page: a stage across the top, with the theme's banner behind the player turned by
//! dragging, the look's name on the left and its arms, cape and Save on the right; under it,
//! shelves of tiles for the skins, the capes and the game's default skins.
use super::*;
use crate::widgets::button::{danger, secondary};
use crate::widgets::feedback::{banner, dismissible, empty_state_icon, progress, Tone};

mod shelves;
mod stage;
pub(super) use shelves::arms_word;

/// The stage's height on a window tall enough, and the least it shrinks to on a short one.
const STAGE_H: f32 = 380.;
const STAGE_MIN_H: f32 = 260.;
/// Below the stage, the window keeps at least this much for the shelves before the stage
/// shrinks.
const SHELVES_ROOM: f32 = 420.;
/// The room the stage's caption ("Drag to turn") and its top margin take from the preview.
const PREVIEW_MARGIN: f32 = 48.;
/// The narrowest stage that has the name, the player and the controls side by side; narrower,
/// the player stands on the left with the name and controls beside it.
const STAGE_WIDE: f32 = 820.;
/// A tile on the shelves, and its picture: a skin's model, two thirds as wide as tall.
const TILE_W: f32 = 100.;
const TILE_H: f32 = 128.;
const PICTURE_W: f32 = 48.;
const PICTURE_H: f32 = 72.;
/// A cape's face: 10 by 16 texels at 3.5 points.
const CAPE_W: f32 = 35.;
const CAPE_H: f32 = 56.;
/// The shelves' side padding, as the stage's controls stand in from its edge.
const SHELF_PAD: f32 = 28.;

impl Launcher {
    /// The stage's height for the window's.
    fn stage_height(&self) -> f32 {
        (self.window_height - SHELVES_ROOM).clamp(STAGE_MIN_H, STAGE_H)
    }

    /// Too narrow for the name, the player and the controls side by side.
    fn skins_narrow(&self) -> bool {
        self.content_width() + 48. < STAGE_WIDE
    }

    /// The preview's size: as tall as the stage leaves it, two thirds as wide.
    fn preview_size(&self) -> (f32, f32) {
        let h = (self.stage_height() - PREVIEW_MARGIN).round();
        ((h * 2. / 3.).round(), h)
    }

    pub(crate) fn skins_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let page = self.skins_view(window, cx);
        // The files the page asked for while it was drawn.
        self.skins_read_files();
        self.skins_read_defaults();
        div().flex_1().min_h_0().flex().flex_col().child(page)
    }

    pub(super) fn skins_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let page = div().id("skins-page").flex_1().min_h_0().flex().flex_col();
        let offline = self.skins_offline();
        let account = self.look_account();
        // Another account plays now (switched in the account menu while the page is open), or
        // another profile turned the offline developer view on or off.
        let other_account = account
            .as_ref()
            .is_some_and(|a| self.skins.uuid.as_deref() != Some(&a.uuid));
        if self.skins.opened_offline != Some(offline) || other_account {
            self.skins_open();
        }
        let account = match account {
            Some(account) if !offline => account,
            account => {
                let shown = self.skins_unsigned(account, offline, window, cx);
                return self.turned_by_dragging(page.child(shown), cx);
            }
        };
        let worn = self.worn_look(&account);
        let (skin, slim, cape) = self.skins.chosen(&worn);
        let preview = self.look_preview(&account.uuid, (&skin, slim, cape.as_ref()), window, cx);
        let stage = self.look_stage(&skin, slim, preview, cx);
        let shelves = self.skin_shelves(&account, &worn, (&skin, slim, cape.as_ref()), cx);
        self.turned_by_dragging(
            page.child(stage).child(crate::scrollbar::wrap_page(
                "skins-shelves",
                shelves,
                &self.theme,
            )),
            cx,
        )
        // A skin file dropped anywhere on the page is saved and chosen.
        .drag_over::<ExternalPaths>(|s, _, _, _| s.bg(rgb(palette().hover)))
        .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
            this.skins_add(paths.paths().to_vec());
            cx.stop_propagation();
            cx.notify();
        }))
    }

    /// The shelves under the stage: what the last Save or file said, the skins, the capes and
    /// the game's default skins. They scroll when the window is too short for them.
    fn skin_shelves(
        &mut self,
        account: &account::Account,
        worn: &Worn,
        look: (&SkinPick, bool, Option<&CapePick>),
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (skin, slim, cape) = look;
        let uuid = account.uuid.as_str();
        div()
            .id("skins-shelves")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .px(px(SHELF_PAD))
            .pt(px(4.))
            .pb(px(24.))
            .child(self.skin_shelf(uuid, worn, skin, cx))
            .child(self.cape_shelf(cape, cx))
            .children(self.default_skins_group(uuid, skin, slim, cx))
    }

    /// The page with no choice to make. Signed out there is no look to show: the sign-in, centred
    /// in the page. In the offline developer view, the stage shows the game's offline look and why
    /// it can't be changed here.
    fn skins_unsigned(
        &mut self,
        account: Option<account::Account>,
        offline: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        if !offline {
            return div()
                .flex_1()
                .flex()
                .flex_col()
                .p(px(24.))
                .gap(px(20.))
                .child(crate::widgets::nav::page_head(tr("Skins"), None))
                .child(empty_state_icon(
                    Some("t-shirt"),
                    tr("Sign in to choose your skin"),
                    tr(
                        "Sign in with the Microsoft account that owns Minecraft: Java Edition to choose its skin and cape.",
                    ),
                    Some(
                        crate::microsoft::microsoft_button("skins-sign-in", tr("Sign in with Microsoft"), self.theme.dark)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.sign_in_to_play();
                                cx.notify();
                            }))
                            .into_any_element(),
                    ),
                ));
        }
        // The account's default skin (Steve's with no account). Nothing the page knows from online
        // is shown.
        let (uuid, skin, slim) = match account.as_ref() {
            Some(a) => (
                a.uuid.clone(),
                SkinPick::AccountDefault,
                self.default_slim(&a.uuid),
            ),
            None => (String::new(), SkinPick::Default("steve"), false),
        };
        // With no game files there is no picture to show: the account's default skin comes from
        // the prepared game, Steve from the client jar.
        let has_picture = match skin {
            SkinPick::AccountDefault => self.skin_resources().is_some(),
            _ => !matches!(self.default_skins(), Defaults::None),
        };
        let preview =
            has_picture.then(|| self.look_preview(&uuid, (&skin, slim, None), window, cx));
        self.offline_stage(&skin, preview)
    }

    /// A drag begun on the preview turns it wherever the pointer goes on `page`.
    pub(super) fn turned_by_dragging(
        &self,
        page: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        page.on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
            let Some((from, yaw, pitch)) = this.skins.drag else {
                return;
            };
            if ev.pressed_button != Some(MouseButton::Left) {
                this.skins.drag = None;
                cx.notify();
                return;
            }
            let (dx, dy) = (
                f32::from(ev.position.x - from.x),
                f32::from(ev.position.y - from.y),
            );
            this.skins.yaw = yaw + dx * 0.012;
            this.skins.pitch = (pitch + dy * 0.008).clamp(-0.5, 0.6);
            cx.notify();
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                if this.skins.drag.take().is_some() {
                    cx.notify();
                }
            }),
        )
    }

    /// The preview's picture of the look at the window's scale, drawn again only when the look or
    /// the turn changes (the one drawn last is kept, and the old one dropped).
    fn preview_image(
        &mut self,
        skin_key: &str,
        skin: &Texture,
        slim: bool,
        cape: Option<&(String, Rc<Texture>)>,
        window: &mut Window,
    ) -> Arc<RenderImage> {
        let (pw, ph) = self.preview_size();
        let (w, h) = (
            (pw * self.scale).round() as usize,
            (ph * self.scale).round() as usize,
        );
        let key = {
            use std::hash::{Hash, Hasher};
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            (
                skin_key,
                slim,
                cape.map(|c| &c.0),
                self.skins.yaw.to_bits(),
                self.skins.pitch.to_bits(),
                w,
                h,
            )
                .hash(&mut hash);
            hash.finish()
        };
        match &self.skins.shown {
            Some((shown, image)) if *shown == key => image.clone(),
            _ => {
                let texels = player_model::render(
                    &Pose {
                        skin,
                        slim,
                        cape: cape.map(|c| c.1.as_ref()),
                        yaw: self.skins.yaw,
                        pitch: self.skins.pitch,
                    },
                    w,
                    h,
                );
                let image = art::bake(&texels, w, h, 1. / self.scale, self.scale);
                if let Some((_, old)) = self.skins.shown.replace((key, image.clone())) {
                    let _ = window.drop_image(old);
                }
                image
            }
        }
    }

    /// The player in the chosen look, turned by dragging, with "Drag to turn" small under it. It
    /// stands straight on the stage, with no card of its own. `look` is the skin, its arms and the
    /// cape, on account `uuid`'s page.
    pub(super) fn look_preview(
        &mut self,
        uuid: &str,
        look: (&SkinPick, bool, Option<&CapePick>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (skin, slim, cape) = look;
        let texture = self.skin_texture(uuid, skin, slim);
        let cape = cape.and_then(|cape| self.cape_texture(cape));
        let image = texture.map(|(skin_key, skin)| {
            self.preview_image(&skin_key, &skin, slim, cape.as_ref(), window)
        });
        let (pw, ph) = self.preview_size();
        let figure = div()
            .id("skin-preview")
            .w(px(pw))
            .h(px(ph))
            .flex()
            .items_center()
            .justify_center()
            .cursor(if self.skins.drag.is_some() {
                gpui::CursorStyle::ClosedHand
            } else {
                gpui::CursorStyle::OpenHand
            })
            .map(|d| match image {
                Ok(image) => d.child(img(image).w(px(pw)).h(px(ph))),
                Err(true) => d.child(crate::settings::hint(tr("Loading your skin…"))),
                Err(false) => d.child(crate::settings::hint(tr(
                    "This skin's picture couldn't be loaded.",
                ))),
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    this.skins.drag = Some((ev.position, this.skins.yaw, this.skins.pitch));
                    cx.notify();
                }),
            );
        div()
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(2.))
            .child(figure)
            .child(
                div()
                    .text_size(px(tokens::CAPTION))
                    .text_color(rgb(palette().muted))
                    .child(crate::selectable::selectable(tr("Drag to turn"))),
            )
    }

    /// What the last Save and the saved skins being written say, in the dock over the page's
    /// foot (`frame::dock`): the progress of writing, each line the Save said, and the question
    /// after the Trash refused a skin. Above the shelves they came and went with each Save and
    /// moved the shelves.
    pub(crate) fn look_notices(&self, cx: &mut Context<Self>) -> Option<Div> {
        let writing = (self.skins.disk_writes > 0)
            .then(|| progress(tr("Updating your saved skins…"), None, None));
        let ask = self.delete_ask(cx);
        if writing.is_none() && self.skins.said.is_empty() && ask.is_none() {
            return None;
        }
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .children(writing)
                .children(
                    self.skins
                        .said
                        .iter()
                        .enumerate()
                        .map(|(i, line)| match line.clone() {
                            Ok(done) => crate::settings::hint(done),
                            Err(why) => dismissible(
                                Tone::Danger,
                                why,
                                None,
                                ("skins-said-dismiss", i),
                                cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    if i < this.skins.said.len() {
                                        let _ = this.skins.said.remove(i);
                                    }
                                    cx.notify();
                                }),
                            ),
                        }),
                )
                .children(ask),
        )
    }

    /// The question after the Trash refused a saved skin: delete it for good, or keep it.
    fn delete_ask(&self, cx: &mut Context<Self>) -> Option<Div> {
        let id = self.skins.ask_delete.clone()?;
        let saved = self.skins.saved.iter().find(|s| s.id == id)?;
        let name = self.saved_label(saved);
        let keep = id.clone();
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(banner(
                    Tone::Warning,
                    trf(
                        "{name} can't go to the Trash. Delete it for good?",
                        &[("name", &name)],
                    ),
                    None,
                ))
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(
                            secondary("skins-delete-keep", tr("Keep it")).on_click(cx.listener(
                                move |this, _: &ClickEvent, _, cx| {
                                    if this.skins.ask_delete.as_deref() == Some(keep.as_str()) {
                                        this.skins.ask_delete = None;
                                    }
                                    cx.notify();
                                },
                            )),
                        )
                        .child(danger("skins-delete-now", tr("Delete for good")).on_click(
                            cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.skin_forget(&id, true);
                                cx.notify();
                            }),
                        )),
                ),
        )
    }

    /// What a saved skin's tile is called: its name, or, for one kept without a name (the skin
    /// worn, kept as it was), "Skin" and its place among the saved skins, oldest first.
    pub(super) fn saved_label(&self, saved: &Saved) -> String {
        if !saved.name.is_empty() {
            return saved.name.clone();
        }
        let place = self
            .skins
            .saved
            .iter()
            .position(|s| s.id == saved.id)
            .map_or(1, |at| at + 1);
        trf("Skin {n}", &[("n", &place.to_string())])
    }

    /// What skin `skin` is called, on its tile and over the stage.
    pub(super) fn skin_name(&self, skin: &SkinPick) -> String {
        match skin {
            SkinPick::Saved(id) => self
                .skins
                .saved
                .iter()
                .find(|s| &s.id == id)
                .map_or_else(|| tr("Your skin").to_string(), |s| self.saved_label(s)),
            SkinPick::Default(name) => default_title(name),
            SkinPick::Texture(_) | SkinPick::AccountDefault => tr("Your skin").to_string(),
        }
    }

    /// A small picture of the model in `skin`, for its tile, standing straight on the tile's fill.
    pub(super) fn skin_thumb(&self, uuid: &str, skin: &SkinPick, slim: bool) -> AnyElement {
        let Ok((key, texture)) = self.skin_texture(uuid, skin, slim) else {
            return div()
                .w(px(PICTURE_W))
                .h(px(PICTURE_H))
                .rounded(crate::tokens::r(crate::tokens::R_SMALL))
                .bg(rgb(palette().field))
                .into_any_element();
        };
        let (w, h) = (
            (PICTURE_W * self.scale).round() as usize,
            (PICTURE_H * self.scale).round() as usize,
        );
        let image = self
            .skins
            .baked
            .borrow_mut()
            .entry((format!("{key}:thumb:{slim}"), self.scale.to_bits()))
            .or_insert_with(|| {
                let texels = player_model::render(
                    &Pose {
                        skin: &texture,
                        slim,
                        cape: None,
                        yaw: 0.45,
                        pitch: 0.1,
                    },
                    w,
                    h,
                );
                art::bake(&texels, w, h, 1. / self.scale, self.scale)
            })
            .clone();
        img(image)
            .w(px(PICTURE_W))
            .h(px(PICTURE_H))
            .into_any_element()
    }

    /// Chooses the skin picked, with arms `slim` when given.
    pub(super) fn pick_skin(&mut self, skin: SkinPick, slim: Option<bool>) {
        self.choose(|edit| {
            edit.skin = Some(skin);
            if let Some(slim) = slim {
                edit.slim = Some(slim);
            }
        });
    }
}

/// A default skin's name as a title: "steve" is "Steve".
pub(super) fn default_title(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}
