use super::list::{ban_time, Lists, Person};
use super::PlayersTab;
use std::path::PathBuf;

fn pair(name: &str, uuid: &str) -> (String, String) {
    (name.to_string(), uuid.to_string())
}

fn lists() -> Lists {
    Lists {
        whitelist: vec![pair("Alex", "a-1"), pair("Robin", "")],
        ops: vec![pair("alex", "a-1"), pair("Kai", "k-1")],
        banned: Vec::new(),
        online: vec![pair("Robin", "r-1")],
        world: PathBuf::new(),
    }
}

#[test]
fn the_whitelist_marks_operators_and_who_is_online() {
    let people = lists().people(PlayersTab::Whitelist);
    assert_eq!(
        people,
        vec![
            Person {
                name: "Alex".into(),
                uuid: "a-1".into(),
                op: true,
                listed: true,
                online: false,
            },
            Person {
                name: "Robin".into(),
                uuid: "r-1".into(),
                op: false,
                listed: true,
                online: true,
            },
        ]
    );
}

#[test]
fn an_operator_off_the_whitelist_is_not_listed() {
    let people = lists().people(PlayersTab::Operators);
    assert_eq!(people.len(), 2);
    assert!(people[0].listed && people[0].op);
    assert_eq!(people[1].name, "Kai");
    assert!(!people[1].listed && people[1].op);
}

#[test]
fn each_tab_counts_its_own_list() {
    let lists = lists();
    assert_eq!(lists.count(PlayersTab::Whitelist), 2);
    assert_eq!(lists.count(PlayersTab::Operators), 2);
    assert_eq!(lists.count(PlayersTab::Banned), 0);
}

#[test]
fn adding_runs_the_tabs_own_command() {
    let name = || "Sam".to_string();
    assert_eq!(
        PlayersTab::Whitelist.add(name()).1,
        ["whitelist", "add", "Sam"]
    );
    assert_eq!(PlayersTab::Operators.add(name()).1, ["op", "Sam"]);
    assert_eq!(PlayersTab::Banned.add(name()).1, ["ban", "Sam"]);
}

#[test]
fn a_name_already_on_the_list_is_found_whatever_its_case() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    std::fs::write(
        dir.path().join("ops.json"),
        r#"[{"uuid":"k-1","name":"Kai","level":4}]"#,
    )
    .expect("ops.json is written");
    assert!(PlayersTab::Operators.lists(dir.path(), "kai"));
    assert!(!PlayersTab::Whitelist.lists(dir.path(), "Kai"));
}

#[test]
fn a_bans_date_is_read_as_vanilla_writes_it() {
    let when = ban_time("2026-11-02 10:00:00 +0000").expect("a date");
    let secs = when
        .duration_since(std::time::UNIX_EPOCH)
        .expect("after 1970")
        .as_secs();
    assert_eq!(secs, 1_793_613_600);
    assert!(ban_time("yesterday").is_none());
}
