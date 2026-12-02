//! The sidebar's own rows: the account at the top, a slim Settings row and the search under it,
//! and at the foot the two places that aren't a profile (Browse, Skins), each with a line saying
//! what it holds. Help & community is a section of Settings. Folded, each is its icon with its name as
//! the tooltip.
use super::*;
use crate::sheets::Sheet;
use crate::widgets::focus::Reach;
use gpui::FontWeight;

/// The account row's height open, and the row a folded sidebar's account and search take.
const ACCOUNT: f32 = 36.;
const FOLDED_ROW: f32 = 36.;
/// A place row's height at the foot (its name over its line).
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
    /// The account at the top: who plays (their face, name and that it's a Microsoft account),
    /// pressed for the account menu; with nobody signed in, Microsoft's mark and Sign in.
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
        let labelled = open >= 1.;
        let block = div()
            .id("account-chip")
            .reach_edge()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .h(px(if labelled { ACCOUNT } else { FOLDED_ROW }))
            .when(signed_out || !labelled, |d| {
                d.tooltip(crate::widgets::tooltip::tip(tip.clone()))
            })
            .px(px(if labelled {
                10.
            } else {
                (CLOSED_ROW - FACE) / 2.
            }))
            .mb(px(4.))
            .rounded(crate::tokens::r(crate::tokens::R_CONTROL))
            .bg(rgb(if menu_open {
                p.selected
            } else {
                p.chrome_raised
            }))
            .hover(move |s| s.bg(rgb(p.selected)))
            .cursor_pointer()
            .child(
                gpui::canvas(move |bounds, _, _| seen.set(Some(bounds)), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(icon_slot(face).w(px(FACE)))
            .when(labelled, |d| {
                d.child(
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
                })
            });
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

    /// The search field under the account. Folded, its icon, with the button that opens the
    /// sidebar again above it (open, Ctrl+B and the search's Sidebar command fold it).
    pub(super) fn find_row(&mut self, open: f32, cx: &mut Context<Self>) -> Div {
        if open < 1. {
            let unfold = self.sidebar_toggle(open, cx);
            return div()
                .flex()
                .flex_col()
                .flex_none()
                .items_center()
                .gap(px(4.))
                .child(unfold)
                .child(self.search_icon(cx));
        }
        div().flex().flex_none().child(self.search_button(cx))
    }

    /// Folds or opens the sidebar (Ctrl+B does the same). Its tooltip says what it will do.
    fn sidebar_toggle(&mut self, open: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        use crate::widgets::button::{icon_only, Look, Size, Style};
        let tip = if open >= 1. {
            tr("Hide sidebar")
        } else {
            tr("Show sidebar")
        };
        icon_only(
            "sidebar-toggle",
            Look::new(Style::Ghost, Size::Medium).icon("sidebar-left"),
        )
        .tooltip(crate::widgets::tooltip::tip(tip))
        .on_click(cx.listener(|this, _, _, cx| {
            this.toggle_sidebar();
            cx.notify();
        }))
    }

    /// Settings, a slim row under the account: its icon and name. Folded, the icon alone.
    pub(super) fn settings_row(&mut self, open: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette();
        let selected = self.ui.page == Page::Settings;
        let labelled = open >= 1.;
        let ink = if selected {
            p.chrome_text
        } else {
            p.chrome_muted
        };
        let row = div()
            .id("sidebar-settings")
            .reach()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .h(px(32.))
            .mb(px(6.))
            .px(px(if labelled { 10. } else { 0. }))
            .when(!labelled, |d| d.justify_center())
            .rounded(crate::tokens::r(crate::tokens::R_CONTROL))
            .cursor_pointer()
            .text_size(px(tokens::LABEL))
            .text_color(rgb(ink))
            .when(selected, |d| d.bg(rgb(p.selected)))
            .when(!selected, |d| {
                d.hover(move |s| s.bg(rgb(p.chrome_raised)).text_color(rgb(p.chrome_text)))
            })
            .child(crate::widgets::icons::line(
                "settings-01",
                16.,
                crate::widgets::focus::c(ink),
            ));
        let row = if labelled {
            row.child(tr("Settings"))
        } else {
            row.tooltip(crate::widgets::tooltip::tip(tr("Settings")))
        };
        row.on_click(cx.listener(|this, _, _, cx| {
            this.navigate(Page::Settings);
            cx.notify();
        }))
    }

    /// The places at the foot: Browse and Skins, each its name over what it holds.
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
        column
    }
}

/// A place's row: its icon in the accent's ink, its name over its line and an arrow; folded,
/// the icon alone with the name as its tooltip.
fn place_row(place: &Place, open: f32, selected: bool, rule: bool) -> Stateful<Div> {
    let p = palette();
    let labelled = open >= 1.;
    let row = div()
        .id(place.id)
        .reach()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(12.))
        .h(px(if labelled { PLACE } else { FOLDED_ROW }))
        .px(px(if labelled { 10. } else { 0. }))
        .when(!labelled, |d| d.justify_center())
        .rounded(crate::tokens::r(crate::tokens::R_CONTROL))
        .cursor_pointer()
        .when(rule && labelled, |d| {
            d.border_t_1().border_color(rgb(p.divider))
        })
        .when(selected, |d| d.bg(rgb(p.selected)))
        .when(!selected, |d| d.hover(move |s| s.bg(rgb(p.chrome_raised))))
        .child(crate::widgets::icons::line(
            place.icon,
            20.,
            crate::widgets::focus::c(p.accent_ink),
        ));
    if !labelled {
        return row.tooltip(crate::widgets::tooltip::tip(tr(place.name)));
    }
    row.child(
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
    ))
}
