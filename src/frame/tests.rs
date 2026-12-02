use super::Page;

#[test]
fn pack_views_keep_the_packs_tab_selected() {
    for page in [Page::Packs, Page::PackFind, Page::PackProject] {
        assert!(page.active_tab() == Page::Packs);
    }
    for page in [Page::Discover, Page::Project] {
        assert!(page.active_tab() == Page::Discover);
    }
}

#[test]
fn page_switch_transitions_only_when_destination_changes_and_rests_after_duration() {
    let mut state = super::State::default();
    let t0 = std::time::Instant::now();
    assert!(state.page_transition(Page::Home, t0, false).is_none());
    assert_eq!(state.page_switched.unwrap().0, Page::Home);
    let t1 = t0 + std::time::Duration::from_millis(50);
    assert_eq!(state.page_transition(Page::Settings, t1, false), Some(t1));
    assert_eq!(
        state.page_transition(
            Page::Settings,
            t1 + std::time::Duration::from_millis(100),
            false
        ),
        Some(t1)
    );
    assert!(state
        .page_transition(
            Page::Settings,
            t1 + std::time::Duration::from_millis(300),
            false
        )
        .is_none());
    // Reduced motion snaps without starting a transition.
    let t2 = t1 + std::time::Duration::from_millis(400);
    assert!(state.page_transition(Page::Home, t2, true).is_none());
    // Sub-tabs within the same top-level section do not replay the whole-page entrance.
    let t3 = t2 + std::time::Duration::from_millis(50);
    assert_eq!(state.page_transition(Page::Project, t3, false), Some(t3));
    let t4 = t3 + std::time::Duration::from_millis(300);
    assert!(state.page_transition(Page::Discover, t4, false).is_none());
}

#[test]
fn leaving_storage_cancels_counts_and_clears_confirmations() {
    {
        let mut settings = crate::settings::SettingsView::default();
        let mut builds = crate::storage_builds::View::default();
        let count = crate::storage_report::Work::count_for_test();
        let count_token = count.cancel_token();
        settings.storage_work = Some(count);
        let (generation, builds_cancel) = builds.start_count(false).unwrap();
        builds.confirm = Some(crate::storage_builds::Confirm::One("26.3-0.1.0".into()));
        let mut storage_confirm = Some(Some(sunrise_launcher::storage::Category::OtherCaches));

        crate::storage_report::stop_storage_counts(
            &mut settings,
            &mut builds,
            &mut storage_confirm,
        );
        assert!(count_token.is_cancelled());
        assert!(!settings.storage_busy());
        assert!(builds_cancel.is_cancelled());
        assert!(builds.confirm.is_none());
        assert!(storage_confirm.is_none());
        builds.accept_rows(generation, Vec::new());
        assert!(!builds.has_rows());
    }
    // A Clear in flight survives leaving Storage while build counting still stops.
    let mut settings = crate::settings::SettingsView::default();
    let mut builds = crate::storage_builds::View::default();
    let clearing = crate::storage_report::Work::clear_for_test();
    let clear_token = clearing.cancel_token();
    settings.storage_work = Some(clearing);
    let (_, builds_cancel) = builds.start_count(false).unwrap();
    let mut storage_confirm = Some(None);
    crate::storage_report::stop_storage_counts(&mut settings, &mut builds, &mut storage_confirm);
    assert!(!clear_token.is_cancelled());
    assert!(settings.storage_busy());
    assert!(builds_cancel.is_cancelled());
    assert!(storage_confirm.is_none());
}
