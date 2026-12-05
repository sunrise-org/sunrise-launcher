//! What the move checks in the game folder's layout: the destination's folders, names in any
//! case, links inside what moves, and the saved paths that follow it.
use super::*;

#[test]
fn a_file_where_the_profile_needs_a_folder_is_refused_on_every_path() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    // Only shared files, and `instances` is a file: nothing to move, yet nothing is recorded.
    put(&game.join("sessions").join("a.json"), "token");
    put(&game.join("instances"), "not a folder");
    assert!(matches!(
        migrate(&game, &data),
        Err(MoveRefused::NotFolder(path)) if path == game.join("instances")
    ));
    assert!(!game.join(MOVED).exists());
    assert!(writable_default_home_in(&game).is_err());

    // Already moved, and `instances/sunrise` became a file since.
    let game = game.with_file_name("moved");
    put(&game.join(MOVED), "");
    put(&home_of(&game), "not a folder");
    assert!(matches!(
        migrate(&game, &data),
        Err(MoveRefused::NotFolder(path)) if path == home_of(&game)
    ));
    assert!(writable_default_home_in(&game).is_err());
    assert!(default_folder_to_open_in(&game).is_err());

    // With profile files to move, `instances/sunrise` as a file is refused before anything moves.
    let game = game.with_file_name("legacy");
    put(&game.join("options.txt"), "fov:90\n");
    put(&home_of(&game), "not a folder");
    assert!(matches!(
        migrate(&game, &data),
        Err(MoveRefused::NotFolder(path)) if path == home_of(&game)
    ));
    assert!(game.join("options.txt").is_file());
    assert!(!game.join(MOVING).exists());
}

#[cfg(unix)]
#[test]
fn a_link_where_the_profile_needs_a_folder_is_refused_on_every_path() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    let elsewhere = game.with_file_name("elsewhere");
    fs::create_dir_all(elsewhere.join("sunrise")).unwrap();
    // A game folder of shared files only, with `instances` leading out of it.
    put(&game.join("sessions").join("a.json"), "token");
    symlink(&elsewhere, game.join("instances")).unwrap();
    assert!(matches!(
        migrate(&game, &data),
        Err(MoveRefused::Linked(path)) if path == game.join("instances")
    ));
    assert!(!game.join(MOVED).exists());
    assert!(writable_default_home_in(&game).is_err());

    // Already moved, and `instances/sunrise` became a link since.
    let game = game.with_file_name("moved");
    put(&game.join(MOVED), "");
    fs::create_dir_all(game.join("instances")).unwrap();
    symlink(elsewhere.join("sunrise"), home_of(&game)).unwrap();
    assert!(matches!(
        migrate(&game, &data),
        Err(MoveRefused::Linked(path)) if path == home_of(&game)
    ));
    assert!(writable_default_home_in(&game).is_err());
    assert!(names(&elsewhere.join("sunrise")).is_empty());
}

#[cfg(any(windows, target_os = "macos"))]
#[test]
fn names_in_another_case_are_the_same_shared_entries_and_the_same_profile() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    put(&game.join("options.txt"), "fov:90\n");
    put(&game.join("Sessions").join("a.json"), "token");
    put(&game.join("mod-browser").join("chosen-versions.json"), "{}");
    put(
        &game
            .join("mod-browser")
            .join("Registry-v2")
            .join("index.json"),
        "registry",
    );
    assert_eq!(
        migrate(&game, &data).unwrap(),
        ["mod-browser/chosen-versions.json", "options.txt"].map(PathBuf::from)
    );
    assert!(game.join("Sessions").join("a.json").is_file());
    assert!(game
        .join("mod-browser")
        .join("Registry-v2")
        .join("index.json")
        .is_file());

    // `instances/Sunrise` is the default profile's folder on Windows and macOS, and never one the
    // player made anywhere: it is not listed as one, and can't be deleted as one.
    put(
        &game.join("instances").join("Sunrise").join("marker.txt"),
        "",
    );
    let all = list_in(&game, &data);
    assert_eq!(
        all.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(),
        [DEFAULT]
    );
    let mut alias = all[0].clone();
    alias.id = "Sunrise".into();
    alias.kind = Kind::Own;
    alias.work = game.join("instances").join("Sunrise");
    alias.home = alias.work.clone();
    let trash = |_: &Path| -> Result<(), String> { panic!("nothing goes to the Trash") };
    assert!(delete_selected(&game, &data, alias, &trash).is_err());
    assert!(game
        .join("instances")
        .join("Sunrise")
        .join("marker.txt")
        .is_file());
}

