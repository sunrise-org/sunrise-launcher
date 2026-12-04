//! The profile menu's Sunrise Extras: one row, and the switches in a submenu beside the menu.
use super::*;

impl Launcher {
    /// The profile menu's Sunrise Extras, as the profile's build stages them: a row, and the
    /// switches in a submenu beside the menu while it is open, or why there are none.
    pub(super) fn extras_section(
        &self,
        instance: &instances::Instance,
        home: &std::path::Path,
        place: &Place,
        cx: &mut Context<Self>,
    ) -> (AnyElement, Option<AnyElement>) {
        let tag = self.version_of(instance);
        let resolved = tag
            .map(|tag| backend::builtins::resolve(&backend::version_dir(tag), home))
            .unwrap_or_default();
        if let Some(error) = resolved.error {
            return (extras_error(error, cx).into_any_element(), None);
        }
        if resolved.extras.is_empty() {
            let why = if tag.is_some() {
                tr("This build has no extras")
            } else {
                tr("Install a build first")
            };
            return (extras_placeholder(why).into_any_element(), None);
        }
        let open = self.ui.sheets.build_sub.extras;
        let on = resolved.extras.iter().filter(|row| row.enabled).count();
        let row = extras_row(on, resolved.extras.len(), open, cx);
        let submenu = open.then(|| self.extras_submenu(resolved.extras, home, place, cx));
        (row.into_any_element(), submenu)
    }

    /// The pointer is on the Extras row: its submenu is open.
    fn extras_row_enter(&mut self, cx: &mut Context<Self>) {
        let sub = &mut self.ui.sheets.build_sub;
        sub.extras_row = true;
        if !sub.extras {
            sub.extras = true;
            cx.notify();
        }
    }

    /// The pointer left the Extras row.
    fn extras_row_left(&mut self, cx: &mut Context<Self>) {
        self.ui.sheets.build_sub.extras_row = false;
        self.build_sub_wait_to_close(cx);
    }

    /// The pointer is on another row of the menu: the extras submenu goes at once.
    fn extras_close_now(&mut self, cx: &mut Context<Self>) {
        let sub = &mut self.ui.sheets.build_sub;
        sub.extras_row = false;
        if std::mem::take(&mut sub.extras) {
            cx.notify();
        }
    }

    /// The keyboard asked for the extras: they open and the first one takes the focus.
    fn extras_open_by_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.extras_row_enter(cx);
        let back = window.focused(cx);
        let first = cx.focus_handle();
        let sub = &mut self.ui.sheets.build_sub;
        sub.back = back;
        sub.first.get_or_insert(first);
        sub.want_first.set(true);
        cx.notify();
    }

    /// The extras' switches in a card beside the menu, opposite the Extras row: to its right,
    /// or to its left when there is no room.
    fn extras_submenu(
        &self,
        rows: Vec<backend::builtins::ExtraRow>,
        home: &std::path::Path,
        place: &Place,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let high = (rows.len() as f32 * (ROW_HEIGHT + 1.) + 10.).min(SUB_MAX);
        let (at, at_left, slide) = submenu::sub_position(place, 0, high);
        let (first, want_first) = (
            self.ui.sheets.build_sub.first.clone(),
            self.ui.sheets.build_sub.want_first.clone(),
        );
        let mut list = div()
            .id("alt-extras-list")
            .flex()
            .flex_col()
            .gap(px(1.))
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&crate::widgets::scrolls::scrolls("profile-extras"))
            .on_key_down(cx.listener(|this, ev: &gpui::KeyDownEvent, window, cx| {
                match ev.keystroke.key.as_str() {
                    "left" | "escape" => this.build_sub_back(window, cx),
                    "down" => window.focus_next(cx),
                    "up" => window.focus_prev(cx),
                    _ => return,
                }
                cx.stop_propagation();
            }));
        for (index, row) in rows.into_iter().enumerate() {
            let mut item = extras_item(index, row, home, cx);
            if index == 0 {
                item = item.when_some(first.clone(), |d, handle| {
                    d.child(claim_first(want_first.clone(), handle.clone()))
                        .track_focus(&handle)
                });
            }
            list = list.child(item);
        }
        menu_card()
            .id("alt-extras-sub")
            .absolute()
            .w(px(SUB_WIDTH))
            .max_h(px(SUB_MAX))
            .child(list)
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.ui.sheets.build_sub.over = *hovered;
                if !*hovered {
                    this.build_sub_wait_to_close(cx);
                }
            }))
            .with_animation(
                "alt-extras-sub-in",
                crate::motion::eased(sunrise_launcher_theme::QUICK),
                move |d, t| {
                    d.opacity(t)
                        .top(px(at))
                        .left(px(at_left + slide * (1. - t)))
                },
            )
            .into_any_element()
    }
}

