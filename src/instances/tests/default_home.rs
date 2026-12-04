//! The default profile's folder: `instances/sunrise`, and the move there from the game folder.
use super::*;

const MOVED: &str = ".default-profile-moved";
const MOVING: &str = ".default-profile-moving";

/// A game folder and a launcher data folder of this test's own, in their real spelling.
fn folders(temp: &tempfile::TempDir) -> (PathBuf, PathBuf) {
    let root = temp.path().canonicalize().unwrap();
    let (game, data) = (root.join("game"), root.join("launcher"));
    fs::create_dir_all(&data).unwrap();
    (game, data)
}

fn migrate(game: &Path, data: &Path) -> Result<Vec<PathBuf>, MoveRefused> {
    migrate_default_home_in(game, data, &[data])
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_new_game_folder_starts_with_the_default_profile_beside_the_others() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    assert_eq!(default_home_in(&game), game.join("instances/sunrise"));
    assert_eq!(migrate(&game, &data).unwrap(), Vec::<PathBuf>::new());
    // Only the mark is written: the profile's folder appears when something first uses it, and
    // the first-profile choice still sees a launcher nobody has used.
    assert_eq!(names(&game), [MOVED]);
    initialize_default_in(&game, &data).unwrap();
    let all = list_in(&game, &data);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].kind, Kind::Default);
    assert_eq!(all[0].channel, Channel::Stable);
    assert_eq!(all[0].home, game.join("instances/sunrise"));
    assert_eq!(all[0].work, all[0].home);
    assert_eq!(all[0].incarnation, None);

    // Its folder is never listed a second time as a profile the player made.
    all[0].admit().unwrap();
    create_in(&game, &data, "Survival", None).unwrap();
    let ids: Vec<String> = list_in(&game, &data).into_iter().map(|i| i.id).collect();
    assert_eq!(ids, [DEFAULT, "survival"]);
    assert_eq!(
        lifecycle::owner_file(&game, &game.join("instances/sunrise")).unwrap(),
        Some(game.join(".launcher-instance-gates/instances/sunrise"))
    );
}

#[test]
fn an_earlier_launchers_files_move_into_the_default_profile_and_the_shared_ones_stay() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    player_home(&game);
    put(&game.join("mod-browser/chosen-versions.json"), "{}");
    put(&game.join("mod-browser/registry-v2/index.json"), "registry");
    put(&game.join("bug-reports/bug-report-1.txt"), "report");
    put(&game.join("instances/other/saves/Mine/level.dat"), "mine");
    put(&game.join("screenshots/a.png"), "picture");
    // What the launcher saved about files in the game folder: one that moves, one that stays.
    let saved = |background: PathBuf| serde_json::json!({ "background": background, "server_dir": game.join("sessions") });
    put(
        &data.join("settings.json"),
        &saved(game.join("screenshots/a.png")).to_string(),
    );
    let before = files(&game);
    // Until the move, the profile is where its files are.
    assert_eq!(default_home_in(&game), game);
    assert_eq!(list_in(&game, &data)[0].home, game);

    let moved = migrate(&game, &data).unwrap();
    assert_eq!(
        moved,
        [
            "logs",
            "mod-browser/chosen-versions.json",
            "options.txt",
            "resourcepacks",
            "saves",
            "screenshots",
            "sunrise-player.txt",
            "telemetry",
        ]
        .map(PathBuf::from)
    );
    let home = game.join("instances/sunrise");
    let all = list_in(&game, &data);
    let ids: Vec<&str> = all.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, [DEFAULT, "pack:cozy", "other"]);
    assert_eq!(all[0].home, home);
    let after = files(&game);
    let shared = [
        "sessions",
        "ports",
        "sunrise-packs",
        "bug-reports",
        "instances",
        "mod-browser/registry-v2",
    ];
    for (path, bytes) in &before {
        let stays = shared.iter().any(|shared| path.starts_with(shared));
        let now = if stays {
            path.clone()
        } else {
            Path::new("instances/sunrise").join(path)
        };
        assert_eq!(after.get(&now), Some(bytes), "{}", path.display());
        assert_eq!(after.contains_key(path), stays, "{}", path.display());
    }
    assert!(game.join(MOVED).is_file());
    assert!(!game.join(MOVING).exists());
    assert_eq!(
        fs::read_to_string(data.join("settings.json")).unwrap(),
        serde_json::to_string_pretty(&saved(home.join("screenshots/a.png"))).unwrap()
    );

    // Running it again changes nothing, and neither does what a game started outside the
    // launcher writes into the game folder afterwards.
    assert!(migrate(&game, &data).unwrap().is_empty());
    put(&game.join("options.txt"), "fov:30\n");
    put(&game.join("saves/Standalone/level.dat"), "standalone");
    assert!(migrate(&game, &data).unwrap().is_empty());
    assert_eq!(default_home_in(&game), home);
    assert_eq!(
        fs::read_to_string(home.join("options.txt")).unwrap(),
        "fov:90\n"
    );
    assert!(game.join("saves/Standalone/level.dat").is_file());
}

