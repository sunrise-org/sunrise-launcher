use super::*;

fn status(phase: &str, uptime: Option<u64>) -> Status {
    Status {
        phase: phase.into(),
        uptime,
        ..Status::default()
    }
}

/// Only the server's status has been seen since the press.
fn seen(status: &Status) -> Since<'_> {
    Since {
        status: Some(status),
        ..Since::default()
    }
}

fn pressed(press: Press, from: &Status, at: Instant) -> Pressed {
    Pressed::new(PathBuf::from("/s"), press, Some(from), false, at)
}

#[test]
fn stop_works_until_the_server_says_it_is_stopping() {
    let at = Instant::now();
    let running = status("running", Some(300));
    let p = pressed(Press::Stop, &running, at);
    let later = at + Duration::from_secs(2);
    // The API took the stop at once, but the poll still says running.
    assert!(!p.settled(seen(&running), later));
    assert!(!p.settled(seen(&status("running", Some(302))), later));
    assert!(p.settled(seen(&status("stopping", None)), later));
    assert!(p.settled(seen(&status("stopped", None)), later));
}

#[test]
fn a_restart_between_two_polls_shows_as_the_uptime_starting_over() {
    let at = Instant::now();
    let p = pressed(Press::Restart, &status("running", Some(500)), at);
    let later = at + Duration::from_secs(4);
    // Restarting is still on the way; a fresh uptime says it is done.
    assert!(!p.settled(seen(&status("restarting", None)), later));
    assert!(!p.settled(seen(&status("running", Some(504))), later));
    assert!(p.settled(seen(&status("running", Some(3))), later));
    assert!(p.settled(seen(&status("stopped", None)), later));
}

#[test]
fn a_press_holds_while_its_job_runs_and_frees_on_a_new_problem_or_after_a_while() {
    let at = Instant::now();
    let stopped = status("stopped", None);
    let p = pressed(Press::Start, &stopped, at);
    let long = at + HOLD + Duration::from_secs(1);
    let running_job = Since {
        status: Some(&stopped),
        job_running: true,
        problem: true,
    };
    assert!(!p.settled(running_job, long));
    let failed = Since {
        status: Some(&stopped),
        job_running: false,
        problem: true,
    };
    assert!(p.settled(failed, at));
    let quiet = Since {
        status: Some(&stopped),
        ..Since::default()
    };
    assert!(!p.settled(quiet, at + Duration::from_secs(5)));
    assert!(p.settled(quiet, long));
}

#[test]
fn a_problem_already_shown_doesnt_free_the_press() {
    let at = Instant::now();
    let running = status("running", None);
    let p = Pressed::new(
        PathBuf::from("/s"),
        Press::ForceStop,
        Some(&running),
        true,
        at,
    );
    let since = Since {
        status: Some(&running),
        job_running: false,
        problem: true,
    };
    assert!(!p.settled(since, at));
    assert!(p.on(Path::new("/s")));
    assert!(!p.on(Path::new("/t")));
}
