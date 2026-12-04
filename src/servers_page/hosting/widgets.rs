//! The hosting page's small controls, labels and rows.
use super::*;
use crate::widgets::button::{button, Look, Size, Style};
use crate::widgets::field::field_box;

/// A heading inside a section, as the section's own title is drawn but over part of it:
/// "Online now", "Who may join", "Console". `text` is already in the player's language.
pub(super) fn sub_head(text: &str) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(52.))
        .mt(px(6.))
        .text_size(px(17.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(palette().text))
        .child(crate::selectable::selectable(text.to_string()))
}

/// Rows one under another, each with a hairline over it: the page is flat, so a list of rows
/// is drawn on the page itself rather than in a card.
pub(super) fn rows(items: Vec<Div>) -> Div {
    let mut list = div().flex().flex_col();
    for row in items {
        list = list.child(
            row.py(px(12.))
                .border_t_1()
                .border_color(rgb(palette().divider)),
        );
    }
    list
}

/// A quiet line in place of a list that has nothing in it, on the list's hairline.
pub(super) fn flat_note(text: impl Into<SharedString>) -> Div {
    div()
        .py(px(12.))
        .border_t_1()
        .border_color(rgb(palette().divider))
        .child(hint(text))
}

/// One fact of the Overview: its name on the left, in a column as wide as `name_width`, and its
/// value beside it, 40 px tall with a hairline over it. The value may wrap onto a second line
/// (the address's network choice does at a narrow window), so the height is a minimum.
pub(super) fn fact(name: impl Into<SharedString>, value: impl IntoElement, name_width: f32) -> Div {
    let p = palette();
    div()
        .flex()
        .items_center()
        .min_h(px(40.))
        .py(px(4.))
        .gap(px(12.))
        .border_t_1()
        .border_color(rgb(p.divider))
        .text_size(px(tokens::LABEL))
        .child(
            div()
                .flex_none()
                .w(px(name_width))
                .text_color(rgb(p.muted))
                .child(crate::selectable::selectable(name.into())),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(px(14.))
                .gap_y(px(6.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(p.text))
                .child(value),
        )
}

/// "Copy" in the accent, as a link beside an address: it copies `text` and says Copied for a
/// moment, as the other copy buttons do, with no toast.
pub(super) fn copy_link(id: &'static str, text: String) -> Stateful<Div> {
    let key: SharedString = format!("{id}:{text}").into();
    let copied = crate::widgets::copies::copied(&key).is_some();
    let p = palette();
    div()
        .id(id)
        .reach()
        .flex_none()
        .px(px(2.))
        .text_size(px(tokens::SMALL))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(if copied { p.success } else { p.accent_ink }))
        .cursor_pointer()
        .hover(|s| s.underline())
        .child(tr(if copied { "Copied" } else { "Copy" }))
        .on_click(move |_, window, cx| {
            crate::selectable::clipboard::copy_quietly(
                cx,
                gpui::ClipboardItem::new_string(text.clone()),
            );
            crate::widgets::copies::note_copy(key.clone(), window, cx);
        })
}

pub(super) fn dot(color: u32) -> Div {
    div()
        .flex_none()
        .size(px(8.))
        .rounded(crate::tokens::r(crate::tokens::R_SMALL))
        .bg(rgb(color))
}

/// Why Start is off for a server that isn't running, or None when it can start. Only a server
/// the engine reported stopped may start: an unknown status (not polled yet, or a failed poll)
/// may be a server started elsewhere, which Start would claim as this launcher's.
pub(super) fn start_off_reason(status: &Status, idle: bool) -> Option<&'static str> {
    if !idle {
        Some(crate::i18n::tr_key(
            "Wait for the current operation to finish.",
        ))
    } else if status.phase == "stopped" {
        None
    } else {
        Some(crate::i18n::tr_key(
            "Start is off until the server's status can be read.",
        ))
    }
}

