//! A move that fails, stops, or meets a game: what is put back, what stays closed, and how the
//! next start finishes it.
use super::*;

/// A game folder of the old layout with an entry of each kind: a file, folders, and a part of
/// `mod-browser` beside the registry's cache, which stays.
fn old_layout(game: &Path) {
    put(&game.join("options.txt"), "fov:90\n");
    put(&game.join("saves/World/level.dat"), "world");
    put(&game.join("screenshots/a.png"), "picture");
    put(&game.join("mod-browser/chosen-versions.json"), "{}");
    put(&game.join("mod-browser/registry-v2/index.json"), "registry");
    put(&game.join("sessions/a.json"), "token");
}

fn default_profile(game: &Path, data: &Path) -> Instance {
    list_in(game, data).remove(0)
}

/// Nothing may write to the profile: not the window or the CLI through admission, not a setting.
fn closed(game: &Path, data: &Path) {
    assert!(writable_default_home_in(game).is_err());
    assert!(default_folder_to_open_in(game).is_err());
    let profile = default_profile(game, data);
    assert!(ManagedProfile::open_instance(game, data, &profile).is_err());
    assert_eq!(default_homes_in(game), [game.to_owned(), home_of(game)]);
}

#[test]
fn a_move_that_fails_partway_puts_every_entry_back() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    old_layout(&game);
    let before = files(&game);
    // Entries move in order: `mod-browser/chosen-versions.json` and `options.txt` are across
    // when `saves` fails, as a world a game holds open fails on Windows.
    fail_at(&game.join("saves"));
    let refused = migrate(&game, &data).unwrap_err();
    assert!(
        matches!(&refused, MoveRefused::Io(path, _) if *path == game.join("saves")),
        "{refused}"
    );
    untouched(&game, &before);
    assert!(!game.join(MOVING).exists());
    assert!(!home_of(&game).exists());
    assert_eq!(default_home_in(&game), game);
    assert_eq!(writable_default_home_in(&game).ok(), Some(game.clone()));

    assert_eq!(
        migrate(&game, &data).unwrap(),
        [
            "mod-browser/chosen-versions.json",
            "options.txt",
            "saves",
            "screenshots"
        ]
        .map(PathBuf::from)
    );
}

#[test]
fn an_undo_that_fails_keeps_the_profile_closed_until_the_next_start_finishes_the_move() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    old_layout(&game);
    let home = home_of(&game);
    fail_at(&game.join("saves"));
    // `options.txt` can't go back; every other entry is still tried.
    fail_at(&home.join("options.txt"));
    let refused = migrate(&game, &data).unwrap_err();
    assert!(
        matches!(&refused, MoveRefused::Stranded(_, stranded) if *stranded == [PathBuf::from("options.txt")]),
        "{refused}"
    );
    assert!(refused.to_string().contains("options.txt"));
    assert!(game.join(MOVING).is_file());
    assert!(home.join("options.txt").is_file());
    assert!(game
        .join("mod-browser")
        .join("chosen-versions.json")
        .is_file());
    assert!(game.join("saves").join("World").join("level.dat").is_file());
    assert_eq!(default_home_in(&game), game);
    closed(&game, &data);

    // The next start continues from the inventory it wrote.
    assert_eq!(
        migrate(&game, &data).unwrap(),
        ["mod-browser/chosen-versions.json", "saves", "screenshots"].map(PathBuf::from)
    );
    assert!(game.join(MOVED).is_file());
    assert!(!game.join(MOVING).exists());
    for moved in ["options.txt", "saves", "screenshots"] {
        assert!(home.join(moved).exists(), "{moved}");
        assert!(!game.join(moved).exists(), "{moved}");
    }
    assert!(home
        .join("mod-browser")
        .join("chosen-versions.json")
        .is_file());
    assert!(game
        .join("mod-browser")
        .join("registry-v2")
        .join("index.json")
        .is_file());
    assert!(game.join("sessions").join("a.json").is_file());
    assert_eq!(writable_default_home_in(&game).ok(), Some(home));
}