#[test]
fn an_interrupted_move_continues_where_it_stopped() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    // Stopped after the worlds moved: the mark says a move was under way.
    put(&game.join(MOVING), "");
    put(
        &game.join("instances/sunrise/saves/World/level.dat"),
        "world",
    );
    put(&game.join("options.txt"), "fov:90\n");
    put(&game.join("mod-browser/chosen-versions.json"), "{}");
    assert_eq!(default_home_in(&game), game);
    assert_eq!(
        migrate(&game, &data).unwrap(),
        ["mod-browser/chosen-versions.json", "options.txt"].map(PathBuf::from)
    );
    let home = game.join("instances/sunrise");
    assert_eq!(
        files(&home).into_keys().collect::<Vec<_>>(),
        [
            "mod-browser/chosen-versions.json",
            "options.txt",
            "saves/World/level.dat"
        ]
        .map(PathBuf::from)
    );
    assert!(game.join(MOVED).is_file());
    assert!(!game.join(MOVING).exists());
    assert!(!game.join("mod-browser").exists());

    // Stopped after the last file moved, before the move was recorded.
    let (game, data) = (game.with_file_name("second"), data);
    put(&game.join(MOVING), "");
    put(&game.join("instances/sunrise/options.txt"), "fov:90\n");
    assert!(migrate(&game, &data).unwrap().is_empty());
    assert!(game.join(MOVED).is_file());
    assert!(!game.join(MOVING).exists());
    assert_eq!(default_home_in(&game), game.join("instances/sunrise"));
}

#[test]
fn a_filled_profile_folder_or_a_file_in_the_way_stops_the_move_untouched() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    // Both an earlier launcher's files and a filled `instances/sunrise` nobody recorded a move
    // into: which of the two is the profile is not guessed.
    put(&game.join("saves/World/level.dat"), "world");
    put(&game.join("options.txt"), "fov:90\n");
    put(
        &game.join("instances/sunrise/saves/Other/level.dat"),
        "other",
    );
    let before = files(&game);
    let refused = migrate(&game, &data).unwrap_err();
    assert!(
        matches!(&refused, MoveRefused::Occupied(path) if *path == game.join("instances/sunrise")),
        "{refused}"
    );
    let untouched = |game: &Path, before: &BTreeMap<PathBuf, Vec<u8>>| {
        let mut after = files(game);
        // The game folder's own gates, taken to prove nothing plays in it.
        after.retain(|path, _| !path.to_string_lossy().ends_with(".lock"));
        assert_eq!(&after, before);
    };
    untouched(&game, &before);
    assert!(!game.join(MOVING).exists());
    // The profile stays the game folder, and the other folder is not shown as a second one.
    let all = list_in(&game, &data);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].home, game);

    // An interrupted move meets a file where the next one would go: neither is replaced.
    let game = game.with_file_name("second");
    put(&game.join(MOVING), "");
    put(&game.join("options.txt"), "fov:90\n");
    put(&game.join("saves/World/level.dat"), "world");
    put(&game.join("instances/sunrise/options.txt"), "fov:70\n");
    let before = files(&game);
    let refused = migrate(&game, &data).unwrap_err();
    assert!(
        matches!(&refused, MoveRefused::Occupied(path) if path.ends_with("instances/sunrise/options.txt")),
        "{refused}"
    );
    untouched(&game, &before);
    assert!(!game.join(MOVED).exists());
}

#[test]
fn nothing_moves_while_the_profile_is_in_use() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    put(&game.join("saves/World/level.dat"), "world");
    // A game the launcher started holds the folder's gate until it exits.
    let playing = crate::profile_txn::Admission::claim(&game, None).unwrap();
    assert!(matches!(
        migrate(&game, &data),
        Err(MoveRefused::Profile(_))
    ));
    assert!(game.join("saves/World/level.dat").is_file());
    assert!(!game.join("instances").exists());
    assert!(!game.join(MOVING).exists());
    assert_eq!(default_home_in(&game), game);
    drop(playing);
    assert_eq!(migrate(&game, &data).unwrap(), [PathBuf::from("saves")]);
    assert!(game
        .join("instances/sunrise/saves/World/level.dat")
        .is_file());
}

#[test]
fn the_launchers_own_folder_inside_the_game_folder_stays() {
    let temp = tempfile::tempdir().unwrap();
    let game = temp.path().canonicalize().unwrap().join("game");
    let data = game.join("launcher");
    put(&data.join("settings.json"), "{}");
    put(&game.join("options.txt"), "fov:90\n");
    assert_eq!(
        migrate(&game, &data).unwrap(),
        [PathBuf::from("options.txt")]
    );
    assert!(data.join("settings.json").is_file());
    assert!(!game.join("instances/sunrise/launcher").exists());

    // One folder for both the game and the launcher: whose file is whose can't be told, so the
    // profile stays the folder itself.
    let shared = game.with_file_name("shared");
    put(&shared.join("settings.json"), "{}");
    put(&shared.join("options.txt"), "fov:90\n");
    assert!(migrate(&shared, &shared).unwrap().is_empty());
    assert_eq!(names(&shared), ["options.txt", "settings.json"]);
    assert_eq!(default_home_in(&shared), shared);
}

