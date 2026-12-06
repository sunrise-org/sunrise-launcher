use super::*;

fn backup(name: &str) -> Backup {
    Backup {
        name: name.to_string(),
        bytes: 0,
        modified: None,
    }
}

#[test]
fn the_last_backup_is_the_newest_by_its_name() {
    let list = [
        backup("2026-10-19_11-28-57-manual.zip"),
        backup("2026-11-02_08-00-00-auto.zip"),
        backup("2026-10-30_23-59-59-before-reset.zip"),
    ];
    let last = newest(&list).map(|b| b.name.as_str());
    assert_eq!(last, Some("2026-11-02_08-00-00-auto.zip"));
    assert!(newest(&[]).is_none());
}

#[test]
fn a_setting_shows_its_label_or_else_its_value() {
    assert_eq!(option_label(&MODES, "creative"), "Creative");
    assert_eq!(option_label(&DIFFICULTIES, "spooky"), "spooky");
}

#[test]
fn escape_goes_back_to_the_profiles_before_it_closes_replace() {
    let mut view = WorldView::default();
    assert!(!view.escape());
    view.dialog = Some(WorldDialog::Reset { new_seed: true });
    assert!(view.escape());
    assert!(view.dialog.is_none());
    let pick = PickWorld {
        profiles: vec![profile("A"), profile("B")],
        profile: Some(1),
        picked: None,
    };
    view.dialog = Some(WorldDialog::Replace(Replace::Mine(pick)));
    assert!(view.escape());
    assert!(matches!(
        &view.dialog,
        Some(WorldDialog::Replace(Replace::Mine(p))) if p.profile.is_none()
    ));
    assert!(view.escape());
    assert!(view.dialog.is_none());
}

#[test]
fn forgetting_the_facts_drops_a_read_still_under_way() {
    let mut view = WorldView {
        loading: true,
        ..WorldView::default()
    };
    let asked = view.asked;
    view.forget();
    assert!(!view.loading);
    assert_ne!(view.asked, asked);
}

#[test]
fn an_exported_world_is_named_after_its_title() {
    assert_eq!(zip_name("Sunny Island"), "Sunny Island.zip");
    assert_eq!(zip_name("a/b: c?"), "a-b- c-.zip");
    assert_eq!(zip_name(" .. "), "world.zip");
}

fn profile(name: &str) -> super::super::pick_world::ProfileWorlds {
    super::super::pick_world::ProfileWorlds {
        id: Some(name.to_string()),
        name: name.to_string(),
        worlds: Vec::new(),
    }
}
