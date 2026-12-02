//! The sidebar's own rows: the account at the top, a slim Settings row and the search under it,
//! and at the foot the two places that aren't a profile (Browse, Skins), each with a line saying
//! what it holds, and the button that folds the sidebar. Help & community is a section of
//! Settings. Each row keeps its icon in the folded sidebar's column and its height as the
//! sidebar eases; only its words fade. Folded, the name is the tooltip.
use super::*;
use crate::sheets::Sheet;
use crate::widgets::focus::Reach;
use gpui::FontWeight;

/// The account row's height, a slim row's (Settings, the fold button), and a place's at the
/// foot (its name over its line). Each is the same folded and open, so nothing moves.
const ACCOUNT: f32 = 36.;
const SLIM: f32 = 32.;
const PLACE: f32 = 56.;
/// The face (or Microsoft's mark) in the account block.
const FACE: f32 = 20.;

/// One of the places at the foot: its icon, name, the line under it, and where it goes.
struct Place {
    id: &'static str,
    icon: &'static str,
    name: &'static str,
    line: &'static str,
    page: Page,
}

const PLACES: [Place; 2] = [
    Place {
        id: "nav-discover",
        icon: "compass-01",
        name: crate::i18n::tr_key("Browse"),
        line: crate::i18n::tr_key("Mods, packs and shaders"),
        page: Page::Discover,
    },
    Place {
        id: "nav-skins",
        icon: "t-shirt",
        name: crate::i18n::tr_key("Skins"),
        line: crate::i18n::tr_key("Your look and cape"),
        page: Page::Skins,
    },
];

impl Launcher {
    /// The account at the top: who plays (their face and name), pressed for the account menu;
    /// with nobody signed in, Microsoft's mark and Sign in.
    pub(super) fn account_block(&mut self, open: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette();
        let menu_open = self.ui.sheet == Some(Sheet::AccountMenu);
        let nobody = self.accounts.accounts.is_empty();
        let who = self.accounts.selected();
        let signed_out = who.is_some_and(|a| {
            self.auth_status
                .get(&a.uuid)
                .is_some_and(|s| s.state == crate::account::session::State::SignInRequired)
        });
        let name = match who {
            _ if nobody => tr("Sign in").to_string(),
            Some(a) => a.name.clone(),
            None => tr("Choose who plays").to_string(),
        };
        // A sign-in that ran out shows as a dot, with what it means in the tooltip.
        let tip = if signed_out {
            format!("{name} · {}", tr("Sign in again"))
        } else {
            name.clone()
        };
        let face = if nobody {
            crate::microsoft::logo(16.)
        } else {
            let uuid = who.map(|a| a.uuid.clone());
            div()
                .flex_none()
                .rounded(crate::tokens::r(crate::tokens::R_SMALL))
                .overflow_hidden()
                .child(
                    self.profile_heads
                        .draw(uuid.as_deref(), FACE, self.scale, &self.theme),
                )
        };
        let seen = self.account_menu.chip.clone();
        let label = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .pr(px(10.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(tokens::LABEL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.chrome_text))
                    .child(name),
            )
            .when(signed_out, |d| {
                d.child(
                    div()
                        .flex_none()
                        .size(px(7.))
                        .rounded_full()
                        .bg(rgb(p.warning)),
                )
            })
            // Signed in, the row opens the account menu: its chevron turns with it.
            .when(!nobody, |d| {
                d.child(crate::widgets::motion_bits::chevron(
                    "account-chip-chevron",
                    menu_open,
                    12.,
                    rgb(p.chrome_muted).into(),
                ))
            });
        let block = fold_row("account-chip", ACCOUNT, open, face, label)
            .reach_edge()
            .mb(px(4.))
            .bg(rgb(if menu_open {
                p.selected
            } else {
                p.chrome_raised
            }))
            .hover(move |s| s.bg(rgb(p.selected)))
            .when(signed_out || open < 0.99, |d| {
                d.tooltip(crate::widgets::tooltip::tip(tip.clone()))
            })
            .child(
                gpui::canvas(move |bounds, _, _| seen.set(Some(bounds)), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            );
        block.on_click(cx.listener(move |this, _, _, cx| {
            if this.accounts.accounts.is_empty() {
                this.account_action(crate::account_chip::Action::Add);
            } else {
                let was_open = this.ui.sheet == Some(Sheet::AccountMenu);
                this.close_menus();
                if !was_open {
                    this.open_sheet(Sheet::AccountMenu);
                }
            }
            cx.notify();
        }))
    }

    /// The search field under Settings: one field at every width, its magnifier in the folded
    /// sidebar's column.
    pub(super) fn find_row(&mut self, open: f32, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_none()
            .child(self.search_button(CLOSED_ROW, label_opacity(open), cx))
    }

    /// Settings, a slim row under the account: its icon and name, the name fading as the
    /// sidebar folds.
    pub(super) fn settings_row(&mut self, open: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette();
        let selected = self.ui.page == Page::Settings;
        let ink = if selected {
            p.chrome_text
        } else {
            p.chrome_muted
        };
        let icon = crate::widgets::icons::line("settings-01", 16., crate::widgets::focus::c(ink));
        let label = div()
            .text_size(px(tokens::LABEL))
            .text_color(rgb(ink))
            .child(tr("Settings"));
        fold_row("sidebar-settings", SLIM, open, icon, label)
            .reach()
            .mb(px(6.))
            .when(selected, |d| d.bg(rgb(p.selected)))
            .when(!selected, |d| d.hover(move |s| s.bg(rgb(p.chrome_raised))))
            .when(open < 0.99, |d| {
                d.tooltip(crate::widgets::tooltip::tip(tr("Settings")))
            })
            .on_click(cx.listener(|this, _, _, cx| {
                this.navigate(Page::Settings);
                cx.notify();
            }))
    }

    /// The places at the foot: Browse and Skins, each its name over what it holds, then the
    /// button that folds or opens the sidebar (Ctrl+B does the same).
    pub(super) fn places(&mut self, open: f32, cx: &mut Context<Self>) -> Div {
        let active = self.ui.page.active_tab();
        let mut column = div().flex().flex_col().flex_none().mt(px(8.));
        for (n, place) in PLACES.iter().enumerate() {
            let selected = match place.page {
                Page::Discover => matches!(active, Page::Discover | Page::Packs),
                page => active == page,
            };
            // The hairline over a row is left out next to the selected one, whose fill is its edge.
            let below_selected = n > 0 && {
                let before = &PLACES[n - 1];
                match before.page {
                    Page::Discover => matches!(active, Page::Discover | Page::Packs),
                    page => active == page,
                }
            };
            let page = place.page;
            column = column.child(
                place_row(place, open, selected, !selected && !below_selected).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.navigate(page);
                        cx.notify();
                    }),
                ),
            );
        }
        column.child(self.fold_button(open, cx))
    }

    /// Folds or opens the sidebar. Its words say what it will do, and fade with the sidebar.
    fn fold_button(&mut self, open: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette();
        // What a press does: the setting, not the width (which can rest a hair short of 1).
        let words = if self.settings.sidebar_expanded {
            tr("Hide sidebar")
        } else {
            tr("Show sidebar")
        };
        let icon = crate::widgets::icons::line(
            "sidebar-left",
            16.,
            crate::widgets::focus::c(p.chrome_muted),
        );
        let label = div()
            .text_size(px(tokens::LABEL))
            .text_color(rgb(p.chrome_muted))
            .child(words);
        fold_row("sidebar-toggle", SLIM, open, icon, label)
            .reach()
            .mt(px(4.))
            .hover(move |s| s.bg(rgb(p.chrome_raised)))
            .when(open < 0.99, |d| {
                d.tooltip(crate::widgets::tooltip::tip(words))
            })
            .on_click(cx.listener(|this, _, _, cx| {
                this.toggle_sidebar();
                cx.notify();
            }))
    }
}

