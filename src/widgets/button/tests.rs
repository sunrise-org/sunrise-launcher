use super::*;

#[test]
fn look_builders_set_one_field_each() {
    let look = Look::new(Style::Accent, Size::Small);
    assert_eq!(look.style, Style::Accent);
    assert_eq!(look.size, Size::Small);
    assert_eq!(look.icon, None);
    assert!(!look.disabled);

    let look = look.icon("plus-sign").disabled(true);
    assert_eq!(look.icon, Some("plus-sign"));
    assert!(look.disabled);
    assert_eq!(look.style, Style::Accent);
}

#[test]
fn medium_is_the_control_height_and_small_is_shorter() {
    assert_eq!(Size::Medium.height(), tokens::CONTROL);
    assert_eq!(Size::Small.height(), tokens::CONTROL_SMALL);
    assert!(Size::Small.height() < Size::Medium.height());
    assert!(Size::Small.pad() < Size::Medium.pad());
    assert!(Size::Small.gap() < Size::Medium.gap());
}

#[test]
fn large_is_the_main_action_height_set_larger_and_bolder() {
    assert_eq!(Size::Large.height(), tokens::ACTION);
    assert!(Size::Large.height() > Size::Medium.height());
    assert!(Size::Large.text() > Size::Medium.text());
    assert_eq!(Size::Large.weight(), FontWeight::SEMIBOLD);
}

#[test]
fn a_toggle_that_is_on_reads_in_the_accent_ink() {
    assert_eq!(ink(Style::Accent), palette().accent_ink);
}

#[test]
fn primary_label_is_on_the_accent_and_outlines_keep_their_edges() {
    assert_eq!(ink(Style::Primary), palette().accent_on);
    assert_eq!(ink(Style::Ghost), palette().text);
    assert_eq!(edge(Style::Secondary), Some(palette().line));
    assert_eq!(edge(Style::Accent), Some(palette().accent_ink));
    assert_eq!(edge(Style::Primary), None);
    assert_eq!(edge(Style::Ghost), None);
}

#[test]
fn working_is_its_own_field_and_starts_off() {
    let look = Look::new(Style::Primary, Size::Medium).icon("play");
    assert!(!look.working);
    let look = look.working(true);
    assert!(look.working);
    assert!(!look.disabled);
    assert_eq!(look.icon, Some("play"));
    assert!(!look.working(false).working);
}

#[test]
fn a_working_button_shows_its_working_label_and_keeps_the_other_for_its_width() {
    assert_eq!(
        shown_label(false, "Stop", "Stopping…"),
        ("Stop", "Stopping…")
    );
    assert_eq!(
        shown_label(true, "Stop", "Stopping…"),
        ("Stopping…", "Stop")
    );
}

#[test]
fn the_working_ring_fits_inside_the_icon_box() {
    for size in [Size::Medium, Size::Small] {
        assert!(ring_size(size) > 0.);
        assert!(ring_size(size) < size.icon());
    }
}
