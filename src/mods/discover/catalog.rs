//! Discover's page body: the registry read (loading, failed or ready), the notices above the list,
//! and the list of mod cards with its empty states.
use super::*;
use crate::widgets::button::{button, Look, Size, Style};

impl Launcher {
    pub(in crate::mods) fn discover(
        &mut self,
        window: &mut Window,
        focus: &FocusHandle,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let V2Catalog::Failed(error) = &self.mods_state.v2_catalog {
            let body = self.registry_failed(error, cx);
            return self
                .discover_shell(KindTab::Mods, None, body, cx)
                .into_any_element();
        }
        if matches!(self.mods_state.v2_catalog, V2Catalog::Ready { .. }) {
            let search_focus = self.discover_search_focus(focus, window, cx);
            let search = self.discover_search(KindTab::Mods, focus, window, search_focus.field, cx);
            let body = self.discover_ready(cx);
            return self
                .discover_shell(
                    KindTab::Mods,
                    Some(band_search(search, search_focus.field)),
                    body,
                    cx,
                )
                .into_any_element();
        }
        self.discover_shell(KindTab::Mods, None, self.registry_loading(), cx)
            .into_any_element()
    }

    /// The registry is still being read: placeholder cards in the list's shape, breathing.
    fn registry_loading(&self) -> Div {
        div()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .child(crate::widgets::feedback::skeleton_tiles(
                tile_columns(self.discover_list_width()),
                4,
            ))
    }

    /// The registry can't be read and nothing saved is shown: why, and Try again.
    fn registry_failed(&self, error: &str, cx: &mut Context<Self>) -> Div {
        let retry = secondary("alt-retry", tr("Try again")).on_click(cx.listener(
            |this, _: &ClickEvent, _, cx| {
                this.ensure_v2_catalog(true);
                cx.notify();
            },
        ));
        empty_state_icon(
            Some("alert-02"),
            tr("The Sunrise registry can't be reached"),
            error.to_owned(),
            Some(retry.into_any_element()),
        )
    }

