//! Discover's header and filter row: the title, the kind tabs, the search field, the profile
//! picker, the category chips and the sort menu, and the count line above the list.
use super::*;
use crate::home::tabs::Collection;
use crate::motion::{Fade, SEARCH_FOCUS};
use crate::widgets::button::{button, icon_button, Look, Size, Style};
use crate::widgets::dropdown::{Dropdown, Item};
use std::cell::Cell;
use std::rc::Rc;

/// The kinds Discover browses: mods on Discover itself, and the three pack kinds on Packs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::mods) enum KindTab {
    Mods,
    Resource,
    Shader,
    Data,
}

/// The scene band across Discover's top.
const BAND: f32 = 168.;
/// The band's search field at its widest, before focus.
const BAND_SEARCH: f32 = 600.;

impl KindTab {
    const ALL: [KindTab; 4] = [
        KindTab::Mods,
        KindTab::Resource,
        KindTab::Shader,
        KindTab::Data,
    ];

    fn label(self) -> &'static str {
        match self {
            KindTab::Mods => tr("Mods"),
            KindTab::Resource => tr("Resource packs"),
            KindTab::Shader => tr("Shader packs"),
            KindTab::Data => tr("Data packs"),
        }
    }

    pub(in crate::mods) fn from_scope(scope: pack_discover::Scope) -> KindTab {
        match scope {
            pack_discover::Scope::Resource => KindTab::Resource,
            pack_discover::Scope::Shader => KindTab::Shader,
            pack_discover::Scope::Data => KindTab::Data,
        }
    }

    /// Its icon in the filter column.
    fn icon(self) -> &'static str {
        match self {
            KindTab::Mods => "puzzle",
            KindTab::Resource => "image-01",
            KindTab::Shader => "sparkles",
            KindTab::Data => "folder-01",
        }
    }

    fn search_placeholder(self) -> &'static str {
        match self {
            KindTab::Mods => tr("Search mods…"),
            KindTab::Resource => tr("Search resource packs…"),
            KindTab::Shader => tr("Search shader packs…"),
            KindTab::Data => tr("Search data packs…"),
        }
    }
}

/// How far the Discover search field has eased toward focus. Only the field changes: the page
/// under it stays as it is, since what the player types changes that page.
#[derive(Clone, Copy)]
pub(in crate::mods) struct SearchFocus {
    pub(in crate::mods) field: f32,
}

