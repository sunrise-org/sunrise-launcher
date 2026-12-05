use super::*;
use std::path::PathBuf;
use std::sync::Mutex;

/// This module's path in the test binary, without the crate's name.
fn tests_path() -> &'static str {
    module_path!()
        .split_once("::")
        .map_or(module_path!(), |(_, path)| path)
}

/// Runs `test` in a child process with scratch data folders, as the window tests do: the launcher reads its folders from the environment, which a test never sets in its own process.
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

/// A test app with the launcher's window open and remembered, its close observed as the real app does.
fn launcher_app() -> (
    gpui::TestAppContext,
    gpui::WindowHandle<crate::window_root::Shell>,
    Entity<Launcher>,
) {
    let mut app = gpui::TestAppContext::single();
    app.update(|cx| cx.on_window_closed(|cx, _| closed(cx)).detach());
    let first = app.add_window(crate::window_root::Shell::new_for_test);
    let launcher = first.read_with(&app, |shell, _| shell.launcher()).unwrap();
    app.update(|cx| remember(launcher.clone(), cx));
    app.run_until_parked();
    (app, first, launcher)
}

fn close(app: &mut gpui::TestAppContext) {
    app.update(close_windows);
    app.run_until_parked();
}

fn windowless(app: &mut gpui::TestAppContext) -> bool {
    app.update(|cx| is_windowless(cx))
}

/// Whether this launcher takes second starts' requests.
fn marked() -> bool {
    hand_over::is_marked(&backend::data_dir(), own_id())
}

/// A second start's request to this launcher, as `hand_over_in` asks it.
fn ask_for_window(token: &str) -> Option<hand_over::Request> {
    hand_over::ask(&backend::data_dir(), token, &[])
}

/// The test app with the launcher's window closed while a game starts: it runs without one.
fn windowless_app() -> (gpui::TestAppContext, Entity<Launcher>) {
    let (mut app, _, launcher) = launcher_app();
    launcher.update(&mut app, |l, _| l.starting_client = Some("fixture".into()));
    close(&mut app);
    assert!(app.windows().is_empty());
    assert!(windowless(&mut app));
    (app, launcher)
}

/// The restart flag each install was started with, by [`record_install`].
static INSTALLS: Mutex<Vec<bool>> = Mutex::new(Vec::new());

fn record_install(restart: bool) {
    INSTALLS.lock().unwrap().push(restart);
}

/// One tick with self-update allowed (a debug build never allows it) and installs recorded.
fn tick_installing(app: &mut gpui::TestAppContext, launcher: &Entity<Launcher>) {
    launcher.update(app, |l, cx| l.tick_windowless(true, record_install, cx));
    app.run_until_parked();
}

fn quitting(app: &mut gpui::TestAppContext) -> bool {
    app.update(|cx| cx.global::<Main>().quitting)
}

#[test]
fn a_window_closed_while_a_game_starts_keeps_the_launcher_and_a_second_start_brings_it_back() {
    if scratch_child(
        "a_window_closed_while_a_game_starts_keeps_the_launcher_and_a_second_start_brings_it_back",
    )
    .is_none()
    {
        return;
    }
    let (mut app, launcher) = windowless_app();
    assert!(marked());
    let first = launcher.read_with(&app, |l, _| l.window.window_id());
    tick(&mut app);
    assert!(windowless(&mut app), "still starting, still kept");

    // A second start asks for the window: the same launcher draws in a new one, then answers.
    let request = ask_for_window("t").unwrap();
    tick(&mut app);
    assert!(!windowless(&mut app));
    assert!(
        request.answered(&backend::data_dir()),
        "answered once the window is up"
    );
    assert!(!marked(), "with its window up it takes no new requests");
    let windows = app.windows();
    assert_eq!(windows.len(), 1);
    assert_ne!(windows[0].window_id(), first);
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
}

#[test]
fn the_dock_answers_a_start_that_asked_before_it_and_a_later_start_opens_its_own() {
    if scratch_child(
        "the_dock_answers_a_start_that_asked_before_it_and_a_later_start_opens_its_own",
    )
    .is_none()
    {
        return;
    }
    let (mut app, _) = windowless_app();
    let request = ask_for_window("before").unwrap();
    app.update(reopen_kept);
    app.run_until_parked();
    assert!(!windowless(&mut app));
    assert!(request.answered(&backend::data_dir()));
    assert!(
        ask_for_window("after").is_none(),
        "nothing to ask: it opens its own launcher"
    );
    assert_eq!(app.windows().len(), 1);
}

