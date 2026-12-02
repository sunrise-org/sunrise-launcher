//! The stage across the top of the page: the theme's banner behind the player, the look's name
//! and what it is at the bottom left, and its arms, cape and Save at the bottom right.
use super::*;
use crate::widgets::button::{button, primary, Look, Size, Style};
use crate::widgets::choice::compact_choices;
use crate::widgets::dropdown::{Dropdown, Item};

/// The controls' column at the stage's right.
const CONTROLS_W: f32 = 220.;
/// Where the name stands in from the stage's left edge.
const NAME_LEFT: f32 = 32.;

impl Launcher {
    /// The stage for the chosen look: its preview, name and controls.
    pub(super) fn look_stage(
        &mut self,
        skin: &SkinPick,
        slim: bool,
        cape: Option<&CapePick>,
        preview: Div,
        cx: &mut Context<Self>,
    ) -> Div {
        let name = name_block(self.skin_name(skin), self.look_about(slim, cape));
        let controls = self.stage_controls(slim, cape, cx);
        self.stage(Some(preview), name, controls)
    }

    /// The stage of the offline developer view: the game's offline look, and why it can't be
    /// changed here where the controls would be.
    pub(super) fn offline_stage(&self, skin: &SkinPick, preview: Option<Div>) -> Div {
        let name = name_block(self.skin_name(skin), String::new());
        let why = div().child(crate::settings::hint(tr(
            "Offline developer session: skins and capes can't be changed here.",
        )));
        self.stage(preview, name, why)
    }

