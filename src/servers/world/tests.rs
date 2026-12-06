use super::*;
use sunrise_launcher_nbt::{self as nbt, Tag};

/// A world folder in `dir` whose level.dat (plain NBT) holds `data` under `Data`.
fn saved_world(dir: &Path, folder: &str, data: Vec<(&str, Tag)>) -> PathBuf {
    let world = dir.join(folder);
    fs::create_dir_all(world.join("region")).unwrap();
    let root = nbt::NamedTag {
        name: "".into(),
        tag: Tag::compound([("Data", Tag::compound(data))]),
    };
    let bytes = nbt::write_named(&root, nbt::Limits::default()).unwrap();
    fs::write(world.join("level.dat"), bytes).unwrap();
    fs::write(world.join("region/r.0.0.mca"), [7u8; 1000]).unwrap();
    world
}

fn named_world(dir: &Path, name: &str) {
    fs::write(
        dir.join("server.toml"),
        format!("[server]\nport = 25565\n\n[world]\nname = '{name}'\n"),
    )
    .unwrap();
}

#[test]
fn the_world_folder_is_the_one_server_toml_names_else_world() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(world_folder(dir.path()), "world");
    named_world(dir.path(), "survival");
    assert_eq!(world_folder(dir.path()), "survival");
    named_world(dir.path(), "");
    assert_eq!(world_folder(dir.path()), "world");
}

#[test]
fn facts_are_read_from_the_level_dat_and_folder() {
    let dir = tempfile::tempdir().unwrap();
    named_world(dir.path(), "island");
    saved_world(
        dir.path(),
        "island",
        vec![
            ("LevelName", Tag::String("Sunny Island".into())),
            (
                "WorldGenSettings",
                Tag::compound([("seed", Tag::Long(-42))]),
            ),
        ],
    );
    let facts = facts(dir.path());
    assert_eq!(facts.name, "Sunny Island");
    assert_eq!(facts.folder, "island");
    assert_eq!(facts.seed.as_deref(), Some("-42"));
    let level = fs::metadata(dir.path().join("island/level.dat"))
        .unwrap()
        .len();
    assert_eq!(facts.size_bytes, level + 1000);
}

#[test]
fn a_world_without_a_level_name_or_folder_has_plain_facts() {
    let dir = tempfile::tempdir().unwrap();
    saved_world(dir.path(), "world", vec![]);
    let saved = facts(dir.path());
    assert_eq!((saved.name.as_str(), saved.seed), ("world", None));
    let missing = tempfile::tempdir().unwrap();
    let none = facts(missing.path());
    assert_eq!((none.size_bytes, none.created), (0, None));
}

#[test]
fn a_newer_world_keeps_its_seed_beside_level_dat() {
    let dir = tempfile::tempdir().unwrap();
    let world = saved_world(
        dir.path(),
        "world",
        vec![("LevelName", Tag::String("world".into()))],
    );
    fs::create_dir_all(world.join("data/minecraft")).unwrap();
    let root = nbt::NamedTag {
        name: "".into(),
        tag: Tag::compound([(
            "data",
            Tag::compound([("seed", Tag::Long(-8_754_311_220_905_469_816))]),
        )]),
    };
    let bytes = nbt::write_named(&root, nbt::Limits::default()).unwrap();
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(&bytes).unwrap();
    fs::write(world.join(worlds::GEN_SETTINGS), gz.finish().unwrap()).unwrap();
    assert_eq!(
        facts(dir.path()).seed.as_deref(),
        Some("-8754311220905469816")
    );
}

#[test]
fn without_a_saved_seed_the_one_server_toml_asks_for_is_shown() {
    let dir = tempfile::tempdir().unwrap();
    saved_world(dir.path(), "world", vec![]);
    let seed = |value: &str| {
        let toml = format!("[world]\nname = \"world\"\nseed = {value}\n");
        fs::write(dir.path().join("server.toml"), toml).unwrap();
        facts(dir.path()).seed
    };
    assert_eq!(seed("\"12345\"").as_deref(), Some("12345"));
    assert_eq!(seed("-3").as_deref(), Some("-3"));
    // Words become a seed as the game makes them: Java's hash of the text.
    assert_eq!(seed("\" hello \"").as_deref(), Some("99162322"));
    assert_eq!(seed("\"\""), None);
    assert_eq!(java_hash("polygenelubricants"), i64::from(i32::MIN));
}

