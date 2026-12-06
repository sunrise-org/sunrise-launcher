//! The Settings section's groups: the server itself, the game it runs, and how it keeps running.
use super::rows::{group, setting_row};
use super::*;

impl Launcher {
    /// Its name in the Hosting list, the line under it in Multiplayer, how many may play at once
    /// and its port.
    pub(super) fn host_settings_server(&mut self, cx: &mut Context<Self>) -> Div {
        let name = self.host_name_field(cx);
        let motd = div().child(self.host_field(Field::Motd, tr("A Minecraft Server"), 260., cx));
        let port = div().child(self.host_field(Field::Port, "25565", 100., cx));
        let port_error = self
            .servers
            .invalid
            .and_then(|(f, e)| (f == Field::Port).then_some(e));
        group(vec![
            setting_row(
                tr("Server name"),
                false,
                tr("Shown in your Hosting list."),
                name,
            ),
            setting_row(
                tr("Message in the server list"),
                self.waits_for_restart("server.motd"),
                tr("Shown under the name in Multiplayer."),
                motd,
            ),
            setting_row(
                tr("Most players at once"),
                self.waits_for_restart("server.max_players"),
                "",
                self.stepper_or("server.max_players", 20, 1..=100, cx),
            ),
            setting_row(
                tr("Port"),
                self.waits_for_restart("server.port"),
                tr(port_error.unwrap_or("1024 to 65535.")),
                port,
            ),
        ])
    }

    /// The rules of the game: its mode, difficulty, PvP, command blocks, spawn protection and how
    /// far the world reaches around each player.
    pub(super) fn host_settings_game(&mut self, running: bool, cx: &mut Context<Self>) -> Div {
        let pvp = match (running, self.servers.pvp) {
            (true, Some(on)) => {
                switch("host-pvp", on).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.servers.pvp = Some(!on);
                    this.api_command(format!("gamerule pvp {}", !on));
                    cx.notify();
                }))
            }
            _ => off(switch("host-pvp", true)),
        };
        group(vec![
            setting_row(
                tr("Game mode"),
                self.waits_for_restart("world.game_mode"),
                tr("For players joining for the first time."),
                self.host_choice("world.game_mode", &MODES, cx),
            ),
            self.switch_row(
                "Force game mode",
                tr("Everyone is put in that game mode when they join."),
                "properties.force-gamemode",
                false,
                cx,
            ),
            setting_row(
                tr("Difficulty"),
                self.waits_for_restart("world.difficulty"),
                "",
                self.host_choice("world.difficulty", &DIFFICULTIES, cx),
            ),
            // A game rule, so it is changed in the running game, not in server.toml.
            setting_row(
                tr("Players can hurt each other (PvP)"),
                false,
                if running {
                    ""
                } else {
                    tr("Start the server to change it.")
                },
                div().child(pvp),
            ),
            self.switch_row(
                "Command blocks",
                "",
                "properties.enable-command-block",
                false,
                cx,
            ),
            setting_row(
                tr("Spawn protection"),
                self.waits_for_restart("properties.spawn-protection"),
                tr("Blocks around spawn only operators can change. 0 turns it off."),
                self.stepper_or("properties.spawn-protection", 16, 0..=64, cx),
            ),
            setting_row(
                tr("View distance"),
                self.waits_for_restart("server.view_distance"),
                tr("In chunks (2 to 32)."),
                self.stepper_or("server.view_distance", 10, 2..=32, cx),
            ),
            setting_row(
                tr("Simulation distance"),
                self.waits_for_restart("server.simulation_distance"),
                tr("In chunks."),
                self.stepper_or("server.simulation_distance", 10, 2..=32, cx),
            ),
        ])
    }

    /// Running in the background, coming back after a crash, and checking players' accounts.
    pub(super) fn host_settings_running(&mut self, cx: &mut Context<Self>) -> Div {
        let accounts = self.shown_or("server.online_mode", "true") == "true";
        group(vec![
            self.host_background_row(cx),
            self.switch_row(
                "Restart if it crashes",
                "",
                "engine.restart_on_crash",
                true,
                cx,
            ),
            self.switch_row(
                "Check Minecraft accounts",
                tr(if accounts {
                    "On: players must own Minecraft and sign in with Microsoft."
                } else {
                    "Off: anyone can play under any name, so keep the whitelist on."
                }),
                "server.online_mode",
                true,
                cx,
            ),
        ])
    }

    /// Running in the background and at login: a service of this computer's, not a setting in
    /// server.toml.
    fn host_background_row(&mut self, cx: &mut Context<Self>) -> Div {
        let service = self.servers.service.unwrap_or(false);
        let background = switch("host-background", service);
        let background = if self.servers.busy.is_none() && self.servers.service.is_some() {
            background.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.server_command(
                    if service {
                        crate::i18n::tr_key("Turning off running in the background")
                    } else {
                        crate::i18n::tr_key("Setting it to run in the background")
                    },
                    vec![
                        "service".into(),
                        if service { "uninstall" } else { "install" }.into(),
                    ],
                );
                cx.notify();
            }))
        } else {
            off(background)
        };
        setting_row(
            tr("Run in the background and at login"),
            false,
            tr(if service {
                "On: starts when you log in and keeps running when the launcher closes."
            } else {
                "Off: the server stops when you close the launcher."
            }),
            div().child(background),
        )
    }
}
