use super::*;
use std::sync::{Arc, Barrier};

const OWNER: &str = "4000000-1";
const PLENTY: Waits = Waits {
    take: 1_000,
    show: 1_000,
};

/// A scratch data folder with owner `owner` marked in it, and the file that keeps it alive: dropping it ends the owner.
fn with_owner(owner: &str) -> (tempfile::TempDir, File) {
    let data = tempfile::tempdir().unwrap();
    let alive = add_owner(data.path(), owner);
    (data, alive)
}

fn add_owner(data: &Path, owner: &str) -> File {
    let mut alive = None;
    mark(data, owner, &mut alive).unwrap();
    alive.unwrap()
}

/// The request files left in `data`, whatever their state.
fn requests_left(data: &Path) -> Vec<String> {
    fs::read_dir(data)
        .unwrap()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.starts_with(SHOW))
        .collect()
}

/// A pause that runs `step` with each poll's number instead of sleeping, so a test decides what the owner does between polls.
fn stepped(mut step: impl FnMut(u32)) -> impl FnMut() {
    let mut poll = 0;
    move || {
        step(poll);
        poll += 1;
    }
}

/// The owner opening its window for its requests at once.
fn show_window(data: &Path, owner: &str) -> usize {
    settle(data, owner, commit(data, owner), false)
}

#[test]
fn without_an_owner_a_start_opens_its_own_launcher() {
    let data = tempfile::tempdir().unwrap();
    assert!(!hand_over_in(data.path(), "t", PLENTY, &mut || {}));
}

#[test]
fn an_ended_owner_is_told_by_its_lock_not_its_process_id_and_only_its_files_go() {
    let (data, ended) = with_owner(OWNER);
    // A later launcher given the same process ID: its own ID, and its own lock.
    let later = "4000000-2";
    let _later_alive = add_owner(data.path(), later);
    drop(ended);
    let mut owner = stepped(|_| {
        show_window(data.path(), later);
    });
    assert!(hand_over_in(data.path(), "t", PLENTY, &mut owner));
    assert!(
        files_of(data.path(), OWNER).is_empty(),
        "the ended one's marker and alive file go"
    );
    assert!(requests_left(data.path()).is_empty());
}

#[test]
fn a_live_owners_marker_stays_when_it_doesnt_answer() {
    // It hangs: this start opens its own launcher, but only the owner may take its marker away.
    let (data, _alive) = with_owner(OWNER);
    let waits = Waits { take: 3, show: 0 };
    assert!(!hand_over_in(data.path(), "t", waits, &mut || {}));
    assert!(is_marked(data.path(), OWNER));
    assert!(requests_left(data.path()).is_empty());
}

#[test]
fn an_unanswering_owner_is_skipped_for_the_next() {
    let (data, _hung) = with_owner(OWNER);
    let next = "4000001-1";
    let _next_alive = add_owner(data.path(), next);
    let waits = Waits {
        take: 3,
        show: 1_000,
    };
    let mut owners = stepped(|_| {
        if has_pending(data.path(), next) {
            show_window(data.path(), next);
        }
    });
    assert!(hand_over_in(data.path(), "t", waits, &mut owners));
    assert!(is_marked(data.path(), OWNER));
    assert!(requests_left(data.path()).is_empty());
}

#[test]
fn a_start_ends_once_the_window_it_asked_for_is_up() {
    let (data, _alive) = with_owner(OWNER);
    let mut owner = stepped(|poll| {
        if poll == 1 {
            assert_eq!(show_window(data.path(), OWNER), 1);
        }
    });
    assert!(hand_over_in(data.path(), "t", PLENTY, &mut owner));
    assert!(requests_left(data.path()).is_empty(), "the answer is taken");
    assert!(
        !is_marked(data.path(), OWNER),
        "with its window up it takes no new requests"
    );
}

#[test]
fn a_committed_request_whose_window_is_slow_is_revoked_and_the_owner_learns_it() {
    let (data, _alive) = with_owner(OWNER);
    let mut committed = Vec::new();
    let mut owner = stepped(|poll| {
        if poll == 0 {
            committed = commit(data.path(), OWNER);
        }
    });
    let waits = Waits {
        take: 1_000,
        show: 3,
    };
    assert!(!hand_over_in(data.path(), "t", waits, &mut owner));
    drop(owner);
    assert_eq!(committed.len(), 1);
    // Its window comes up late: nothing to answer, so it closes it again and stays reachable; one window either way.
    assert_eq!(settle(data.path(), OWNER, committed, true), 0);
    assert!(requests_left(data.path()).is_empty());
    assert!(is_marked(data.path(), OWNER));
}

#[test]
fn a_declined_or_left_request_opens_the_starts_own_launcher_at_once() {
    for leaves in [false, true] {
        let (data, _alive) = with_owner(OWNER);
        let mut polls = 0;
        let mut owner = stepped(|poll| {
            polls = poll;
            match (poll, leaves) {
                // Its window didn't open.
                (0, false) => decline(data.path(), OWNER, &commit(data.path(), OWNER)),
                // It quits.
                (0, true) => leave(data.path(), OWNER),
                _ => {}
            }
        });
        assert!(!hand_over_in(data.path(), "t", PLENTY, &mut owner));
        drop(owner);
        assert_eq!(polls, 0, "no waiting out the timeouts");
        assert!(requests_left(data.path()).is_empty());
    }
}

#[test]
fn an_owner_that_ends_after_committing_is_no_hand_over() {
    let (data, alive) = with_owner(OWNER);
    let mut alive = Some(alive);
    let mut owner = stepped(|poll| {
        if poll == 0 {
            commit(data.path(), OWNER);
            alive.take();
        }
    });
    assert!(!hand_over_in(data.path(), "t", PLENTY, &mut owner));
    assert!(requests_left(data.path()).is_empty());
}

