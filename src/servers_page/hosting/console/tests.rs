use super::*;

#[test]
fn vanilla_headers_name_the_level() {
    let kind = |l| line_kind(l);
    assert_eq!(
        kind("[14:28:40] [Server thread/INFO]: Starting Sunrise server 26.3-0.1.0"),
        LineKind::Info
    );
    assert_eq!(
        kind("[14:33:19] [Server thread/WARN]: Can't keep up! Is the server overloaded?"),
        LineKind::Warning
    );
    assert_eq!(
        kind("[14:28:47] [Worker-Main-3/ERROR]: Failed to load recipe sunrise:copper_lantern"),
        LineKind::Error
    );
    assert_eq!(kind("[14:28:47] [main/FATAL]: Crashed"), LineKind::Error);
}

#[test]
fn other_layouts_name_the_level_too() {
    assert_eq!(line_kind("[14:28:47 WARN]: Slow tick"), LineKind::Warning);
    assert_eq!(line_kind("[14:28:47 ERROR]: Broke"), LineKind::Error);
    assert_eq!(line_kind("[WARNING] Old config"), LineKind::Warning);
    assert_eq!(line_kind("[12:00:01] [main/SEVERE] Gone"), LineKind::Error);
}

#[test]
fn only_the_header_counts() {
    // A player saying it in chat is an ordinary line.
    assert_eq!(
        line_kind("[14:36:05] [Server thread/INFO]: <Alex> [ERROR]: /WARN] ha"),
        LineKind::Info
    );
    assert_eq!(line_kind("Something about ERROR handling"), LineKind::Info);
    assert_eq!(line_kind(""), LineKind::Info);
}

#[test]
fn typed_commands_are_their_own_kind() {
    assert_eq!(line_kind("> say Hello"), LineKind::Command);
}

#[test]
fn filters_keep_worse_lines_and_commands() {
    let info = "[1:00:00] [Server thread/INFO]: Hi";
    let warn = "[1:00:00] [Server thread/WARN]: Slow";
    let error = "[1:00:00] [Server thread/ERROR]: Broke";
    let command = "> list";
    let shown = |f: ConsoleFilter| {
        [info, warn, error, command]
            .into_iter()
            .filter(|l| f.shows(l))
            .collect::<Vec<_>>()
    };
    assert_eq!(shown(ConsoleFilter::All), [info, warn, error, command]);
    assert_eq!(shown(ConsoleFilter::Warnings), [warn, error, command]);
    assert_eq!(shown(ConsoleFilter::Errors), [error, command]);
}

#[test]
fn the_leading_time_is_found() {
    assert_eq!(time_end("[14:28:40] [Server thread/INFO]: x"), Some(11));
    assert_eq!(time_end("[Server thread/INFO]: x"), None);
    assert_eq!(time_end("> say hi"), None);
}
