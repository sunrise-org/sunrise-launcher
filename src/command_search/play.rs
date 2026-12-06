//! Play actions for profile and world results.
use super::*;
use crate::widgets::button::{icon_only, Look, Size, Style};
use crate::widgets::tooltip::tip;
use gpui::Modifiers;

pub(super) fn enter_action(target: Option<&Target>, modifiers: Modifiers) -> Press {
    let Some(target) = target else {
        return Press::Stay;
    };
    if modifiers
        == (Modifiers {
            shift: true,
            ..Modifiers::default()
        })
    {
        if target.can_play() {
            Press::Play(target.clone())
        } else {
            Press::Stay
        }
    } else {
        Press::Open(target.clone())
    }
}

impl Target {
    pub(super) fn can_play(&self) -> bool {
        matches!(self, Target::Profile(_) | Target::World { .. })
    }
}

impl Launcher {
    fn search_play_blocked(&self) -> Option<&'static str> {
        if self.any_game() {
            Some(tr("The game is already running."))
        } else {
            self.play_blocked_reason()
        }
    }

    pub(super) fn search_play_button(
        &self,
        n: usize,
        target: Target,
        highlighted: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let blocked = self.search_play_blocked();
        let shortcut = keys(Shortcut::Play);
        let tooltip = trf("Play ({shortcut})", &[("shortcut", &shortcut)]);
        let tooltip = match blocked {
            Some(reason) => format!("{tooltip}\n{reason}"),
            None => tooltip,
        };
        icon_only(
            ElementId::named_usize("search-play", n),
            Look::new(Style::Ghost, Size::Small)
                .icon("play")
                .disabled(blocked.is_some()),
        )
        .when(!highlighted, |d| {
            d.invisible().group_hover("search-row", |s| s.visible())
        })
        .tooltip(tip(tooltip))
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.search_play(target.clone(), cx);
            cx.notify();
        }))
    }

    pub(super) fn search_play(&mut self, target: Target, cx: &mut Context<Self>) {
        if self.search_play_blocked().is_some() {
            return;
        }
        match target {
            Target::Profile(id) => {
                let Some(profile) = self.instances.list.iter().find(|i| i.id == id).cloned() else {
                    return;
                };
                self.close_sheet();
                self.switch_profile(&profile, cx);
                // A profile lock can leave the previous profile selected.
                if self.selected_instance().is_some_and(|i| i.id == id)
                    && self.launch_facts().view().enabled
                    && !self.registry_play_queued()
                {
                    self.press_play();
                }
            }
            Target::World { home, folder } => {
                if !self.selected_instance().is_some_and(|i| i.home == home)
                    || self.worlds.home.as_ref() != Some(&home)
                    || !self.worlds.list.iter().any(|world| world.folder == folder)
                {
                    return;
                }
                self.close_sheet();
                self.show_worlds_tab();
                self.play_to("--world", folder);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