#[test]
fn retiring_and_asking_are_one_decision_in_either_order() {
    // The owner retires first: no start can ask it any more.
    let (data, _alive) = with_owner(OWNER);
    assert!(retire(data.path(), OWNER));
    assert!(ask(data.path(), "t", &[]).is_none());
    // A start asks first: the owner can't retire past it, and commits to it instead.
    let (data, _alive) = with_owner(OWNER);
    let request = ask(data.path(), "t", &[]).unwrap();
    assert!(!retire(data.path(), OWNER));
    assert_eq!(show_window(data.path(), OWNER), 1);
    assert!(request.answered(data.path()));
}

#[test]
fn a_start_racing_an_owner_that_would_quit_is_answered_exactly_when_it_got_in_first() {
    for round in 0..200 {
        let (data, _alive) = with_owner(OWNER);
        let go = Arc::new(Barrier::new(2));
        // A start that got in waits for the owner's decision before it looks, so its polls can't crowd the owner out of the lock.
        let (decided, decision) = std::sync::mpsc::channel();
        let start = {
            let (data, go) = (data.path().to_owned(), go.clone());
            std::thread::spawn(move || {
                go.wait();
                let mut pause = stepped(|poll| {
                    if poll == 0 {
                        decision.recv().unwrap();
                    }
                });
                hand_over_in(&data, "t", PLENTY, &mut pause)
            })
        };
        go.wait();
        // The owner's quit decision: it retires, or a request got in first and it opens its window for it.
        let retired = retire(data.path(), OWNER);
        if !retired {
            assert_eq!(show_window(data.path(), OWNER), 1, "round {round}");
        }
        // A start that found no marker has already ended, and its end of the channel with it.
        let _ = decided.send(());
        assert_eq!(start.join().unwrap(), !retired, "round {round}");
        assert!(
            requests_left(data.path()).is_empty(),
            "round {round}: nothing stranded"
        );
    }
}

#[test]
fn starts_at_the_same_time_each_get_their_own_answer() {
    let (data, _alive) = with_owner(OWNER);
    let (asked, answered) = (Arc::new(Barrier::new(3)), Arc::new(Barrier::new(3)));
    let starts: Vec<_> = ["first", "second"]
        .map(|token| {
            let data = data.path().to_owned();
            let (asked, answered) = (asked.clone(), answered.clone());
            std::thread::spawn(move || {
                let mut pause = stepped(|poll| {
                    if poll == 0 {
                        asked.wait();
                        answered.wait();
                    }
                });
                hand_over_in(&data, token, PLENTY, &mut pause)
            })
        })
        .into_iter()
        .collect();
    asked.wait();
    assert_eq!(show_window(data.path(), OWNER), 2);
    answered.wait();
    for start in starts {
        assert!(start.join().unwrap());
    }
    assert!(requests_left(data.path()).is_empty());
}

#[test]
fn a_quitting_owner_removes_its_files_and_leaves_anothers() {
    let (data, _alive) = with_owner(OWNER);
    let other = "4000001-1";
    let _other_alive = add_owner(data.path(), other);
    ask(data.path(), "t", &[]).unwrap();
    leave(data.path(), OWNER);
    assert!(files_of(data.path(), OWNER).is_empty());
    assert!(is_marked(data.path(), other));
}

#[test]
fn only_a_free_alive_lock_is_an_ended_owner() {
    assert!(!running(Ok(())));
    assert!(running(Err(fs::TryLockError::WouldBlock)));
    // A lock error says nothing about the owner: its marker and alive file stay, or it couldn't be asked for the rest of its run.
    let hiccup = io::Error::other("no locks available");
    assert!(running(Err(fs::TryLockError::Error(hiccup))));
}

#[test]
fn an_owner_whose_alive_file_cant_be_read_keeps_its_marker() {
    // Neither ended nor known to be running (here: a folder where its alive file should be): asked, never cleaned away.
    let data = tempfile::tempdir().unwrap();
    File::create(marker(data.path(), OWNER)).unwrap();
    fs::create_dir(alive_file(data.path(), OWNER)).unwrap();
    assert!(ask(data.path(), "t", &[]).is_some());
    assert!(is_marked(data.path(), OWNER));
    assert!(alive_file(data.path(), OWNER).exists());
}

#[test]
fn a_start_arriving_while_the_owner_opens_its_window_is_answered_by_that_window() {
    let (data, _alive) = with_owner(OWNER);
    let committed = commit(data.path(), OWNER);
    // The window takes longer to open than a start waits for a commit: it still waits, and joins in.
    let waits = Waits {
        take: 2,
        show: 1_000,
    };
    let mut owner = stepped(|poll| {
        if poll == 5 {
            assert_eq!(settle(data.path(), OWNER, committed.clone(), true), 1);
        }
    });
    assert!(hand_over_in(data.path(), "t", waits, &mut owner));
    assert!(requests_left(data.path()).is_empty());
    assert!(
        !is_marked(data.path(), OWNER),
        "with its window up it takes no new requests"
    );
}

#[test]
fn a_start_arriving_while_the_window_fails_to_open_stays_with_a_still_reachable_owner() {
    let (data, _alive) = with_owner(OWNER);
    let committed = commit(data.path(), OWNER);
    let request = ask(data.path(), "t", &[]).expect("still marked while it opens");
    decline(data.path(), OWNER, &committed);
    assert!(
        is_marked(data.path(), OWNER),
        "still windowless, still reachable"
    );
    // Its next try opens the window and answers it.
    assert_eq!(
        settle(data.path(), OWNER, commit(data.path(), OWNER), true),
        1
    );
    assert!(request.answered(data.path()));
}
