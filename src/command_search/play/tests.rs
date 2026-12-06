use super::*;

#[test]
fn enter_opens_rows_and_shift_enter_plays_only_profiles_and_worlds() {
    let plain = Modifiers::default();
    let shift = Modifiers {
        shift: true,
        ..plain
    };
    let control_shift = Modifiers {
        control: true,
        ..shift
    };
    for target in [
        Target::Profile("profile".into()),
        Target::World {
            home: PathBuf::from("profile"),
            folder: "save".into(),
        },
    ] {
        assert!(enter_action(Some(&target), plain) == Press::Open(target.clone()));
        assert!(enter_action(Some(&target), control_shift) == Press::Open(target.clone()));
        assert!(enter_action(Some(&target), shift) == Press::Play(target));
    }
    let page = Target::Page(Page::Home);
    assert!(enter_action(Some(&page), shift) == Press::Stay);
    assert!(enter_action(Some(&page), plain) == Press::Open(page));
    assert!(enter_action(None, plain) == Press::Stay);
    assert!(enter_action(None, shift) == Press::Stay);
}