/// Linux tells names apart by case: each spelling is an entry of its own.
#[cfg(target_os = "linux")]
#[test]
fn names_in_another_case_are_other_entries_and_another_profile_on_linux() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    put(&game.join("options.txt"), "fov:90\n");
    put(&game.join("sessions").join("a.json"), "token");
    put(&game.join("Sessions").join("b.json"), "mine");
    put(&game.join("Mod-Browser").join("notes.txt"), "mine");
    put(&game.join("mod-browser").join("chosen-versions.json"), "{}");
    put(
        &game
            .join("mod-browser")
            .join("Registry-v2")
            .join("index.json"),
        "mine",
    );
    put(
        &game.join("instances").join("Sunrise").join("marker.txt"),
        "",
    );
    assert_eq!(
        migrate(&game, &data).unwrap(),
        [
            "Mod-Browser",
            "Sessions",
            "mod-browser/Registry-v2",
            "mod-browser/chosen-versions.json",
            "options.txt"
        ]
        .map(PathBuf::from)
    );
    let home = home_of(&game);
    assert!(game.join("sessions").join("a.json").is_file());
    assert!(home.join("Sessions").join("b.json").is_file());
    assert!(home.join("Mod-Browser").join("notes.txt").is_file());
    assert!(home
        .join("mod-browser")
        .join("Registry-v2")
        .join("index.json")
        .is_file());

    let all = list_in(&game, &data);
    assert_eq!(
        all.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(),
        [DEFAULT, "Sunrise"]
    );
}

#[cfg(unix)]
#[test]
fn a_link_inside_what_moves_that_would_point_elsewhere_stops_the_move() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    put(&game.join("options.txt"), "fov:90\n");
    put(&game.join("saves/World/level.dat"), "world");
    put(&game.join("saves/Other/level.dat"), "other");
    put(&game.join("screenshots/a.png"), "picture");
    put(&game.join("sessions/a.json"), "token");
    let world = game.join("saves").join("World");
    // Inside the entry it moves with: still right two folders deeper.
    symlink("../Other", world.join("other")).unwrap();
    // The shared sessions stay where an absolute link finds them.
    symlink(game.join("sessions"), world.join("sessions")).unwrap();

    // Written relative to the game folder: it would dangle.
    symlink("../../options.txt", world.join("up")).unwrap();
    let refused = migrate(&game, &data).unwrap_err();
    assert!(
        matches!(&refused, MoveRefused::Linked(path) if *path == world.join("up")),
        "{refused}"
    );
    fs::remove_file(world.join("up")).unwrap();
    // Naming another entry by where it is now: it would dangle too.
    symlink(game.join("screenshots"), world.join("pictures")).unwrap();
    let refused = migrate(&game, &data).unwrap_err();
    assert!(
        matches!(&refused, MoveRefused::Linked(path) if *path == world.join("pictures")),
        "{refused}"
    );
    assert!(game.join("options.txt").is_file());
    assert!(!game.join(MOVING).exists());
    fs::remove_file(world.join("pictures")).unwrap();

    migrate(&game, &data).unwrap();
    let world = home_of(&game).join("saves").join("World");
    assert!(world.join("other").join("level.dat").is_file());
    assert!(world.join("sessions").join("a.json").is_file());
}