#[test]
fn an_exported_world_is_a_zip_of_its_folder_without_its_lock() {
    let dir = tempfile::tempdir().unwrap();
    named_world(dir.path(), "island");
    let world = saved_world(
        dir.path(),
        "island",
        vec![("LevelName", Tag::String("Sunny Island".into()))],
    );
    fs::write(world.join(LOCK), "locked").unwrap();
    fs::create_dir_all(world.join("region/deeper")).unwrap();
    fs::write(world.join("region/deeper/note.txt"), "hi").unwrap();
    let out = dir.path().join("out/Sunny Island.zip");
    fs::create_dir_all(out.parent().unwrap()).unwrap();
    let lines = std::cell::RefCell::new(Vec::new());
    let made = export(dir.path(), &out, &|l| lines.borrow_mut().push(l)).unwrap();
    assert_eq!(made, out);
    assert!(!out.with_extension("zip.part").exists());
    let mut zip = zip::ZipArchive::new(fs::File::open(&out).unwrap()).unwrap();
    let mut names: Vec<String> = zip.file_names().map(|n| n.unwrap().into_owned()).collect();
    names.sort();
    assert_eq!(
        names,
        [
            "island/level.dat",
            "island/region/deeper/note.txt",
            "island/region/r.0.0.mca"
        ]
    );
    assert_eq!(zip.by_name("island/region/r.0.0.mca").unwrap().size(), 1000);
    assert!(lines.borrow().iter().any(|l| l == "Packed 3 of 3 files"));
    // Replace world and Add a world take it back.
    let back = dir.path().join("back");
    worlds::extract_world(&out, &back).unwrap();
    assert!(back.join("level.dat").is_file());
}

#[test]
fn a_server_without_a_world_exports_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("world.zip");
    assert!(export(dir.path(), &out, &|_| {}).is_err());
    assert!(!out.exists());
}

#[test]
fn a_world_folder_outside_the_server_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["..", "../home", "a/b", "a\\b", "C:x"] {
        named_world(dir.path(), name);
        assert!(world_path(dir.path()).is_err(), "{name}");
    }
    named_world(dir.path(), "world");
    assert_eq!(world_path(dir.path()).unwrap(), dir.path().join("world"));
}

#[test]
fn the_reset_seed_pins_the_old_one_or_sets_the_new() {
    let set = |seed: Seed, old| seed_setting(&seed, old).join(" ");
    assert_eq!(set(Seed::Same, Some(-7)), "config set world.seed=-7");
    assert_eq!(set(Seed::Same, None), "config set world.seed=");
    assert_eq!(
        set(Seed::New(Some(" hello ".into())), Some(1)),
        "config set world.seed=hello"
    );
    assert_eq!(set(Seed::New(None), Some(1)), "config set world.seed=");
    assert_eq!(backup_args("before-reset"), ["backup", "before-reset"]);
}

#[test]
fn a_swapped_world_takes_the_old_ones_place() {
    let dir = tempfile::tempdir().unwrap();
    let world = saved_world(
        dir.path(),
        "world",
        vec![("LevelName", Tag::String("Old".into()))],
    );
    let staged = saved_world(
        dir.path(),
        STAGED,
        vec![("LevelName", Tag::String("New".into()))],
    );
    swap_in(dir.path(), &staged, &world).unwrap();
    assert_eq!(facts(dir.path()).name, "New");
    assert!(!staged.exists());
    assert!(!dir.path().join(SET_ASIDE).exists());
}

#[test]
fn a_failed_swap_keeps_the_old_world() {
    let dir = tempfile::tempdir().unwrap();
    let world = saved_world(
        dir.path(),
        "world",
        vec![("LevelName", Tag::String("Old".into()))],
    );
    let missing = dir.path().join(STAGED);
    assert!(swap_in(dir.path(), &missing, &world).is_err());
    assert_eq!(facts(dir.path()).name, "Old");
}