#[test]
fn a_move_stopped_before_its_mark_finishes_without_following_the_saved_paths_twice() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    old_layout(&game);
    let home = home_of(&game);
    let saved = |picture: PathBuf| serde_json::json!({ "background": picture, "language": "fr" });
    put(
        &data.join("settings.json"),
        &saved(game.join("screenshots").join("a.png")).to_string(),
    );
    let followed =
        serde_json::to_string_pretty(&saved(home.join("screenshots").join("a.png"))).unwrap();
    // Every entry is across and the settings follow them, then the launcher stops.
    fail_at(&game.join(MOVED));
    assert!(matches!(migrate(&game, &data), Err(MoveRefused::Io(..))));
    assert!(game.join(MOVING).is_file());
    assert!(!game.join(MOVED).exists());
    assert!(home.join("saves").join("World").join("level.dat").is_file());
    assert_eq!(
        fs::read_to_string(data.join("settings.json")).unwrap(),
        followed
    );
    closed(&game, &data);
    // What a process that started now keeps refusing with, until the move is done.
    assert!(!finished(&game));

    assert!(migrate(&game, &data).unwrap().is_empty());
    assert!(finished(&game));
    assert!(game.join(MOVED).is_file());
    assert!(!game.join(MOVING).exists());
    assert_eq!(
        fs::read_to_string(data.join("settings.json")).unwrap(),
        followed
    );
    assert_eq!(default_home_in(&game), home);
    assert_eq!(default_folder_to_open_in(&game).ok(), Some(home));
}

#[test]
fn a_settings_file_that_cant_be_read_is_not_taken_for_a_missing_one() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    old_layout(&game);
    // A folder where the settings file should be: reading it fails, unlike a missing file.
    fs::create_dir_all(data.join("settings.json")).unwrap();
    assert!(matches!(migrate(&game, &data), Err(MoveRefused::Io(..))));
    assert!(game.join(MOVING).is_file());
    closed(&game, &data);
    fs::remove_dir(data.join("settings.json")).unwrap();
    assert!(migrate(&game, &data).unwrap().is_empty());
    assert!(game.join(MOVED).is_file());
}

#[test]
fn nothing_moves_while_a_game_started_outside_the_launcher_has_a_world_open() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    old_layout(&game);
    let world = game.join("saves").join("World");
    put(&world.join("session.lock"), "");
    let before = files(&game);
    // The game's own lock on the world, as it holds it while the world is open.
    let lock = fs::File::options()
        .read(true)
        .write(true)
        .open(world.join("session.lock"))
        .unwrap();
    lock.lock().unwrap();
    let refused = migrate(&game, &data).unwrap_err();
    assert!(
        matches!(&refused, MoveRefused::Playing(path) if *path == world),
        "{refused}"
    );
    untouched(&game, &before);
    assert!(!game.join(MOVING).exists());
    assert_eq!(default_home_in(&game), game);

    drop(lock);
    assert!(migrate(&game, &data)
        .unwrap()
        .contains(&PathBuf::from("saves")));
    assert!(home_of(&game)
        .join("saves")
        .join("World")
        .join("session.lock")
        .is_file());
}

#[test]
fn a_folder_the_unfinished_move_recorded_that_was_replaced_stops_it() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    old_layout(&game);
    let home = home_of(&game);
    fail_at(&game.join("saves"));
    fail_at(&home.join("options.txt"));
    assert!(migrate(&game, &data).is_err());
    // Someone put another folder in its place, with the stranded file in it.
    fs::rename(&home, game.join("aside")).unwrap();
    put(&home.join("options.txt"), "fov:30\n");
    let refused = migrate(&game, &data).unwrap_err();
    assert!(
        matches!(&refused, MoveRefused::Changed(path) if *path == home),
        "{refused}"
    );
    assert!(game.join("saves").join("World").join("level.dat").is_file());
    closed(&game, &data);
}

/// The old layout of a player who never opened the registry browser: `mod-browser` empties.
fn without_registry(game: &Path) {
    put(&game.join("options.txt"), "fov:90\n");
    put(&game.join("saves/World/level.dat"), "world");
    put(&game.join("mod-browser/chosen-versions.json"), "{}");
}

#[test]
fn a_move_whose_emptied_mod_browser_is_gone_still_finishes() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    without_registry(&game);
    // Every entry is across, then the launcher stops before the move is recorded, and the
    // emptied `mod-browser` is gone (an earlier build removed it there, or the player did).
    fail_at(&game.join(MOVED));
    assert!(migrate(&game, &data).is_err());
    fs::remove_dir(game.join("mod-browser")).unwrap();
    closed(&game, &data);
    assert!(migrate(&game, &data).unwrap().is_empty());
    assert!(game.join(MOVED).is_file());
    assert!(!game.join(MOVING).exists());
    let home = home_of(&game);
    assert!(home
        .join("mod-browser")
        .join("chosen-versions.json")
        .is_file());
    assert_eq!(writable_default_home_in(&game).ok(), Some(home));
}

