//! Picking one of the player's worlds for a server: first the profile (its mark, its name and how
//! many worlds it has), then that profile's worlds with a search over them. The profile list is
//! left out when only one profile has worlds. The Create dialog's One of my worlds and the World
//! section's Replace world use it, and the state is kept by whoever shows it, named by [`PickFor`].
use super::world::{Replace, WorldDialog};
use super::*;
use crate::widgets::field::field_box;
use gpui::ElementId;
use sunrise_launcher::worlds::World;

/// Mod ids a world's saved list may name that are the game itself, which every server has.
const THE_GAME: [&str; 5] = ["minecraft", "sunrise", "forge", "neoforge", "fml"];

/// The mods `world` was last saved with that a new server doesn't have: a server starts with
/// none, and the game refuses to open a world whose mods are missing (`servers::missing_mods`).
pub(crate) fn world_mods(world: &World) -> Vec<String> {
    (world.mods.iter())
        .filter(|id| !THE_GAME.contains(&id.as_str()))
        .cloned()
        .collect()
}

/// A warning that the world's mods are missing on the server, naming them; None without any.
pub(super) fn mods_warning(mods: &[String]) -> Option<Div> {
    (!mods.is_empty()).then(|| {
        crate::widgets::feedback::banner(
            crate::widgets::feedback::Tone::Warning,
            tr("This world was played with mods. The server has none, so it may refuse to open it."),
            Some(mods.join(", ").into()),
        )
    })
}

/// How tall the list grows before it scrolls.
const LIST_MAX_H: f32 = 300.;
/// A row's world picture or profile mark.
const TILE: f32 = 42.;

/// Whose picker is drawn: where its state lives and what a pick does.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum PickFor {
    /// The Create dialog's One of my worlds: a pick names the new server after the world.
    Create,
    /// The World section's Replace world: a pick asks to be sure.
    World,
}

/// One profile's worlds.
pub(crate) struct ProfileWorlds {
    /// The profile's id, for its mark; None for the game folder used when there are no profiles.
    pub(crate) id: Option<String>,
    pub(crate) name: String,
    /// The last played first.
    pub(crate) worlds: Vec<World>,
}

/// The picker's state.
#[derive(Default)]
pub(crate) struct PickWorld {
    /// The profiles with worlds, in the profile list's order.
    pub(crate) profiles: Vec<ProfileWorlds>,
    /// The profile whose worlds show; None while the profiles do.
    pub(crate) profile: Option<usize>,
    /// The world picked: its folder.
    pub(crate) picked: Option<PathBuf>,
}

impl PickWorld {
    /// The worlds of every profile in `instances` (the game folder when there are none) that has
    /// any. With only one, its worlds show at once.
    pub(crate) fn load(instances: &[sunrise_launcher::instances::Instance]) -> Self {
        let mut homes: Vec<(Option<String>, String, PathBuf)> = instances
            .iter()
            .map(|i| (Some(i.id.clone()), i.name.clone(), i.home.clone()))
            .collect();
        if homes.is_empty() {
            homes.push((None, String::new(), backend::game_home()));
        }
        let mut seen: Vec<PathBuf> = Vec::new();
        let mut profiles = Vec::new();
        for (id, name, home) in homes {
            if seen.contains(&home) {
                continue;
            }
            let worlds = servers::player_world_list(&home);
            seen.push(home);
            if !worlds.is_empty() {
                profiles.push(ProfileWorlds { id, name, worlds });
            }
        }
        let profile = (profiles.len() == 1).then_some(0);
        PickWorld {
            profiles,
            profile,
            picked: None,
        }
    }

    /// Whether there is a world to pick.
    pub(crate) fn any(&self) -> bool {
        !self.profiles.is_empty()
    }

    /// The world picked.
    pub(crate) fn picked_world(&self) -> Option<&World> {
        let picked = self.picked.as_ref()?;
        self.profiles
            .iter()
            .flat_map(|p| &p.worlds)
            .find(|w| &w.path == picked)
    }