#[test]
fn a_server_whose_supervisor_holds_its_folder_is_not_reset_or_replaced() {
    let dir = tempfile::tempdir().unwrap();
    saved_world(dir.path(), "world", vec![]);
    fs::create_dir_all(dir.path().join(".sunrise")).unwrap();
    let lock = fs::File::create(dir.path().join(".sunrise/lock")).unwrap();
    lock.try_lock().unwrap();
    let quiet = |_: String| {};
    assert!(reset(dir.path(), Seed::Same, &quiet).is_err());
    assert!(replace(dir.path(), &dir.path().join("world"), &quiet).is_err());
    assert!(dir.path().join("world/level.dat").is_file());
}

/// A control API in `dir` that answers each request with the next of `replies` (status code and
/// JSON body), and returns the console lines it was sent, in order.
fn console(dir: &Path, replies: Vec<(u16, Value)>) -> std::thread::JoinHandle<Vec<String>> {
    use std::io::{BufRead, BufReader, Read};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    fs::create_dir_all(dir.join(".sunrise")).unwrap();
    fs::write(
        dir.join(".sunrise/api.json"),
        json!({"address": listener.local_addr().unwrap().to_string(), "token": "t"}).to_string(),
    )
    .unwrap();
    std::thread::spawn(move || {
        let mut lines = Vec::new();
        for (code, body) in replies {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(&mut stream);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            assert!(line.starts_with("POST /api/v1/command "), "{line}");
            let mut length = 0;
            loop {
                line.clear();
                if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                    break;
                }
                if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap();
                }
            }
            let mut sent = vec![0; length];
            reader.read_exact(&mut sent).unwrap();
            let sent: Value = serde_json::from_slice(&sent).unwrap();
            lines.push(sent["line"].as_str().unwrap().to_string());
            let body = body.to_string();
            write!(
                stream,
                "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
        lines
    })
}

fn ok() -> (u16, Value) {
    (200, json!({"output": []}))
}

#[test]
fn saving_resumes_after_a_copy_that_worked() {
    let dir = tempfile::tempdir().unwrap();
    let api = console(dir.path(), vec![ok(), ok(), ok()]);
    let held = with_saves_held(Api::open(dir.path()).as_ref(), &|_| {}, || Ok(7));
    assert_eq!(held.unwrap(), 7);
    assert_eq!(
        api.join().unwrap(),
        ["save-off", "save-all flush", "save-on"]
    );
}

#[test]
fn saving_resumes_after_a_copy_that_failed() {
    let dir = tempfile::tempdir().unwrap();
    let api = console(dir.path(), vec![ok(), ok(), ok()]);
    let held: Result<(), _> = with_saves_held(Api::open(dir.path()).as_ref(), &|_| {}, || {
        Err(Problem::plain("disk full".to_string()))
    });
    assert!(held.is_err());
    assert_eq!(
        api.join().unwrap(),
        ["save-off", "save-all flush", "save-on"]
    );
}

#[test]
fn saving_resumes_after_a_flush_that_failed_and_nothing_is_copied() {
    let dir = tempfile::tempdir().unwrap();
    let refused = (500, json!({"error": "busy"}));
    let api = console(dir.path(), vec![ok(), refused, ok()]);
    let copied = std::cell::Cell::new(false);
    let held = with_saves_held(Api::open(dir.path()).as_ref(), &|_| {}, || {
        copied.set(true);
        Ok(())
    });
    assert!(held.is_err());
    assert!(!copied.get());
    assert_eq!(
        api.join().unwrap(),
        ["save-off", "save-all flush", "save-on"]
    );
}

#[test]
fn a_refused_save_off_copies_nothing_and_sends_nothing_more() {
    let dir = tempfile::tempdir().unwrap();
    let api = console(dir.path(), vec![(500, json!({"error": "no"}))]);
    let held = with_saves_held(
        Api::open(dir.path()).as_ref(),
        &|_| {},
        || -> Result<(), _> { panic!("copied while saving was on") },
    );
    assert!(held.is_err());
    assert_eq!(api.join().unwrap(), ["save-off"]);
}

#[test]
fn a_stopped_server_is_copied_without_asking() {
    assert_eq!(with_saves_held(None, &|_| {}, || Ok(1)).unwrap(), 1);
}