/// A line that says something happened, with what can be done about it: edged with a hairline
/// on the page, no fill, the dot giving its tone.
pub(super) fn notice(color: u32, text: impl Into<SharedString>, actions: Div) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(14.))
        .py(px(10.))
        .rounded(crate::tokens::r(crate::tokens::R_CONTROL))
        .border_1()
        .border_color(rgb(palette().divider))
        .child(dot(color))
        .child(div().flex_1().min_w_0().child(text.into()))
        .child(actions.flex_none().flex().items_center().gap(px(6.)))
}

/// One choice among `options`, as chips. The group is one Tab stop with the ring around it, and
/// the arrow keys move the choice within it.
pub(super) fn chip_group(
    id: &'static str,
    options: &[(&'static str, &'static str)],
    current: &str,
    cx: &mut Context<Launcher>,
    set: impl Fn(&mut Launcher, &'static str) + Clone + 'static,
) -> Div {
    let chips: Vec<(usize, SharedString)> = options
        .iter()
        .enumerate()
        .map(|(n, &(_, name))| (n, tr(name).into()))
        .collect();
    let at = options
        .iter()
        .position(|&(value, _)| value == current)
        .unwrap_or(0);
    let values: Vec<&'static str> = options.iter().map(|&(value, _)| value).collect();
    let this = cx.entity();
    div().flex().child(choices(id, &chips, at, move |n, _, cx| {
        let set = set.clone();
        let value = values[n];
        this.update(cx, |this, cx| {
            set(this, value);
            cx.notify();
        })
    }))
}

impl Launcher {
    /// A text field of the Servers page, drawn in the plain field frame.
    pub(super) fn host_field(
        &mut self,
        f: Field,
        placeholder: &'static str,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let focused = self.servers.has_focus(f);
        let invalid = self.servers.invalid.is_some_and(|(g, _)| g == f);
        let base = field_box(focused, invalid).text_size(px(tokens::LABEL));
        self.field_on(f, placeholder, width, base, cx)
    }

    /// A plain button of the Servers page.
    pub(super) fn host_button(
        &self,
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
        enabled: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        self.host_action(Style::Secondary, id, text, enabled, cx, action)
    }

    /// The main action of a Servers page view: the accent fill.
    pub(super) fn host_primary(
        &self,
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
        enabled: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        self.host_action(Style::Primary, id, text, enabled, cx, action)
    }

    /// A Medium button in `style`. Disabled, it is faded and takes no click; enabled, a click
    /// runs `action` and redraws.
    pub(super) fn host_action(
        &self,
        style: Style,
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
        enabled: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        let id: ElementId = id.into();
        let look = Look::new(style, Size::Medium).disabled(!enabled);
        let b = button(id.to_string(), text, look);
        if enabled {
            b.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                action(this, cx);
                cx.notify();
            }))
        } else {
            b
        }
    }

    /// − value + for a number setting within `range`.
    pub(super) fn host_stepper(
        &self,
        key: &'static str,
        range: std::ops::RangeInclusive<i64>,
        cx: &mut Context<Self>,
    ) -> Div {
        let (section, field) = key.split_once('.').unwrap_or_default();
        let value: i64 = self.servers.shown(section, field).parse().unwrap_or(0);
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
            .child(step("less", "−", value - 1, cx))
            .child(
                div()
                    .w(px(36.))
                    .flex()
                    .justify_center()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(value.to_string()),
            )
            .child(step("more", "+", value + 1, cx))
    }

    pub(super) fn host_choice(
        &self,
        key: &'static str,
        options: &[(&'static str, &'static str)],
        cx: &mut Context<Self>,
    ) -> Div {
        let (section, field) = key.split_once('.').unwrap_or_default();
        let current = self.servers.shown(section, field);
        chip_group(key, options, &current, cx, move |this, value| {
            this.set_setting(key, value.to_string())
        })
    }

    pub(super) fn host_person(name: String, about: Option<String>, face: Div, actions: Div) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(face)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(crate::selectable::selectable(name)),
                    )
                    .children(about.map(hint)),
            )
            .child(actions.flex_none().flex().items_center().gap(px(6.)))
    }
}
