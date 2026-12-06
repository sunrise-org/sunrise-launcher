use super::*;

#[test]
fn a_chevron_turns_only_when_its_menu_opens_or_closes() {
    let mut folds = HashMap::new();
    // First drawn, closed or open, it is where it belongs, without turning.
    assert_eq!(turns_after(&mut folds, "a".into(), false), 0);
    assert_eq!(turns_after(&mut folds, "b".into(), true), 0);
    // Drawn again the same: still no turn.
    assert_eq!(turns_after(&mut folds, "a".into(), false), 0);
    // Each opening and closing is one turn, and each chevron counts its own.
    assert_eq!(turns_after(&mut folds, "a".into(), true), 1);
    assert_eq!(turns_after(&mut folds, "a".into(), true), 1);
    assert_eq!(turns_after(&mut folds, "a".into(), false), 2);
    assert_eq!(turns_after(&mut folds, "b".into(), true), 0);
    assert_eq!(turns_after(&mut folds, "b".into(), false), 1);
}

#[test]
fn the_working_ring_keeps_a_readable_stroke_at_every_size() {
    assert_eq!(ring_stroke(16.), 2.);
    assert_eq!(ring_stroke(8.), 1.5);
    assert_eq!(ring_stroke(40.), 2.5);
}
