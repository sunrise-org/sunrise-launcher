use super::*;

#[test]
fn a_dismissed_notice_stays_hidden_for_the_same_key_and_text() {
    let mut dismissed = Dismissed::default();
    let text = SharedString::from("Try again later");
    assert!(!dismissed.hides("install", &text));
    dismissed.hide("install", text.clone());
    assert!(dismissed.hides("install", &text));
}

#[test]
fn a_dismissed_notice_is_shown_when_its_text_changes() {
    let mut dismissed = Dismissed::default();
    dismissed.hide("install", "Try again later".into());
    assert!(!dismissed.hides("install", &"Check the game folder".into()));
}

#[test]
fn dismissing_a_notice_does_not_hide_the_same_text_under_another_key() {
    let mut dismissed = Dismissed::default();
    let text = SharedString::from("Try again later");
    dismissed.hide("install", text.clone());
    assert!(!dismissed.hides("update", &text));
}

#[test]
fn a_bar_never_drops_below_a_sliver_and_never_passes_full() {
    assert_eq!(clamp_fraction(0.), 0.02);
    assert_eq!(clamp_fraction(0.5), 0.5);
    assert_eq!(clamp_fraction(3.), 1.);
}

#[test]
fn an_empty_state_line_loses_its_full_stop_only() {
    assert_eq!(
        label_line("Nothing here yet.".into()).as_ref(),
        "Nothing here yet"
    );
    assert_eq!(label_line("Nothing here。".into()).as_ref(), "Nothing here");
    assert_eq!(label_line("Add one.  ".into()).as_ref(), "Add one.  ");
}

#[test]
fn the_home_folder_is_written_as_a_tilde() {
    assert_eq!(
        tilde_with("/home/me/.config/s.json: full", Some("/home/me")),
        "~/.config/s.json: full"
    );
    assert_eq!(tilde_with("/home/meg/x", Some("/home/me")), "/home/meg/x");
    assert_eq!(tilde_with("/home/me/x", None), "/home/me/x");
    assert_eq!(tilde_with("/x", Some("/")), "/x");
}

#[test]
fn a_system_error_is_cut_to_its_reason() {
    assert_eq!(
        os_reason("/tmp/settings.json: Disk quota exceeded (os error 122)").as_deref(),
        Some("Disk quota exceeded")
    );
    assert_eq!(os_reason("no reason here"), None);
}

#[test]
fn a_title_of_several_lines_is_a_title_and_a_detail() {
    let (title, detail) = split_title("Failed\nBecause of this".into(), None);
    assert_eq!(title.as_ref(), "Failed");
    assert_eq!(detail.as_deref(), Some("Because of this"));
    let (title, detail) = split_title("One line".into(), None);
    assert_eq!((title.as_ref(), detail.as_deref()), ("One line", None));
    let (title, detail) = split_title("A\nB".into(), Some("given".into()));
    assert_eq!((title.as_ref(), detail.as_deref()), ("A\nB", Some("given")));
}

#[test]
fn forgetting_a_key_shows_its_notices_again_and_keeps_the_others() {
    let mut dismissed = Dismissed::default();
    dismissed.hide("game-running", "The game is running".into());
    dismissed.hide("home-state", "An update waits".into());
    dismissed.forget("game-running");
    assert!(!dismissed.hides("game-running", &"The game is running".into()));
    assert!(dismissed.hides("home-state", &"An update waits".into()));
}
