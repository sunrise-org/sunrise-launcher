use super::*;

/// A scratch data folder with a launcher's marker in it, live unless the test says otherwise.
fn with_marker() -> tempfile::TempDir {
    let data = tempfile::tempdir().unwrap();
    std::fs::write(data.path().join(MARKER), "4000000").unwrap();
    data
}

#[test]
fn no_marker_starts_a_launcher_of_its_own() {
    let data = tempfile::tempdir().unwrap();
    assert!(!hand_over_in(
        data.path(),
        "t",
        |_| true,
        (Duration::ZERO, Duration::ZERO)
    ));
    assert!(!data.path().join(SHOW).exists());
}

#[test]
fn a_marker_of_an_ended_launcher_is_cleaned_up() {
    let data = with_marker();
    assert!(!hand_over_in(
        data.path(),
        "t",
        |_| false,
        (Duration::ZERO, Duration::ZERO)
    ));
    assert!(!data.path().join(MARKER).exists());
    assert!(!data.path().join(SHOW).exists());
}

#[test]
fn a_request_nobody_takes_is_withdrawn() {
    let data = with_marker();
    assert!(!hand_over_in(
        data.path(),
        "t",
        |_| true,
        (Duration::from_millis(60), Duration::ZERO)
    ));
    assert!(
        !data.path().join(SHOW).exists(),
        "the request is taken back"
    );
    assert!(
        data.path().join(MARKER).exists(),
        "a live launcher's marker stays"
    );
}

/// A windowless launcher's side: takes the request, then answers it as `answer` says.
fn launcher_side(data: PathBuf, answer: impl Fn(String) -> Option<String> + Send + 'static) {
    std::thread::spawn(move || {
        let until = Instant::now() + Duration::from_secs(5);
        while Instant::now() < until {
            if let Some(token) = take_request(&data) {
                if let Some(reply) = answer(token) {
                    std::fs::write(data.join(SHOWN), reply).unwrap();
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
    launcher_side(data.path().to_owned(), Some);
    assert!(hand_over_in(
        data.path(),
        "mine",
        |_| true,
        (Duration::from_secs(5), Duration::from_secs(5))
    ));
    assert!(!data.path().join(SHOWN).exists(), "the answer is cleared");
}

#[test]
fn a_taken_request_without_a_window_is_no_hand_over() {
    // The launcher took the request and then quit, or its window didn't open: no answer comes.
    let data = with_marker();
    launcher_side(data.path().to_owned(), |_| None);
    assert!(!hand_over_in(
        data.path(),
        "mine",
        |_| true,
        (Duration::from_millis(200), Duration::from_millis(200))
    ));
}

#[test]
fn another_starts_answer_is_not_this_ones() {
    let data = with_marker();
    launcher_side(data.path().to_owned(), |_| Some("theirs".into()));
    assert!(!hand_over_in(
        data.path(),
        "mine",
        |_| true,
        (Duration::from_millis(200), Duration::from_millis(200))
    ));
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
    std::fs::write(backend::data_dir().join(SHOW), "token-1").unwrap();
    tick(&mut app);
    assert!(!app.update(|cx| is_windowless(cx)));
    assert!(!marker().exists());
    assert_eq!(
        std::fs::read_to_string(backend::data_dir().join(SHOWN)).unwrap(),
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
    let (reply, _answer) = std::sync::mpsc::channel();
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

    // Recorded: the launcher quits as the closed window asked.
    launcher.update(&mut app, |l, _| l.finishing_game = 0);
    tick(&mut app);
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
