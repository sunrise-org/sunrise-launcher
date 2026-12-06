//! Every word Hosting shows that isn't a button can be selected and copied: text put straight
//! into a `div` can't be. This reads the source for the easy slip, `.child(tr(…))`,
//! `.child(trf(…))` or `.child(format!(…))`, and names each one it finds.
use std::path::{Path, PathBuf};

/// Places where the text is a button's or a tab's own label, as `button` draws a label.
const NOT_TEXT: [(&str, &str); 2] = [
    // "‹ Hosting": the way back, a link.
    ("hosting/banner.rs", "tr(\"Hosting\")"),
    // A section's name in the list down the left: a tab.
    ("hosting/sections.rs", "tr(name)"),
];

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir)
        .expect("the source folder reads")
        .flatten()
    {
        let path = entry.path();
        let name = entry.file_name();
        if path.is_dir() {
            if name != "tests" {
                sources(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") && name != "tests.rs" {
            out.push(path);
        }
    }
}

/// The text `.child(` takes in `source`, where it starts with one of the slips: its line and
/// the call.
fn bare_text(source: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (at, _) in source.match_indices(".child(") {
        let rest = source[at + ".child(".len()..].trim_start();
        if ["tr(", "trf(", "format!("]
            .iter()
            .any(|s| rest.starts_with(s))
        {
            let line = source[..at].matches('\n').count() + 1;
            let call: String = rest.chars().take_while(|&c| c != '\n').collect();
            found.push((line, call));
        }
    }
    found
}

#[test]
fn hosting_text_can_be_selected() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = vec![root.join("internet/hosting_share.rs")];
    sources(&root.join("servers_page"), &mut files);
    let mut slips = Vec::new();
    for file in files {
        let source = std::fs::read_to_string(&file).expect("a source file reads");
        let short = file
            .strip_prefix(root.join("servers_page"))
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        for (line, call) in bare_text(&source) {
            let allowed = NOT_TEXT
                .iter()
                .any(|(f, c)| short == *f && call.starts_with(c));
            if !allowed {
                slips.push(format!("{short}:{line}: .child({call}"));
            }
        }
    }
    assert!(
        slips.is_empty(),
        "wrap these in crate::selectable::selectable(…):\n{}",
        slips.join("\n")
    );
}

#[test]
fn the_check_sees_a_slip_over_two_lines() {
    let source =
        "div()\n    .child(\n        tr(\"Hi\"),\n    )\n    .child(selectable(tr(\"Ok\")))";
    assert_eq!(bare_text(source), [(2, "tr(\"Hi\"),".to_string())]);
}