/// A sidebar row that folds without moving: its icon centred in the folded sidebar's column
/// (where it stays as the sidebar eases), then `label`, fading in as room opens. The row is
/// `height` tall however open the sidebar is, and cuts what doesn't fit yet.
fn fold_row(
    id: &'static str,
    height: f32,
    open: f32,
    icon: impl IntoElement,
    label: impl IntoElement,
) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .h(px(height))
        .w_full()
        .overflow_hidden()
        .rounded(crate::tokens::r(crate::tokens::R_CONTROL))
        .cursor_pointer()
        .child(icon_slot(icon))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .whitespace_nowrap()
                .opacity(label_opacity(open))
                .child(label),
        )
}

/// A place's row: its icon in the accent's ink, its name over its line and an arrow, all but
/// the icon fading as the sidebar folds; folded, the name is its tooltip.
fn place_row(place: &Place, open: f32, selected: bool, rule: bool) -> Stateful<Div> {
    let p = palette();
    let icon = crate::widgets::icons::line(place.icon, 20., crate::widgets::focus::c(p.accent_ink));
    let label = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .pr(px(10.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .truncate()
                        .text_size(px(tokens::BODY))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.chrome_text))
                        .child(tr(place.name)),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(tokens::CAPTION))
                        .text_color(rgb(p.chrome_muted))
                        .child(tr(place.line)),
                ),
        )
        .child(crate::widgets::icons::line(
            "arrow-right-01",
            14.,
            crate::widgets::focus::c(p.chrome_muted),
        ));
    fold_row(place.id, PLACE, open, icon, label)
        .reach()
        .when(rule, |d| d.border_t_1().border_color(rgb(p.divider)))
        .when(selected, |d| d.bg(rgb(p.selected)))
        .when(!selected, |d| d.hover(move |s| s.bg(rgb(p.chrome_raised))))
        .when(open < 0.99, |d| {
            d.tooltip(crate::widgets::tooltip::tip(tr(place.name)))
        })
}