#[cfg(unix)]
#[test]
fn a_links_dot_dot_is_resolved_as_the_system_does_not_by_name() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    put(&game.join("saves/World/level.dat"), "world");
    put(&game.join("saves/World/deep/inner/x"), "x");
    put(&game.join("screenshots/a.png"), "picture");
    let world = game.join("saves").join("World");
    // Absolute and written with `..`: it names another entry that moves.
    symlink(
        game.join("saves").join("..").join("screenshots"),
        world.join("up"),
    )
    .unwrap();
    let refused = migrate(&game, &data).unwrap_err();
    assert!(
        matches!(&refused, MoveRefused::Linked(path) if *path == world.join("up")),
        "{refused}"
    );
    fs::remove_file(world.join("up")).unwrap();
    // Relative, through another link before its `..`: the system follows that link first.
    symlink("deep/inner", world.join("hop")).unwrap();
    symlink("hop/../level.dat", world.join("via")).unwrap();
    let refused = migrate(&game, &data).unwrap_err();
    assert!(
        matches!(&refused, MoveRefused::Linked(path) if *path == world.join("via")),
        "{refused}"
    );
    fs::remove_file(world.join("via")).unwrap();
    migrate(&game, &data).unwrap();
    assert!(home_of(&game).join("saves/World/hop/x").is_file());
}

#[test]
fn saved_paths_follow_what_moved_but_not_a_remote_server_or_the_registry_cache() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    let home = home_of(&game);
    put(&game.join("options.txt"), "fov:90\n");
    put(&game.join("hosted").join("a").join("server.toml"), "");
    put(
        &game.join("mod-browser").join("registry-v2").join("x.png"),
        "picture",
    );
    put(&game.join("mod-browser").join("chosen-versions.json"), "{}");
    let cached = game.join("mod-browser").join("registry-v2").join("x.png");
    put(
        &data.join("settings.json"),
        &serde_json::json!({ "background": cached }).to_string(),
    );
    let servers = |here: PathBuf| {
        serde_json::json!([
            { "name": "Here", "dir": here },
            { "name": "There", "dir": game.join("hosted").join("a"), "host": "me@box" },
        ])
    };
    put(
        &data.join("servers.json"),
        &servers(game.join("hosted").join("a")).to_string(),
    );
    migrate(&game, &data).unwrap();
    let read = |name: &str| -> serde_json::Value {
        serde_json::from_slice(&fs::read(data.join(name)).unwrap()).unwrap()
    };
    assert_eq!(read("servers.json"), servers(home.join("hosted").join("a")));
    assert_eq!(
        read("settings.json"),
        serde_json::json!({ "background": cached })
    );
}

#[test]
fn a_settings_save_read_before_the_move_keeps_the_paths_it_followed() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    put(&game.join("hosted").join("a").join("server.toml"), "");
    put(
        &data.join("settings.json"),
        &serde_json::json!({ "server_dir": game.join("hosted") }).to_string(),
    );
    // A window read its settings, then another process moved the files.
    let window: crate::backend::Settings =
        serde_json::from_slice(&fs::read(data.join("settings.json")).unwrap()).unwrap();
    migrate(&game, &data).unwrap();
    let saved = || -> Option<PathBuf> {
        let read: crate::backend::Settings =
            serde_json::from_slice(&fs::read(data.join("settings.json")).unwrap()).unwrap();
        read.server_dir
    };
    window.save_to(&data).unwrap();
    assert_eq!(saved(), Some(home_of(&game).join("hosted")));

    // A folder the player picks since is saved as picked.
    let mut picked = window.clone();
    picked.server_dir = Some(game.with_file_name("servers"));
    picked.save_to(&data).unwrap();
    assert_eq!(saved(), Some(game.with_file_name("servers")));
}

#[test]
fn the_profile_folder_is_made_before_it_is_opened() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    put(&game.join("sessions").join("a.json"), "token");
    migrate(&game, &data).unwrap();
    assert!(!home_of(&game).exists());
    assert_eq!(default_folder_to_open_in(&game).ok(), Some(home_of(&game)));
    assert!(home_of(&game).is_dir());
}

#[test]
fn after_the_move_the_game_folder_is_no_profile_to_settle_or_copy() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    put(&game.join("options.txt"), "fov:90\n");
    assert_eq!(
        lifecycle::profile_paths(&game).unwrap(),
        std::slice::from_ref(&game)
    );
    migrate(&game, &data).unwrap();
    assert_eq!(lifecycle::profile_paths(&game).unwrap(), [home_of(&game)]);
}