impl Launcher {
    /// The scene and its search above the page's controls and results. Narrow windows put the
    /// title, profile picker and kind tabs below the band too.
    pub(in crate::mods) fn discover_shell(
        &mut self,
        tab: KindTab,
        band: Option<Div>,
        body: Div,
        cx: &mut Context<Self>,
    ) -> Div {
        let header = (!self.discover_sidebar_shown()).then(|| self.discover_header(tab, cx));
        // Smaller blocks than the profile's banner: the whole scene fits the short band.
        let scene = self.banner_design_at(4.);
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(14.))
            .p(px(24.))
            .text_color(c(palette().text))
            .child(
                // The band runs to the panel's edges, out of the page's padding.
                div()
                    .relative()
                    .flex_none()
                    .mx(px(-24.))
                    .mt(px(-24.))
                    .h(px(BAND))
                    .overflow_hidden()
                    .border_b_1()
                    .border_color(c(palette().divider))
                    .children(scene)
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .px(px(24.))
                            .children(band),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .children(header)
                    .children(self.strip(cx))
                    .child(body),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.mods_state.menu.take().is_some() {
                        cx.notify();
                    }
                }),
            )
    }

    /// The title with Add from source and the profile chip at its end, over the kind tabs with
    /// the way to Installed at theirs. Below 640 px of content, Add from source shrinks to its
    /// icon so the row never wraps.
    fn discover_header(&self, tab: KindTab, cx: &mut Context<Self>) -> Div {
        let narrow = self.content_width() < 640.;
        let add = if narrow {
            icon_button(
                "add-from-source",
                "plus-sign",
                tr("Add from source"),
                Style::Ghost,
            )
        } else {
            button(
                "add-from-source",
                tr("Add from source"),
                Look::new(Style::Ghost, Size::Medium).icon("plus-sign"),
            )
        }
        .seen()
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.open_add_from_source();
            cx.notify();
        }));
        // Narrow, what the filter column holds on a wide window stands over the list: the
        // profile it installs into with Installed and Add from source beside it, then the kinds.
        let installed = button(
            "alt-discover-installed-narrow",
            tr("Installed"),
            Look::new(Style::Ghost, Size::Medium).icon("package-01"),
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.open_installed(tab);
            cx.notify();
        }));
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(div().min_w_0().child(self.profile_picker(cx)))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(4.))
                            .child(installed)
                            .child(add),
                    ),
            )
            .child(crate::widgets::nav::tab_row(
                self.kind_tabs(tab, cx).seen(),
                None,
            ))
    }

    /// What a profile already has of `tab`'s kind: its tab on Home, or the Packs shelves.
    fn open_installed(&mut self, tab: KindTab) {
        match tab {
            KindTab::Mods => self.show_home_tab(Collection::Mods),
            KindTab::Resource => self.show_home_tab(Collection::Resource),
            KindTab::Shader => self.show_home_tab(Collection::Shader),
            KindTab::Data => self.choose_view(Page::Packs),
        }
    }

    /// The top of the filter column on a wide window: the profile things are installed into,
    /// then the kinds Discover browses, each a row with its icon.
    pub(in crate::mods) fn discover_column_head(
        &mut self,
        tab: KindTab,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette();
        let caption = |text: &'static str| {
            div()
                .px(px(10.))
                .pt(px(4.))
                .pb(px(6.))
                .text_size(px(tokens::SMALL))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(c(p.muted))
                .child(text)
        };
        let mut kinds = div().flex().flex_col().gap(px(2.));
        for kind in KindTab::ALL {
            let on = kind == tab;
            let this = cx.entity();
            kinds = kinds.child(
                div()
                    .id(("discover-kind", kind as usize))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(px(34.))
                    .px(px(10.))
                    .rounded(tokens::r(tokens::R_CONTROL))
                    .cursor_pointer()
                    .tab_index(0)
                    .text_size(px(tokens::BODY))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c(if on { p.text } else { p.muted }))
                    .when(on, |d| d.bg(c(p.selected)))
                    .when(!on, |d| d.hover(|s| s.bg(c(p.hover)).text_color(c(p.text))))
                    .focus_visible(|s| s.border_1().border_color(c(p.focus)))
                    .child(crate::widgets::icons::line(
                        kind.icon(),
                        16.,
                        c(if on { p.text } else { p.muted }),
                    ))
                    .child(div().min_w_0().truncate().child(kind.label()))
                    .on_click(move |_, _, cx| {
                        this.update(cx, |view, cx| {
                            view.pick_kind(kind);
                            cx.notify();
                        })
                    }),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(caption(tr("Installing into")))
            .child(self.profile_picker_named(cx))
            .child(kinds.mt(px(14.)))
            .child(self.installed_link(tab, cx))
            .into_any_element()
    }

    /// The foot of the filter column: Add from source, across its width.
    pub(in crate::mods) fn discover_column_foot(&self, cx: &mut Context<Self>) -> AnyElement {
        button(
            "add-from-source",
            tr("Add from source"),
            Look::new(Style::Secondary, Size::Medium).icon("plus-sign"),
        )
        .w_full()
        .justify_center()
        .seen()
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.open_add_from_source();
            cx.notify();
        }))
        .into_any_element()
    }

    fn kind_tabs(&self, tab: KindTab, cx: &mut Context<Self>) -> Stateful<Div> {
        let options: Vec<(KindTab, SharedString)> = KindTab::ALL
            .into_iter()
            .map(|kind| (kind, kind.label().into()))
            .collect();
        let this = cx.entity();
        crate::widgets::nav::tabs("alt-mods-tabs", &options, tab, move |kind, _, cx| {
            this.update(cx, |view, cx| {
                view.pick_kind(kind);
                cx.notify();
            });
        })
    }

    /// Opens the kind a tab names: Mods on Discover, a pack kind on Packs' Discover.
    fn pick_kind(&mut self, kind: KindTab) {
        let shelf = match kind {
            KindTab::Mods => return self.choose_view(Page::Discover),
            KindTab::Resource => Shelf::Resource,
            KindTab::Shader => Shelf::Shader,
            KindTab::Data => Shelf::Data,
        };
        self.mods_state.shelf = shelf;
        self.choose_view(Page::PackFind);
    }

    /// The way to what is installed: Home's Mods, Packs or Shaders tab, or the shelf of the
    /// data packs.
    fn installed_link(&self, tab: KindTab, cx: &mut Context<Self>) -> Stateful<Div> {
        // A row as the kinds above it are, set off by a hairline: it leads out of Browse, to
        // what the profile already has, so its arrow points away.
        let p = palette();
        div()
            .id("alt-discover-installed")
            .flex()
            .items_center()
            .gap(px(10.))
            .h(px(34.))
            .px(px(10.))
            .mt(px(6.))
            .border_t_1()
            .border_color(c(p.divider))
            .rounded(tokens::r(tokens::R_CONTROL))
            .cursor_pointer()
            .tab_index(0)
            .text_size(px(tokens::BODY))
            .font_weight(FontWeight::MEDIUM)
            .text_color(c(p.muted))
            .hover(|s| s.bg(c(p.hover)).text_color(c(p.text)))
            .focus_visible(|s| s.border_1().border_color(c(p.focus)))
            .child(crate::widgets::icons::line("package-01", 16., c(p.muted)))
            .child(div().flex_1().min_w_0().truncate().child(tr("Installed")))
            .child(crate::widgets::icons::line(
                "arrow-right-01",
                14.,
                c(p.muted),
            ))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.open_installed(tab);
                cx.notify();
            }))
    }

    pub(crate) fn discover_search_focused(&self, window: &Window) -> bool {
        self.mods_state
            .find_focus
            .as_ref()
            .is_some_and(|focus| focus.is_focused(window))
    }

    pub(crate) fn discover_layer_open(&self) -> bool {
        self.layer_open() || self.mods_state.menu.is_some() || self.mods_state.viewer.is_some()
    }

    /// The field eases toward focus on the search's curve.
    pub(in crate::mods) fn discover_search_focus(
        &self,
        focus: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> SearchFocus {
        let focused = focus.is_focused(window);
        let state = window.use_state(cx, |_, _| Cell::new(None));
        let state = state.read(cx);
        let now = Instant::now();
        let field = search_fade(state.get(), focused, now);
        state.set(field);
        if field.is_some_and(|f| f.moving(now)) {
            window.request_animation_frame();
        }
        SearchFocus {
            field: field.map_or(0., |f| f.value(now)),
        }
    }

    /// The search field: the find text, Escape to leave it, Enter to search packs.
    pub(in crate::mods) fn discover_search(
        &self,
        tab: KindTab,
        focus: &FocusHandle,
        window: &Window,
        progress: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let t = crate::widgets::field::field_theme(self.theme);
        let focused = focus.is_focused(window);
        let key_hint = (!focused && self.mods_state.find.text().is_empty()).then(|| {
            if cfg!(target_os = "macos") {
                tr("⌘F").into()
            } else {
                tr("Ctrl F").into()
            }
        });
        let packs = tab != KindTab::Mods;
        let placeholder: SharedString = tab.search_placeholder().into();
        let p = palette();
        let field = crate::widgets::field::search_box_with_icon(
            focused,
            key_hint,
            c(p.muted).blend(c(p.accent).opacity(progress)),
            line_edit::content_with(
                &self.mods_state.find,
                &t,
                focused,
                false,
                false,
                placeholder,
            ),
        )
        .id("alt-mods-find")
        .track_focus(focus)
        .seen()
        .flex_1()
        // Room for the icon and the whole placeholder on one line.
        .min_w(px(190.))
        .max_w(px(360.))
        .whitespace_nowrap()
        .h(px(tokens::FIELD))
        .text_size(px(tokens::BODY))
        .cursor_text()
        .on_click({
            let focus = focus.clone();
            cx.listener(move |_, _: &ClickEvent, window, cx| {
                window.focus(&focus, cx);
                cx.notify();
            })
        })
        .when(focused, |field| {
            let focus = focus.clone();
            field.on_mouse_down_out(move |ev, window, cx| {
                if ev.button == MouseButton::Left && focus.is_focused(window) {
                    window.blur(cx);
                }
            })
        })
        .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
            let packs_scope = packs && this.ui.page == Page::PackFind;
            let m = &mut this.mods_state;
            match line_edit::handle(&mut m.find, ev, cx) {
                Key::Escape => window.blur(cx),
                Key::Pass => return,
                Key::Enter if packs_scope => this.pack_search(),
                Key::Edited => {
                    m.filters.text = m.find.text().to_owned();
                    m.limit = 0;
                }
                _ => {}
            }
            cx.stop_propagation();
            cx.notify();
        }));
        line_edit::mouse(field, cx, |this: &mut Launcher| &mut this.mods_state.find)
    }

    /// The profile Mods are added to, as a dropdown over the profiles.
    fn profile_picker(&self, cx: &mut Context<Self>) -> Div {
        self.install_profile_menu(cx)
    }

    /// The profile picker as the filter column shows it, under "Installing into": the name alone.
    /// The column's profile picker: the profile's mark, its name and its build, as wide as the
    /// column.
    fn profile_picker_named(&mut self, cx: &mut Context<Self>) -> Div {
        let picked = self.selected_instance().cloned();
        let mark = picked
            .as_ref()
            .map(|i| self.profile_mark(i, 24.).into_any_element());
        let build: Option<SharedString> = self
            .selected_exact_build()
            .as_deref()
            .map(|b| crate::sheets::build_name(b).into());
        let menu = self.install_profile_dropdown(cx).fill();
        match mark {
            Some(mark) => menu.mark(mark, build).build(),
            None => menu.build(),
        }
    }

    /// The menu of profiles to install into.
    fn install_profile_menu(&self, cx: &mut Context<Self>) -> Div {
        self.install_profile_dropdown(cx).max_width(240.).build()
    }

    /// The dropdown of profiles to install into, wired but not yet built.
    fn install_profile_dropdown(&self, cx: &mut Context<Self>) -> Dropdown {
        let selected = self.selected_instance().map(|i| i.id.clone());
        let (items, picks): (Vec<Item>, Vec<Pick>) = self
            .instances
            .list
            .iter()
            .map(|instance| {
                let picked = instance.clone();
                let on = selected.as_deref() == Some(instance.id.as_str());
                let shown = if on {
                    self.adding_to_name()
                } else {
                    instance.name.clone()
                };
                (
                    Item::new(instance.name.clone()).current(on).shown(shown),
                    Box::new(move |this: &mut Launcher| this.select_instance(&picked)) as Pick,
                )
            })
            .unzip();
        self.discover_dropdown("alt-profile-menu", Menu::Profile, items, picks, cx)
    }

    /// The name of the profile mods are added to.
    pub(in crate::mods) fn adding_to_name(&self) -> String {
        self.selected_instance()
            .map(|i| i.name.clone())
            .unwrap_or_else(|| tr("Default").to_owned())
    }

    /// Discover's filter row, the same for mods and packs: the search field and the category
    /// dropdown, then the switch that keeps to what fits (off: show all) and the sort dropdown.
    pub(in crate::mods) fn filter_bar(
        &self,
        category_menu: Div,
        show_all: bool,
        flip_show_all: fn(&mut Launcher),
        sort_menu: Div,
        cx: &mut Context<Self>,
    ) -> Div {
        // Said the way the filter column says it: on keeps to what fits.
        let label = if self.ui.page == Page::PackFind {
            tr("Only packs that fit")
        } else {
            tr("Only mods that fit")
        };
        let show_all_toggle = div()
            .id("alt-show-all")
            .flex()
            .items_center()
            .gap(px(8.))
            .cursor_pointer()
            .child(switch("alt-show-all-switch", !show_all).tab_stop(false))
            .child(div().text_size(px(tokens::LABEL)).child(label))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                flip_show_all(this);
                cx.notify();
            }));
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(12.))
            // The categories keep their own width: with too little room the switch and the sort
            // wrap to a line of their own, instead of squeezing under it. The search is in the
            // band above, at every width.
            .child(div().flex().flex_none().child(category_menu))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(14.))
                    .child(show_all_toggle)
                    .child(sort_menu),
            )
    }

    /// A dropdown of Discover's menu `which`: its field, and the list of options under it while
    /// it is open. A pick runs its function on the launcher and closes the menu.
    pub(in crate::mods) fn discover_menu(
        &self,
        id: &'static str,
        which: Menu,
        items: Vec<Item>,
        picks: Vec<Pick>,
        max_width: Option<f32>,
        cx: &mut Context<Self>,
    ) -> Div {
        let menu = self.discover_dropdown(id, which, items, picks, cx);
        match max_width {
            Some(width) => menu.max_width(width).build(),
            None => menu.build(),
        }
    }

    /// The dropdown behind [`Self::discover_menu`], wired to `which` but not yet built.
    fn discover_dropdown(
        &self,
        id: &'static str,
        which: Menu,
        items: Vec<Item>,
        picks: Vec<Pick>,
        cx: &mut Context<Self>,
    ) -> Dropdown {
        let open = self.mods_state.menu == Some(which);
        let picks: Rc<Vec<Pick>> = Rc::new(picks);
        let (toggle, close, pick) = (cx.entity(), cx.entity(), cx.entity());
        Dropdown::new(id, items, open)
            .on_toggle(move |_, cx| {
                toggle.update(cx, |view, cx| {
                    let was = view.mods_state.menu;
                    view.close_menus();
                    view.mods_state.menu = match was {
                        Some(m) if m == which => None,
                        _ => Some(which),
                    };
                    cx.notify();
                })
            })
            .on_close(move |_, cx| {
                close.update(cx, |view, cx| {
                    view.mods_state.menu = None;
                    cx.notify();
                })
            })
            .on_pick(move |n, _, cx| {
                pick.update(cx, |view, cx| {
                    picks[n](view);
                    view.mods_state.menu = None;
                    cx.notify();
                })
            })
    }
}

