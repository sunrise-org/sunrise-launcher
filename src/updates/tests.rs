use super::*;

fn release(tag: &str) -> Release {
    Release {
        tag: tag.into(),
        name: String::new(),
        body: "A shorter route to your installed packs.".into(),
        date: String::new(),
        time: String::new(),
        published_at: String::new(),
        asset: None,
        prerelease: false,
        nightly: None,
    }
}

#[test]
fn shows_a_discovered_update_and_keeps_showing_it_through_download_and_restart() {
    assert!(Offer::new(&SelfUpdate::Idle, None, None, true, false).is_none());
    let found = release("v1.3.0");
    let offer = Offer::new(&SelfUpdate::Idle, Some(&found), None, true, false).unwrap();
    assert_eq!(offer.status, Status::Available);
    assert_eq!(
        offer.action(None, false).as_deref(),
        Some("Update to 1.3.0")
    );
    assert!(!offer.dot);
    // A refresh cannot strip an active update of its version or notes.
    let downloading = SelfUpdate::Downloading(found.clone(), 0.5);
    let offer = Offer::new(&downloading, None, None, true, false).unwrap();
    assert_eq!(offer.version, "1.3.0");
    assert_eq!(offer.status, Status::Downloading(0.5));
    assert!(offer.action(None, true).is_none());
    let ready = SelfUpdate::Ready(found);
    let offer = Offer::new(&ready, None, None, true, false).unwrap();
    assert_eq!(offer.status, Status::Ready);
    assert_eq!(
        offer.action(None, false).as_deref(),
        Some("Restart to update")
    );
}

/// Automatic updates download the newest release only when nothing else owns the slot, this
/// copy can replace itself, and the player did not hide that version.
#[test]
fn automatic_updates_take_the_newest_release_unless_hidden_or_impossible() {
    let found = release("v1.3.0");
    let idle = SelfUpdate::Idle;
    let latest = Some(&found);
    fn tag(release: Option<&Release>) -> Option<&str> {
        release.map(|r| r.tag.as_str())
    }
    assert_eq!(
        tag(auto_update_release(&idle, latest, None, true, false, false)),
        Some("v1.3.0")
    );
    assert_eq!(
        tag(auto_update_release(
            &idle, latest, None, false, false, false
        )),
        None
    );
    assert_eq!(
        tag(auto_update_release(&idle, latest, None, true, true, false)),
        None
    );
    assert_eq!(
        tag(auto_update_release(&idle, latest, None, true, false, true)),
        None
    );
    // Hiding this version keeps it out; hiding another one changes nothing.
    assert_eq!(
        tag(auto_update_release(
            &idle,
            latest,
            Some("1.3.0"),
            true,
            false,
            false
        )),
        None
    );
    assert_eq!(
        tag(auto_update_release(
            &idle,
            latest,
            Some("1.2.0"),
            true,
            false,
            false
        )),
        Some("v1.3.0")
    );
    for state in [
        SelfUpdate::Downloading(found.clone(), 0.5),
        SelfUpdate::Ready(found.clone()),
        SelfUpdate::Discarding,
        SelfUpdate::Stuck(None),
        SelfUpdate::Failed(found.clone(), "offline".into()),
    ] {
        assert_eq!(
            tag(auto_update_release(
                &state, latest, None, true, false, false
            )),
            None
        );
    }
    // A tag without a version is nothing to offer.
    let unversioned = release("nightly");
    assert_eq!(
        tag(auto_update_release(
            &idle,
            Some(&unversioned),
            None,
            true,
            false,
            false
        )),
        None
    );
    assert_eq!(
        tag(auto_update_release(&idle, None, None, true, false, false)),
        None
    );
}

