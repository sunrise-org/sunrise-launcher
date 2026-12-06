//! A hosted server's Players section: who can join, and its whitelist, operators and bans, each
//! with a field to add a name to it.
use super::*;
use crate::widgets::button::{button, Look, Size, Style};
use crate::widgets::nav::{tab_row, tabs};

mod list;
#[cfg(test)]
mod tests;

use list::Lists;

/// The lists the Players section switches between.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum PlayersTab {
    #[default]
    Whitelist,
    Operators,
    Banned,
}

impl PlayersTab {
    const ALL: [PlayersTab; 3] = [Self::Whitelist, Self::Operators, Self::Banned];

    fn label(self) -> &'static str {
        match self {
            Self::Whitelist => crate::i18n::tr_key("Whitelist"),
            Self::Operators => crate::i18n::tr_key("Operators"),
            Self::Banned => crate::i18n::tr_key("Banned"),
        }
    }

    /// What the add button beside the name field says.
    fn verb(self) -> &'static str {
        match self {
            Self::Whitelist => crate::i18n::tr_key("Add"),
            Self::Operators => crate::i18n::tr_key("Make operator"),
            Self::Banned => crate::i18n::tr_key("Ban"),
        }
    }

    fn empty(self) -> &'static str {
        match self {
            Self::Whitelist => crate::i18n::tr_key("No one on the whitelist"),
            Self::Operators => crate::i18n::tr_key("No operators"),
            Self::Banned => crate::i18n::tr_key("No one is banned"),
        }
    }

    /// The file vanilla keeps this list in.
    pub(crate) fn file(self) -> &'static str {
        match self {
            Self::Whitelist => "whitelist.json",
            Self::Operators => "ops.json",
            Self::Banned => "banned-players.json",
        }
    }

    /// Whether `name` is on this list of the server in `dir` already.
    pub(crate) fn lists(self, dir: &Path, name: &str) -> bool {
        servers::names(dir, self.file())
            .iter()
            .any(|n| n.eq_ignore_ascii_case(name))
    }

    /// The job's label and the `sunrise-server` command that puts `name` on this list.
    pub(crate) fn add(self, name: String) -> (&'static str, Vec<String>) {
        match self {
            Self::Whitelist => (
                crate::i18n::tr_key("Updating the list"),
                vec!["whitelist".into(), "add".into(), name],
            ),
            Self::Operators => (
                crate::i18n::tr_key("Changing operators"),
                vec!["op".into(), name],
            ),
            Self::Banned => (
                crate::i18n::tr_key("Banning a player"),
                vec!["ban".into(), name],
            ),
        }
    }
}

/// The Players section's own state, kept while the server stays open.
#[derive(Default)]
pub(crate) struct PlayersView {
    pub(crate) tab: PlayersTab,
}

/// A small outlined button of a player's row, running `action` when clicked while `enabled`.
fn small_button(
    id: ElementId,
    text: impl Into<SharedString>,
    enabled: bool,
    cx: &mut Context<Launcher>,
    action: impl Fn(&mut Launcher) + 'static,
) -> Stateful<Div> {
    let look = Look::new(Style::Secondary, Size::Small).disabled(!enabled);
    let b = button(id, text, look);
    if enabled {
        b.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            action(this);
            cx.notify();
        }))
    } else {
        b
    }
}

impl Launcher {
    pub(super) fn host_players(
        &mut self,
        dir: &Path,
        status: &Status,
        cx: &mut Context<Self>,
    ) -> Div {
        let tab = self.servers.players.tab;
        let lists = Lists::read(dir, status);
        let list = self.player_list(&lists, tab, cx);
        let who = self.who_can_join(cx);
        let strip = self.players_tabs(&lists, tab, cx);
        let add = self.add_player_line(tab, cx);
        div()
            .flex()
            .flex_col()
            .child(who)
            .child(div().h(px(24.)))
            .child(strip)
            .child(add)
            .child(list)
    }