    /// The registry is read: the notices, the filter row, the list and its empty states.
    fn discover_ready(&mut self, cx: &mut Context<Self>) -> Div {
        let V2Catalog::Ready {
            cards,
            collections,
            categories,
            ..
        } = &self.mods_state.v2_catalog
        else {
            return div();
        };
        let (cards, collections, categories) =
            (cards.clone(), collections.clone(), categories.clone());
        let f = self.mods_state.filters.clone();
        let matching = discover_v2::discover(&cards, &f);
        // The count line counts every mod that matches, the ones a collection card holds too, and
        // each in-game mod ID once.
        let (matched, fitting_shown) = discover_v2::distinct_mod_count(&cards, &matching);
        let profile_name = self.adding_to_name();
        let build_label = self
            .selected_exact_build()
            .as_deref()
            .map(crate::sheets::build_name);
        let wide = self.discover_sidebar_shown();
        let (filter_row, head_sort) = self.discover_filters(&categories, &f, wide, cx);
        let mut results = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(14.))
            .children(self.discover_notices(cx));
        let count = (matched > 0).then(|| {
            count_line(CountLine {
                total: matched,
                fitting: fitting_shown,
                other: matched.saturating_sub(fitting_shown),
                show_all: f.show_all,
                profile: &profile_name,
                build: build_label.as_deref(),
            })
        });
        results = match head_sort {
            Some(sort) => {
                results.child(results_head(count.map(IntoElement::into_any_element), sort))
            }
            None => results.children(count),
        };
        let results = results.child(self.discover_tiles(&cards, &collections, &f, matching, cx));
        if !wide {
            return div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .gap(px(14.))
                .children(filter_row)
                .child(results);
        }
        let all_matching = discover_v2::discover(
            &cards,
            &discover_v2::V2Filters {
                category: None,
                ..f.clone()
            },
        );
        let all = discover_v2::distinct_mod_count(&cards, &all_matching).0;
        let counts = discover_v2::category_counts(&cards, &categories, &f);
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .gap(px(20.))
            .child(self.discover_sidebar(all, counts, cx))
            .child(results)
    }

    /// Wide windows put the sort at the head of the results; narrow ones use the filter row.
    fn discover_filters(
        &self,
        categories: &[String],
        f: &discover_v2::V2Filters,
        wide: bool,
        cx: &mut Context<Self>,
    ) -> (Option<Div>, Option<Div>) {
        let (sort_items, sort_picks) = menu_parts(sort_options(f.sort));
        let sort = self.discover_menu(
            "alt-sort-menu",
            Menu::Sort,
            sort_items,
            sort_picks,
            None,
            cx,
        );
        if wide {
            return (None, Some(sort));
        }
        let (items, picks) = menu_parts(category_options(categories, f.category.as_ref()));
        let category = self.discover_menu(
            "alt-category-menu",
            Menu::Category,
            items,
            picks,
            Some(220.),
            cx,
        );
        let row = self.filter_bar(
            category,
            f.show_all,
            |this| {
                this.mods_state.filters.show_all = !this.mods_state.filters.show_all;
                this.mods_state.limit = 0;
            },
            sort,
            cx,
        );
        (Some(row), None)
    }

    fn discover_tiles(
        &mut self,
        cards: &[discover_v2::V2Card],
        collections: &[discover_v2::V2Collection],
        f: &discover_v2::V2Filters,
        mut shown: Vec<usize>,
        cx: &mut Context<Self>,
    ) -> Div {
        discover_v2::fold_members(&mut shown, collections, f);
        let installed = self.discover_installed_projects();
        let tiles = super::super::ports::preferred_port_tiles(cards, &shown, &installed);
        let words = discover_v2::query_words(&f.text);
        let sorted = discover_v2::sort_discover(cards, f, &words, tiles.keys().copied());
        let grid = self.discover_list(&sorted, cards, &tiles, &words, cx);
        let profile_target = self.adding_to_name();
        let empty = self.discover_empty_state(
            f,
            discover_v2::hidden_other_build_count(cards, f),
            !cards.is_empty(),
            &profile_target,
            cx,
        );
        let shown_collections = discover_v2::discover_collections(collections, cards, f);
        let results =
            self.with_collections(grid, collections, &shown_collections, cards, &words, cx);
        let shown_total = sorted.len().max(shown_collections.len());
        self.discover_results(results, shown_total, "discover", empty, cx)
    }

    /// Notices above the list: a stale or cached registry, a fit check that stopped, a build the
    /// registry doesn't list yet.
    fn discover_notices(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out: Vec<AnyElement> = Vec::new();
        let build_label = self
            .selected_exact_build()
            .as_deref()
            .map(crate::sheets::build_name);
        if let V2Catalog::Ready {
            stale_warning,
            from_cache,
            build_listed,
            ..
        } = &self.mods_state.v2_catalog
        {
            if let Some(warning) = stale_warning {
                out.extend(self.registry_notice(
                    ("registry-stale", "alt-v2-stale-dismiss"),
                    warning.clone(),
                    ("alt-v2-refresh", tr("Refresh")),
                    |this| this.ensure_v2_catalog(true),
                    cx,
                ));
            } else if *from_cache {
                out.extend(self.registry_notice(
                    ("registry-offline", "alt-v2-offline-dismiss"),
                    tr("Showing the saved registry list while offline."),
                    ("alt-v2-offline-retry", tr("Try again")),
                    |this| this.ensure_v2_catalog(true),
                    cx,
                ));
            }
            if !build_listed {
                if let Some(build) = build_label.as_deref() {
                    out.push(
                        note(trf(
                            "{build} isn't in the Sunrise registry yet: mods are checked on this computer.",
                            &[("build", build)],
                        ))
                        .into_any_element(),
                    );
                }
            }
        }
        if let Some(error) = self.local_fit_failure() {
            let line = trf(
                "Couldn't check which mods fit {build}: {error}",
                &[
                    ("build", build_label.as_deref().unwrap_or_default()),
                    ("error", error),
                ],
            );
            out.extend(self.registry_notice(
                ("local-fit", "alt-local-fit-dismiss"),
                line,
                ("alt-local-fit-retry", tr("Try again")),
                |this| this.retry_local_fit(),
                cx,
            ));
        }
        out
    }

    /// Cull rows outside the viewport after taking one tile per mod and applying the page limit.
    fn discover_list(
        &mut self,
        shown: &[usize],
        cards: &[discover_v2::V2Card],
        alternatives: &std::collections::HashMap<usize, usize>,
        words: &[String],
        cx: &mut Context<Self>,
    ) -> Div {
        let limit = self.mods_state.limit.max(PAGE).min(shown.len());
        let visible = &shown[..limit];
        let cull = self.mods.discover_list.clone();
        cull.items({
            use std::hash::{Hash, Hasher};
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            words.hash(&mut hash);
            for &i in visible {
                cards[i].id.hash(&mut hash);
                alternatives[&i].hash(&mut hash);
            }
            hash.finish()
        });
        let scroll = crate::widgets::scrolls::scrolls("discover");
        let cols = tile_columns(self.discover_list_width());
        cull.column(
            &scroll,
            visible.len().div_ceil(cols),
            12.,
            |_| false,
            |row_idx| {
                let start = row_idx * cols;
                let end = (start + cols).min(visible.len());
                let mut row = div().grid().grid_cols(cols as u16).gap(px(12.));
                for (offset, &i) in visible[start..end].iter().enumerate() {
                    row = row.child(self.discover_card(
                        start + offset,
                        &cards[i],
                        alternatives[&i],
                        words,
                        cx,
                    ));
                }
                row
            },
        )
    }

    /// One registry mod's card: its artwork and facts, its control, and what it opens.
    fn discover_card(
        &mut self,
        n: usize,
        card_data: &discover_v2::V2Card,
        alternatives: usize,
        words: &[String],
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let id = card_data.id.clone();
        // Icons are loaded strictly from verified content-addressed pages/<id>/<sha256>.<png|jpg>.
        // Screenshots are never fetched on Discover.
        let picture = card_data
            .icon
            .as_deref()
            .and_then(|rel| self.v2_mod_image(&id, rel, images::ICON));
        let package = self.discover_installed().and_then(|rows| {
            let entry = rows.registry_entry(&id)?;
            rows.archives.get(&entry.file)?.icon.clone()
        });
        let working = self
            .card_working_label(&id)
            .map(|label| button(format!("alt-add-{}", n), label, faded()).into_any_element());
        let issue = self.registry_card_note(&id);
        let control = self.card_control(n, &id, card_data.fit.fits(), working, cx);

        let foot = match (card_data.fit.fitting_version(), card_data.fit.reason()) {
            (Some(version), _) => fit_foot(version, card_data.downloads),
            (None, Some(reason)) => muted(reason).truncate(),
            (None, None) => div(),
        };
        let mut card_el = browse_tile_with_ports(
            ("alt-card", n),
            mod_artwork(picture, package),
            TileText {
                project: &id,
                name: &card_data.name,
                author: &card_data.authors,
                summary: &card_data.summary,
                words,
            },
            foot,
            control,
            issue,
            alternatives,
        );
        if card_data.fit.faded() {
            card_el = card_el.opacity(0.62);
        }
        card_el.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.mods_show_v2_project(id.clone());
            cx.notify();
        }))
    }

    /// What a registry card says where Install goes: a working label, Finishing, the installed
    /// version (or Off), Install, or Install dimmed when the mod doesn't fit this build.
    fn card_control(
        &mut self,
        n: usize,
        id: &str,
        fits: bool,
        working: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if working.is_some() {
            return working;
        }
        let installed = self.discover_installed();
        let entry = installed.and_then(|rows| rows.registry_entry(id));
        let installed_version = entry.map(|entry| entry.number.clone());
        // An installed mod says so once, where Install would be: its version, and Off when the mod
        // is turned off (a build switch holds off a mod that doesn't fit the new build).
        let off = entry
            .and_then(sunrise::mod_id)
            .zip(installed)
            .is_some_and(|(mod_id, rows)| !rows.enabled.contains(mod_id));
        // An install that just ended keeps saying so until the installed list it changed has been
        // read again, rather than offering Install for a moment.
        let rereading = installed_version.is_none()
            && self.mods_state.snapshot.as_ref().is_some_and(|s| s.reading)
            && matches!(
                self.registry_card(id),
                Some(crate::mods_page::install::Card::Done(outcome))
                    if outcome.failure.is_none()
            );
        if rereading {
            return Some(
                button(format!("alt-add-{}", n), tr("Finishing…"), faded()).into_any_element(),
            );
        }
        if let (Some(rows), Some(version)) = (installed, installed_version.as_deref()) {
            return Some(if off {
                status(
                    "minus-sign",
                    trf("Off · {version}", &[("version", version)]),
                    palette().muted,
                )
                .into_any_element()
            } else {
                install_fact(version, rows.registry_pending(id)).into_any_element()
            });
        }
        if !fits {
            // Non-fitting cards in Show all display Install disabled.
            return Some(
                button(format!("alt-add-{}", n), tr("Install"), faded())
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .into_any_element(),
            );
        }
        let id_for_add = id.to_owned();
        Some(
            secondary(format!("alt-add-{}", n), tr("Install"))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.add_v2(id_for_add.clone());
                    cx.notify();
                }))
                .into_any_element(),
        )
    }

    fn discover_empty_state(
        &self,
        f: &discover_v2::V2Filters,
        hidden_other_builds: usize,
        has_any_cards: bool,
        profile_target: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let show_all = |cx: &mut Context<Self>| {
            primary("alt-discover-show-all", tr("Show all")).on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    this.mods_state.filters.show_all = true;
                    this.mods_state.limit = 0;
                    cx.notify();
                },
            ))
        };
        if !f.show_all && (hidden_other_builds > 0 || has_any_cards) {
            let title = if f.text.is_empty() && f.category.is_none() {
                trf("No mods fit {target} yet", &[("target", profile_target)])
            } else {
                trf(
                    "No matching mods fit {target}",
                    &[("target", profile_target)],
                )
            };
            let line = if hidden_other_builds > 0 {
                if !f.text.trim().is_empty() {
                    if hidden_other_builds == 1 {
                        trf(
                            "1 mod matches \"{query}\" on other builds. Turn on Show all.",
                            &[("query", f.text.trim())],
                        )
                    } else {
                        trf(
                            "{count} mods match \"{query}\" on other builds. Turn on Show all.",
                            &[
                                ("count", &hidden_other_builds.to_string()),
                                ("query", f.text.trim()),
                            ],
                        )
                    }
                } else if hidden_other_builds == 1 {
                    tr("1 mod fits other builds. Turn on Show all.").to_owned()
                } else {
                    trf(
                        "{count} mods fit other builds. Turn on Show all.",
                        &[("count", &hidden_other_builds.to_string())],
                    )
                }
            } else {
                tr("Try another search, or turn on Show all.").to_owned()
            };
            return empty_state_icon(
                Some("search-01"),
                title,
                line,
                Some(show_all(cx).into_any_element()),
            )
            .into_any_element();
        }
        let has_filters = !f.text.trim().is_empty() || f.category.is_some();
        if !has_any_cards && !has_filters {
            // Show all lists every build, so an empty list there means an empty registry.
            let title = if f.show_all {
                tr("The registry lists no mods yet").to_owned()
            } else {
                trf("No mods fit {target} yet", &[("target", profile_target)])
            };
            return empty_state_icon(Some("puzzle"), title, "", None).into_any_element();
        }
        let action = has_filters.then(|| {
            secondary("alt-discover-clear", tr("Clear filters")).on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    this.mods_state.filters.text.clear();
                    this.mods_state.filters.category = None;
                    this.mods_state.find.set(String::new());
                    this.mods_state.limit = 0;
                    cx.notify();
                },
            ))
        });
        empty_state_icon(
            Some("search-01"),
            tr("No matching mods"),
            tr("Clear filters."),
            action.map(|action| action.into_any_element()),
        )
        .into_any_element()
    }
}

