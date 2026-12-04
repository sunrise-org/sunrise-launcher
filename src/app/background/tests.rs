use super::*;

/// Another launcher's process ID, as the tests' markers name it.
const OTHER: u32 = 4_000_000;

/// A scratch data folder with launcher `OTHER`'s marker in it.
fn with_marker() -> tempfile::TempDir {
    let data = tempfile::tempdir().unwrap();
    std::fs::write(marker_in(data.path(), OTHER), "").unwrap();
    data
}

const NO_WAIT: (Duration, Duration) = (Duration::ZERO, Duration::ZERO);
const SHORT: (Duration, Duration) = (Duration::from_millis(200), Duration::from_millis(200));
const LONG: (Duration, Duration) = (Duration::from_secs(5), Duration::from_secs(5));

#[test]
fn no_marker_starts_a_launcher_of_its_own() {
    let data = tempfile::tempdir().unwrap();
    assert!(!hand_over_in(data.path(), "t", |_| true, NO_WAIT));
}

#[test]
fn a_marker_of_an_ended_launcher_is_cleaned_up() {
    let data = with_marker();
    assert!(!hand_over_in(data.path(), "t", |_| false, NO_WAIT));
    assert!(!marker_in(data.path(), OTHER).exists());
    assert!(!request_in(data.path(), OTHER).exists());
}

#[test]
fn a_request_nobody_takes_is_withdrawn() {
    let data = with_marker();
    let waits = (Duration::from_millis(60), Duration::ZERO);
    assert!(!hand_over_in(data.path(), "t", |_| true, waits));
    assert!(
        !request_in(data.path(), OTHER).exists(),
        "the request is taken back"
    );
    assert!(
        marker_in(data.path(), OTHER).exists(),
        "a live launcher's marker stays"
    );
}

