use super::*;

/// Another launcher's process ID and generation, as the tests' markers name them.
const OTHER: u32 = 4_000_000;
const GENERATION: &str = "gen-a";

/// A scratch data folder with launcher `OTHER`'s marker in it.
fn with_marker() -> tempfile::TempDir {
    let data = tempfile::tempdir().unwrap();
    publish(&marker_in(data.path(), OTHER), GENERATION).unwrap();
    data
}

/// The request files left in `data`, answers and part files included.
fn leftover_requests(data: &Path) -> Vec<String> {
    std::fs::read_dir(data)
        .unwrap()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.starts_with(SHOW))
        .collect()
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
    assert!(leftover_requests(data.path()).is_empty());
}

#[test]
fn a_request_nobody_takes_is_withdrawn() {
    let data = with_marker();
    let waits = (Duration::from_millis(60), Duration::ZERO);
    assert!(!hand_over_in(data.path(), "t", |_| true, waits));
    assert!(
        leftover_requests(data.path()).is_empty(),
        "the request is taken back"
    );
    assert!(
        marker_in(data.path(), OTHER).exists(),
        "a live launcher's marker stays"
    );
}

/// Launcher `OTHER`'s side: claims requests to it, `count` of them, answering each if `answer`.
fn launcher_side(data: PathBuf, count: usize, answer: bool) -> std::thread::JoinHandle<usize> {
    std::thread::spawn(move || {
        let (until, mut claimed) = (Instant::now() + Duration::from_secs(5), 0);
        while claimed < count && Instant::now() < until {
            for request in claim_requests(&data, OTHER, GENERATION) {
                claimed += 1;
                if answer {
                    publish(&data.join(format!("{request}{SHOWN}")), "").unwrap();
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        claimed
    })
}

#[test]
fn a_start_ends_once_the_window_it_asked_for_is_up() {
    let data = with_marker();
    let side = launcher_side(data.path().to_owned(), 1, true);
    assert!(hand_over_in(data.path(), "mine", |_| true, LONG));
    assert_eq!(side.join().unwrap(), 1);
    assert!(
        leftover_requests(data.path()).is_empty(),
        "the answer is cleared"
    );
}

#[test]
fn a_taken_request_without_a_window_is_no_hand_over() {
    // The launcher took the request and then quit, or its window didn't open: no answer comes.
    let data = with_marker();
    let side = launcher_side(data.path().to_owned(), 1, false);
    assert!(!hand_over_in(data.path(), "mine", |_| true, SHORT));
    assert_eq!(side.join().unwrap(), 1);
    assert!(leftover_requests(data.path()).is_empty());
}

#[test]
fn starts_at_the_same_time_each_get_their_own_answer() {
    let data = with_marker();
    let side = launcher_side(data.path().to_owned(), 2, true);
    let starts: Vec<_> = ["first", "second"]
        .map(|token| {
            let data = data.path().to_owned();
            std::thread::spawn(move || hand_over_in(&data, token, |_| true, LONG))
        })
        .into_iter()
        .collect();
    for start in starts {
        assert!(start.join().unwrap());
    }
    assert_eq!(side.join().unwrap(), 2);
    assert!(leftover_requests(data.path()).is_empty());
}

#[test]
fn a_request_is_only_its_own_launchers_to_claim() {
    let data = with_marker();
    // To an earlier launcher that had the same process ID, and one still being written.
    let earlier = format!("{}old", requests_for(OTHER, "gen-old"));
    publish(&data.path().join(earlier), "").unwrap();
    let writing = format!("{}mine{PART}", requests_for(OTHER, GENERATION));
    std::fs::write(data.path().join(writing), "").unwrap();
    assert!(claim_requests(data.path(), OTHER, GENERATION).is_empty());
    assert!(claim_requests(data.path(), OTHER + 1, GENERATION).is_empty());
}

#[test]
fn each_windowless_launcher_has_its_own_marker() {
    let data = with_marker();
    let ended = OTHER + 1;
    publish(&marker_in(data.path(), ended), "gen-b").unwrap();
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
    let side = launcher_side(data.path().to_owned(), 1, true);
    assert!(hand_over_in(data.path(), "mine", |pid| pid == OTHER, LONG));
    assert_eq!(side.join().unwrap(), 1);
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
    let request = format!("{}token-1", requests_for(me, generation()));
    publish(&data.join(&request), "").unwrap();
    tick(&mut app);
    assert!(!app.update(|cx| is_windowless(cx)));
    assert!(!marker().exists());
    assert!(
        data.join(format!("{request}{SHOWN}")).exists(),
        "answered once the window is up"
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

    // Closed again, two jar questions arrive (Play and a hosted server's start): they wait for
    // the window, which comes back to ask them, one at a time.
    close(&mut app);
    assert!(app.update(|cx| is_windowless(cx)));
    let (play, play_answer) = std::sync::mpsc::channel();
    let (server, server_answer) = std::sync::mpsc::channel();
    launcher.update(&mut app, |l, cx| {
        l.ask_consent(Vec::new(), play, cx);
        l.ask_consent(Vec::new(), server, cx);
    });
    assert!(!app.has_pending_prompt(), "no window to ask in");
    tick(&mut app);
    assert!(
        !app.update(|cx| is_windowless(cx)),
        "back for the questions"
    );
    assert_eq!(app.windows().len(), 1);
    // Each answer reaches the worker waiting on it, and only then is the next asked.
    assert!(app.has_pending_prompt());
    app.simulate_prompt_answer("Download jars");
    app.run_until_parked();
    assert_eq!(play_answer.try_recv(), Ok(true));
    assert_eq!(
        server_answer.try_recv(),
        Err(std::sync::mpsc::TryRecvError::Empty)
    );
    assert!(app.has_pending_prompt(), "the second question, in its turn");
    app.simulate_prompt_answer("Cancel");
    app.run_until_parked();
    assert_eq!(server_answer.try_recv(), Ok(false));
    assert!(launcher.read_with(&app, |l, _| !l.consents.waiting()));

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
    publish(&marker_in(&data, OTHER), GENERATION).unwrap();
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
