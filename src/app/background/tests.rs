use super::*;

fn scratch(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("sunrise-windowless-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn no_marker_starts_a_launcher_of_its_own() {
    let data = scratch("none");
    assert!(!hand_over_in(&data, |_| true, Duration::ZERO));
    assert!(!data.join(SHOW).exists());
}

#[test]
fn a_marker_of_an_ended_launcher_is_cleaned_up() {
    let data = scratch("ended");
    std::fs::write(data.join(MARKER), "4000000").unwrap();
    assert!(!hand_over_in(&data, |_| false, Duration::ZERO));
    assert!(!data.join(MARKER).exists());
    assert!(!data.join(SHOW).exists());
}

#[test]
fn a_request_nobody_takes_is_withdrawn() {
    let data = scratch("silent");
    std::fs::write(data.join(MARKER), "4000000").unwrap();
    assert!(!hand_over_in(&data, |_| true, Duration::from_millis(60)));
    assert!(!data.join(SHOW).exists(), "the request is taken back");
    assert!(data.join(MARKER).exists(), "a live launcher's marker stays");
}

#[test]
fn the_windowless_launcher_taking_the_request_ends_this_start() {
    let data = scratch("taken");
    std::fs::write(data.join(MARKER), "4000000").unwrap();
    let request = data.join(SHOW);
    let taker = std::thread::spawn(move || {
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until {
            if std::fs::remove_file(&request).is_ok() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    });
    assert!(hand_over_in(&data, |_| true, Duration::from_secs(5)));
    assert!(taker.join().unwrap());
}

/// This module's path in the test binary, without the crate's name.
fn tests_path() -> &'static str {
    module_path!()
        .split_once("::")
        .map_or(module_path!(), |(_, path)| path)
}

/// Runs `test` in a child process with scratch data folders, as the window tests do: the launcher
/// reads its folders from the environment, which a test never sets in its own process.
fn scratch_child(test: &str) -> Option<PathBuf> {
    const CHILD: &str = "SUNRISE_WINDOWLESS_TEST";
    if let Some(root) = std::env::var_os(CHILD) {
        return Some(root.into());
    }
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    let nowhere = "http://127.0.0.1:9";
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &format!("{}::{test}", tests_path())])
        .env(CHILD, root)
        .env("SUNRISE_HOME", root.join("game"))
        .env("SUNRISE_LAUNCHER_HOME", root.join("launcher"))
        .env("SUNRISE_LAUNCHER_LOCATION_FILE", root.join("location.json"))
        .env("SUNRISE_NO_KEYCHAIN", "1")
        .env("SUNRISE_LAUNCHER_NO_SELF_UPDATE", "1")
        .env("SUNRISE_TELEMETRY_URL", "off")
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("HTTP_PROXY", nowhere)
        .env("HTTPS_PROXY", nowhere)
        .env("ALL_PROXY", nowhere)
        .env_remove("NO_PROXY")
        .env_remove("SUNRISE_GITHUB_MIRROR")
        .env_remove("SUNRISE_LAUNCHER_BENCH")
        .status()
        .unwrap();
    assert!(status.success(), "{test} failed in its child process");
    None
}

/// The pump's ticks, on the test clock.
fn tick(app: &mut gpui::TestAppContext) {
    for _ in 0..4 {
        app.executor().advance_clock(Duration::from_millis(500));
        app.run_until_parked();
    }
}

#[test]
fn a_window_closed_during_a_game_keeps_the_launcher_and_comes_back_to_it() {
    if scratch_child("a_window_closed_during_a_game_keeps_the_launcher_and_comes_back_to_it")
        .is_none()
    {
        return;
    }
    let mut app = gpui::TestAppContext::single();
    let first = app.add_window(crate::window_root::Shell::new_for_test);
    let launcher = first.read_with(&app, |shell, _| shell.launcher()).unwrap();
    app.run_until_parked();

    // No game: closing the window lets the launcher go, as before.
    assert!(!app.update(|cx| keep_if_playing(launcher.clone(), cx)));
    assert!(!app.update(|cx| is_windowless(cx)));

    // A game starting: the launcher stays without its window, and says so in its data folder.
    launcher.update(&mut app, |l, _| l.starting_client = Some("fixture".into()));
    assert!(app.update(|cx| keep_if_playing(launcher.clone(), cx)));
    assert!(app.update(|cx| is_windowless(cx)));
    assert!(marker().exists());
    first
        .update(&mut app, |_, window, _| window.remove_window())
        .unwrap();
    app.run_until_parked();
    assert!(app.windows().is_empty());
    tick(&mut app);
    assert!(
        app.update(|cx| is_windowless(cx)),
        "still playing, still kept"
    );

    // A second start asks for the window: the same launcher draws in a new one.
    std::fs::write(show_request(), "fixture").unwrap();
    tick(&mut app);
    assert!(!show_request().exists(), "the request is taken");
    assert!(!marker().exists());
    assert!(!app.update(|cx| is_windowless(cx)));
    let windows = app.windows();
    assert_eq!(windows.len(), 1);
    assert_ne!(windows[0].window_id(), first.window_id());
    let drawn = windows[0]
        .downcast::<crate::window_root::Shell>()
        .unwrap()
        .read_with(&app, |shell, _| shell.launcher())
        .unwrap();
    assert_eq!(drawn.entity_id(), launcher.entity_id(), "the same launcher");
    assert_eq!(
        launcher.read_with(&app, |l, _| l.window.window_id()),
        windows[0].window_id(),
        "it follows its new window"
    );

    // Closed again, then the game ends: the launcher lets go of being kept.
    assert!(app.update(|cx| keep_if_playing_in(windows[0], cx)));
    launcher.update(&mut app, |l, _| l.starting_client = None);
    tick(&mut app);
    assert!(!app.update(|cx| is_windowless(cx)));
    assert!(!marker().exists());
}
