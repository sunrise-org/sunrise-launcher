//! The Settings section's pieces: a group's heading, a setting's row with its "After restart"
//! tag, and the switches and steppers for settings that may be missing from server.toml.
use super::*;
use crate::widgets::chip::{tag, Kind};

/// A group's heading over its rows: small capitals, quiet, as the board draws "SERVER".
pub(in crate::servers_page::hosting) fn group_head(text: &str) -> Div {
    div()
        .mt(px(24.))
        .mb(px(2.))
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(palette().muted))
        .child(crate::selectable::selectable(text.to_uppercase()))
}

/// Rows one under another, each with a hairline under it.
pub(in crate::servers_page::hosting) fn group(items: Vec<Div>) -> Div {
    let mut list = div().flex().flex_col();
    for row in items {
        list = list.child(row.border_b_1().border_color(rgb(palette().divider)));
    }
    list
}

/// One setting: its name (and "After restart" while a saved change waits for one), a quiet line
/// about it, and its control on the right. The control goes under the words when the pane is
/// too narrow for both.
pub(in crate::servers_page::hosting) fn setting_row(
    title: impl Into<SharedString>,
    after_restart: bool,
    about: impl Into<SharedString>,
    control: Div,
) -> Div {
    let about: SharedString = about.into();
    let name = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .child(crate::selectable::selectable(title.into())),
        )
        .when(after_restart, |d| {
            d.child(tag(tr("After restart"), Kind::Neutral))
        });
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .min_h(px(62.))
        .py(px(10.))
        .gap_x(px(20.))
        .gap_y(px(10.))
        .child(
            div()
                .flex_1()
                .min_w(px(160.))
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(name)
                .when(!about.is_empty(), |d| d.child(hint(about))),
        )
        .child(control.flex_none().flex().items_center())
}

impl Launcher {
    /// A setting as shown, or `default` when server.toml doesn't set it: `[properties]` lists
    /// only the vanilla keys someone changed.
    pub(in crate::servers_page::hosting) fn shown_or(&self, key: &str, default: &str) -> String {
        let (section, field) = key.split_once('.').unwrap_or((key, ""));
        let value = self.servers.shown(section, field);
        if value.is_empty() {
            default.to_string()
        } else {
            value
        }
    }

    /// Whether the open server saved a change to `key` that waits for a restart.
    pub(in crate::servers_page::hosting) fn waits_for_restart(&self, key: &str) -> bool {
        self.servers
            .open
            .as_ref()
            .and_then(|dir| self.servers.settings_outcomes.get(dir))
            .is_some_and(|outcome| outcome.restart.contains(key))
    }

    /// A row for an on/off setting kept in server.toml, `default` when it isn't set there.
    pub(in crate::servers_page::hosting) fn switch_row(
        &self,
        title: &'static str,
        about: impl Into<SharedString>,
        key: &'static str,
        default: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let on = self.shown_or(key, if default { "true" } else { "false" }) == "true";
        let control = switch(SharedString::from(format!("host-{key}")), on).on_click(cx.listener(
            move |this, _: &ClickEvent, _, cx| {
                this.set_setting(key, (!on).to_string());
                cx.notify();
            },
        ));
        setting_row(
            tr(title),
            self.waits_for_restart(key),
            about,
            div().child(control),
        )
    }

    /// − value + for a number setting within `range`, `default` when server.toml doesn't set it.
    pub(in crate::servers_page::hosting) fn stepper_or(
        &self,
        key: &'static str,
        default: i64,
        range: std::ops::RangeInclusive<i64>,
        cx: &mut Context<Self>,
    ) -> Div {
        let value: i64 = self
            .shown_or(key, &default.to_string())
            .parse()
            .unwrap_or(default);
        let step = |id: &'static str, sign: &'static str, to: i64, cx: &mut Context<Self>| {
            self.host_button(
                SharedString::from(format!("{key}-{id}")),
                sign,
                range.contains(&to),
                cx,
                move |this, _| this.set_setting(key, to.to_string()),
            )
            .w(px(32.))
            .px(px(0.))
        };
        div()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(step("less", "−", value - 1, cx))
            .child(
                div()
                    .w(px(44.))
                    .flex()
                    .justify_center()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(crate::selectable::selectable(value.to_string())),
            )
            .child(step("more", "+", value + 1, cx))
    }
}