    /// The mods the world picked was played with that a server lacks (see [`world_mods`]).
    pub(crate) fn picked_mods(&self) -> Vec<String> {
        self.picked_world().map(world_mods).unwrap_or_default()
    }

    /// Back from a profile's worlds to the profiles, when there are profiles to go back to.
    /// Whether it went back.
    pub(crate) fn back(&mut self) -> bool {
        if self.profile.is_some() && self.profiles.len() > 1 {
            self.profile = None;
            self.picked = None;
            return true;
        }
        false
    }
}

/// `w`'s name and folder, searched for `query` (any case).
fn matches(w: &World, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty()
        || w.name.to_lowercase().contains(&query)
        || w.folder.to_lowercase().contains(&query)
}

/// A row to press: outlined, in the accent's ring and tint while chosen.
fn pick_row(id: ElementId, on: bool) -> Stateful<Div> {
    let p = palette();
    div()
        .id(id)
        .tab_index(0)
        .seen()
        .flex()
        .items_center()
        .gap(px(12.))
        .p(px(8.))
        .pr(px(14.))
        .rounded(tokens::r(tokens::R_CONTROL))
        .border_1()
        .border_color(if on {
            rgb(p.accent)
        } else {
            p.input_edge().into()
        })
        .bg(rgb(if on { p.selected } else { p.field }))
        .when(!on, |d| d.hover(|s| s.border_color(rgb(palette().muted))))
        .focus_visible(|s| s.border_color(rgb(palette().focus)))
        .cursor_pointer()
}

/// A row's two lines: the name over a muted line.
fn row_words(name: String, about: String) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .truncate()
                .text_size(px(tokens::BODY))
                .font_weight(FontWeight::SEMIBOLD)
                .child(name),
        )
        .child(
            div()
                .truncate()
                .text_size(px(tokens::SMALL))
                .text_color(rgb(palette().muted))
                .child(about),
        )
}

/// The list the rows go in: it scrolls once it is tall.
fn list(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .gap(px(6.))
        .max_h(px(LIST_MAX_H))
        .overflow_y_scroll()
}

impl Launcher {
    fn pick_state(&self, of: PickFor) -> Option<&PickWorld> {
        match of {
            PickFor::Create => self.servers.create.as_ref().map(|c| &c.pick),
            PickFor::World => match self.servers.world.dialog.as_ref() {
                Some(WorldDialog::Replace(Replace::Mine(pick))) => Some(pick),
                _ => None,
            },
        }
    }

    fn pick_state_mut(&mut self, of: PickFor) -> Option<&mut PickWorld> {
        match of {
            PickFor::Create => self.servers.create.as_mut().map(|c| &mut c.pick),
            PickFor::World => match self.servers.world.dialog.as_mut() {
                Some(WorldDialog::Replace(Replace::Mine(pick))) => Some(pick),
                _ => None,
            },
        }
    }

    /// The picker: the profiles, or the chosen profile's worlds.
    pub(super) fn pick_world(&mut self, of: PickFor, width: f32, cx: &mut Context<Self>) -> Div {
        match self.pick_state(of).map(|s| s.profile) {
            Some(Some(n)) => self.pick_world_worlds(of, n, width, cx),
            Some(None) => self.pick_world_profiles(of, cx),
            None => div(),
        }
    }

