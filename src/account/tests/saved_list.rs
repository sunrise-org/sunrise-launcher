//! accounts.json: loading old fields, switching, ordering, a damaged sign-in, and secrets from an earlier launcher.

use super::*;

#[test]
fn retired_account_and_settings_fields_are_ignored_on_load_without_deleting_files() {
    let dir = std::env::temp_dir().join(format!("sunrise-retired-fields-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("skins")).unwrap();
    let store = MemoryStore::default();
    let mut old = serde_json::to_value(signed_in(&store, &secrets("mc-token", true))).unwrap();
    old["selected"] = serde_json::Value::Null;
    old["offline"] = serde_json::json!(["Builder_1"]);
    old["offline_selected"] = serde_json::json!("Builder_1");
    old["looks"] =
        serde_json::json!({ "builder_1": { "skin": true, "cape": true, "model": "slim" } });
    let path = dir.join("accounts.json");
    std::fs::write(&path, old.to_string()).unwrap();
    let skin_file = dir.join("skins/builder_1.png");
    std::fs::write(&skin_file, b"png").unwrap();
    let mut accounts = Accounts::load_from(&path);
    assert_eq!(accounts.accounts, vec![notch()]);
    assert!(accounts.selected().is_none());
    let (_, ep) = mock(|_| {});
    let pass = launch_for_game(&ep, Some("test-client"), &store, &mut accounts).unwrap();
    assert_eq!(pass.session.unwrap().0.uuid, UUID);
    accounts.save_to(&path).unwrap();
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(
        saved,
        serde_json::json!({ "accounts": accounts.accounts, "selected": UUID })
    );
    assert!(skin_file.is_file());
    // Retired settings fields are ignored on load and not written back.
    let settings = crate::backend::Settings::parse(
        r#"{"dev_offline": true, "welcomed": true, "corners": 12, "keep_versions": 3}"#,
    );
    let saved = serde_json::to_value(&settings).unwrap();
    assert!(saved.get("dev_offline").is_none(), "{saved}");
    assert!(saved.get("welcomed").is_none(), "{saved}");
    assert!(saved.get("corners").is_none(), "{saved}");
    assert_eq!(saved["keep_versions"], 3);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The account switcher's one click: who plays is on disk at once, and is still who plays
/// after a restart; an account that isn't signed in changes nothing.
#[test]
fn a_switch_is_saved_and_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("accounts.json");
    let store = MemoryStore::default();
    let named = |uuid: &str, name: &str| Account {
        uuid: uuid.into(),
        name: name.into(),
        skin: None,
        cape: None,
    };
    Accounts {
        accounts: vec![
            named("a1", "Juniper"),
            named("b2", "Mossbyte"),
            named("c3", "Cinder"),
        ],
        selected: Some("a1".into()),
    }
    .save_to(&path)
    .unwrap();

    let kept = Accounts::switch_in(&store, &path, "c3").unwrap();
    assert_eq!(kept.selected().unwrap().name, "Cinder");
    let restarted = Accounts::load_from(&path);
    assert_eq!(restarted, kept);
    assert_eq!(restarted.selected.as_deref(), Some("c3"));
    assert_eq!(restarted.accounts.len(), 3, "switching signs nobody out");

    assert!(Accounts::switch_in(&store, &path, "zz").is_err());
    assert_eq!(
        Accounts::load_from(&path).selected.as_deref(),
        Some("c3"),
        "a refused switch leaves who plays"
    );
    // An account signed in since the window read the list is not lost by a switch.
    let mut grown = Accounts::load_from(&path);
    grown.accounts.push(named("d4", "Fennel"));
    grown.save_to(&path).unwrap();
    let after = Accounts::switch_in(&store, &path, "b2").unwrap();
    assert_eq!(after.accounts.len(), 4);
    assert_eq!(after.selected.as_deref(), Some("b2"));
}

#[test]
fn play_as_picks_a_signed_in_account() {
    let mut a = Accounts {
        accounts: vec![Account {
            uuid: "abc".into(),
            name: "Ludo".into(),
            skin: None,
            cape: None,
        }],
        ..Accounts::default()
    };
    a.play_as("abc").unwrap();
    assert_eq!(a.selected().unwrap().name, "Ludo");
    assert!(a.play_as("zzz").is_err());
    assert_eq!(a.selected.as_deref(), Some("abc"));
    // An accounts.json written now has nothing but the accounts and who plays.
    assert_eq!(
        serde_json::to_string(&Accounts::default()).unwrap(),
        r#"{"accounts":[],"selected":null}"#
    );
}

#[test]
fn a_damaged_saved_sign_in_is_not_overwritten_or_exposed() {
    let store = MemoryStore::default();
    store.set(UUID, "damaged-secret-contents").unwrap();
    let status = session::refresh_with(
        &offline(),
        Some("test-client"),
        &store,
        &notch(),
        &nowhere(),
    );
    assert_eq!(status.state, session::State::SignInRequired);
    assert_eq!(
        store.get(UUID).unwrap().as_deref(),
        Some("damaged-secret-contents")
    );
    assert!(!serde_json::to_string(&status)
        .unwrap()
        .contains("damaged-secret-contents"));
}

/// A sign-in the launcher before this one saved is read once from its service, never written
/// there, and kept under this launcher's own; this launcher's own secret always wins.
#[test]
fn an_earlier_launchers_secret_is_copied_and_the_own_one_wins() {
    let Some(&earlier) = crate::identity::EARLIER_KEYCHAIN_SERVICES.first() else {
        return;
    };
    let kept = std::cell::RefCell::new(Vec::new());
    let read = |service: &'static str| Ok((service == earlier).then(|| "old".to_string()));
    let got = get_carried(None, read, |secret| {
        kept.borrow_mut().push(secret.to_string());
        Ok(())
    });
    assert_eq!(got, Ok(Some("old".into())));
    assert_eq!(*kept.borrow(), ["old"]);
    let got = get_carried(Some("own".into()), read, |_| panic!("nothing to copy"));
    assert_eq!(got, Ok(Some("own".into())));
    // Nothing anywhere: no secret, nothing written.
    assert_eq!(
        get_carried(None, |_| Ok(None), |_| panic!("nothing to copy")),
        Ok(None)
    );
}

#[test]
fn accounts_can_be_reordered_and_persist_to_disk() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("accounts.json");
    let store = MemoryStore::default();
    let accounts = Accounts {
        accounts: vec![
            Account {
                uuid: "a".into(),
                name: "Alpha".into(),
                skin: None,
                cape: None,
            },
            Account {
                uuid: "b".into(),
                name: "Beta".into(),
                skin: None,
                cape: None,
            },
            Account {
                uuid: "c".into(),
                name: "Gamma".into(),
                skin: None,
                cape: None,
            },
        ],
        selected: Some("b".into()),
    };
    accounts.save_to(&path).unwrap();

    // Moving the first up or last down is a no-op.
    let same = Accounts::reorder_in(&store, &path, "a", -1).unwrap();
    assert_eq!(
        same.accounts
            .iter()
            .map(|a| a.uuid.as_str())
            .collect::<Vec<_>>(),
        ["a", "b", "c"]
    );
    let moved_up = Accounts::reorder_in(&store, &path, "c", -1).unwrap();
    assert_eq!(
        moved_up
            .accounts
            .iter()
            .map(|a| a.uuid.as_str())
            .collect::<Vec<_>>(),
        ["a", "c", "b"]
    );
    let moved_down = Accounts::reorder_in(&store, &path, "a", 1).unwrap();
    assert_eq!(
        moved_down
            .accounts
            .iter()
            .map(|a| a.uuid.as_str())
            .collect::<Vec<_>>(),
        ["c", "a", "b"]
    );
    assert_eq!(Accounts::load_from(&path).selected.as_deref(), Some("b"));
}

/// A mutation waits for the account lock and reads the list again inside it, so a change made
/// while it waited is not overwritten.
#[test]
fn switching_waits_for_the_account_lock_and_reloads_the_list() {
    let store = Arc::new(MemoryStore::default());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("accounts.json");
    let named = |uuid: &str, name: &str| Account {
        uuid: uuid.into(),
        name: name.into(),
        skin: None,
        cape: None,
    };
    Accounts {
        accounts: vec![named("a1", "Juniper"), named("b2", "Mossbyte")],
        selected: Some("a1".into()),
    }
    .save_to(&path)
    .unwrap();

    let held = session::lock(store.as_ref()).unwrap();
    let (started_tx, started_rx) = std::sync::mpsc::channel();
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    let worker = {
        let (store, path) = (store.clone(), path.clone());
        std::thread::spawn(move || {
            started_tx.send(()).unwrap();
            let switched = Accounts::switch_in(store.as_ref(), &path, "b2");
            let _ = done_tx.send(switched);
        })
    };
    started_rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    assert!(
        done_rx
            .recv_timeout(std::time::Duration::from_millis(150))
            .is_err(),
        "switching ignored the account lock"
    );
    // Another process finishes while this switch is waiting: the switch must see this account.
    let mut changed = Accounts::load_from(&path);
    changed.accounts.push(named("c3", "Cinder"));
    changed.save_to(&path).unwrap();
    drop(held);

    let switched = done_rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap()
        .unwrap();
    assert_eq!(switched.selected.as_deref(), Some("b2"));
    worker.join().unwrap();
    let saved = Accounts::load_from(&path);
    assert_eq!(saved.selected.as_deref(), Some("b2"));
    assert_eq!(
        saved
            .accounts
            .iter()
            .map(|a| a.uuid.as_str())
            .collect::<Vec<_>>(),
        ["a1", "b2", "c3"]
    );
}

#[test]
fn signing_in_and_out_save_the_reloaded_list_and_secret_together() {
    let store = MemoryStore::default();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("accounts.json");
    let named = |uuid: &str, name: &str| Account {
        uuid: uuid.into(),
        name: name.into(),
        skin: None,
        cape: None,
    };
    Accounts {
        accounts: vec![named("a1", "Juniper")],
        selected: Some("a1".into()),
    }
    .save_to(&path)
    .unwrap();

    let added = Accounts::add_saved_to(
        &store,
        &path,
        named("b2", "Mossbyte"),
        &secrets("mc-token", true),
    )
    .unwrap();
    assert_eq!(added.selected.as_deref(), Some("b2"));
    assert_eq!(Accounts::load_from(&path), added);
    assert!(store.get("b2").unwrap().is_some());

    let removed = Accounts::remove_saved_to(&store, &path, "b2").unwrap();
    assert_eq!(
        removed
            .accounts
            .iter()
            .map(|a| a.uuid.as_str())
            .collect::<Vec<_>>(),
        ["a1"]
    );
    assert_eq!(removed.selected.as_deref(), None);
    assert_eq!(Accounts::load_from(&path), removed);
    assert_eq!(store.get("b2").unwrap(), None);
}