fn extras_header() -> Div {
    div()
        .flex_none()
        .min_h(px(32.))
        .py(px(4.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(10.))
        .text_size(px(tokens::LABEL))
        .text_color(rgb(palette().text))
        .child(div().flex_none().child(crate::mark(15.)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(tr("Sunrise Extras")),
        )
}

/// Sunrise Extras' switch, shown off and dim when the selected build has no staged built-ins,
/// with `why` under its name.
fn extras_placeholder(why: &str) -> Div {
    let name = div().flex_1().min_w_0().flex().flex_col();
    div()
        .min_h(px(32.))
        .py(px(4.))
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(10.))
        .text_size(px(tokens::LABEL))
        .child(div().flex_none().opacity(0.55).child(crate::mark(15.)))
        .child(
            name.child(div().opacity(0.55).truncate().child(tr("Sunrise Extras")))
                .child(
                    div()
                        .text_size(px(tokens::CAPTION))
                        .text_color(rgb(palette().muted))
                        .child(why.to_owned()),
                ),
        )
        .child(div().opacity(0.55).child(extra_switch_pill(false, true)))
}

fn extras_error(error: String, cx: &mut Context<Launcher>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(extras_header())
        .child(
            div()
                .px(px(10.))
                .pb(px(4.))
                .child(build_menu_error(error, |whole| {
                    secondary("alt-extras-error-details", tr("Details")).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.open_notice(whole.clone(), None);
                            cx.notify();
                        },
                    ))
                })),
        )
}

fn extra_switch_pill(on: bool, locked: bool) -> Div {
    let p = palette();
    let knob = div()
        .size(px(12.))
        .rounded_full()
        .bg(rgb(if on { p.accent_on } else { p.muted }));
    div()
        .flex_none()
        .w(px(28.))
        .h(px(16.))
        .flex()
        .items_center()
        .rounded_full()
        .when(on, |d| d.px(px(2.)).justify_end().bg(rgb(p.accent)))
        .when(!on, |d| {
            d.px(px(1.))
                .justify_start()
                .border_1()
                .border_color(rgb(p.line))
        })
        .when(locked, |d| d.opacity(0.5))
        .child(knob)
}

/// The profile menu's one Sunrise Extras row: how many are on, and the arrow of a row that opens
/// a submenu, which opens with the pointer or the Right key.
fn extras_row(on: usize, total: usize, open: bool, cx: &mut Context<Launcher>) -> Stateful<Div> {
    let p = palette();
    div()
        .id("alt-profile-extras-row")
        .reach()
        .h(px(ROW_HEIGHT))
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(10.))
        .rounded(crate::tokens::r(crate::tokens::R_SMALL))
        .cursor_pointer()
        .when(open, |d| d.bg(rgb(p.hover)))
        .hover(move |d| d.bg(rgb(p.hover)))
        .text_size(px(tokens::LABEL))
        .child(div().flex_none().child(crate::mark(15.)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(tr("Sunrise Extras")),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(tokens::SMALL))
                .text_color(rgb(p.muted))
                .child(trf(
                    "{on} of {total} on",
                    &[("on", &on.to_string()), ("total", &total.to_string())],
                )),
        )
        .child(crate::widgets::icons::line(
            "arrow-right-01",
            14.,
            rgb(if open { p.text } else { p.muted }).into(),
        ))
        .on_click(cx.listener(|this, ev: &ClickEvent, window, cx| {
            if ev.is_keyboard() {
                this.extras_open_by_key(window, cx);
            } else {
                this.extras_row_enter(cx);
            }
            cx.notify();
        }))
        .on_key_down(cx.listener(|this, ev: &gpui::KeyDownEvent, window, cx| {
            match ev.keystroke.key.as_str() {
                "right" => this.extras_open_by_key(window, cx),
                "down" => window.focus_next(cx),
                "up" => window.focus_prev(cx),
                _ => return,
            }
            cx.stop_propagation();
        }))
        .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
            if *hovered {
                this.extras_row_enter(cx);
            } else {
                this.extras_row_left(cx);
            }
        }))
}

/// One extra's row in the submenu: its name and switch, its description in the tooltip.
fn extras_item(
    index: usize,
    row: backend::builtins::ExtraRow,
    home: &std::path::Path,
    cx: &mut Context<Launcher>,
) -> Stateful<Div> {
    let p = palette();
    let locked = !row.required_by.is_empty();
    let subtitle = if locked {
        Some(trf(
            "Required by {mods}",
            &[("mods", &row.required_by.join(", "))],
        ))
    } else {
        row.description.clone()
    };
    let mut item = div()
        .id(("alt-extra", index))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(ROW_HEIGHT))
        .px(px(8.))
        .rounded(crate::tokens::r(crate::tokens::R_SMALL))
        .text_size(px(tokens::LABEL))
        .text_color(rgb(p.text))
        .child(div().flex_1().min_w_0().truncate().child(row.name))
        .child(extra_switch_pill(row.enabled, locked));
    if let Some(text) = subtitle {
        item = item.tooltip(crate::widgets::tooltip::tip(text));
    }
    if locked {
        return item.cursor_default();
    }
    let row_home = home.to_owned();
    let row_id = row.id;
    let next = !row.enabled;
    item.reach()
        .cursor_pointer()
        .hover(move |d| d.bg(rgb(p.hover)))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            if let Err(err) = backend::builtins::set_enabled(&row_home, &row_id, next) {
                this.open_notice(err.to_string(), None);
            } else {
                this.mods_refresh();
            }
            cx.notify();
        }))
}

/// Another row of the profile menu under the pointer closes the extras at once.
pub(super) fn extras_away(
    cx: &mut Context<Launcher>,
) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
    let view = cx.weak_entity();
    move |hovered: &bool, _: &mut Window, cx: &mut App| {
        if *hovered {
            let _ = view.update(cx, |this, cx| this.extras_close_now(cx));
        }
    }
}