/// Launcher `pid`'s side: takes its request, then answers it as `answer` says.
fn launcher_side(
    data: PathBuf,
    pid: u32,
    answer: impl Fn(String) -> Option<String> + Send + 'static,
) {
    std::thread::spawn(move || {
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until {
            if let Some(token) = take_request(&data, pid) {
                if let Some(reply) = answer(token) {
                    std::fs::write(answer_in(&data, pid), reply).unwrap();
                }
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    });
}

#[test]
fn a_start_ends_once_the_window_it_asked_for_is_up() {
    let data = with_marker();
    launcher_side(data.path().to_owned(), OTHER, Some);
    assert!(hand_over_in(data.path(), "mine", |_| true, LONG));
    assert!(
        !answer_in(data.path(), OTHER).exists(),
        "the answer is cleared"
    );
}

#[test]
fn a_taken_request_without_a_window_is_no_hand_over() {
    // The launcher took the request and then quit, or its window didn't open: no answer comes.
    let data = with_marker();
    launcher_side(data.path().to_owned(), OTHER, |_| None);
    assert!(!hand_over_in(data.path(), "mine", |_| true, SHORT));
}

#[test]
fn another_starts_answer_is_not_this_ones() {
    let data = with_marker();
    launcher_side(data.path().to_owned(), OTHER, |_| Some("theirs".into()));
    assert!(!hand_over_in(data.path(), "mine", |_| true, SHORT));
}

#[test]
fn each_windowless_launcher_has_its_own_marker_and_requests() {
    let data = with_marker();
    let ended = OTHER + 1;
    std::fs::write(marker_in(data.path(), ended), "").unwrap();
    // A request for one launcher is never another's to take.
    std::fs::write(request_in(data.path(), OTHER), "token").unwrap();
    assert_eq!(take_request(data.path(), ended), None);
    assert_eq!(take_request(data.path(), OTHER).as_deref(), Some("token"));
    // Nobody answers: every marker is visited, whatever order the folder lists them in, and the
    // ended one's goes.
    assert!(!hand_over_in(
        data.path(),
        "mine",
        |pid| pid == OTHER,
        SHORT
    ));
    assert!(!marker_in(data.path(), ended).exists());
    assert!(marker_in(data.path(), OTHER).exists());
    // The live one answers: the start ends.
    launcher_side(data.path().to_owned(), OTHER, Some);
    assert!(hand_over_in(data.path(), "mine", |pid| pid == OTHER, LONG));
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

/// A launcher release, as an update being downloaded names it.
fn downloading() -> Release {
    Release {
        tag: "v9.9.9".into(),
        name: String::new(),
        body: String::new(),
        date: String::new(),
        time: String::new(),
        published_at: String::new(),
        asset: None,
        prerelease: false,
        nightly: None,
    }
}

/// The pump's ticks, on the test clock.
fn tick(app: &mut gpui::TestAppContext) {
    for _ in 0..4 {
        app.executor().advance_clock(Duration::from_millis(500));
        app.run_until_parked();
    }
}

#[test]
fn a_window_closed_while_a_game_needs_the_launcher_keeps_it_until_the_game_is_recorded() {
    if scratch_child(
        "a_window_closed_while_a_game_needs_the_launcher_keeps_it_until_the_game_is_recorded",
    )
    .is_none()
    {
        return;
    }
    let mut app = gpui::TestAppContext::single();
    app.update(|cx| cx.on_window_closed(|cx, _| closed(cx)).detach());
    let first = app.add_window(crate::window_root::Shell::new_for_test);
    let launcher = first.read_with(&app, |shell, _| shell.launcher()).unwrap();
    app.update(|cx| remember(launcher.clone(), cx));
    app.run_until_parked();
    let close = |app: &mut gpui::TestAppContext| {
        app.update(close_windows);
        app.run_until_parked();
    };

    // A game starting: the closed window leaves the launcher running, marked in its data folder.
    launcher.update(&mut app, |l, _| l.starting_client = Some("fixture".into()));
    close(&mut app);
    assert!(app.windows().is_empty());
    assert!(app.update(|cx| is_windowless(cx)));
    assert!(marker().exists());
    tick(&mut app);
    assert!(
        app.update(|cx| is_windowless(cx)),
        "still starting, still kept"
    );

    // A second start asks for the window: the same launcher draws in a new one, then answers.
    let (data, me) = (backend::data_dir(), std::process::id());
    std::fs::write(request_in(&data, me), "token-1").unwrap();
    tick(&mut app);
    assert!(!app.update(|cx| is_windowless(cx)));
    assert!(!marker().exists());
    assert_eq!(
        std::fs::read_to_string(answer_in(&data, me)).unwrap(),
        "token-1",
        "answered only once the window is up"
    );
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

    // Closed again, a jar prompt arrives: it waits for the window, which comes back to ask it.
    close(&mut app);
    assert!(app.update(|cx| is_windowless(cx)));
    // As the pump reads it: straight from its receiver (a worker's message reaches that through a
    // thread of its own, which a test's clock doesn't wait for).
    let (reply, answer) = std::sync::mpsc::channel();
    let held = launcher.update(&mut app, |l, cx| {
        l.hold_for_window(
            Msg::JarConsent {
                jars: Vec::new(),
                reply,
            },
            cx,
        )
    });
    assert!(held.is_none(), "the prompt waits for the window");
    tick(&mut app);
    assert!(!app.update(|cx| is_windowless(cx)), "back for the question");
    assert_eq!(app.windows().len(), 1);
    assert!(
        launcher.read_with(&app, |l, _| l.background.prompts.is_empty()
            && !l.background.ask_player)
    );
    // Asked in the window: the player's answer reaches the Play that's waiting on it.
    assert!(app.has_pending_prompt());
    app.simulate_prompt_answer("Download jars");
    app.run_until_parked();
    assert_eq!(answer.try_recv(), Ok(true));

    // Closed again; the game ends but its play is still being recorded: still kept.
    close(&mut app);
    assert!(app.update(|cx| is_windowless(cx)));
    launcher.update(&mut app, |l, _| {
        l.starting_client = None;
        l.finishing_game = 1;
    });
    tick(&mut app);
    assert!(
        app.update(|cx| is_windowless(cx)),
        "waits for the game's record"
    );

    // Recorded, but an update the player asked for is still downloading: still kept.
    launcher.update(&mut app, |l, _| {
        l.finishing_game = 0;
        l.restart_for_launcher_update = true;
        l.self_update = SelfUpdate::Downloading(downloading(), 0.5);
    });
    tick(&mut app);
    assert!(
        app.update(|cx| is_windowless(cx)),
        "waits for the asked-for update"
    );

    // Downloaded: the launcher quits as the closed window asked, leaving another's marker.
    std::fs::write(marker_in(&data, OTHER), "").unwrap();
    launcher.update(&mut app, |l, _| l.self_update = SelfUpdate::Idle);
    tick(&mut app);
    assert!(
        marker_in(&data, OTHER).exists(),
        "another launcher's marker stays"
    );
    assert!(!app.update(|cx| is_windowless(cx)));
    assert!(!marker().exists());
    assert!(app.update(|cx| cx.global::<Main>().quitting));
}

#[test]
fn a_window_closed_with_no_game_quits() {
    if scratch_child("a_window_closed_with_no_game_quits").is_none() {
        return;
    }
    let mut app = gpui::TestAppContext::single();
    app.update(|cx| cx.on_window_closed(|cx, _| closed(cx)).detach());
    let window = app.add_window(crate::window_root::Shell::new_for_test);
    let launcher = window.read_with(&app, |shell, _| shell.launcher()).unwrap();
    app.update(|cx| remember(launcher, cx));
    app.update(close_windows);
    app.run_until_parked();
    assert!(!app.update(|cx| is_windowless(cx)));
    assert!(!marker().exists());
    assert!(app.update(|cx| cx.global::<Main>().quitting), "it quits");
}
