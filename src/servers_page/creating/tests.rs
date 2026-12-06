use super::*;
use crate::servers_page::hosting::pick_world::ProfileWorlds;
use std::time::SystemTime;

/// The page with the Create dialog open on `step`, named `name`.
fn creating(step: Step, name: &str) -> Servers {
    let mut servers = Servers::new();
    servers.text(Field::Name).set(name.to_string());
    servers.create = Some(Create {
        step,
        mode: "survival",
        difficulty: "normal",
        pick: PickWorld::default(),
        file: None,
        eula: true,
        eula_missing: false,
    });
    servers
}

fn create(servers: &mut Servers) -> &mut Create {
    servers.create.as_mut().unwrap()
}

fn world(path: &str, mode: &'static str) -> sunrise_launcher::worlds::World {
    sunrise_launcher::worlds::World {
        folder: path.into(),
        path: PathBuf::from(path),
        name: path.into(),
        mode,
        last_played: SystemTime::UNIX_EPOCH,
        version: None,
        size: 0,
        icon: None,
        mods: Vec::new(),
    }
}

fn chosen(path: &str, found: Found) -> Option<Chosen> {
    Some(Chosen {
        path: PathBuf::from(path),
        found: Some(found),
    })
}

fn a_server_folder() -> Found {
    Found::Server {
        size: 1,
        world: "world".into(),
        players: 0,
        operators: 0,
        port: None,
    }
}

#[test]
fn a_worlds_mode_becomes_the_servers_and_hardcore_is_survival_that_is_hardcore() {
    assert_eq!(server_mode("Survival"), ("survival", false));
    assert_eq!(server_mode("creative"), ("creative", false));
    assert_eq!(server_mode("Adventure"), ("adventure", false));
    assert_eq!(server_mode("Spectator"), ("spectator", false));
    assert_eq!(server_mode("Hardcore"), ("survival", true));
    assert_eq!(server_mode("hardcore"), ("survival", true));
    assert_eq!(server_mode("something else"), ("survival", false));
}

#[test]
fn a_new_hardcore_world_is_on_hard_whatever_difficulty_was_chosen() {
    let mut servers = creating(Step::New, "  Island  ");
    servers.text(Field::Seed).set(" 42 ".into());
    create(&mut servers).mode = "hardcore";
    create(&mut servers).difficulty = "peaceful";
    let spec = servers.create_spec(vec!["Alex".into()]).unwrap();
    assert_eq!(spec.name, "Island");
    assert_eq!(spec.world, World::New { seed: "42".into() });
    assert_eq!(spec.game_mode, "survival");
    assert_eq!(spec.difficulty, "hard");
    assert!(spec.hardcore && spec.eula);
    assert_eq!(spec.players, ["Alex"]);
    assert_eq!(spec.operators, ["Alex"]);
}

#[test]
fn a_new_world_keeps_the_chosen_difficulty() {
    let mut servers = creating(Step::New, "Island");
    create(&mut servers).mode = "creative";
    create(&mut servers).difficulty = "easy";
    let spec = servers.create_spec(Vec::new()).unwrap();
    assert_eq!(
        (spec.game_mode.as_str(), spec.difficulty.as_str()),
        ("creative", "easy")
    );
    assert!(!spec.hardcore);
}

#[test]
fn a_picked_world_is_copied_with_its_own_mode() {
    let mut servers = creating(Step::Mine, "Mine");
    assert_eq!(servers.create_spec(Vec::new()), None);
    let pick = &mut create(&mut servers).pick;
    pick.profiles.push(ProfileWorlds {
        id: None,
        name: "Main".into(),
        worlds: vec![world("saves/hc", "Hardcore")],
    });
    pick.picked = Some(PathBuf::from("saves/hc"));
    let spec = servers.create_spec(Vec::new()).unwrap();
    assert_eq!(spec.world, World::Copy(PathBuf::from("saves/hc")));
    assert_eq!(spec.game_mode, "survival");
    assert_eq!(spec.difficulty, "hard");
    assert!(spec.hardcore);
}

#[test]
fn a_chosen_file_is_imported_with_the_mode_found_in_it() {
    let mut servers = creating(Step::File, "Hermit");
    let found = Found::World {
        size: 1,
        name: "Hermit map".into(),
        mode: "Creative",
        version: None,
        mods: Vec::new(),
    };
    create(&mut servers).file = chosen("/maps/hermit", found);
    let spec = servers.create_spec(Vec::new()).unwrap();
    assert_eq!(spec.world, World::Import(PathBuf::from("/maps/hermit")));
    assert_eq!(spec.game_mode, "creative");
    // A zip is looked through as the server is made: survival until then.
    create(&mut servers).file = chosen("/maps/sky.zip", Found::Zip { size: 1 });
    let spec = servers.create_spec(Vec::new()).unwrap();
    assert_eq!(spec.world, World::Import(PathBuf::from("/maps/sky.zip")));
    assert_eq!(spec.game_mode, "survival");
}

#[test]
fn the_first_step_makes_no_server() {
    assert_eq!(creating(Step::Start, "x").create_spec(Vec::new()), None);
}

#[test]
fn create_needs_a_world_and_a_name() {
    assert_eq!(Servers::new().create_go(), Go::NoWorld);
    assert_eq!(creating(Step::Start, "Island").create_go(), Go::NoWorld);
    assert_eq!(creating(Step::Mine, "Island").create_go(), Go::NoWorld);
    assert_eq!(creating(Step::File, "Island").create_go(), Go::NoWorld);
    assert_eq!(creating(Step::New, "   ").create_go(), Go::NoName);
    assert_eq!(creating(Step::New, "Island").create_go(), Go::Ready);
    let mut nothing = creating(Step::File, "Island");
    create(&mut nothing).file = chosen("/notes.txt", Found::Nothing);
    assert_eq!(nothing.create_go(), Go::NoWorld);
    // Still being looked through.
    let mut looking = creating(Step::File, "Island");
    create(&mut looking).file = Some(Chosen {
        path: PathBuf::from("/maps/big.zip"),
        found: None,
    });
    assert_eq!(looking.create_go(), Go::NoWorld);
}

#[test]
fn a_server_folder_is_added_without_a_name_but_a_world_file_is_not() {
    let mut adding = creating(Step::File, "");
    create(&mut adding).file = chosen("/servers/old", a_server_folder());
    assert_eq!(adding.create_go(), Go::Ready);
    let mut zip = creating(Step::File, "");
    create(&mut zip).file = chosen("/maps/sky.zip", Found::Zip { size: 1 });
    assert_eq!(zip.create_go(), Go::NoName);
}