fn search_fade(last: Option<Fade>, on: bool, now: Instant) -> Option<Fade> {
    if last.map_or(on, |fade| fade.on != on) {
        let mut fade = Fade::toward(last, on, now);
        fade.motion = SEARCH_FOCUS;
        Some(fade)
    } else {
        last
    }
}

/// The band's search grows and drops from its resting position as it gains focus.
pub(in crate::mods) fn band_search(search: Stateful<Div>, progress: f32) -> Div {
    let p = palette();
    let accent = c(p.accent);
    let field = search
        .relative()
        .top(px(16. * progress))
        .w_full()
        .min_w(px(0.))
        .max_w(px(BAND_SEARCH + 120. * progress))
        .h(px(46. + 6. * progress))
        .pl(px(14.))
        .gap(px(12.))
        .text_size(px(tokens::BODY))
        .border_color(c(p.line).blend(accent.opacity(progress)))
        .when(progress > 0., |d| {
            d.shadow(vec![
                gpui::BoxShadow {
                    color: gpui::black().opacity(0.35 * progress),
                    offset: gpui::point(px(0.), px(10.)),
                    blur_radius: px(24.),
                    spread_radius: px(0.),
                    inset: false,
                },
                gpui::BoxShadow {
                    color: accent.opacity(0.2 * progress),
                    offset: gpui::point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(3.),
                    inset: false,
                },
            ])
        });
    div().flex().justify_center().w_full().child(field)
}

