use super::super::tests::{scratch, world};
use super::*;

#[test]
fn the_seed_is_read_from_either_place_the_game_keeps_it() {
    let home = scratch("seed");
    let new = world(
        &home,
        "new",
        vec![(
            "WorldGenSettings",
            Tag::compound([("seed", Tag::Long(-4172144997902289642))]),
        )],
    );
    let old = world(&home, "old", vec![("RandomSeed", Tag::Long(42))]);
    let none = world(&home, "none", vec![]);
    assert_eq!(seed(&new), Some(-4172144997902289642));
    assert_eq!(seed(&old), Some(42));
    assert_eq!(seed(&none), None);
    assert_eq!(seed(&home.join("saves/missing")), None);
    let _ = fs::remove_dir_all(home);
}

#[test]
fn a_newer_world_keeps_its_seed_in_world_gen_settings() {
    let home = scratch("seed-gen-settings");
    let newer = world(
        &home,
        "newer",
        vec![("LevelName", Tag::String("New".into()))],
    );
    fs::create_dir_all(newer.join("data/minecraft")).unwrap();
    let root = nbt::NamedTag {
        name: "".into(),
        tag: Tag::compound([(
            "data",
            Tag::compound([("seed", Tag::Long(-8_754_311_220_905_469_816))]),
        )]),
    };
    let bytes = nbt::write_named(&root, Limits::default()).unwrap();
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(&bytes).unwrap();
    fs::write(newer.join(GEN_SETTINGS), gz.finish().unwrap()).unwrap();
    assert_eq!(seed(&newer), Some(-8_754_311_220_905_469_816));
    let _ = fs::remove_dir_all(home);
}