/// What the count line says about the list: how many fit the profile and build.
struct CountLine<'a> {
    total: usize,
    fitting: usize,
    other: usize,
    show_all: bool,
    profile: &'a str,
    build: Option<&'a str>,
}

/// The count line above the list, with the sort's summary on the right.
/// How many there are. The sort is the dropdown's to say, not a line of its own.
fn count_line(count: CountLine<'_>) -> Div {
    let line = summary_count_line(
        count.total,
        count.fitting,
        count.other,
        count.show_all,
        count.profile,
        count.build,
    );
    div().flex().flex_none().child(note(line))
}

impl Launcher {
    /// A card-shaped notice above the list: its text in the warning colour, one action, and a
    /// quiet dismiss button. Returns `None` once the player has dismissed this `key` and text.
    fn registry_notice(
        &self,
        dismiss: (&'static str, &'static str),
        text: impl Into<SharedString>,
        button: (&'static str, &'static str),
        action: fn(&mut Launcher),
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (key, dismiss_id) = dismiss;
        let (id, label) = button;
        let text: SharedString = text.into();
        if self.ui.dismissed.hides(key, &text) {
            return None;
        }
        let dismissed = text.clone();
        let close = crate::widgets::button::icon_only(
            dismiss_id,
            crate::widgets::button::Look::new(
                crate::widgets::button::Style::Ghost,
                crate::widgets::button::Size::Small,
            )
            .icon("cancel-01"),
        )
        .tooltip(crate::widgets::tooltip::tip(tr("Dismiss")))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.ui.dismissed.hide(key, dismissed.clone());
            cx.notify();
        }));
        Some(
            card()
                .px(px(12.))
                .py(px(8.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(tokens::SMALL))
                        .text_color(c(palette().warning))
                        .child(text),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(secondary(id, label).on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| {
                                action(this);
                                cx.notify();
                            },
                        )))
                        .child(close),
                )
                .into_any_element(),
        )
    }
}