    /// Kick, Make or Remove operator, and Ban for the player `name`: on each row of Players, and
    /// on the Overview's players online. Kick shows only while they are `online`. `id` keeps the
    /// buttons of one list apart from another's, `i` those of one row from the next.
    pub(super) fn host_player_actions(
        &self,
        id: &str,
        i: usize,
        name: &str,
        op: bool,
        online: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let idle = self.servers.busy.is_none();
        let (kick, toggle, ban) = (name.to_string(), name.to_string(), name.to_string());
        let mut actions = div().flex().items_center().gap(px(8.));
        if online {
            let kick_id = ElementId::named_usize(format!("{id}-kick"), i);
            actions = actions.child(small_button(kick_id, tr("Kick"), true, cx, move |this| {
                this.api_command(format!("kick {kick}"))
            }));
        }
        let op_label = tr(if op {
            "Remove operator"
        } else {
            "Make operator"
        });
        let op_id = ElementId::named_usize(format!("{id}-op"), i);
        actions = actions.child(small_button(op_id, op_label, idle, cx, move |this| {
            let verb = if op { "deop" } else { "op" };
            this.server_command(
                crate::i18n::tr_key("Changing operators"),
                vec![verb.into(), toggle.clone()],
            );
        }));
        let ban_id = ElementId::named_usize(format!("{id}-ban"), i);
        actions.child(small_button(ban_id, tr("Ban"), idle, cx, move |this| {
            let (label, args) = PlayersTab::Banned.add(ban.clone());
            this.server_command(label, args);
        }))
    }

    /// The card over the lists: whether only the whitelist can join, or anyone with the address.
    fn who_can_join(&self, cx: &mut Context<Self>) -> Div {
        let p = palette();
        let only_added = self
            .servers
            .shown("server", "whitelist")
            .parse::<bool>()
            .unwrap_or(true);
        let options: [(bool, SharedString); 2] = [
            (true, tr("Only players you add").into()),
            (false, tr("Anyone with the address").into()),
        ];
        let this = cx.entity();
        let pick = choices(
            "host-who-can-join",
            &options,
            only_added,
            move |v, _, cx| {
                if v != only_added {
                    this.update(cx, |this, cx| {
                        this.set_setting("server.whitelist", v.to_string());
                        cx.notify();
                    });
                }
            },
        );
        let help = tr(if only_added {
            "Only players on the whitelist can join."
        } else {
            "Anyone with the address can join."
        });
        // In a narrow window the choice goes under the words rather than squeezing them.
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(16.))
            .p(px(18.))
            .rounded(tokens::r(tokens::R_CARD))
            .border_1()
            .border_color(rgb(p.line))
            .bg(rgb(p.card_color))
            .child(
                div()
                    .flex_1()
                    .min_w(px(200.))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.text))
                            .child(crate::selectable::selectable(tr("Who can join"))),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(p.muted))
                            .child(crate::selectable::selectable(help)),
                    ),
            )
            .child(pick)
    }

    /// Whitelist, Operators and Banned, each with how many names it has.
    fn players_tabs(&self, lists: &Lists, tab: PlayersTab, cx: &mut Context<Self>) -> Div {
        let labels: Vec<(PlayersTab, SharedString)> = PlayersTab::ALL
            .iter()
            .map(|&t| {
                let n = crate::join::group_digits(lists.count(t) as u64);
                (t, format!("{}  {n}", tr(t.label())).into())
            })
            .collect();
        let this = cx.entity();
        let strip = tabs("host-players-tabs", &labels, tab, move |t, _, cx| {
            this.update(cx, |this, cx| {
                this.servers.players.tab = t;
                if this
                    .servers
                    .invalid
                    .is_some_and(|(f, _)| f == Field::AddPlayer)
                {
                    this.servers.invalid = None;
                }
                cx.notify();
            })
        });
        tab_row(strip, None)
    }

    /// The name field, its button (Add, Make operator or Ban, by the list open) and why a name
    /// was refused.
    fn add_player_line(&mut self, tab: PlayersTab, cx: &mut Context<Self>) -> Div {
        let idle = self.servers.busy.is_none();
        let refused = self
            .servers
            .invalid
            .and_then(|(f, e)| (f == Field::AddPlayer).then_some(e));
        let look = Look::new(Style::Secondary, Size::Medium)
            .icon("plus-sign")
            .disabled(!idle);
        let add = button("host-add-player", tr(tab.verb()), look).h(px(tokens::FIELD));
        let add = if idle {
            add.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.add_player();
                cx.notify();
            }))
        } else {
            add
        };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .mt(px(16.))
            .mb(px(6.))
            .child(self.host_field(Field::AddPlayer, tr("A player's name"), 320., cx))
            .child(add)
            .children(refused.map(|e| {
                div()
                    .text_size(px(13.))
                    .text_color(rgb(palette().danger))
                    .child(crate::selectable::selectable(tr(e)))
            }))
    }
}
