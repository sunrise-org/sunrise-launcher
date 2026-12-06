use super::*;
use std::io::{BufRead, BufReader};
use std::process::Child;

/// A process the test owns and that would outlive it by far.
fn long_child() -> Child {
    let mut command = if cfg!(windows) {
        let mut c = std::process::Command::new("ping");
        c.args(["-n", "60", "127.0.0.1"]);
        c
    } else {
        let mut c = std::process::Command::new("sleep");
        c.arg("60");
        c
    };
    command
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

fn alive(child: &mut Child) -> bool {
    child.try_wait().unwrap().is_none()
}

/// A server folder whose supervisor holds its lock (the returned file) and has no API.
fn locked_server() -> (tempfile::TempDir, fs::File) {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join(".sunrise")).unwrap();
    let lock = fs::File::create(dir.path().join(".sunrise/lock")).unwrap();
    lock.try_lock().unwrap();
    (dir, lock)
}

/// Answers one status request with `pid` and `engine_pid`.
fn api_answering(dir: &Path, pids: (u64, u64)) -> std::thread::JoinHandle<()> {
    api_reporting(
        dir,
        json!({"phase": "running", "pid": pids.0, "engine_pid": pids.1}),
    )
}

/// Answers one status request with `body`.
fn api_reporting(dir: &Path, body: Value) -> std::thread::JoinHandle<()> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    fs::write(
        dir.join(".sunrise/api.json"),
        json!({"address": listener.local_addr().unwrap().to_string(), "token": "t"}).to_string(),
    )
    .unwrap();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(&mut stream);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert!(line.starts_with("GET /api/v1/status "), "{line}");
        loop {
            line.clear();
            if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                break;
            }
        }
        let body = body.to_string();
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
    })
}

#[test]
fn a_silent_supervisor_holding_its_lock_is_killed_with_its_engine() {
    let (dir, _lock) = locked_server();
    let mut supervisor = long_child();
    let mut engine = long_child();
    let pids = (u64::from(supervisor.id()), u64::from(engine.id()));
    force_stop(dir.path(), pids).unwrap();
    let ended = [supervisor.wait().unwrap(), engine.wait().unwrap()];
    assert!(ended.iter().all(|s| !s.success()), "{ended:?}");
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        assert!(ended.iter().all(|s| s.signal() == Some(libc::SIGKILL)));
    }
    // Already gone: nothing left to do, and that's no error.
    force_stop(dir.path(), pids).unwrap();
}

#[test]
fn the_processes_the_api_names_now_are_killed() {
    let (dir, _lock) = locked_server();
    let mut supervisor = long_child();
    let mut engine = long_child();
    let pids = (u64::from(supervisor.id()), u64::from(engine.id()));
    let api = api_answering(dir.path(), pids);
    force_stop(dir.path(), pids).unwrap();
    api.join().unwrap();
    assert!(!supervisor.wait().unwrap().success());
    assert!(!engine.wait().unwrap().success());
}

#[test]
fn numbers_the_api_no_longer_names_are_left_alone() {
    let (dir, _lock) = locked_server();
    let mut supervisor = long_child();
    let mut engine = long_child();
    let pids = (u64::from(supervisor.id()), u64::from(engine.id()));
    // The server restarted: the same supervisor runs another engine.
    let api = api_answering(dir.path(), (pids.0, pids.1 + 1));
    assert!(force_stop(dir.path(), pids).is_err());
    api.join().unwrap();
    assert!(alive(&mut supervisor) && alive(&mut engine));
    for mut child in [supervisor, engine] {
        child.kill().unwrap();
        child.wait().unwrap();
    }
}

#[test]
fn a_server_that_says_it_has_stopped_needs_nothing_more() {
    let (dir, _lock) = locked_server();
    let mut supervisor = long_child();
    let mut engine = long_child();
    let pids = (u64::from(supervisor.id()), u64::from(engine.id()));
    // The game stopped by itself: the supervisor answers with no engine left to name.
    let api = api_reporting(dir.path(), json!({"phase": "stopped", "pid": pids.0}));
    force_stop(dir.path(), pids).unwrap();
    api.join().unwrap();
    assert!(alive(&mut supervisor) && alive(&mut engine));
    for mut child in [supervisor, engine] {
        child.kill().unwrap();
        child.wait().unwrap();
    }
}

#[test]
fn with_the_lock_free_the_numbers_may_be_anyone_s_now() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join(".sunrise")).unwrap();
    fs::File::create(dir.path().join(".sunrise/lock")).unwrap();
    let mut other = long_child();
    let pid = u64::from(other.id());
    force_stop(dir.path(), (pid, pid)).unwrap();
    assert!(alive(&mut other));
    // No folder state at all: the same.
    force_stop(&dir.path().join("missing"), (pid, pid)).unwrap();
    assert!(alive(&mut other));
    other.kill().unwrap();
    other.wait().unwrap();
}

#[test]
fn process_groups_init_and_the_launcher_itself_are_refused() {
    assert!(kill(0).is_err());
    assert!(kill(u64::from(std::process::id())).is_err());
    #[cfg(unix)]
    {
        assert!(kill(1).is_err());
        assert!(kill(u64::MAX).is_err());
    }
}
