use super::{size_of, valid_name, Found};
use std::fs;
use sunrise_launcher_nbt::{write_named, Limits, NamedTag, Tag};

#[test]
fn a_world_folder_is_named_from_its_level_dat() {
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("hermit");
    fs::create_dir(&world).unwrap();
    let data = Tag::compound([(
        "Data",
        Tag::compound([
            ("LevelName", Tag::String("Hermit map".into())),
            ("GameType", Tag::Int(1)),
            (
                "Version",
                Tag::compound([("Name", Tag::String("1.21.4".into()))]),
            ),
        ]),
    )]);
    let root = NamedTag {
        name: "".into(),
        tag: data,
    };
    fs::write(
        world.join("level.dat"),
        write_named(&root, Limits::default()).unwrap(),
    )
    .unwrap();
    match Found::of(&world) {
        Found::World {
            name,
            mode,
            version,
            ..
        } => {
            assert_eq!(name, "Hermit map");
            assert_eq!(mode, "Creative");
            assert_eq!(version.as_deref(), Some("1.21.4"));
        }
        other => panic!("not a world: {other:?}"),
    }
}

#[test]
fn a_vanilla_server_folder_says_its_world_lists_and_port() {
    let dir = tempfile::tempdir().unwrap();
    let server = dir.path();
    fs::write(
        server.join("server.properties"),
        "level-name=friday\nserver-port=25570\n",
    )
    .unwrap();
    fs::write(
        server.join("whitelist.json"),
        r#"[{"name":"a"},{"name":"b"},{"name":"c"}]"#,
    )
    .unwrap();
    fs::write(server.join("ops.json"), r#"[{"name":"a"}]"#).unwrap();
    assert_eq!(
        Found::of(server),
        Found::Server {
            size: size_of(server),
            world: "friday".into(),
            players: 3,
            operators: 1,
            port: Some(25570),
        }
    );
}

#[test]
fn a_zip_is_taken_and_other_files_are_not() {
    let dir = tempfile::tempdir().unwrap();
    let zip = dir.path().join("skyblock.ZIP");
    fs::write(&zip, b"1234").unwrap();
    assert_eq!(Found::of(&zip), Found::Zip { size: 4 });
    let text = dir.path().join("notes.txt");
    fs::write(&text, b"hi").unwrap();
    assert_eq!(Found::of(&text), Found::Nothing);
    let empty = dir.path().join("empty");
    fs::create_dir(&empty).unwrap();
    assert_eq!(Found::of(&empty), Found::Nothing);
}

#[test]
fn friend_names_follow_minecrafts_rules() {
    assert!(valid_name("Player46008"));
    assert!(valid_name("oak_leaf"));
    assert!(!valid_name("ab"));
    assert!(!valid_name("seventeen_letters"));
    assert!(!valid_name("no spaces"));
    assert!(!valid_name("dash-name"));
}
