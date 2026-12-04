//! The build menu's submenu: the builds of one channel, opened from its row by the pointer or
//! the keyboard, and the hover timing that keeps it open while the pointer crosses to it.
use super::*;

impl Launcher {
    /// The pointer is on `channel`'s row (which has builds to pick) or on its submenu: that
    /// submenu is open.
    pub(super) fn build_sub_enter(&mut self, channel: instances::Channel, cx: &mut Context<Self>) {
        let sub = &mut self.ui.sheets.build_sub;
        sub.row = Some(channel);
        if sub.open != Some(channel) {
            sub.open = Some(channel);
            cx.notify();
        }
    }

    /// The keyboard asked for `channel`'s builds: they open and the first one takes the focus.
    pub(super) fn build_sub_open_by_key(
        &mut self,
        channel: instances::Channel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.build_sub_enter(channel, cx);
        let back = window.focused(cx);
        let first = cx.focus_handle();
        let sub = &mut self.ui.sheets.build_sub;
        sub.back = back;
        sub.first.get_or_insert(first);
        sub.want_first.set(true);
        cx.notify();
    }

    /// Left or Escape in the submenu: it closes and the channel's row has the focus again.
    pub(super) fn build_sub_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let sub = &mut self.ui.sheets.build_sub;
        sub.open = None;
        sub.extras = false;
        sub.extras_row = false;
        if let Some(back) = sub.back.take() {
            window.focus(&back, cx);
        }
        cx.notify();
    }

    /// The pointer is on a row with nothing to pick from: any open submenu goes at once.
    pub(super) fn build_sub_close_now(
        &mut self,
        channel: instances::Channel,
        cx: &mut Context<Self>,
    ) {
        let sub = &mut self.ui.sheets.build_sub;
        sub.row = Some(channel);
        if sub.open.take().is_some() {
            cx.notify();
        }
    }

    /// The pointer left `channel`'s row.
    pub(super) fn build_sub_row_left(
        &mut self,
        channel: instances::Channel,
        cx: &mut Context<Self>,
    ) {
        let sub = &mut self.ui.sheets.build_sub;
        // Another row may already have been entered.
        if sub.row == Some(channel) {
            sub.row = None;
        }
        self.build_sub_wait_to_close(cx);
    }

    /// Closes the submenu after a short while, unless the pointer is on a row or on the submenu
    /// by then, so a path across the gap between them doesn't lose it.
    pub(super) fn build_sub_wait_to_close(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LEAVE_DELAY).await;
            let _ = this.update(cx, |this, cx| {
                let sub = &mut this.ui.sheets.build_sub;
                if sub.row.is_none() && !sub.extras_row && !sub.over {
                    let closed = sub.open.take().is_some() | std::mem::take(&mut sub.extras);
                    if closed {
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    /// `channel`'s builds to pin, newest first, in a card beside the menu: opposite the row it
    /// opens from, to its right, or to its left when there is no room.
    pub(super) fn build_submenu(
        &self,
        chooses: Chooses,
        facts: &Facts,
        channel: instances::Channel,
        index: usize,
        place: Place,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let p = palette();
        let pinned = facts.pinned.clone();
        // "Newest" heads the list: it follows the channel, so a long list never has to be read.
        let follows_this = pinned.is_none() && facts.channel == channel;
        let tags = self.profile_build_choices(channel);
        if tags.is_empty() {
            return None;
        }
        let high = ((tags.len() + 1) as f32 * (ROW_HEIGHT + 1.) + 15.).min(SUB_MAX);
        let (at, at_left, slide) = sub_position(&place, index, high);
        let mut list = div()
            .id("alt-build-sub-list")
            .flex()
            .flex_col()
            .gap(px(1.))
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&crate::widgets::scrolls::scrolls("build-sub"))
            .on_key_down(cx.listener(|this, ev: &gpui::KeyDownEvent, window, cx| {
                match ev.keystroke.key.as_str() {
                    "left" | "escape" => this.build_sub_back(window, cx),
                    "down" => window.focus_next(cx),
                    "up" => window.focus_prev(cx),
                    _ => return,
                }
                cx.stop_propagation();
            }));
        let (first, want_first) = (
            self.ui.sheets.build_sub.first.clone(),
            self.ui.sheets.build_sub.want_first.clone(),
        );
        list = list
            .child(
                div()
                    .id("alt-build-newest")
                    .when_some(first.clone(), |d, handle| {
                        d.child(claim_first(want_first.clone(), handle.clone()))
                            .track_focus(&handle)
                    })
                    .reach()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(ROW_HEIGHT))
                    .px(px(8.))
                    .rounded(crate::tokens::r(crate::tokens::R_SMALL))
                    .cursor_pointer()
                    .text_size(px(tokens::LABEL))
                    .text_color(rgb(p.text))
                    .when(follows_this, |d| d.bg(rgb(p.selected)))
                    .hover(move |d| d.bg(rgb(p.hover)))
                    .child(div().flex_1().min_w_0().truncate().child(tr("Newest")))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(tokens::SMALL))
                            .text_color(rgb(p.muted))
                            .child(tr("always")),
                    )
                    .children(
                        follows_this.then(|| {
                            crate::widgets::icons::line("tick-02", 16., rgb(p.accent).into())
                        }),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.build_picked(chooses, Pick::Follow(channel));
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .flex_none()
                    .h(px(1.))
                    .mx(px(6.))
                    .my(px(3.))
                    .bg(rgb(p.divider)),
            );
        for (n, tag) in tags.iter().enumerate() {
            let on = pinned.as_deref() == Some(tag.as_str());
            let pick = tag.clone();
            list =
                list.child(
                    div()
                        .id(gpui::ElementId::named_usize("alt-build-pin", n))
                        .reach()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .h(px(ROW_HEIGHT))
                        .px(px(8.))
                        .rounded(crate::tokens::r(crate::tokens::R_SMALL))
                        .cursor_pointer()
                        .text_size(px(tokens::LABEL))
                        .text_color(rgb(p.text))
                        .when(on, |d| d.bg(rgb(p.selected)))
                        .hover(move |d| d.bg(rgb(p.hover)))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(self.build_name_with_commit(tag)),
                        )
                        .children(self.build_age(tag).map(|age| {
                            div()
                                .flex_none()
                                .text_size(px(tokens::SMALL))
                                .text_color(rgb(p.muted))
                                .child(age)
                        }))
                        .children(on.then(|| {
                            crate::widgets::icons::line("tick-02", 16., rgb(p.accent).into())
                        }))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.build_picked(chooses, Pick::Keep(pick.clone()));
                            cx.notify();
                        })),
                );
        }
        Some(
            menu_card()
                .id("alt-build-sub")
                .absolute()
                .w(px(SUB_WIDTH))
                .max_h(px(SUB_MAX))
                .child(list)
                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    this.ui.sheets.build_sub.over = *hovered;
                    if !*hovered {
                        this.build_sub_wait_to_close(cx);
                    }
                }))
                .with_animation(
                    SharedString::from(format!("alt-build-sub-in-{}", channel_name(channel))),
                    crate::motion::eased(sunrise_launcher_theme::QUICK),
                    move |d, t| {
                        d.opacity(t)
                            .top(px(at))
                            .left(px(at_left + slide * (1. - t)))
                    },
                )
                .into_any_element(),
        )
    }
}

/// Where a submenu `high` tall opens from the row `index` of the menu at `place`: its top, its
/// left, and which way it slides in. It is beside the menu, to its right or to its left when
/// there is no room.
pub(super) fn sub_position(place: &Place, index: usize, high: f32) -> (f32, f32, f32) {
    match place.window {
        Some((window_width, window_height)) => {
            // The card's border and padding sit above its first row.
            let row_top = place.top + 5. + index as f32 * (ROW_HEIGHT + 1.);
            let at = (row_top - 5.).min(window_height - high - 12.).max(12.);
            let beside = place.left + place.width + SUB_GAP;
            if beside + SUB_WIDTH <= window_width - 8. {
                (at, beside, -SLIDE)
            } else {
                (at, (place.left - SUB_GAP - SUB_WIDTH).max(8.), SLIDE)
            }
        }
        None => (
            place.top + index as f32 * (ROW_HEIGHT + 1.),
            place.left + place.width + SUB_GAP,
            -SLIDE,
        ),
    }
}
