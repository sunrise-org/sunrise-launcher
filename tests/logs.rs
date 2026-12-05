//! `sunrise-launcher logs`: the end of the game's latest.log, and its newest crash report.
use std::path::Path;
use std::process::Command;

/// `root` holds the game folder (`game`) and everything else the launcher writes.
fn logs(root: &Path, args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_sunrise-launcher"))
        .arg("logs")
        .args(args)
        .env("SUNRISE_HOME", root.join("game"))
        .env("SUNRISE_LAUNCHER_HOME", root.join("launcher"))
        .env("SUNRISE_LAUNCHER_LOCATION_FILE", root.join("location.json"))
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("SUNRISE_LAUNCHER_NO_SELF_UPDATE", "1")
        .output()
        .unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn logs_prints_the_log_tail_and_the_newest_crash_report() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    // The default profile's folder, where the game it plays writes its logs.
    let home = root.join("game/instances/sunrise");

    let (ok, _, err) = logs(root, &[]);
    assert!(!ok);
    assert!(err.contains("latest.log"), "{err}");

    std::fs::create_dir_all(home.join("logs")).unwrap();
    let text: String = (1..=150)
        .map(|i| format!("[10:00:00] [Render thread/INFO]: line {i}\n"))
        .collect();
    std::fs::write(home.join("logs/latest.log"), text).unwrap();
    let (ok, out, _) = logs(root, &[]);
    assert!(ok);
    assert_eq!(out.lines().count(), 100);
    assert!(out.starts_with("[10:00:00] [Render thread/INFO]: line 51\n"));
    let (_, out, _) = logs(root, &["--lines", "1"]);
    assert_eq!(out, "[10:00:00] [Render thread/INFO]: line 150\n");
    let (_, out, _) = logs(root, &["--json", "--lines", "1"]);
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(json["text"], "[10:00:00] [Render thread/INFO]: line 150\n");
    assert!(json["path"].as_str().unwrap().ends_with("latest.log"));

    let (ok, _, err) = logs(root, &["--crash"]);
    assert!(!ok);
    assert!(err.contains("No crash report"), "{err}");
    std::fs::create_dir_all(home.join("crash-reports")).unwrap();
    std::fs::write(
        home.join("crash-reports/crash-2026-10-13_08.00.00-client.txt"),
        "old\n",
    )
    .unwrap();
    std::fs::write(
        home.join("crash-reports/crash-2026-10-14_08.00.00-client.txt"),
        "new\n",
    )
    .unwrap();
    let (ok, out, _) = logs(root, &["--crash"]);
    assert!(ok);
    assert_eq!(out, "new\n");
}

#[test]
fn an_earlier_launchers_log_is_read_from_the_default_profile_it_moved_into() {
    let root = tempfile::tempdir().unwrap();
    let game = root.path().join("game");
    std::fs::create_dir_all(game.join("logs")).unwrap();
    std::fs::create_dir_all(game.join("sessions")).unwrap();
    std::fs::write(game.join("logs/latest.log"), "from before\n").unwrap();
    std::fs::write(game.join("sessions/a.json"), "token").unwrap();
    let (ok, out, err) = logs(root.path(), &["--json"]);
    assert!(ok, "{err}");
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(json["text"], "from before\n");
    let moved = game.join("instances/sunrise/logs/latest.log");
    assert_eq!(
        Path::new(json["path"].as_str().unwrap())
            .canonicalize()
            .unwrap(),
        moved.canonicalize().unwrap()
    );
    assert!(!game.join("logs").exists());
    assert!(game.join("sessions/a.json").is_file());
}