    /// The profiles with worlds: each with its mark, its name and how many worlds it has.
    fn pick_world_profiles(&mut self, of: PickFor, cx: &mut Context<Self>) -> Div {
        let rows: Vec<(Option<String>, String, usize)> = self
            .pick_state(of)
            .map(|s| {
                s.profiles
                    .iter()
                    .map(|p| (p.id.clone(), p.name.clone(), p.worlds.len()))
                    .collect()
            })
            .unwrap_or_default();
        let mut out = list("host-pick-profiles");
        for (n, (id, name, count)) in rows.into_iter().enumerate() {
            let instance = id
                .as_ref()
                .and_then(|id| self.instances.list.iter().find(|i| &i.id == id))
                .cloned();
            let mark = match &instance {
                Some(i) => self.profile_mark(i, TILE),
                None => div(),
            };
            let about = if count == 1 {
                tr("1 world").to_string()
            } else {
                trf("{count} worlds", &[("count", &count.to_string())])
            };
            let row = pick_row(ElementId::named_usize("host-pick-profile", n), false)
                .child(mark)
                .child(row_words(name, about))
                .child(crate::widgets::icons::line(
                    "arrow-right-01",
                    16.,
                    rgb(palette().muted).into(),
                ))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if let Some(s) = this.pick_state_mut(of) {
                        s.profile = Some(n);
                        s.picked = None;
                    }
                    this.servers.text(Field::WorldSearch).set(String::new());
                    cx.notify();
                }));
            out = out.child(row);
        }
        div().flex().flex_col().child(out)
    }

    /// One profile's worlds under the search field: each with its picture, its name, and its
    /// game mode and when it was last played.
    fn pick_world_worlds(
        &mut self,
        of: PickFor,
        profile: usize,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let query = self.servers.value(Field::WorldSearch).to_string();
        let (worlds, picked): (Vec<World>, Option<PathBuf>) = self
            .pick_state(of)
            .map(|s| {
                let worlds = s.profiles.get(profile).map_or_else(Vec::new, |p| {
                    p.worlds
                        .iter()
                        .filter(|w| matches(w, &query))
                        .cloned()
                        .collect()
                });
                (worlds, s.picked.clone())
            })
            .unwrap_or_default();
        let focused = self.servers.has_focus(Field::WorldSearch);
        let search_box = field_box(focused, false)
            .gap(px(8.))
            .child(crate::widgets::icons::line(
                "search-01",
                16.,
                rgb(palette().muted).into(),
            ));
        let search = self
            .field_on(
                Field::WorldSearch,
                tr("Search your worlds"),
                width,
                search_box,
                cx,
            )
            .w_full();
        let mut rows = list("host-pick-worlds");
        if worlds.is_empty() {
            rows = rows.child(
                div()
                    .py(px(16.))
                    .flex()
                    .justify_center()
                    .text_color(rgb(palette().muted))
                    .child(crate::selectable::selectable(tr("No worlds found"))),
            );
        }
        for (n, w) in worlds.iter().enumerate() {
            rows = rows.child(self.pick_world_row(of, n, w, picked.as_ref() == Some(&w.path), cx));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(search)
            .child(rows)
    }

    /// A world to pick: its picture, its name, its game mode and when it was last played, and a
    /// tick once it is picked.
    fn pick_world_row(
        &mut self,
        of: PickFor,
        n: usize,
        w: &World,
        on: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let about = format!(
            "{} · {}",
            tr(w.mode),
            crate::home::sentence(&crate::worlds_page::ago(w.last_played))
        );
        let path = w.path.clone();
        pick_row(ElementId::named_usize("host-pick-world", n), on)
            .child(self.world_icon(w, TILE))
            .child(row_words(w.name.clone(), about))
            .when(on, |d| {
                d.child(crate::widgets::icons::line(
                    "tick-02",
                    18.,
                    rgb(palette().accent_ink).into(),
                ))
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.world_picked(of, path.clone());
                cx.notify();
            }))
    }

    /// `path` is picked: what that does depends on whose picker it is.
    fn world_picked(&mut self, of: PickFor, path: PathBuf) {
        let Some(s) = self.pick_state_mut(of) else {
            return;
        };
        s.picked = Some(path.clone());
        let world = s.picked_world().map(|w| (w.name.clone(), world_mods(w)));
        let Some((name, mods)) = world else {
            return;
        };
        match of {
            PickFor::Create => self.servers.text(Field::Name).set(name),
            PickFor::World => {
                let sure = Replace::Sure {
                    source: path,
                    name,
                    mods,
                };
                self.servers.world.dialog = Some(WorldDialog::Replace(sure));
            }
        }
    }
}

#[cfg(test)]
mod tests;
