use super::Glides;
use std::collections::HashMap;

#[test]
fn unchanged_profiles_do_not_replay_an_old_swap_when_motion_resumes() {
    let order = ["sunrise".to_owned(), "asdad".to_owned()];
    let reversed = [order[1].clone(), order[0].clone()];
    let mut glides = Glides::default();
    let shown = HashMap::new();
    glides.note_frame(&reversed, &[], &shown, 62., 32., true);
    let offsets = glides.note_frame(&order, &[], &shown, 62., 32., true);
    assert_eq!(offsets.get("sunrise"), Some(&(1, 62.)));
    assert_eq!(offsets.get("asdad"), Some(&(1, -62.)));

    glides.note_frame(&order, &[], &shown, 62., 32., false);
    assert!(glides
        .note_frame(&order, &[], &shown, 62., 32., true)
        .is_empty());
}

#[test]
fn a_group_move_under_reduced_motion_establishes_a_new_baseline() {
    let groups = ["first".to_owned(), "second".to_owned()];
    let swapped_groups = [groups[1].clone(), groups[0].clone()];
    let ids = ["sunrise".to_owned(), "asdad".to_owned()];
    let swapped_ids = [ids[1].clone(), ids[0].clone()];
    let shown = HashMap::from([
        (groups[0].clone(), (1, vec![ids[0].clone()])),
        (groups[1].clone(), (1, vec![ids[1].clone()])),
    ]);
    let mut glides = Glides::default();
    glides.note_frame(&ids, &groups, &shown, 62., 32., true);
    glides.note_frame(&swapped_ids, &swapped_groups, &shown, 62., 32., false);
    assert!(glides
        .note_frame(&swapped_ids, &swapped_groups, &shown, 62., 32., true)
        .is_empty());

    let offsets = glides.note_frame(&ids, &groups, &shown, 62., 32., true);
    assert_eq!(offsets["group:first"].1, 94.);
    assert_eq!(offsets["sunrise"].1, 94.);
    assert_eq!(offsets["group:second"].1, -94.);
    assert_eq!(offsets["asdad"].1, -94.);
}
