//! Settings › Help & community: where to ask for help and follow Sunrise (the links the sidebar
//! held before the rework gave it Browse, Skins and Settings).
use super::*;
use crate::widgets::button::{button, Look, Size, Style};

impl Launcher {
    pub(super) fn settings_help(&mut self, cx: &mut Context<Self>) -> Div {
        let link = |id: &'static str, label: &'static str, icon: &'static str, url: String| {
            button(
                id,
                tr(label),
                Look::new(Style::Secondary, Size::Medium)
                    .icon(icon)
                    .disabled(url.is_empty()),
            )
            .when(!url.is_empty(), |d| {
                d.on_click(cx.listener(move |_, _, _, cx| {
                    Launcher::open_url(&url, cx);
                    cx.notify();
                }))
            })
        };
        group(vec![
            row(
                tr("Discord"),
                tr("Help and news."),
                div().child(link(
                    "settings-discord",
                    crate::i18n::tr_key("Open Discord"),
                    "discord",
                    self.links.discord.clone(),
                )),
            ),
            row(
                tr("Website"),
                "",
                div().child(link(
                    "settings-website",
                    crate::i18n::tr_key("Open website"),
                    "earth",
                    self.links.website.clone(),
                )),
            ),
        ])
    }
}