/// The line over the results (how many, or where they come from) with the sort menu at its
/// right end.
pub(in crate::mods) fn results_head(line: Option<AnyElement>, sort: Div) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .child(div().min_w_0().children(line))
        .child(sort)
}

/// A menu's options as the dropdown's items and what each does.
pub(in crate::mods) fn menu_parts(options: Vec<MenuOption>) -> (Vec<Item>, Vec<Pick>) {
    options
        .into_iter()
        .map(|(label, current, pick)| (Item::new(label).current(current), pick))
        .unzip()
}

pub(in crate::mods) fn summary_count_line(
    total: usize,
    fitting: usize,
    other: usize,
    show_all: bool,
    profile_name: &str,
    build_label: Option<&str>,
) -> String {
    let target = match build_label {
        Some(build) => trf(
            "{profile} ({build})",
            &[("profile", profile_name), ("build", build)],
        ),
        None => profile_name.to_owned(),
    };
    if show_all && other > 0 {
        trf(
            "{total} mods total · {fit} fit {target} · {other} for other builds",
            &[
                ("total", &total.to_string()),
                ("fit", &fitting.to_string()),
                ("target", &target),
                ("other", &other.to_string()),
            ],
        )
    } else if build_label.is_some() {
        if total == 1 {
            trf("1 mod fits {target}", &[("target", &target)])
        } else {
            trf(
                "{count} mods fit {target}",
                &[("count", &total.to_string()), ("target", &target)],
            )
        }
    } else if total == 1 {
        tr("1 mod").to_owned()
    } else {
        trf("{count} mods", &[("count", &total.to_string())])
    }
}