    /// The stage itself, as tall as the window leaves it. On a wide page the player stands in
    /// the middle, the name at the bottom left and the controls at the bottom right; on a narrow
    /// one the player stands at the left with the name and the controls beside it. Nothing clips
    /// it, so the cape menu can hang below it over the shelves.
    fn stage(&self, preview: Option<Div>, name: Div, controls: Div) -> Div {
        let base = div()
            .relative()
            .flex_none()
            .w_full()
            .h(px(self.stage_height()))
            .border_b_1()
            .border_color(palette().rule())
            .children(self.banner_design());
        if self.skins_narrow() {
            let beside = div()
                .flex_1()
                .min_w_0()
                .pb(px(24.))
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(name)
                .child(controls.w_full().max_w(px(CONTROLS_W)));
            return base.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_end()
                    .gap(px(20.))
                    .px(px(SHELF_PAD))
                    .pb(px(4.))
                    .children(preview)
                    .child(beside),
            );
        }
        // The name has the room left of the player, less its margins.
        let stage_w = self.content_width() + 48.;
        let name_w = ((stage_w - self.preview_size().0) / 2. - NAME_LEFT - 16.).max(120.);
        base.child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(4.))
                .flex()
                .justify_center()
                .children(preview),
        )
        .child(
            name.absolute()
                .left(px(NAME_LEFT))
                .bottom(px(28.))
                .max_w(px(name_w)),
        )
        .child(
            controls
                .absolute()
                .right(px(SHELF_PAD))
                .bottom(px(24.))
                .w(px(CONTROLS_W)),
        )
    }

    /// The muted line under the look's name: whether it is worn, its arms and its cape.
    fn look_about(&self, slim: bool, cape: Option<&CapePick>) -> String {
        let state = if self.skins.saving.is_some() || self.skins.recording > 0 {
            tr("Saving…")
        } else if self.skins.edit.is_empty() {
            tr("Worn now")
        } else {
            tr("Not saved yet")
        };
        let arms = if slim {
            tr("Slim arms")
        } else {
            tr("Classic arms")
        };
        let mut parts = vec![state.to_string(), arms.to_string()];
        // The cape is left out while it is unknown (the profile still being read).
        match cape {
            Some(CapePick::None) => parts.push(tr("No cape").to_string()),
            Some(CapePick::Minecraft(id)) => parts.extend(self.cape_alias(id)),
            None => {}
        }
        parts.join(" · ")
    }

    /// The name the account gives cape `id`, once its profile has been read.
    fn cape_alias(&self, id: &str) -> Option<String> {
        match &self.skins.profile {
            Some(Ok(profile)) => profile
                .capes
                .iter()
                .find(|c| c.id == id)
                .map(|c| c.alias.clone()),
            _ => None,
        }
    }

    /// The column at the stage's right: the arms, the cape and Save.
    fn stage_controls(
        &mut self,
        slim: bool,
        cape: Option<&CapePick>,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(control_label(tr("Arms")))
            .child(self.arms_choice(slim, cx))
            .child(control_label(tr("Cape")).mt(px(4.)))
            .child(self.cape_menu(cape, cx))
            .child(self.save_row(cx).mt(px(6.)))
    }

    /// The arms the skin is drawn for: classic (like Steve) or slim (like Alex), named as the
    /// official launcher names them. Only an edit: the saved skin takes these arms once it is
    /// worn with them. The bar before each word is the arm's width as the game draws it: 4
    /// pixels wide, 3 slim.
    fn arms_choice(&self, slim: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let this = cx.entity();
        let arms: [(bool, SharedString, Option<f32>); 2] = [
            (false, tr("Classic").into(), Some(4.)),
            (true, tr("Slim").into(), Some(3.)),
        ];
        compact_choices("skins-model", &arms, slim, move |wanted, _, cx| {
            this.update(cx, |this, cx| {
                this.choose(|edit| edit.slim = Some(wanted));
                cx.notify();
            });
        })
    }

    /// The cape, as a menu: no cape, or one of the capes the account owns. The same choice as
    /// the Capes shelf, for when the shelves are scrolled out of view.
    fn cape_menu(&self, cape: Option<&CapePick>, cx: &mut Context<Self>) -> Div {
        let owned: Vec<(String, String)> = match &self.skins.profile {
            Some(Ok(profile)) => profile
                .capes
                .iter()
                .map(|c| (c.id.clone(), c.alias.clone()))
                .collect(),
            _ => Vec::new(),
        };
        let mut picks = vec![CapePick::None];
        let mut items = vec![Item::new(tr("No cape")).current(cape == Some(&CapePick::None))];
        for (id, alias) in owned {
            let pick = CapePick::Minecraft(id);
            items.push(Item::new(alias).current(cape == Some(&pick)));
            picks.push(pick);
        }
        let this = cx.entity();
        let closer = cx.entity();
        let picker = cx.entity();
        Dropdown::new("skins-cape", items, self.skins.cape_menu)
            .fill()
            .on_toggle(move |_, cx| {
                this.update(cx, |this, cx| {
                    let was = this.skins.cape_menu;
                    this.close_menus();
                    this.skins.cape_menu = !was;
                    cx.notify();
                })
            })
            .on_close(move |_, cx| {
                closer.update(cx, |this, cx| {
                    this.skins.close_menu();
                    cx.notify();
                })
            })
            .on_pick(move |n, _, cx| {
                picker.update(cx, |this, cx| {
                    if let Some(pick) = picks.get(n).cloned() {
                        this.choose(|edit| edit.cape = Some(pick));
                    }
                    cx.notify();
                })
            })
            .build()
    }

    /// Save, across the column, with Undo beside it while there is something to undo. A Save
    /// also waits while what an earlier one confirmed is being recorded.
    fn save_row(&mut self, cx: &mut Context<Self>) -> Div {
        let p = palette();
        let changed = !self.skins.edit.is_empty();
        let saving = self.skins.saving.is_some() || self.skins.recording > 0;
        let save = primary(
            "skins-save",
            if saving { tr("Saving…") } else { tr("Save") },
        )
        .flex_1()
        .when(!changed || saving, |d| d.opacity(0.5).cursor_default())
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.look_save();
            cx.notify();
        }));
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .when(changed && !saving, |d| {
                d.child(
                    button(
                        "skins-undo",
                        tr("Undo"),
                        Look::new(Style::Ghost, Size::Medium),
                    )
                    .text_color(rgb(p.muted))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.skins.edit = Edit::default();
                        this.skins.said.clear();
                        cx.notify();
                    })),
                )
            })
            .child(save)
    }
}

/// The look's name, large, with the muted line under it when there is one.
fn name_block(name: String, about: String) -> Div {
    let p = palette();
    div()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .truncate()
                .text_size(px(30.))
                .line_height(px(36.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.text))
                .child(SharedString::from(name)),
        )
        .when(!about.is_empty(), |d| {
            d.child(
                div()
                    .truncate()
                    .text_size(px(tokens::LABEL))
                    .text_color(rgb(p.muted))
                    .child(SharedString::from(about)),
            )
        })
}

/// A small label over one of the stage's controls.
fn control_label(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(tokens::CAPTION))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(palette().muted))
        .child(text.into())
}