#[cfg(unix)]
#[test]
fn links_move_as_links_and_never_lead_the_move_outside() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    let outside = game.with_file_name("outside");
    put(&outside.join("worlds/World/level.dat"), "world");
    put(&game.join("options.txt"), "fov:90\n");
    // The player keeps their worlds on another disk: the link moves, its target is not entered.
    symlink(outside.join("worlds"), game.join("saves")).unwrap();
    let outside_before = files(&outside);
    assert_eq!(
        migrate(&game, &data).unwrap(),
        ["options.txt", "saves"].map(PathBuf::from)
    );
    let saves = game.join("instances/sunrise/saves");
    assert_eq!(fs::read_link(&saves).unwrap(), outside.join("worlds"));
    assert!(saves.join("World/level.dat").is_file());
    assert_eq!(files(&outside), outside_before);

    // A link written relative to the game folder would point somewhere else once moved.
    let game = game.with_file_name("relative");
    put(&game.join("options.txt"), "fov:90\n");
    symlink("../outside/worlds", game.join("saves")).unwrap();
    assert!(matches!(
        migrate(&game, &data),
        Err(MoveRefused::Linked(link)) if link == game.join("saves")
    ));
    assert!(game.join("options.txt").is_file());
    assert!(!game.join("instances").exists());

    // `instances` leading out of the game folder: nothing is put through it.
    let game = game.with_file_name("linked");
    put(&game.join("options.txt"), "fov:90\n");
    let elsewhere = game.with_file_name("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    symlink(&elsewhere, game.join("instances")).unwrap();
    assert!(matches!(
        migrate(&game, &data),
        Err(MoveRefused::Linked(link)) if link == game.join("instances")
    ));
    assert!(game.join("options.txt").is_file());
    assert!(names(&elsewhere).is_empty());
    assert_eq!(files(&outside), outside_before);
}

#[test]
fn play_starts_the_default_profile_in_its_own_folder_and_the_others_follow_it() {
    let temp = tempfile::tempdir().unwrap();
    let (game, data) = folders(&temp);
    migrate(&game, &data).unwrap();
    let default = list_in(&game, &data).remove(0);
    let mut cmd = Command::new("sunrise-client");
    apply(&mut cmd, &default).unwrap();
    let home = game.join("instances/sunrise");
    assert!(home.is_dir());
    assert_eq!(cmd.get_current_dir(), Some(home.as_path()));
    let env: Vec<_> = cmd.get_envs().collect();
    assert_eq!(
        env,
        [(std::ffi::OsStr::new("SUNRISE_HOME"), Some(home.as_os_str()))]
    );

    // The default profile keeps the player's answers: a new profile starts with them, and
    // nothing of another profile's comes back into it.
    put(&home.join("options.txt"), "fov:90\n");
    put(&home.join("sunrise-player.txt"), "name:Player123\n");
    let own = create_in(&game, &data, "Survival", None).unwrap();
    assert_eq!(
        fs::read_to_string(own.home.join("options.txt")).unwrap(),
        "fov:90\n"
    );
    crate::no_ai::set(&home, true).unwrap();
    put(&own.home.join("telemetry/consent.json"), r#"{"version":1}"#);
    fs::remove_file(own.home.join("sunrise-player.txt")).unwrap();
    follow_player(&default_home_in(&game), &own.home);
    assert!(crate::no_ai::is_on(&own.home));
    assert_eq!(
        fs::read_to_string(own.home.join("sunrise-player.txt")).unwrap(),
        "name:Player123\n"
    );
    assert!(!home.join("telemetry").exists());
}

#[test]
fn an_imported_game_folder_is_arranged_like_the_one_it_joins() {
    let temp = tempfile::tempdir().unwrap();
    let staged = temp.path().join("staged");
    player_home(&staged);
    put(&staged.join("instances/other/options.txt"), "fov:70\n");
    let launcher = temp.path().join("launcher");
    let joined = temp.path().join("joined");
    let saved =
        |folder: &Path| serde_json::json!({ "background": folder.join("a.png"), "language": "fr" });
    put(&staged.join("screenshots/a.png"), "picture");
    put(
        &launcher.join("settings.json"),
        &saved(&joined.join("screenshots")).to_string(),
    );
    arrange_default_home(&staged, &launcher, &joined).unwrap();
    assert_eq!(
        fs::read_to_string(launcher.join("settings.json")).unwrap(),
        serde_json::to_string_pretty(&saved(
            &joined.join("instances").join("sunrise").join("screenshots")
        ))
        .unwrap()
    );
    assert_eq!(
        names(&staged),
        ["instances", "ports", "sessions", "sunrise-packs"]
    );
    assert_eq!(names(&staged.join("instances")), ["other", "sunrise"]);
    assert!(staged
        .join("instances/sunrise/saves/World/region/r.0.0.mca")
        .is_file());
    // A copy with nothing of the default profile's is left as it is.
    let empty = temp.path().join("empty");
    put(&empty.join("sessions/a.json"), "token");
    arrange_default_home(&empty, &launcher, &joined).unwrap();
    assert_eq!(names(&empty), ["sessions"]);
}
