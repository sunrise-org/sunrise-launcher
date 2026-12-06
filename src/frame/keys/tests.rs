use super::slash_focuses_search;
use gpui::Modifiers;

#[test]
fn slash_focuses_search_only_with_no_editor_layer_or_modifier() {
    let plain = Modifiers::default();
    assert!(slash_focuses_search(false, false, plain));
    assert!(!slash_focuses_search(true, false, plain));
    assert!(!slash_focuses_search(false, true, plain));

    for modified in [
        Modifiers {
            control: true,
            ..plain
        },
        Modifiers { alt: true, ..plain },
        Modifiers {
            shift: true,
            ..plain
        },
        Modifiers {
            platform: true,
            ..plain
        },
        Modifiers {
            function: true,
            ..plain
        },
    ] {
        assert!(!slash_focuses_search(false, false, modified));
    }
}
