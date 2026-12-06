use super::*;

use std::path::{Path, PathBuf};

#[test]
fn a_copy_is_counted_under_its_text() {
    assert_eq!(copy_key("copy", "one"), copy_key("copy", "one"));
    assert_ne!(copy_key("copy", "one"), copy_key("copy", "two"));
    assert_ne!(copy_key("copy", "one"), copy_key("other", "one"));
}

/// Every `.rs` file under `src/` that isn't a test, as its path from `src/` with `/` between
/// folders.
fn sources() -> Vec<(String, String)> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, String)>) {
        let entries = std::fs::read_dir(dir).expect("src/ can be read");
        for entry in entries {
            let path: PathBuf = entry.expect("src/ can be read").path();
            if path.is_dir() {
                if path.file_name().is_some_and(|n| n != "tests") {
                    walk(&path, root, out);
                }
                continue;
            }
            let name = path
                .strip_prefix(root)
                .expect("under src/")
                .to_string_lossy()
                .replace('\\', "/");
            if name.ends_with(".rs") && !name.ends_with("tests.rs") {
                let text = std::fs::read_to_string(&path).expect("a source file can be read");
                out.push((name, text));
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut out = Vec::new();
    walk(&root, &root, &mut out);
    out
}

/// The files that use `needle`, outside `allowed`.
fn strays(needle: &str, allowed: &[&str]) -> Vec<String> {
    let mut found: Vec<String> = sources()
        .into_iter()
        .filter(|(name, text)| text.contains(needle) && !allowed.contains(&name.as_str()))
        .map(|(name, _)| name)
        .collect();
    found.sort();
    found
}

/// Where the clipboard is written, and by what. A copy button that copies its own way animates
/// its own way too, which is how the launcher came to have several kinds; these lists keep it at
/// one. A new copy button is `copies::copy_words`, `copies::copy_made` or
/// `motion_bits::copy_icon`, never a clipboard write of its own.
///
/// - The clipboard itself is written in `selectable/clipboard.rs` alone (it also honours the test
///   runs' `SUNRISE_LAUNCHER_CLIPBOARD`), and in `line_edit.rs`, a text field's own Ctrl+C and
///   Ctrl+X.
const WRITES: &[&str] = &["selectable/clipboard.rs", "line_edit.rs"];

/// - `copy_quietly`, a copy without the toast, is a copy button's: `widgets/copies.rs` (through
///   which `motion_bits::copy_icon` copies too) and selected text (`selectable.rs`), which says the
///   copy with a toast only when the selection isn't marked quiet.
const QUIET: &[&str] = &[
    "selectable/clipboard.rs",
    "selectable.rs",
    "widgets/copies.rs",
];

/// - `copy_to_clipboard`, a copy said with the shared toast, is a menu row's: the row closes as it
///   copies, so the toast says it instead of a tick. These are the menus with a Copy row, and
///   selected text.
const TOASTED: &[&str] = &[
    "selectable/clipboard.rs",
    "selectable.rs",
    // The account menu's Copy UUID.
    "account_chip.rs",
    // A saved server's menu: Copy address.
    "join/dialog.rs",
    // A hosted server's ⋯ menu: Copy address.
    "servers_page/hosting/menu.rs",
    // A mod's menu on Home: Copy name.
    "home_mods/menu.rs",
    // The owner page's Open menu: Copy link.
    "owner_page/open_menu.rs",
    // A world's menu: Copy seed.
    "worlds_page/actions.rs",
];

#[test]
fn the_clipboard_is_written_in_one_place() {
    assert_eq!(strays("write_to_clipboard", WRITES), Vec::<String>::new());
}

#[test]
fn a_quiet_copy_is_only_a_copy_buttons() {
    assert_eq!(strays("copy_quietly(", QUIET), Vec::<String>::new());
}

#[test]
fn a_toasted_copy_is_only_a_menu_rows() {
    assert_eq!(strays("copy_to_clipboard(", TOASTED), Vec::<String>::new());
}

#[test]
fn a_clipboard_item_is_only_made_where_it_is_copied() {
    let allowed: Vec<&str> = WRITES.iter().chain(QUIET).chain(TOASTED).copied().collect();
    assert_eq!(strays("ClipboardItem::new", &allowed), Vec::<String>::new());
}