#[test]
fn a_request_pending_as_the_launcher_would_quit_brings_the_window_back_instead() {
    if scratch_child("a_request_pending_as_the_launcher_would_quit_brings_the_window_back_instead")
        .is_none()
    {
        return;
    }
    let (mut app, launcher) = windowless_app();
    // The game has ended and an update the player asked for is ready, as a start asks for the window.
    let request = ask_for_window("t").unwrap();
    launcher.update(&mut app, |l, _| {
        l.starting_client = None;
        l.restart_for_launcher_update = true;
        l.self_update = SelfUpdate::Ready(downloading());
    });
    tick_installing(&mut app, &launcher);
    assert!(!quitting(&mut app), "not installing past a waiting start");
    assert!(INSTALLS.lock().unwrap().is_empty());
    assert!(request.answered(&backend::data_dir()));
    assert!(!windowless(&mut app));

    // The reopened window's last close quits: no start can be waiting on it any more.
    assert!(ask_for_window("late").is_none());
    launcher.update(&mut app, |l, _| l.restart_for_launcher_update = false);
    close(&mut app);
    assert!(quitting(&mut app));
    assert!(hand_over::files_of(&backend::data_dir(), own_id()).is_empty());
}

/// The start's wait running out while the window opens: it revokes its committed request, and opens its own launcher.
fn revoke(request: &hand_over::Request) {
    let waits = Waits { take: 0, show: 0 };
    let outcome = hand_over::wait(&backend::data_dir(), request, waits, &mut || {});
    assert_eq!(outcome, hand_over::Outcome::Declined);
}

#[test]
fn a_window_opened_only_for_requests_their_starts_revoked_closes_and_an_asked_for_update_then_goes_in(
) {
    if scratch_child("a_window_opened_only_for_requests_their_starts_revoked_closes_and_an_asked_for_update_then_goes_in").is_none() {
        return;
    }
    let (mut app, launcher) = windowless_app();
    // The game has gone and an update the player asked for is ready, as a start asks for the window.
    launcher.update(&mut app, |l, _| {
        l.starting_client = None;
        l.restart_for_launcher_update = true;
        l.self_update = SelfUpdate::Ready(downloading());
    });
    let request = ask_for_window("t").unwrap();
    app.update(|cx| {
        reopen_with(
            launcher.clone(),
            true,
            |cx, launcher| {
                revoke(&request);
                crate::app::window::open(cx, launcher)
            },
            cx,
        )
    });
    app.run_until_parked();
    assert!(app.windows().is_empty(), "one window: the start's own");
    assert!(
        !quitting(&mut app),
        "the close neither quits nor drops the update"
    );
    assert!(windowless(&mut app));
    assert!(marked(), "it takes requests again");
    assert!(!request.left(&backend::data_dir()));
    // Its tick quits, installing the update without a restart.
    tick_installing(&mut app, &launcher);
    assert_eq!(*INSTALLS.lock().unwrap(), [false]);
    assert!(quitting(&mut app));
}

#[test]
fn a_window_that_doesnt_open_declines_its_requests_and_tries_again_later() {
    if scratch_child("a_window_that_doesnt_open_declines_its_requests_and_tries_again_later")
        .is_none()
    {
        return;
    }
    let (mut app, launcher) = windowless_app();
    let request = ask_for_window("t").unwrap();
    app.update(|cx| {
        reopen_with(
            launcher.clone(),
            true,
            |_, _| Err(std::io::Error::other("no display").into()),
            cx,
        )
    });
    app.run_until_parked();
    assert!(
        !request.left(&backend::data_dir()),
        "declined: its start opens its own launcher at once"
    );
    assert!(windowless(&mut app));
    assert!(marked(), "still taking requests");
    assert!(
        launcher.read_with(&app, |l, _| l.background.retry_at.is_some()),
        "tried again later"
    );
}

