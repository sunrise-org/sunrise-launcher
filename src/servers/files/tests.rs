use super::*;
use std::io::{BufRead, BufReader};

fn listed(names: &[&str]) -> Vec<Backup> {
    names
        .iter()
        .map(|n| Backup {
            name: n.to_string(),
            bytes: 1,
            modified: None,
        })
        .collect()
}

/// A stopped server with these backups in its folder.
fn stopped_with(names: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("backups")).unwrap();
    for name in names {
        fs::write(dir.path().join("backups").join(name), b"zip").unwrap();
    }
    dir
}

#[test]
fn a_stopped_servers_backup_is_removed_from_its_folder() {
    let dir = stopped_with(&["2026-12-01.zip", "2026-12-02.zip"]);
    let list = listed(&["2026-12-01.zip", "2026-12-02.zip"]);
    remove_listed_backup(dir.path(), "2026-12-01.zip", &list).unwrap();
    assert!(!dir.path().join("backups/2026-12-01.zip").exists());
    assert!(dir.path().join("backups/2026-12-02.zip").exists());
    // Gone already: said, not ignored.
    assert!(remove_listed_backup(dir.path(), "2026-12-01.zip", &list).is_err());
}

#[test]
fn names_the_list_lacks_or_that_leave_the_folder_are_refused() {
    let dir = stopped_with(&["keep.zip"]);
    fs::write(dir.path().join("server.toml"), b"[server]\n").unwrap();
    // Even listed, a name with a separator could reach outside the backups folder.
    let list = listed(&["../server.toml", "a\\b.zip", "..", "", "c:d.zip"]);
    for name in [
        "../server.toml",
        "a\\b.zip",
        "..",
        "",
        "c:d.zip",
        "keep.zip",
    ] {
        assert!(
            remove_listed_backup(dir.path(), name, &list).is_err(),
            "{name:?}"
        );
    }
    assert!(dir.path().join("server.toml").exists());
    assert!(dir.path().join("backups/keep.zip").exists());
}

#[test]
fn a_silent_supervisor_keeps_its_backups() {
    let dir = stopped_with(&["b.zip"]);
    fs::create_dir_all(dir.path().join(".sunrise")).unwrap();
    let lock = fs::File::create(dir.path().join(".sunrise/lock")).unwrap();
    lock.try_lock().unwrap();
    assert!(remove_listed_backup(dir.path(), "b.zip", &listed(&["b.zip"])).is_err());
    assert!(dir.path().join("backups/b.zip").exists());
}

/// A supervisor answering in `phase` deletes the backup itself: one status request, then the DELETE.
fn asked_to_delete_it(phase: &str) {
    let dir = stopped_with(&["a b.zip"]);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    fs::create_dir_all(dir.path().join(".sunrise")).unwrap();
    fs::write(
        dir.path().join(".sunrise/api.json"),
        json!({"address": listener.local_addr().unwrap().to_string(), "token": "t"}).to_string(),
    )
    .unwrap();
    let server = std::thread::spawn({
        let phase = phase.to_string();
        move || {
            let mut seen = Vec::new();
            for body in [json!({"phase": phase}), json!({"deleted": "a b.zip"})] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(&mut stream);
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                seen.push(line.trim_end().to_string());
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
            }
            seen
        }
    });
    remove_listed_backup(dir.path(), "a b.zip", &listed(&["a b.zip"])).unwrap();
    let seen = server.join().unwrap();
    assert_eq!(seen[0], "GET /api/v1/status HTTP/1.1");
    assert_eq!(seen[1], "DELETE /api/v1/backups?name=a+b.zip HTTP/1.1");
    // The server deletes it; the launcher doesn't touch the folder itself.
    assert!(dir.path().join("backups/a b.zip").exists());
}

#[test]
fn a_running_server_is_asked_to_delete_it() {
    asked_to_delete_it("running");
}

/// A supervisor that answers still owns the folder with its game stopped.
#[test]
fn a_stopped_server_whose_supervisor_answers_is_asked_to_delete_it() {
    asked_to_delete_it("stopped");
}

#[test]
fn last_seen_is_when_the_game_saved_the_player() {
    let world = tempfile::tempdir().unwrap();
    let uuid = "069a79f4-44e9-4726-a5be-fca90e38aaf5";
    assert_eq!(last_seen(world.path(), uuid), None);
    fs::create_dir_all(world.path().join("playerdata")).unwrap();
    let file = world.path().join(format!("playerdata/{uuid}.dat"));
    fs::write(&file, b"nbt").unwrap();
    let saved = fs::metadata(&file).unwrap().modified().unwrap();
    assert_eq!(last_seen(world.path(), uuid), Some(saved));
    assert_eq!(last_seen(world.path(), "../level"), None);
    assert_eq!(last_seen(world.path(), ""), None);
}