#[test]
fn automatic_launcher_updates_are_on_unless_turned_off() {
    assert!(Settings::parse("{}").auto_updates_launcher());
    assert!(!Settings::parse(r#"{"auto_update_launcher":false}"#).auto_updates_launcher());
    // A bad value falls back to on without losing the rest of the file.
    let kept = Settings::parse(r#"{"auto_update_launcher":"soon","scenery":false}"#);
    assert!(kept.auto_updates_launcher());
    assert!(!kept.scenery());
}

#[test]
fn dismissal_survives_reopening_but_only_for_the_same_version() {
    let saved = serde_json::to_string(&Settings {
        dismissed_launcher_update: Some("1.3.0".into()),
        ..Settings::default()
    })
    .unwrap();
    let settings = Settings::parse(&saved);
    let dismissed = settings.dismissed_launcher_update.as_deref();
    for (tag, dot) in [("v1.3.0", true), ("v1.3.1", false)] {
        let found = release(tag);
        let offer = Offer::new(&SelfUpdate::Idle, Some(&found), dismissed, true, false).unwrap();
        assert_eq!(offer.dot, dot);
    }
    assert!(Settings::parse("{}").dismissed_launcher_update.is_none());
    let malformed = Settings::parse(r#"{"dismissed_launcher_update":42,"skip_opening":true}"#);
    assert!(malformed.dismissed_launcher_update.is_none());
    assert!(malformed.skip_opening);
}

#[test]
fn disabled_self_update_and_managed_installs_show_notes_but_no_install_action() {
    let found = release("v1.3.0");
    let offer = Offer::new(&SelfUpdate::Idle, Some(&found), None, false, false).unwrap();
    assert_eq!(offer.status, Status::Disabled);
    assert!(offer.action(None, false).is_none());
    assert_eq!(offer.version, "1.3.0");
    assert_eq!(offer.release.body, found.body);
    for allowed in [true, false] {
        let offer = Offer::new(&SelfUpdate::Idle, Some(&found), None, allowed, true).unwrap();
        assert_eq!(offer.status, Status::Stuck(None));
        assert!(offer.action(None, false).is_none());
    }
}

#[test]
fn a_download_that_finishes_during_a_write_waits_for_its_worker() {
    let hosting = servers_page::Servers::new();
    for (importing, other_work) in [(true, false), (false, true)] {
        let ready = SelfUpdate::Ready(release("v1.3.0"));
        let wait = Wait::for_activity(false, importing, &hosting, other_work);
        assert_eq!(wait, Some(Wait::Work));
        assert!(ready.ready_to_restart(true, true, || wait).is_none());
        assert!(ready
            .ready_to_restart(true, true, || Wait::for_activity(
                false, false, &hosting, false
            ))
            .is_some());
    }
}

#[test]
fn canceling_a_restart_exposes_the_newer_verified_release_without_another_check() {
    let old = release("v1.3.0");
    let latest = release("v1.3.1");
    for canceled_before_completion in [true, false] {
        let mut state = SelfUpdate::Downloading(old.clone(), 0.5);
        state.reconcile_offer(Some(&latest), !canceled_before_completion, || {
            panic!("the download still owns its stage")
        });
        assert!(
            Offer::new(&state, Some(&latest), Some("1.3.0"), true, false)
                .unwrap()
                .dot
        );
        state = SelfUpdate::Ready(old.clone());
        if !canceled_before_completion {
            state.reconcile_offer(Some(&latest), true, || panic!("the restart is still armed"));
            assert!(
                Offer::new(&state, Some(&latest), Some("1.3.0"), true, false)
                    .unwrap()
                    .dot
            );
        }
        let mut dropped = false;
        state.reconcile_offer(Some(&latest), false, || dropped = true);
        assert!(dropped);
        let offer = Offer::new(&state, Some(&latest), Some("1.3.0"), true, false).unwrap();
        assert_eq!(offer.version, "1.3.1");
        assert!(!offer.dot);
    }
}

#[test]
fn a_rejected_manifest_invalidates_only_its_attempt_and_never_restarts_it() {
    let found = release("v1.3.0");
    let mut staged = SelfUpdate::Ready(found.clone());
    assert!(!staged.withdraw("v1.3.1", || panic!("unrelated tag")));
    let mut dropped = false;
    assert!(staged.withdraw(&found.tag, || dropped = true));
    assert!(dropped);
    assert!(staged.ready_to_restart(true, true, || None).is_none());
    let mut downloading = SelfUpdate::Downloading(found.clone(), 0.5);
    assert!(downloading.withdraw(&found.tag, || panic!("stage is still being written")));
    assert!(Offer::new(&downloading, None, None, true, false).is_none());
    let fresh = release("v1.3.1");
    let offer = Offer::new(&downloading, Some(&fresh), None, true, false).unwrap();
    assert_eq!(offer.version, "1.3.1");
    assert!(offer.action(None, false).is_none());
}

#[test]
fn a_stage_rejection_withdraws_only_its_tag_but_a_transport_failure_can_retry() {
    use backend::{LauncherCheckError, StageUpdateError};
    let release = release("v1.3.0");
    for (offer, transport) in [("v1.3.0", false), ("v1.3.1", false), ("v1.3.0", true)] {
        let mut updates = Updates {
            launcher: Some(Release {
                tag: offer.into(),
                ..release.clone()
            }),
            ..Updates::default()
        };
        let mut armed = true;
        let mut attempt = SelfUpdate::Downloading(release.clone(), 0.5);
        let error = if transport {
            LauncherCheckError::Unavailable("offline".into())
        } else {
            LauncherCheckError::Rejected {
                tag: release.tag.clone(),
                reason: "manifest disappeared".into(),
            }
        };
        assert!(attempt.finish_download(
            &mut updates,
            &mut armed,
            Err(StageUpdateError::Check(error.clone()))
        ));
        assert!(!armed);
        if transport {
            assert!(matches!(attempt, SelfUpdate::Failed(_, ref message) if message == "offline"));
            assert!(updates.launcher_error.is_none());
            let offer = Offer::new(&attempt, updates.launcher.as_ref(), None, true, false).unwrap();
            assert_eq!(
                offer.action(None, false).as_deref(),
                Some("Try update again")
            );
        } else {
            assert!(matches!(attempt, SelfUpdate::Idle));
            assert_eq!(updates.launcher_error, Some(error));
            let visible = Offer::new(&attempt, updates.launcher.as_ref(), None, true, false);
            assert_eq!(
                visible.map(|offer| offer.release.tag.as_str()),
                (offer != release.tag).then_some(offer)
            );
        }
    }
}

#[test]
fn an_armed_update_restarts_only_after_verification_and_when_idle() {
    let found = release("v1.3.0");
    let offer = Offer::new(&SelfUpdate::Idle, Some(&found), None, true, false).unwrap();
    assert_eq!(
        offer.action(Some(Wait::Game), false).as_deref(),
        Some("Update when you close the game")
    );
    assert!(SelfUpdate::Downloading(found.clone(), 1.0)
        .ready_to_restart(true, true, || None)
        .is_none());
    let ready = SelfUpdate::Ready(found);
    assert!(ready
        .ready_to_restart(true, true, || Some(Wait::Game))
        .is_none());
    assert!(ready.ready_to_restart(false, true, || None).is_none());
    assert!(ready.ready_to_restart(true, false, || None).is_none());
    assert!(ready.ready_to_restart(true, true, || None).is_some());
}