#[test]
fn a_start_arriving_while_the_window_opens_is_answered_by_it() {
    if scratch_child("a_start_arriving_while_the_window_opens_is_answered_by_it").is_none() {
        return;
    }
    let (mut app, launcher) = windowless_app();
    let first = ask_for_window("first").unwrap();
    let mut during = None;
    app.update(|cx| {
        reopen_with(
            launcher.clone(),
            true,
            |cx, launcher| {
                during = ask_for_window("during");
                crate::app::window::open(cx, launcher)
            },
            cx,
        )
    });
    app.run_until_parked();
    let during = during.expect("still reachable while its window opens");
    let data = backend::data_dir();
    assert!(first.answered(&data));
    assert!(
        during.answered(&data),
        "joined the window being opened, not a launcher of its own"
    );
    assert_eq!(app.windows().len(), 1);
    assert!(!windowless(&mut app));
    assert!(!marked(), "with its window up it takes no new requests");
}

#[test]
fn a_start_arriving_while_the_window_fails_to_open_is_answered_at_the_next_try() {
    if scratch_child("a_start_arriving_while_the_window_fails_to_open_is_answered_at_the_next_try")
        .is_none()
    {
        return;
    }
    let (mut app, launcher) = windowless_app();
    let first = ask_for_window("first").unwrap();
    let mut during = None;
    app.update(|cx| {
        reopen_with(
            launcher.clone(),
            true,
            |_, _| {
                during = ask_for_window("during");
                Err(std::io::Error::other("no display").into())
            },
            cx,
        )
    });
    app.run_until_parked();
    let during = during.expect("still reachable while its window opens");
    let data = backend::data_dir();
    assert!(
        !first.left(&data),
        "declined: its start opens its own launcher"
    );
    assert!(
        during.left(&data) && !during.answered(&data),
        "still waiting"
    );
    assert!(windowless(&mut app));
    assert!(marked(), "still reachable");
    tick(&mut app);
    assert!(during.answered(&data));
    assert!(!windowless(&mut app));
}

#[test]
fn jar_questions_bring_the_window_back_one_at_a_time() {
    if scratch_child("jar_questions_bring_the_window_back_one_at_a_time").is_none() {
        return;
    }
    let (mut app, launcher) = windowless_app();
    let (play, play_answer) = std::sync::mpsc::channel();
    let (server, server_answer) = std::sync::mpsc::channel();
    launcher.update(&mut app, |l, cx| {
        l.ask_consent(Vec::new(), play, cx);
        l.ask_consent(Vec::new(), server, cx);
    });
    assert!(!app.has_pending_prompt(), "no window to ask in");
    tick(&mut app);
    assert!(!windowless(&mut app), "back for the questions");
    assert!(!marked());
    // Each answer reaches the worker waiting on it, and only then is the next asked.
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
}

#[test]
fn an_asked_for_update_waits_for_the_game_record_and_each_write_then_installs_without_a_restart() {
    if scratch_child("an_asked_for_update_waits_for_the_game_record_and_each_write_then_installs_without_a_restart").is_none() {
        return;
    }
    let (mut app, launcher) = windowless_app();
    let data = backend::data_dir();
    let other = "4000000-1";
    let mut other_alive = None;
    hand_over::mark(&data, other, &mut other_alive).unwrap();
    launcher.update(&mut app, |l, _| {
        l.starting_client = None;
        l.finishing_game = 1;
        l.restart_for_launcher_update = true;
        l.self_update = SelfUpdate::Downloading(downloading(), 0.5);
    });
    let waits = |app: &mut gpui::TestAppContext, why: &str| {
        tick_installing(app, &launcher);
        assert!(windowless(app), "waits for {why}");
        assert!(
            INSTALLS.lock().unwrap().is_empty(),
            "no install during {why}"
        );
    };
    waits(&mut app, "the game's record");
    launcher.update(&mut app, |l, _| l.finishing_game = 0);
    waits(&mut app, "the download");
    // Downloaded: each write the visible launcher's restart waits on holds it back alone.
    launcher.update(&mut app, |l, _| {
        l.self_update = SelfUpdate::Ready(downloading());
        l.skins.disk_writes_for_test(1);
    });
    waits(&mut app, "a skin save");
    launcher.update(&mut app, |l, _| {
        l.skins.disk_writes_for_test(0);
        l.servers.busy_for_test(Some("Saving".into()));
    });
    waits(&mut app, "a hosted server's write");
    launcher.update(&mut app, |l, _| l.servers.busy_for_test(None));
    tick_installing(&mut app, &launcher);
    assert_eq!(
        *INSTALLS.lock().unwrap(),
        [false],
        "installed once, without a new launcher"
    );
    assert!(quitting(&mut app));
    assert!(hand_over::files_of(&data, own_id()).is_empty());
    assert!(
        hand_over::is_marked(&data, other),
        "another launcher's marker stays"
    );
}