/// The category options: "All categories", then each category of the registry.
fn category_options(categories: &[String], current: Option<&String>) -> Vec<MenuOption> {
    std::iter::once((
        tr("All categories").into(),
        current.is_none(),
        Box::new(|this: &mut Launcher| {
            this.mods_state.filters.category = None;
            this.mods_state.limit = 0;
        }) as Box<dyn Fn(&mut Launcher)>,
    ))
    .chain(categories.iter().map(|k| {
        let key = k.clone();
        (
            category_label(k).into(),
            current == Some(k),
            Box::new(move |this: &mut Launcher| {
                this.mods_state.filters.category = Some(key.clone());
                this.mods_state.limit = 0;
            }) as Box<dyn Fn(&mut Launcher)>,
        )
    }))
    .collect()
}

/// The sort options, the one in use marked.
fn sort_options(current: V2Sort) -> Vec<MenuOption> {
    V2Sort::ALL
        .into_iter()
        .map(|s| {
            (
                s.label().into(),
                current == s,
                Box::new(move |this: &mut Launcher| {
                    this.mods_state.filters.sort = s;
                    this.mods_state.limit = 0;
                }) as Box<dyn Fn(&mut Launcher)>,
            )
        })
        .collect()
}

/// A card's Install while it can't be pressed.
fn faded() -> Look {
    Look::new(Style::Secondary, Size::Medium).disabled(true)
}