#[test]
fn a_move_stopped_between_its_mark_and_removing_the_inventory_finishes() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    without_registry(&game);
    fail_at(&game.join(MOVED));
    assert!(migrate(&game, &data).is_err());
    // The mark was written; the inventory was not removed yet.
    put(&game.join(MOVED), "");
    closed(&game, &data);
    assert!(migrate(&game, &data).unwrap().is_empty());
    assert!(!game.join(MOVING).exists());
    // The game folder's emptied `mod-browser` goes once the move is recorded.
    assert!(!game.join("mod-browser").exists());
    let home = home_of(&game);
    assert!(home
        .join("mod-browser")
        .join("chosen-versions.json")
        .is_file());
    assert_eq!(writable_default_home_in(&game).ok(), Some(home));
}

#[test]
fn while_the_move_is_unfinished_a_profile_follows_the_answers_from_either_folder() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    put(&game.join("options.txt"), "fov:90\n");
    crate::no_ai::set(&game, true).unwrap();
    put(&game.join("zz-last.txt"), "");
    let home = home_of(&game);
    // No AI's file is across when the last entry fails, and it can't go back.
    fail_at(&game.join("zz-last.txt"));
    fail_at(&home.join("sunrise-extras.txt"));
    assert!(matches!(
        migrate(&game, &data),
        Err(MoveRefused::Stranded(..))
    ));
    assert!(crate::no_ai::is_on(&home));
    assert!(!crate::no_ai::is_on(&game));

    let own = game.join("instances").join("survival");
    crate::no_ai::set(&own, true).unwrap();
    follow_player(&default_homes_in(&game), &own);
    assert!(crate::no_ai::is_on(&own));
    assert_eq!(
        fs::read_to_string(own.join("options.txt")).unwrap(),
        "fov:90\n"
    );
}

#[test]
fn a_setting_written_into_the_game_folder_holds_the_move_off_until_it_is_written() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    put(&game.join("options.txt"), "fov:90\n");
    let home = claim_default_home_in(&game).unwrap();
    assert_eq!(home.path, game);
    // Another start can't move the files while the setting goes into the game folder.
    assert!(matches!(
        migrate(&game, &data),
        Err(MoveRefused::Profile(_))
    ));
    crate::no_ai::set(&home, true).unwrap();
    drop(home);

    migrate(&game, &data).unwrap();
    assert!(crate::no_ai::is_on(&home_of(&game)));
    assert!(!game.join("sunrise-extras.txt").exists());
    // After the move nothing is held: the game may be playing in the profile's folder.
    let home = claim_default_home_in(&game).unwrap();
    assert_eq!(home.path, home_of(&game));
    assert!(migrate(&game, &data).unwrap().is_empty());
}

#[test]
fn writers_share_the_game_folder_and_only_the_move_shuts_them_out() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    put(&game.join("options.txt"), "fov:90\n");
    // A long writer, as an upload holds it, and No AI switched meanwhile.
    let upload = claim_default_home_in(&game).unwrap();
    let toggle = claim_default_home_in(&game).unwrap();
    crate::no_ai::set(&toggle, true).unwrap();
    drop(toggle);
    assert!(matches!(
        migrate(&game, &data),
        Err(MoveRefused::Profile(_))
    ));
    drop(upload);

    // While a move holds the gate, a writer is turned away.
    let gate = lifecycle::gate_path(&game, OWN, DEFAULT.as_ref()).unwrap();
    let moving = NameGate::open(&gate).unwrap();
    assert!(matches!(
        claim_default_home_in(&game),
        Err(MoveRefused::Unfinished)
    ));
    drop(moving);
    migrate(&game, &data).unwrap();
    assert!(crate::no_ai::is_on(&home_of(&game)));
}

#[test]
fn a_writer_in_the_game_folder_holds_off_recording_a_move_with_nothing_to_move() {
    let temp = tempfile::tempdir().unwrap();
    let (game, _) = folders(&temp);
    // The launcher's own folder inside the game folder: the move leaves it, a writer can't tell.
    let data = game.join("launcher");
    put(&data.join("settings.json"), "{}");
    let writer = claim_default_home_in(&game).unwrap();
    assert_eq!(writer.path, game);
    assert!(matches!(
        migrate(&game, &data),
        Err(MoveRefused::Profile(_))
    ));
    assert!(!game.join(MOVED).exists());
    drop(writer);
    assert!(migrate(&game, &data).unwrap().is_empty());
    assert!(game.join(MOVED).is_file());
}