/// The game recorded and an asked-for update there, which `block` holds back until the player acts.
fn update_waiting_on_the_player(
    block: impl FnOnce(&mut Launcher),
) -> (gpui::TestAppContext, Entity<Launcher>) {
    let (mut app, launcher) = windowless_app();
    launcher.update(&mut app, |l, _| {
        l.starting_client = None;
        l.restart_for_launcher_update = true;
        l.self_update = SelfUpdate::Ready(downloading());
        block(l);
    });
    (app, launcher)
}

/// The window is back for the player to act, nothing installed yet.
fn back_for_the_player(app: &mut gpui::TestAppContext) {
    assert_eq!(app.windows().len(), 1, "the window is back to ask");
    assert!(!windowless(app));
    assert!(!quitting(app));
    assert!(INSTALLS.lock().unwrap().is_empty());
    assert!(!marked(), "with its window up it takes no requests");
}

fn an_update_waiting_on_the_player_brings_the_window_back(
    block: impl FnOnce(&mut Launcher),
) -> (gpui::TestAppContext, Entity<Launcher>) {
    let (mut app, launcher) = update_waiting_on_the_player(block);
    tick_installing(&mut app, &launcher);
    back_for_the_player(&mut app);
    (app, launcher)
}

fn stopped_deletion() -> Option<profile_delete::Action> {
    Some(profile_delete::Action::Problem {
        heading: "Couldn't delete".into(),
        message: None,
        error: "busy".into(),
        details: false,
        recovery: None,
    })
}

/// The installs so far: one, without a new launcher, as the close the player made.
fn installed_as_the_close() -> bool {
    *INSTALLS.lock().unwrap() == [false]
}

#[test]
fn settings_that_didnt_save_bring_the_window_back_for_an_asked_for_update() {
    if scratch_child("settings_that_didnt_save_bring_the_window_back_for_an_asked_for_update")
        .is_none()
    {
        return;
    }
    an_update_waiting_on_the_player_brings_the_window_back(|l| {
        l.settings_save_error = Some("disk full".into());
    });
}

#[test]
fn a_stopped_profile_deletion_brings_the_window_back_for_an_asked_for_update_and_a_running_one_doesnt(
) {
    if scratch_child("a_stopped_profile_deletion_brings_the_window_back_for_an_asked_for_update_and_a_running_one_doesnt").is_none() {
        return;
    }
    let (mut app, launcher) = update_waiting_on_the_player(|l| {
        l.ui.sheets.profile_action = Some(profile_delete::Action::Deleting("fixture".into()));
    });
    tick_installing(&mut app, &launcher);
    assert!(
        windowless(&mut app),
        "a deletion under way ends alone: it waits without the window"
    );
    assert!(INSTALLS.lock().unwrap().is_empty());
    drop(app);
    an_update_waiting_on_the_player_brings_the_window_back(|l| {
        l.ui.sheets.profile_action = stopped_deletion();
    });
}

#[test]
fn a_window_back_for_an_update_that_first_fails_to_open_keeps_the_update_and_the_pump_installs_it_as_the_close(
) {
    if scratch_child("a_window_back_for_an_update_that_first_fails_to_open_keeps_the_update_and_the_pump_installs_it_as_the_close").is_none() {
        return;
    }
    let (mut app, launcher) =
        update_waiting_on_the_player(|l| l.ui.sheets.profile_action = stopped_deletion());
    // The tick's first try at the window fails.
    app.update(|cx| {
        reopen_with(
            launcher.clone(),
            false,
            |_, _| Err(std::io::Error::other("no display").into()),
            cx,
        )
    });
    app.run_until_parked();
    tick_installing(&mut app, &launcher);
    assert!(windowless(&mut app), "waits out the retry delay");
    assert!(!quitting(&mut app), "its staged update isn't dropped");
    assert!(INSTALLS.lock().unwrap().is_empty());
    launcher.update(&mut app, |l, _| {
        l.background.retry_at = Some(Instant::now())
    });
    tick_installing(&mut app, &launcher);
    back_for_the_player(&mut app);
    launcher.update(&mut app, |l, _| l.ui.sheets.profile_action = None);
    tick(&mut app);
    assert!(installed_as_the_close(), "{:?}", INSTALLS.lock().unwrap());
    assert!(quitting(&mut app));
}

