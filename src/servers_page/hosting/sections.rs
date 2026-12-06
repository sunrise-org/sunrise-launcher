//! The server page's sections down its left side (Overview, Console, Players, World, Settings,
//! Backups), drawn as the profile page's are (`home::tabs` and `profile_sections`) so the two
//! pages read as one family.
use super::*;

/// As wide as the profile's column of sections.
const SECTIONS_WIDTH: f32 = 188.;

impl Launcher {
    /// The column of sections, each with its count where it is known: the players online while
    /// the server runs, and the backups once listed. The open one is filled.
    pub(super) fn host_sections(
        &mut self,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette();
        let active = self.servers.tab;
        let players = status.running().then_some(status.players.len());
        let backups = (!self.servers.backups.is_empty()).then_some(self.servers.backups.len());
        let mut column = div()
            .id("host-sections")
            .flex()
            .flex_col()
            .flex_none()
            .w(px(SECTIONS_WIDTH))
            .gap(px(2.))
            .px(px(10.))
            .py(px(16.))
            .border_r_1()
            .border_color(rgb(p.divider));
        for (i, (tab, name)) in TABS.into_iter().enumerate() {
            let on = tab == active;
            let count = match tab {
                Tab::Players => players,
                Tab::Backups => backups,
                Tab::Overview | Tab::Console | Tab::World | Tab::Settings => None,
            };
            let this = cx.entity();
            column = column.child(
                div()
                    .id(("host-section", i))
                    .reach()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(36.))
                    .px(px(10.))
                    .rounded(crate::tokens::r(crate::tokens::R_CONTROL))
                    .cursor_pointer()
                    .text_size(px(tokens::BODY))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(if on { p.text } else { p.muted }))
                    .when(on, |d| d.bg(rgb(p.selected)))
                    .when(!on, |d| d.hover(move |s| s.bg(rgb(p.hover))))
                    .child(div().flex_1().min_w_0().truncate().child(tr(name)))
                    .children(count.map(|n| {
                        div()
                            .flex_none()
                            .text_size(px(tokens::CAPTION))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(rgb(p.muted))
                            .child(n.to_string())
                    }))
                    .on_click(move |_, _, cx| {
                        this.update(cx, |this, cx| {
                            // Leaving the Overview stops a public address lookup it started.
                            if this.servers.tab == Tab::Overview && tab != Tab::Overview {
                                this.servers.reset_public_lookup();
                            }
                            this.servers.tab = tab;
                            this.servers.backup_ask = None;
                            cx.notify();
                        })
                    }),
            );
        }
        column
    }
}
