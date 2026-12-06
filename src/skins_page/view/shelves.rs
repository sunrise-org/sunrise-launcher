//! The shelves under the stage: a heading over a row of tiles, one size for every skin and cape,
//! the chosen one outlined in the accent ink.
use super::*;
use crate::widgets::focus::c;
use sunrise_launcher::account::capes::Cape;

/// A tile's corners, and the chosen tile's outline.
const TILE_R: f32 = 5.;
const CHOSEN_EDGE: f32 = 1.5;

impl Launcher {
    /// A shelf's heading, with a muted note beside it when there is one. `title` and `about` are
    /// English keys.
    pub(in super::super) fn section(title: &str, about: &str) -> Div {
        let p = palette();
        div()
            .min_h(px(50.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .flex_none()
                    .text_size(px(tokens::LEAD))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.text))
                    .child(SharedString::from(tr(title).to_string())),
            )
            .when(!about.is_empty(), |d| {
                d.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(tokens::SMALL))
                        .text_color(rgb(p.muted))
                        .child(SharedString::from(tr(about).to_string())),
                )
            })
    }

    /// One choice on a shelf: a picture, its name and, when given, a small caption under it, on
    /// the card's fill. The chosen one is outlined in the accent ink, its caption in the same
    /// ink. Every tile, skin or cape, is one size.
    pub(in super::super) fn tile(
        &self,
        id: SharedString,
        picture: AnyElement,
        name: SharedString,
        caption: Option<SharedString>,
        chosen: bool,
    ) -> Stateful<Div> {
        let p = palette();
        div()
            .id(id.clone())
            .group(id)
            .reach_edge()
            .relative()
            .flex_none()
            .w(px(TILE_W))
            .h(px(TILE_H))
            .px(px(6.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(2.))
            .rounded(crate::tokens::r(TILE_R))
            .bg(p.card())
            .border(px(CHOSEN_EDGE))
            .cursor_pointer()
            .when(chosen, |d| d.border_color(rgb(p.accent_ink)))
            .when(!chosen, |d| {
                d.border_color(gpui::transparent_black())
                    .hover(|s| s.bg(rgb(p.hover)))
            })
            .child(
                div()
                    .h(px(PICTURE_H))
                    .mb(px(6.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(picture),
            )
            .child(
                div()
                    .w_full()
                    .text_center()
                    .truncate()
                    .text_size(px(tokens::SMALL))
                    .line_height(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(p.text))
                    .child(name),
            )
            .children(caption.map(|caption| {
                div()
                    .w_full()
                    .text_center()
                    .truncate()
                    .text_size(px(tokens::CAPTION))
                    .line_height(px(14.))
                    .text_color(rgb(if chosen { p.accent_ink } else { p.muted }))
                    .child(caption)
            }))
    }

    /// The last tile of the skins: a dashed outline with a plus, the size of the tiles beside
    /// it, which picks PNG files to add. Dropping one anywhere on the page does the same.
    fn add_tile(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette();
        div()
            .id("skin-add")
            .reach_edge()
            .flex_none()
            .w(px(TILE_W))
            .h(px(TILE_H))
            .px(px(6.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(2.))
            .rounded(crate::tokens::r(TILE_R))
            .border_1()
            .border_dashed()
            .border_color(p.input_edge())
            .cursor_pointer()
            .hover(|s| s.bg(rgb(p.hover)).border_color(rgb(p.text)))
            .child(div().mb(px(8.)).child(crate::widgets::icons::line(
                "plus-sign",
                18.,
                c(p.muted),
            )))
            .child(
                div()
                    .text_size(px(tokens::SMALL))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(p.muted))
                    .whitespace_nowrap()
                    .child(tr("Add skin")),
            )
            .child(
                div()
                    .text_size(px(tokens::CAPTION))
                    .text_color(rgb(p.muted))
                    .whitespace_nowrap()
                    .child(tr("or drop a PNG")),
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.skins_pick_file(cx);
            }))
    }

    /// The skins shelf: the skin worn while no saved skin keeps it, the saved skins (the worn one
    /// first, then the newest), and the tile that adds more; then what went wrong with them.
    pub(super) fn skin_shelf(
        &self,
        uuid: &str,
        worn: &Worn,
        chosen: &SkinPick,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut tiles = div().flex().flex_wrap().gap(px(8.));
        if let Some(tile) = self.worn_tile(uuid, worn, chosen, cx) {
            tiles = tiles.child(tile);
        }
        let mut history = self.skins.saved.clone();
        history.reverse();
        history.sort_by_key(|saved| SkinPick::Saved(saved.id.clone()) != worn.skin);
        for saved in &history {
            tiles = tiles.child(self.saved_tile(uuid, saved, worn, chosen, cx));
        }
        tiles = tiles.child(self.add_tile(cx));
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(Self::section(crate::i18n::tr_key("Your skins"), ""))
            .child(tiles)
            // Files that couldn't be added, beside the one that was (chosen, with its tile).
            .children(self.skins.added.iter().enumerate().map(|(i, why)| {
                dismissible(
                    Tone::Danger,
                    why.clone(),
                    None,
                    ("skins-added-dismiss", i),
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if i < this.skins.added.len() {
                            this.skins.added.remove(i);
                        }
                        cx.notify();
                    }),
                )
            }))
            .when_some(self.skins.library_error.clone(), |d, why| {
                d.child(dismissible(
                    Tone::Danger,
                    why,
                    None,
                    "skins-library-error-dismiss",
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.skins.library_error = None;
                        cx.notify();
                    }),
                ))
            })
            .when_some(self.skins.keep_error.clone(), |d, why| {
                d.child(dismissible(
                    Tone::Danger,
                    why,
                    None,
                    "skins-keep-error-dismiss",
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.skins.keep_error = None;
                        cx.notify();
                    }),
                ))
            })
    }

    /// The skin worn, while no saved skin keeps it: the picture it is now, so a click on it
    /// during a Save stays that picture whatever the Save leaves worn.
    fn worn_tile(
        &self,
        uuid: &str,
        worn: &Worn,
        chosen: &SkinPick,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        if !matches!(worn.skin, SkinPick::Texture(_) | SkinPick::AccountDefault) {
            return None;
        }
        let skin = worn.skin.clone();
        let (slim, on) = (worn.slim, *chosen == skin);
        Some(
            self.tile(
                "skin-worn".into(),
                self.skin_thumb(uuid, &skin, slim),
                tr("Your skin").into(),
                Some(tr("Worn now").into()),
                on,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.pick_skin(skin.clone(), Some(slim));
                cx.notify();
            })),
        )
    }

    /// A saved skin's tile. The skin worn is shown with the arms the profile wears it with, not
    /// the ones saved for it; it can't be forgotten, it would be kept again at once.
    fn saved_tile(
        &self,
        uuid: &str,
        saved: &Saved,
        worn: &Worn,
        chosen: &SkinPick,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let skin = SkinPick::Saved(saved.id.clone());
        let is_worn = skin == worn.skin;
        let slim = if is_worn { worn.slim } else { saved.slim };
        let caption = if is_worn {
            tr("Worn now").into()
        } else {
            arms_word(slim)
        };
        let forget = Self::forget_button(&saved.id, cx);
        self.tile(
            SharedString::from(format!("skin-{}", saved.id)),
            self.skin_thumb(uuid, &skin, slim),
            self.saved_label(saved).into(),
            Some(caption),
            *chosen == skin,
        )
        .when(!is_worn, |d| d.child(forget))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.pick_skin(skin.clone(), Some(slim));
            cx.notify();
        }))
    }

    /// The button that forgets saved skin `id`, always in its tile's corner (GPUI's group hover
    /// isn't always drawn again in this window, so it doesn't wait for one): a small flat square
    /// with the delete glyph, turning the danger colour under the pointer.
    fn forget_button(id: &str, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette();
        let target = id.to_owned();
        div()
            .id(SharedString::from(format!("skin-forget-{id}")))
            .reach()
            .absolute()
            .top(px(4.))
            .right(px(4.))
            .size(px(22.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(crate::tokens::r(crate::tokens::R_SMALL))
            .bg(rgb(p.raised))
            .border_1()
            .border_color(rgb(p.line))
            .cursor_pointer()
            .hover(|s| s.bg(c(p.danger).opacity(0.18)).border_color(c(p.danger)))
            .tooltip(crate::widgets::tooltip::tip(tr("Move to the Trash")))
            .child(crate::widgets::icons::line("delete-02", 12., c(p.text)))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.skin_forget(&target, false);
                cx.notify();
            }))
    }

    /// The capes shelf: no cape, then the capes the account owns, and what keeps them from being
    /// listed when something does.
    pub(super) fn cape_shelf(&self, chosen: Option<&CapePick>, cx: &mut Context<Self>) -> Div {
        let (list, problem) = self.cape_listing(cx);
        // No cape is a choice even while the account's capes can't be listed.
        let mut choices: Vec<(CapePick, String)> = vec![(CapePick::None, tr("No cape").into())];
        choices.extend(
            list.iter()
                .map(|cape| (CapePick::Minecraft(cape.id.clone()), cape.alias.clone())),
        );
        let mut tiles = div().flex().flex_wrap().gap(px(8.));
        for (cape, label) in choices {
            let picture = self.cape_picture(&cape);
            let id = SharedString::from(match &cape {
                CapePick::None => "cape-none".to_string(),
                CapePick::Minecraft(id) => format!("cape-{id}"),
            });
            let on = chosen == Some(&cape);
            tiles = tiles.child(self.tile(id, picture, label.into(), None, on).on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    let cape = cape.clone();
                    this.choose(|edit| edit.cape = Some(cape));
                    cx.notify();
                }),
            ));
        }
        div()
            .pt(px(12.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(Self::section(
                crate::i18n::tr_key("Capes"),
                crate::i18n::tr_key("From your Microsoft account"),
            ))
            .child(tiles)
            .when_some(problem, |d, problem| d.child(problem))
    }

    /// The capes the account owns, and what keeps them from being listed, if anything does.
    fn cape_listing(&self, cx: &mut Context<Self>) -> (Vec<Cape>, Option<Div>) {
        match &self.skins.profile {
            None => (
                Vec::new(),
                Some(crate::settings::hint(tr("Looking up your capes…"))),
            ),
            Some(Err(_)) if self.skins.reading.is_some() => (
                Vec::new(),
                Some(crate::settings::hint(tr("Looking up your capes…"))),
            ),
            Some(Err(why)) => (Vec::new(), Some(self.cape_problem(why, cx))),
            Some(Ok(profile)) => (profile.capes.clone(), None),
        }
    }

    /// Why the capes can't be listed, with the action that helps: sign in again, or try again.
    fn cape_problem(&self, why: &str, cx: &mut Context<Self>) -> Div {
        let needs_sign_in = self.look_account().is_some_and(|a| {
            self.auth_status
                .get(&a.uuid)
                .is_some_and(|s| s.state == crate::account::session::State::SignInRequired)
        });
        let action = if needs_sign_in {
            secondary("capes-sign-in", tr("Sign in again")).on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    if let Some(account) = this.look_account() {
                        this.re_sign_in(&account.uuid);
                    }
                    cx.notify();
                },
            ))
        } else {
            secondary("capes-retry", tr("Try again")).on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    if let Some(account) = this.look_account() {
                        this.profile_read(&account);
                    }
                    cx.notify();
                },
            ))
        };
        // Derived from the capes that can't be read: hidden for this text, with Try again or
        // Sign in again left on its own.
        let text: SharedString = why.to_owned().into();
        let notice = (!self.ui.dismissed.hides("capes-problem", &text)).then(|| {
            let hidden = text.clone();
            dismissible(
                Tone::Danger,
                text,
                None,
                "capes-problem-dismiss",
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.ui.dismissed.hide("capes-problem", hidden.clone());
                    cx.notify();
                }),
            )
        });
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(12.))
            .children(notice)
            .child(action)
    }

    /// A cape's picture: its front, or for no cape a dashed outline of where one would hang.
    fn cape_picture(&self, cape: &CapePick) -> AnyElement {
        let p = palette();
        let face = self.cape_texture(cape).map(|(key, texture)| {
            let front = player_model::cape_front(&texture);
            let image = self
                .skins
                .baked
                .borrow_mut()
                .entry((format!("{key}:front:{CAPE_W}"), self.scale.to_bits()))
                .or_insert_with(|| {
                    art::bake(
                        &front.texels,
                        front.w,
                        front.h,
                        CAPE_W / front.w as f32,
                        self.scale,
                    )
                })
                .clone();
            img(image).w(px(CAPE_W)).h(px(CAPE_H))
        });
        match face {
            Some(face) => face.into_any_element(),
            None if *cape == CapePick::None => div()
                .w(px(CAPE_W))
                .h(px(CAPE_H))
                .rounded(crate::tokens::r(crate::tokens::R_BAR))
                .border_1()
                .border_dashed()
                .border_color(p.input_edge())
                .into_any_element(),
            // A cape whose picture hasn't come yet: the field's fill where it will be.
            None => div()
                .w(px(CAPE_W))
                .h(px(CAPE_H))
                .rounded(crate::tokens::r(crate::tokens::R_BAR))
                .bg(rgb(p.field))
                .into_any_element(),
        }
    }
}

/// A skin's arms, in a word for its tile's caption.
pub(in super::super) fn arms_word(slim: bool) -> SharedString {
    if slim {
        tr("Slim").into()
    } else {
        tr("Classic").into()
    }
}
