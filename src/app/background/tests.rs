use super::*;
use std::sync::{Arc, Barrier};

/// Another launcher's ID, and its process ID, as the tests' markers name them.
const OWNER: &str = "4000000-1";
const OWNER_PID: u32 = 4_000_000;

/// A scratch data folder with launcher `OWNER`'s marker in it.
fn with_marker() -> tempfile::TempDir {
    let data = tempfile::tempdir().unwrap();
    publish(&marker_in(data.path(), OWNER), "").unwrap();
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

const fn polls(take: u32, show: u32) -> Waits {
    Waits { take, show }
}

/// A start's waits that a test never runs out of: it ends on an answer or a withdrawal first.
const PLENTY: Waits = polls(1_000, 1_000);

/// A pause that runs `step` with each poll's number instead of sleeping, so a test decides what the launcher does between polls.
fn stepped(mut step: impl FnMut(u32)) -> impl FnMut() {
    let mut poll = 0;
    move || {
        step(poll);
        poll += 1;
    }
}

#[test]
fn no_marker_starts_a_launcher_of_its_own() {
    let data = tempfile::tempdir().unwrap();
    assert!(!hand_over_in(
        data.path(),
        "t",
        |_| true,
        PLENTY,
        &mut || {}
    ));
}

#[test]
fn a_marker_of_an_ended_launcher_is_cleaned_up() {
    let data = with_marker();
    assert!(!hand_over_in(
        data.path(),
        "t",
        |_| false,
        PLENTY,
        &mut || {}
    ));
    assert!(!marker_in(data.path(), OWNER).exists());
    assert!(leftover_requests(data.path()).is_empty());
}

#[test]
fn an_ended_launchers_marker_goes_but_not_a_later_one_with_its_process_id() {
    let data = with_marker();
    let later = format!("{OWNER_PID}-2");
    // The process ID is given to a new launcher just as this start finds the old one ended.
    let reused = |_| {
        publish(&marker_in(data.path(), &later), "").unwrap();
        false
    };
    assert!(!hand_over_in(data.path(), "t", reused, PLENTY, &mut || {}));
    assert!(!marker_in(data.path(), OWNER).exists());
    assert!(marker_in(data.path(), &later).exists());
}

#[test]
fn a_request_nobody_claims_is_withdrawn_with_the_unresponsive_marker() {
    // A hung launcher, or its process ID now another program's: the marker would cost every start its wait.
    let data = with_marker();
    assert!(!hand_over_in(
        data.path(),
        "t",
        |_| true,
        polls(3, 0),
        &mut || {}
    ));
    assert!(leftover_requests(data.path()).is_empty());
    assert!(!marker_in(data.path(), OWNER).exists());
}

#[test]
fn a_start_ends_once_the_window_it_asked_for_is_up() {
    let data = with_marker();
    let mut launcher = stepped(|poll| {
        if poll == 1 {
            let claimed = claim_requests(data.path(), OWNER);
            assert_eq!(claimed.len(), 1);
            answer(data.path(), &claimed);
        }
    });
    assert!(hand_over_in(
        data.path(),
        "mine",
        |_| true,
        PLENTY,
        &mut launcher
    ));
    assert!(
        leftover_requests(data.path()).is_empty(),
        "the answer is taken"
    );
    assert!(
        marker_in(data.path(), OWNER).exists(),
        "a live launcher's marker stays"
    );
}

#[test]
fn a_claimed_request_without_a_window_is_no_hand_over_and_a_late_answer_is_the_launchers_to_clean()
{
    // The launcher claimed the request, then its window didn't open: no answer comes in time.
    let data = with_marker();
    let mut claimed = Vec::new();
    let mut launcher = stepped(|poll| {
        if poll == 0 {
            claimed = claim_requests(data.path(), OWNER);
        }
    });
    assert!(!hand_over_in(
        data.path(),
        "mine",
        |_| true,
        polls(1_000, 3),
        &mut launcher
    ));
    drop(launcher);
    assert_eq!(claimed.len(), 1);
    assert!(leftover_requests(data.path()).is_empty());
    // It answers late: the start that gave up leaves the answer alone, and the launcher removes its own as it quits.
    let other = format!("{}other{SHOWN}", requests_for("4000001-1"));
    publish(&data.path().join(&other), "").unwrap();
    answer(data.path(), &claimed);
    assert_eq!(leftover_requests(data.path()).len(), 2);
    forget_answers(data.path(), OWNER);
    assert_eq!(leftover_requests(data.path()), [other]);
}

/// The launcher's steps between a start's polls: `None` is before the start published its request, after it found the marker.
type Step = Option<u32>;

fn steps() -> [Step; 5] {
    [None, Some(0), Some(1), Some(2), Some(3)]
}

/// A start racing the launcher, which runs `launcher` at each step and says whether it's still alive: the start's answer, and the requests the launcher claimed.
fn race(
    mut launcher: impl FnMut(Step, &Path) -> Vec<String>,
    ended: &std::cell::Cell<bool>,
) -> (bool, usize) {
    let data = with_marker();
    let mut claimed = launcher(None, data.path()).len();
    let mut pause = stepped(|poll| claimed += launcher(Some(poll), data.path()).len());
    let handed_over = ask_to_show(
        data.path(),
        OWNER,
        "mine",
        || !ended.get(),
        PLENTY,
        &mut pause,
    );
    drop(pause);
    assert!(
        leftover_requests(data.path()).is_empty(),
        "nothing stranded"
    );
    (handed_over, claimed)
}

#[test]
fn a_launcher_whose_window_came_back_still_answers_a_start_that_found_its_marker() {
    // Its window came back (a request, a question, the Dock) at `leaves`, removing its marker; its pump claims from `claims` on.
    for leaves in steps() {
        for claims in steps().into_iter().filter(|claims| *claims >= leaves) {
            let ended = std::cell::Cell::new(false);
            let launcher = |step: Step, data: &Path| {
                if step == leaves {
                    std::fs::remove_file(marker_in(data, OWNER)).unwrap();
                }
                // Its pump claims on every tick from then on.
                if step < claims {
                    return Vec::new();
                }
                let claimed = claim_requests(data, OWNER);
                answer(data, &claimed);
                claimed
            };
            let case = format!("left at {leaves:?}, claimed at {claims:?}");
            assert_eq!(race(launcher, &ended), (true, 1), "{case}");
        }
    }
}

#[test]
fn a_launcher_quitting_never_strands_a_request() {
    // Its last scan (the marker first, then the claim) at `leaves`: a request found makes it open its window instead; otherwise it ends at `ends`.
    for leaves in steps() {
        for ends in steps().into_iter().filter(|ends| *ends >= leaves) {
            let (ended, reopened) = (std::cell::Cell::new(false), std::cell::Cell::new(false));
            let launcher = |step: Step, data: &Path| {
                let mut claimed = Vec::new();
                if step == leaves {
                    claimed = retire(data, OWNER);
                    answer(data, &claimed);
                    reopened.set(!claimed.is_empty());
                }
                if step == ends && !reopened.get() {
                    ended.set(true);
                }
                claimed
            };
            let case = format!("last scan at {leaves:?}, ended at {ends:?}");
            let (handed_over, claimed) = race(launcher, &ended);
            assert_eq!(
                handed_over,
                claimed == 1,
                "{case}: answered exactly when claimed"
            );
        }
    }
}

#[test]
fn starts_at_the_same_time_each_get_their_own_answer() {
    let data = with_marker();
    let (published, answered) = (Arc::new(Barrier::new(3)), Arc::new(Barrier::new(3)));
    let starts: Vec<_> = ["first", "second"]
        .map(|token| {
            let data = data.path().to_owned();
            let (published, answered) = (published.clone(), answered.clone());
            std::thread::spawn(move || {
                let mut pause = stepped(|poll| {
                    if poll == 0 {
                        published.wait();
                        answered.wait();
                    }
                });
                hand_over_in(&data, token, |_| true, PLENTY, &mut pause)
            })
        })
        .into_iter()
        .collect();
    // Both requests are in; the launcher leaves (marker first) and claims both.
    published.wait();
    let claimed = retire(data.path(), OWNER);
    assert_eq!(claimed.len(), 2);
    answer(data.path(), &claimed);
    answered.wait();
    for start in starts {
        assert!(start.join().unwrap());
    }
    assert!(leftover_requests(data.path()).is_empty());
}

#[test]
fn a_start_after_the_launcher_left_opens_its_own_and_one_before_is_answered() {
    let data = with_marker();
    let (published, answered) = (Arc::new(Barrier::new(2)), Arc::new(Barrier::new(2)));
    let before = {
        let data = data.path().to_owned();
        let (published, answered) = (published.clone(), answered.clone());
        std::thread::spawn(move || {
            let mut pause = stepped(|poll| {
                if poll == 0 {
                    published.wait();
                    answered.wait();
                }
            });
            hand_over_in(&data, "before", |_| true, PLENTY, &mut pause)
        })
    };
    published.wait();
    let claimed = retire(data.path(), OWNER);
    answer(data.path(), &claimed);
    assert!(!hand_over_in(
        data.path(),
        "after",
        |_| true,
        PLENTY,
        &mut || {}
    ));
    answered.wait();
    assert!(before.join().unwrap());
    assert!(leftover_requests(data.path()).is_empty());
}

#[test]
fn a_request_is_only_its_own_launchers_to_claim() {
    let data = with_marker();
    // To an earlier launcher that had the same process ID, and one still being written.
    let earlier = format!("{}old", requests_for(&format!("{OWNER_PID}-0")));
    publish(&data.path().join(earlier), "").unwrap();
    let writing = format!("{}mine{PART}", requests_for(OWNER));
    std::fs::write(data.path().join(writing), "").unwrap();
    assert!(claim_requests(data.path(), OWNER).is_empty());
    assert!(claim_requests(data.path(), "4000001-1").is_empty());
}

#[test]
fn each_windowless_launcher_has_its_own_marker() {
    let data = with_marker();
    let ended = "4000001-1";
    publish(&marker_in(data.path(), ended), "").unwrap();
    let alive = |pid| pid == OWNER_PID;
    let mut launcher = stepped(|_| answer(data.path(), &claim_requests(data.path(), OWNER)));
    assert!(hand_over_in(
        data.path(),
        "mine",
        alive,
        PLENTY,
        &mut launcher
    ));
    drop(launcher);
    // The live one leaves; the next start visits the ended one's marker, whatever order the folder lists them in.
    assert!(retire(data.path(), OWNER).is_empty());
    assert!(!hand_over_in(
        data.path(),
        "next",
        alive,
        PLENTY,
        &mut || {}
    ));
    assert!(!marker_in(data.path(), ended).exists());
}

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

/// This launcher's marker in its data folder.
fn own_marker() -> PathBuf {
    marker_in(&backend::data_dir(), own_id())
}

/// A second start's request to this launcher, published as `hand_over_in` does: the path its answer comes to.
fn request_window(token: &str) -> PathBuf {
    let request = format!("{}{token}", requests_for(own_id()));
    let data = backend::data_dir();
    publish(&data.join(&request), "").unwrap();
    data.join(format!("{request}{SHOWN}"))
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
    let (mut app, first, launcher) = launcher_app();

    // A game starting: the closed window leaves the launcher running, marked in its data folder.
    launcher.update(&mut app, |l, _| l.starting_client = Some("fixture".into()));
    close(&mut app);
    assert!(app.windows().is_empty());
    assert!(windowless(&mut app));
    assert!(own_marker().exists());
    tick(&mut app);
    assert!(windowless(&mut app), "still starting, still kept");

    // A second start asks for the window: the same launcher draws in a new one, then answers.
    let answer = request_window("token-1");
    tick(&mut app);
    assert!(!windowless(&mut app));
    assert!(!own_marker().exists());
    assert!(answer.exists(), "answered once the window is up");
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

    // Closed again, the Dock brings it back while a start's request waits, before any tick: that start is answered too.
    close(&mut app);
    assert!(windowless(&mut app));
    let answer = request_window("token-2");
    app.update(reopen_kept);
    app.run_until_parked();
    assert!(!windowless(&mut app));
    assert!(
        answer.exists(),
        "the Dock's window answers the waiting start"
    );
    assert!(leftover_requests(&backend::data_dir())
        .iter()
        .all(|name| name.ends_with(SHOWN)));
    // With its window up, a start that found the marker before it went is still answered: the pump goes on claiming.
    let answer = request_window("token-3");
    tick(&mut app);
    assert!(answer.exists(), "answered with the window up");
    assert_eq!(app.windows().len(), 1);

    // Closed again, two jar questions arrive (Play and a hosted server's start): the window comes back to ask them, one at a time.
    close(&mut app);
    assert!(windowless(&mut app));
    let (play, play_answer) = std::sync::mpsc::channel();
    let (server, server_answer) = std::sync::mpsc::channel();
    launcher.update(&mut app, |l, cx| {
        l.ask_consent(Vec::new(), play, cx);
        l.ask_consent(Vec::new(), server, cx);
    });
    assert!(!app.has_pending_prompt(), "no window to ask in");
    tick(&mut app);
    assert!(!windowless(&mut app), "back for the questions");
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
    let answer = request_window("token-4");
    tick(&mut app);
    assert!(
        answer.exists(),
        "answered in the window the questions brought back"
    );

    // Closed again; the game ends but its play is still being recorded: still kept.
    close(&mut app);
    assert!(windowless(&mut app));
    launcher.update(&mut app, |l, _| {
        l.starting_client = None;
        l.finishing_game = 1;
    });
    tick(&mut app);
    assert!(windowless(&mut app), "waits for the game's record");

    // Recorded, but an update the player asked for is still downloading: still kept.
    launcher.update(&mut app, |l, _| {
        l.finishing_game = 0;
        l.restart_for_launcher_update = true;
        l.self_update = SelfUpdate::Downloading(downloading(), 0.5);
    });
    tick(&mut app);
    assert!(windowless(&mut app), "waits for the asked-for update");

    // Downloaded, but a skin save and a hosted server's write are under way: the update gate visible launchers use holds the install back.
    let data = backend::data_dir();
    publish(&marker_in(&data, OWNER), "").unwrap();
    let install = |app: &mut gpui::TestAppContext| {
        launcher.update(app, |l, cx| l.restart_launcher_if_ready(true, cx));
    };
    launcher.update(&mut app, |l, _| {
        l.self_update = SelfUpdate::Ready(downloading());
        l.skins.disk_writes_for_test(1);
        l.servers.busy_for_test(Some("Saving".into()));
    });
    for writing in ["skins", "server"] {
        install(&mut app);
        tick(&mut app);
        assert!(windowless(&mut app), "waits on the {writing} write");
        assert!(launcher.read_with(&app, |l, _| l.restart_for_launcher_update));
        launcher.update(&mut app, |l, _| match writing {
            "skins" => l.skins.disk_writes_for_test(0),
            _ => l.servers.busy_for_test(None),
        });
    }

    // Written: the gate opens and the launcher installs (without a new launcher) and quits, removing its own files and leaving another's.
    install(&mut app);
    assert!(
        launcher.read_with(&app, |l, _| !l.restart_for_launcher_update),
        "through the gate"
    );
    assert!(
        marker_in(&data, OWNER).exists(),
        "another launcher's marker stays"
    );
    assert!(!windowless(&mut app));
    assert!(!own_marker().exists());
    assert!(
        leftover_requests(&data).is_empty(),
        "its late answers go with it"
    );
    assert!(app.update(|cx| cx.global::<Main>().quitting));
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
    assert!(!own_marker().exists());
    assert!(app.update(|cx| cx.global::<Main>().quitting), "it quits");
}
