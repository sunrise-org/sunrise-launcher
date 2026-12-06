//! The Installed and project pages' competing-ports views.

use super::*;
use crate::widgets::button::{button, Look, Size, Style};

impl Launcher {
    pub(crate) fn refresh_mods_after_port_switch(
        &mut self,
        notice: Result<String, String>,
        open_project_id: Option<String>,
    ) {
        self.mods_state.snapshot = None;
        self.mods_state.notice = Some(notice);
        if let Some(id) = open_project_id.filter(|_| self.ui.page == Page::Project) {
            self.mods_show_project(id);
        }
    }

    pub(in crate::mods) fn other_ports_card(
        &self,
        project_id: &str,
        installed_row: Option<&Row>,
        busy: bool,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if installed_row.is_some_and(|row| row.local.is_some()) {
            return None;
        }
        let catalog = v2::known_index()?;
        let index = &catalog.index;
        let current = index
            .project(project_id)
            .or_else(|| index.project_by_slug(project_id));
        let mod_id = current
            .map(|p| p.mod_id.as_str())
            .or_else(|| installed_row.map(|r| r.id.as_str()))?;
        let current_id = current.map_or(project_id, |p| p.id.as_str());
        let installed = self.installed_port(index, mod_id);
        let build = self.selected_exact_build();
        let local = self.local_fits(index, build.as_deref());
        let alternatives = other_ports_for(
            index,
            current_id,
            mod_id,
            installed.as_ref(),
            build.as_deref(),
            &local,
        );
        if alternatives.is_empty() {
            return None;
        }

        Some(
            card()
                .p(px(12.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(tokens::LABEL))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr("Other ports")),
                )
                .children(
                    alternatives
                        .into_iter()
                        .map(|port| other_port_row(port, busy, cx)),
                ),
        )
    }

    fn installed_port(&self, index: &index_v2::Index, mod_id: &str) -> Option<InstalledPort> {
        let entry = self.discover_installed()?.entries.iter().find(|entry| {
            entry
                .in_game_mod_id()
                .is_some_and(|id| id == mod_id || sunrise::mod_id(entry) == Some(mod_id))
        })?;
        let project = index
            .project(&entry.project)
            .or_else(|| index.project_by_slug(&entry.slug));
        Some(InstalledPort {
            project_id: project.map_or_else(|| entry.project.clone(), |p| p.id.clone()),
            version: entry.number.clone(),
            repo: entry
                .repository
                .as_ref()
                .map(|r| &r.name)
                .or_else(|| project.map(|p| &p.repository.name))
                .unwrap_or(&entry.project)
                .clone(),
        })
    }
}

fn other_port_row(port: OtherPortOption, busy: bool, cx: &mut Context<Launcher>) -> Div {
    let details = if let Some(reason) = port.fit.reason() {
        div().child(muted(port.version)).child(note(reason))
    } else {
        muted(trf("{version} · Fits", &[("version", &port.version)]))
    };
    let control = match port.action {
        PortAction::Installed => Some(muted(tr("Installed")).into_any_element()),
        PortAction::Unavailable => None,
        PortAction::Install => {
            let button = button(
                format!("other-port-install-{}", port.project_id),
                tr("Install"),
                Look::new(Style::Secondary, Size::Medium).disabled(busy),
            );
            Some(if busy {
                button.into_any_element()
            } else {
                button
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.add_v2(port.project_id.clone());
                        cx.notify();
                    }))
                    .into_any_element()
            })
        }
        PortAction::Switch(request) => {
            let button = button(
                format!("other-port-switch-{}", port.project_id),
                tr("Switch to this port"),
                Look::new(Style::Secondary, Size::Medium).disabled(busy),
            );
            Some(if busy {
                button.into_any_element()
            } else {
                button
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.begin_provider_switch(request.clone());
                        cx.notify();
                    }))
                    .into_any_element()
            })
        }
    };
    div()
        .border_t_1()
        .border_color(palette().rule())
        .pt(px(8.))
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .text_size(px(tokens::LABEL))
                .font_weight(FontWeight::SEMIBOLD)
                .child(crate::selectable::selectable(port.publisher_repo)),
        )
        .child(details)
        .children(control.map(|control| div().flex().child(control)))
}
