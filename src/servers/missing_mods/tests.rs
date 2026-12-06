use super::*;

/// What the game logged for the "New World" server: a world made from a profile that used mods.
const REFUSAL: &str = "\
[16:32:50] [Server thread/INFO]: Preparing level \"new-world\"
[16:32:50] [Server thread/ERROR]: Mods are missing
[16:32:50] [Server thread/ERROR]: geckolib (saved with 5.0.0): code mod
[16:32:50] [Server thread/ERROR]: motion_blur (saved with 0.1.9): code mod
[16:32:50] [Server thread/ERROR]: The world was not opened: opening it removes those mods' blocks, and what they hold, for good.
[16:32:50] [Server thread/ERROR]: Restore the missing mods, or back up the world folder first.
[16:32:50] [Server thread/ERROR]: To open it anyway, start the server with --allowMissingMods or set allow = true under [missing_mods] in server.toml
[16:32:50] [Server thread/INFO]: Stopping server
[16:32:50] [Supervisor/WARN]: The game stopped unexpectedly (exit status: 2); restarting in 40 s";

#[test]
fn a_refusal_names_the_missing_mods() {
    assert_eq!(
        refused(REFUSAL.lines()),
        Some(vec!["geckolib".to_string(), "motion_blur".to_string()])
    );
    // The same refusal again after a restart names each mod once.
    let twice = format!("{REFUSAL}\n{REFUSAL}");
    assert_eq!(refused(twice.lines()).map(|m| m.len()), Some(2));
    let problem = problem(&refused(REFUSAL.lines()).unwrap());
    assert_eq!(problem.fix, Some(Fix::OpenWithoutMods));
    assert!(
        problem.message.contains("geckolib, motion_blur"),
        "{}",
        problem.message
    );
}

#[test]
fn a_start_past_the_refusal_ends_it() {
    let opened = format!(
        "{REFUSAL}\n[16:40:00] [Server thread/WARN]: Opening the world anyway, as --allowMissingMods or [missing_mods] allow in server.toml says: those mods' blocks are removed"
    );
    assert_eq!(refused(opened.lines()), None);
    let done =
        format!("{REFUSAL}\n[16:40:02] [Server thread/INFO]: Done (1.2s)! For help, type \"help\"");
    assert_eq!(refused(done.lines()), None);
    assert_eq!(
        refused("[16:40:02] [Server thread/INFO]: Stopping server".lines()),
        None
    );
}

#[test]
fn a_refusal_reads_without_the_log_prefix() {
    let bare = "Mods are missing\nfoo (saved with an unknown version): its blocks\nTo open it anyway, start the server with --allowMissingMods or set allow = true under [missing_mods] in server.toml";
    assert_eq!(refused(bare.lines()), Some(vec!["foo".to_string()]));
}

#[test]
fn allowing_keeps_the_rest_of_server_toml() {
    let text = "[server]\nport = 25566   # the port\n\n[backups]\nkeep = 12\n";
    let out = allowed(text).unwrap();
    assert!(out.starts_with(text), "{out}");
    assert!(out.ends_with("\n[missing_mods]\nallow = true\n"), "{out}");

    let off = "[missing_mods]\nallow = false # not yet\n\n[api]\nbind = \"\"\n";
    let out = allowed(off).unwrap();
    assert_eq!(out, "[missing_mods]\nallow = true\n\n[api]\nbind = \"\"\n");

    let empty = "[missing_mods]\n[api]\nbind = \"\"\n";
    assert_eq!(
        allowed(empty).unwrap(),
        "[missing_mods]\nallow = true\n[api]\nbind = \"\"\n"
    );
    assert!(allowed("[server\n").is_err());
}

#[test]
fn opening_anyway_writes_the_switch() {
    let dir = std::env::temp_dir().join(format!("sunrise-missing-mods-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("server.toml"), "[server]\nport = 25566\n").unwrap();
    allow(&dir).unwrap();
    let table: toml::Table = fs::read_to_string(dir.join("server.toml"))
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(table["missing_mods"]["allow"].as_bool(), Some(true));
    assert_eq!(table["server"]["port"].as_integer(), Some(25566));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_start_that_ends_in_a_refusal_says_so() {
    let dir = std::env::temp_dir().join(format!("sunrise-missing-explain-{}", std::process::id()));
    let problem = Problem::explain_with("the server stopped (exit status: 0)", REFUSAL, &dir);
    assert_eq!(problem.fix, Some(Fix::OpenWithoutMods));
}
