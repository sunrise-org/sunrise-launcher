use super::*;

#[test]
fn init_passes_the_eula_only_when_agreed() {
    let spec = NewServer::default();
    let args = init_args(&spec, "world", 25565);
    assert!(!args.iter().any(|a| a == "--eula"), "{args:?}");
    assert_eq!(
        args.join(" "),
        "init --yes --world world --port 25565 --whitelist"
    );
    let agreed = NewServer {
        eula: true,
        ..NewServer::default()
    };
    assert_eq!(
        init_args(&agreed, "world", 25565).join(" "),
        "init --yes --eula --world world --port 25565 --whitelist"
    );
}

#[test]
fn hardcore_is_played_on_hard() {
    let spec = NewServer {
        name: "Brave".into(),
        difficulty: "easy".into(),
        hardcore: true,
        ..NewServer::default()
    };
    assert_eq!(
        settings_args(&spec, 8130).join(" "),
        "config set world.game_mode=survival world.difficulty=hard world.hardcore=true \
         server.max_players=10 server.motd=Brave panel.bind=127.0.0.1:8130"
    );
    let soft = NewServer {
        hardcore: false,
        ..spec
    };
    let args = settings_args(&soft, 8130);
    assert!(args.contains(&"world.difficulty=easy".to_string()));
    assert!(!args.iter().any(|a| a.starts_with("world.hardcore")));
}
