//! The search field, results and keyboard handling.
use super::*;

impl Launcher {
    fn search_field(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let field = search_box(
            true,
            Some(SharedString::from(tr("Esc"))),
            line_edit::content(
                &self.search.query,
                &self.theme,
                true,
                false,
                false,
                "Search pages, profiles, worlds, mods, settings and shortcuts…",
            ),
        )
        .id("search-field")
        .flex_none()
        .gap(px(12.))
        .h(px(tokens::FIELD))
        .px(px(12.))
        .cursor_text()
        .text_size(px(tokens::BODY));
        line_edit::mouse(field, cx, |this: &mut Launcher| &mut this.search.query)
    }

    fn search_results(&mut self, cx: &mut Context<Self>) -> Stateful<Div> {
        let rows: Vec<Entry> = self.search.rows().cloned().collect();
        let index = self.search.index;
        let mut list = div()
            .id("search-results")
            .flex()
            .flex_col()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.search.scroll)
            .px(px(8.))
            .pb(px(8.));
        let mut group = None;
        for (n, entry) in rows.into_iter().enumerate() {
            if group != Some(entry.group) {
                group = Some(entry.group);
                list = list.child(
                    div()
                        .flex_none()
                        .px(px(8.))
                        .pt(px(10.))
                        .pb(px(4.))
                        .text_size(px(tokens::SMALL))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(palette().muted))
                        .child(tr(entry.group.heading())),
                );
            }
            list = list.child(self.search_row(n, n == index, entry, cx));
        }
        list
    }

    fn search_row(
        &mut self,
        n: usize,
        highlighted: bool,
        entry: Entry,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let target = entry.target.clone();
        let play = target
            .can_play()
            .then(|| self.search_play_button(n, entry.target, highlighted, cx));
        div()
            .id(ElementId::named_usize("search-row", n))
            .group("search-row")
            .flex_none()
            .flex()
            .items_center()
            .gap(px(12.))
            .h(px(ROW_H))
            .px(px(10.))
            .rounded(crate::tokens::r(crate::tokens::R_CONTROL))
            .cursor_pointer()
            .when(highlighted, |d| d.bg(rgb(palette().selected)))
            .child(self.search_art(&entry.art, &entry.label))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(entry.label),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(tokens::SMALL))
                    .text_color(rgb(palette().muted))
                    // A shortcut's key reads as a key.
                    .when(entry.group == Group::Shortcuts, |d| {
                        d.px(px(6.))
                            .py(px(2.))
                            .rounded(crate::tokens::r(crate::tokens::R_SMALL))
                            .bg(rgb(palette().field))
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .child(entry.hint),
            )
            .children(play)
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                if this.search.index != n {
                    this.search.index = n;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.search_go(target.clone(), cx);
                cx.notify();
            }))
    }

    pub(super) fn search_overlay(&mut self, cx: &mut Context<Self>) -> Stateful<Div> {
        let field = self.search_field(cx);
        let list = self.search_results(cx);
        let top = (self.window_height * 0.12).max(16.);
        let card = div()
            .w(px(WIDTH))
            .max_w_full()
            .max_h(px((self.window_height - top - 32.).max(0.)))
            .flex()
            .flex_col()
            .rounded(crate::tokens::r(crate::tokens::R_PANEL))
            // The same faint edge as the menus and sheets, not the strong outline.
            .border_1()
            .border_color(palette().input_edge())
            .bg(rgb(palette().raised))
            .text_color(rgb(palette().text))
            .shadow_lg()
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
                cx.stop_propagation()
            })
            .child(div().flex_none().p(px(8.)).child(field))
            .child(list)
            .child(
                div()
                    .flex_none()
                    .px(px(16.))
                    .pt(px(4.))
                    .pb(px(10.))
                    .text_size(px(tokens::SMALL))
                    .text_color(rgb(palette().muted))
                    .child(trf(
                        "↑ ↓ to move · Enter to open · {shortcut} to play · Esc to close",
                        &[("shortcut", &keys(Shortcut::Play))],
                    )),
            );
        div()
            .id("search")
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(top))
            .px(px(16.))
            .bg(palette().scrim())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    this.close_sheet();
                    cx.notify();
                }),
            )
            // On the layer, which has the keyboard: typing reaches the field from anywhere.
            .on_key_down(cx.listener(|this, ev, _, cx| this.search_key(ev, cx)))
            .child(card)
    }

    fn search_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let pressed =
            self.search
                .press(ev.keystroke.key.as_str(), ev.keystroke.modifiers, |field| {
                    line_edit::handle(field, ev, cx)
                });
        match pressed {
            Press::Pass => return,
            Press::Open(target) => self.search_go(target, cx),
            Press::Play(target) => self.search_play(target, cx),
            Press::Close => self.close_sheet(),
            Press::Stay => {
                // The row the keyboard is on shows; a heading above each group is a
                // child of the list too.
                let s = &self.search;
                let headings = s
                    .rows()
                    .take(s.index + 1)
                    .fold((0, None), |(count, last), entry| {
                        if last == Some(entry.group) {
                            (count, last)
                        } else {
                            (count + 1, Some(entry.group))
                        }
                    })
                    .0;
                s.scroll.scroll_to_item(s.index + headings);
            }
        }
        cx.stop_propagation();
        cx.notify();
    }
}
