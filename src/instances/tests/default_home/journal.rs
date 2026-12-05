//! What an undone or unfinished move leaves for the next start, and journals it can't trust.
use super::*;

fn old_layout(game: &Path) {
    put(&game.join("options.txt"), "fov:90\n");
    put(&game.join("saves/World/level.dat"), "world");
    put(&game.join("mod-browser/chosen-versions.json"), "{}");
}

#[test]
fn an_undone_moves_empty_folders_left_behind_dont_stop_the_next_move() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    old_layout(&game);
    // Stopped after the journal went and before its empty folders did.
    fs::create_dir_all(home_of(&game).join("mod-browser")).unwrap();
    assert_eq!(default_home_in(&game), game);
    assert_eq!(migrate(&game, &data).unwrap().len(), 3);
    assert!(home_of(&game).join("options.txt").is_file());
}

#[test]
fn an_entry_gone_from_both_folders_keeps_the_move_open() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    old_layout(&game);
    let home = home_of(&game);
    fail_at(&game.join("saves"));
    fail_at(&home.join("options.txt"));
    assert!(matches!(
        migrate(&game, &data),
        Err(MoveRefused::Stranded(..))
    ));
    fs::remove_file(home.join("options.txt")).unwrap();
    let refused = migrate(&game, &data).unwrap_err();
    assert!(
        matches!(&refused, MoveRefused::Lost(path) if *path == game.join("options.txt")),
        "{refused}"
    );
    assert!(game.join(MOVING).is_file());
    assert!(game.join("saves").join("World").join("level.dat").is_file());
    assert!(writable_default_home_in(&game).is_err());

    // Put back, the move finishes.
    put(&game.join("options.txt"), "fov:90\n");
    migrate(&game, &data).unwrap();
    assert!(home.join("options.txt").is_file());
    assert!(game.join(MOVED).is_file());
}

#[test]
fn a_journal_it_cant_trust_is_refused_without_moving_anything() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    old_layout(&game);
    let journal = |entries: serde_json::Value, version: u32| {
        serde_json::json!({ "version": version, "entries": entries, "instances": 1, "home": 2 })
            .to_string()
    };
    for bad in [
        journal(serde_json::json!(["../outside"]), 1),
        journal(serde_json::json!([""]), 1),
        journal(serde_json::json!(["saves/World/level.dat"]), 1),
        journal(serde_json::json!(["options.txt"]), 2),
        "{\"entries\": [\"options.txt\"]}".to_owned(),
    ] {
        put(&game.join(MOVING), &bad);
        assert!(
            matches!(migrate(&game, &data), Err(MoveRefused::Io(..))),
            "{bad}"
        );
        assert!(game.join("options.txt").is_file(), "{bad}");
    }
}

#[cfg(unix)]
#[test]
fn a_journal_that_is_a_link_is_not_followed() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    old_layout(&game);
    let elsewhere = game.with_file_name("elsewhere.json");
    put(&elsewhere, "{}");
    std::os::unix::fs::symlink(&elsewhere, game.join(MOVING)).unwrap();
    assert!(migrate(&game, &data).is_err());
    assert!(game.join("options.txt").is_file());
    assert_eq!(fs::read_to_string(&elsewhere).unwrap(), "{}");
}

#[test]
fn an_earlier_builds_empty_mark_resumes_with_what_is_left_to_move() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    old_layout(&game);
    let home = home_of(&game);
    // That build moved `options.txt` across and stopped.
    fs::create_dir_all(&home).unwrap();
    fs::rename(game.join("options.txt"), home.join("options.txt")).unwrap();
    put(&game.join(MOVING), "");
    assert_eq!(
        migrate(&game, &data).unwrap(),
        ["mod-browser/chosen-versions.json", "saves"].map(PathBuf::from)
    );
    assert!(game.join(MOVED).is_file());
    assert!(!game.join(MOVING).exists());
    assert!(home.join("options.txt").is_file());
    assert!(home.join("saves").join("World").join("level.dat").is_file());
}