#[test]
fn a_window_back_for_an_update_closed_once_the_player_cleared_its_blocker_installs_it_as_the_close()
{
    if scratch_child("a_window_back_for_an_update_closed_once_the_player_cleared_its_blocker_installs_it_as_the_close").is_none() {
        return;
    }
    let (mut app, launcher) = an_update_waiting_on_the_player_brings_the_window_back(|l| {
        l.ui.sheets.profile_action = Some(profile_delete::Action::Interrupted(Vec::new()));
    });
    launcher.update(&mut app, |l, _| l.ui.sheets.profile_action = None);
    close(&mut app);
    assert!(installed_as_the_close(), "{:?}", INSTALLS.lock().unwrap());
    assert!(quitting(&mut app));
}

#[test]
fn a_window_closed_while_play_waits_on_a_sign_in_keeps_that_play() {
    if scratch_child("a_window_closed_while_play_waits_on_a_sign_in_keeps_that_play").is_none() {
        return;
    }
    let (mut app, _, launcher) = launcher_app();
    launcher.update(&mut app, |l, _| {
        l.sign_in_state = Some(SignInState::Starting);
        l.ui.after_sign_in = Some(crate::launcher_play::PlayIntent {
            instance: "sunrise".into(),
            incarnation: None,
            account: None,
            destination: Default::default(),
        });
    });
    close(&mut app);
    tick(&mut app);
    assert!(
        windowless(&mut app),
        "the sign-in goes on, and Play after it"
    );
    app.update(reopen_kept);
    app.run_until_parked();
    assert!(!windowless(&mut app));
    assert!(
        launcher.read_with(&app, |l, _| l.ui.after_sign_in.is_some()),
        "the reopened window still plays after the sign-in"
    );

    // The sign-in fails with the window closed: nothing waits any more, and the launcher quits.
    close(&mut app);
    launcher.update(&mut app, |l, _| {
        l.sign_in_state = Some(SignInState::Done(Err("cancelled".into())))
    });
    tick(&mut app);
    assert!(app.update(|cx| cx.global::<Main>().quitting));
}

#[test]
fn a_jar_question_whose_prompt_is_lost_is_asked_again_not_declined() {
    if scratch_child("a_jar_question_whose_prompt_is_lost_is_asked_again_not_declined").is_none() {
        return;
    }
    let (mut app, window, launcher) = launcher_app();
    // Drawn in the window, as on Linux, where a window holds one prompt and a second takes its place.
    app.update(|cx| cx.set_prompt_builder(gpui::fallback_prompt_renderer));
    let (play, play_answer) = std::sync::mpsc::channel();
    launcher.update(&mut app, |l, cx| l.ask_consent(Vec::new(), play, cx));
    app.run_until_parked();
    let showing = |app: &mut gpui::TestAppContext| {
        window
            .update(app, |_, window, _| window.has_active_prompt())
            .unwrap()
    };
    assert!(showing(&mut app));
    // Another prompt replaces it in the still-open window: the player chose nothing, so Play still waits.
    let _replaced = window
        .update(&mut app, |_, window, cx| {
            window.prompt(gpui::PromptLevel::Info, "other", None, &["OK"], cx)
        })
        .unwrap();
    app.run_until_parked();
    assert_eq!(
        play_answer.try_recv(),
        Err(std::sync::mpsc::TryRecvError::Empty)
    );
    assert!(launcher.read_with(&app, |l, _| l.consents.waiting()));
    // Asked again shortly; this time the player answers.
    app.update(|cx| cx.reset_prompt_builder());
    tick(&mut app);
    assert!(app.has_pending_prompt(), "asked again");
    app.simulate_prompt_answer("Download jars");
    app.run_until_parked();
    assert_eq!(play_answer.try_recv(), Ok(true));
    assert!(launcher.read_with(&app, |l, _| !l.consents.waiting()));
}

#[test]
fn a_window_closed_with_no_game_quits() {
    if scratch_child("a_window_closed_with_no_game_quits").is_none() {
        return;
    }
    let (mut app, _, _) = launcher_app();
    close(&mut app);
    assert!(!windowless(&mut app));
    assert!(!marked());
    assert!(app.update(|cx| cx.global::<Main>().quitting), "it quits");
}
