use super::*;

fn played_with(mods: &[&str]) -> World {
    World {
        folder: "w".into(),
        path: PathBuf::from("saves/w"),
        name: "W".into(),
        mode: "Survival",
        last_played: std::time::UNIX_EPOCH,
        version: None,
        size: 0,
        icon: None,
        mods: mods.iter().map(|m| m.to_string()).collect(),
    }
}

#[test]
fn only_mods_beyond_the_game_are_missing_on_a_new_server() {
    assert!(world_mods(&played_with(&[])).is_empty());
    assert!(world_mods(&played_with(&["minecraft", "sunrise"])).is_empty());
    assert_eq!(
        world_mods(&played_with(&["minecraft", "geckolib", "motion_blur"])),
        ["geckolib", "motion_blur"]
    );
}
