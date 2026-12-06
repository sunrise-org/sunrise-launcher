use super::*;

fn named(name: &str) -> Backup {
    Backup {
        name: name.into(),
        bytes: 1,
        modified: None,
    }
}

#[test]
fn a_backup_before_a_reset_or_a_replace_says_so() {
    assert_eq!(
        backup_label(&named("2026-12-01_12-02-00-before-reset.zip")).1,
        "Before reset"
    );
    assert_eq!(
        backup_label(&named("2026-12-01_12-02-00-before-replace.zip")).1,
        "Before replacing"
    );
}

#[test]
fn a_backup_before_an_update_still_names_the_version() {
    assert_eq!(
        backup_label(&named("2026-12-03_18-40-00-before-v26.3-0.1.0.zip")).1,
        "Before updating to v26.3-0.1.0"
    );
    assert_eq!(
        backup_label(&named("2026-10-19_13-35-36-before-v2026-10-19-10.zip")).1,
        "Before updating to v2026.10.19.10"
    );
}

#[test]
fn only_a_manual_backup_is_made_by_hand() {
    assert!(made_by_hand("2026-10-19_11-28-57-manual.zip"));
    assert!(!made_by_hand("2026-10-19_11-28-57-auto.zip"));
    assert!(!made_by_hand("2026-10-19_11-28-57-before-reset.zip"));
}
