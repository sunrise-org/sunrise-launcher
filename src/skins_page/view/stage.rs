//! The stage across the top of the page: the theme's banner behind the player, the look's name
//! at the bottom left, and its arms and Save on a plate at the bottom right. The cape is picked
//! on the Capes shelf below.
use super::*;
use crate::widgets::button::{button_working, Look, Size, Style};
use crate::widgets::choice::wide_choices;

/// The controls' plate at the stage's right.
const CONTROLS_W: f32 = 240.;
/// Where the name stands in from the stage's left edge.
const NAME_LEFT: f32 = 32.;

impl Launcher {
    /// The stage for the chosen look: its preview, name and controls.
    pub(super) fn look_stage(
        &mut self,
        skin: &SkinPick,
        slim: bool,
        preview: Div,
        cx: &mut Context<Self>,
    ) -> Div {
        let name = name_block(self.skin_name(skin));
        let controls = self.stage_controls(slim, cx);
        self.stage(Some(preview), name, controls)
    }

    /// The stage of the offline developer view: the game's offline look, and why it can't be
    /// changed here where the controls would be.
    pub(super) fn offline_stage(&self, skin: &SkinPick, preview: Option<Div>) -> Div {
        let name = name_block(self.skin_name(skin));
        let why = div().child(crate::settings::hint(tr(
            "Offline developer session: skins and capes can't be changed here.",
        )));
        self.stage(preview, name, why)
    }

    /// The stage itself, as tall as the window leaves it. On a wide page the player stands in
    /// the middle, the name at the bottom left and the controls at the bottom right; on a narrow
    /// one the player stands at the left with the name and the controls beside it.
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

    /// The plate at the stage's right: the arms and Save. A solid plate, so it reads over any
    /// banner.
    fn stage_controls(&mut self, slim: bool, cx: &mut Context<Self>) -> Div {
        let p = palette();
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(14.))
            .rounded(tokens::r(tokens::R_CARD))
            .border_1()
            .border_color(rgb(p.line))
            .bg(rgb(p.raised))
            .shadow_lg()
            .child(control_label(tr("Arms")))
            .child(self.arms_choice(slim, cx))
            .child(self.save_button(cx).mt(px(4.)))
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
        wide_choices("skins-model", &arms, slim, move |wanted, _, cx| {
            this.update(cx, |this, cx| {
                this.choose(|edit| edit.slim = Some(wanted));
                cx.notify();
            });
        })
    }

    /// Save, across the plate: Saved while there is nothing to save, Saving… while a Save (or
    /// the recording of what an earlier one confirmed) is under way.
    fn save_button(&mut self, cx: &mut Context<Self>) -> Stateful<Div> {
        let changed = !self.skins.edit.is_empty();
        let saving = self.skins.saving.is_some() || self.skins.recording > 0;
        let label = if changed { tr("Save") } else { tr("Saved") };
        // While it saves, "Saving…" turns in its place and takes no click.
        let look = Look::new(Style::Primary, Size::Medium)
            .working(saving)
            .disabled(!changed && !saving);
        button_working("skins-save", label, tr("Saving…"), look)
            .w_full()
            .when(changed && !saving, |d| {
                d.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.look_save();
                    cx.notify();
                }))
            })
    }
}

/// The look's name, large.
fn name_block(name: String) -> Div {
    let p = palette();
    div().min_w_0().flex().flex_col().child(
        div()
            .truncate()
            .text_size(px(30.))
            .line_height(px(36.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(p.text))
            .child(SharedString::from(name)),
    )
}

/// A small label over one of the stage's controls.
fn control_label(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(tokens::CAPTION))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(palette().muted))
        .child(text.into())
}
