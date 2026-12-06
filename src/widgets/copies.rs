//! Copy buttons, one kind for the whole launcher: a copy shows a tick (and "Copied", on a button
//! with words) for a moment, then the button eases back. No toast; a menu row, which closes as it
//! copies, says it with one instead (`selectable::clipboard::copy_to_clipboard`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{rgb, AnyElement, Div, SharedString, Stateful, Window};

use super::button::{self, Look, Style};
use crate::paint::palette;

/// How long the tick shows after a copy.
const SHOWN: Duration = Duration::from_millis(1400);

thread_local! {
    /// Each box's last copy: when, and how many so far (a new copy restarts the pop).
    static COPIED: RefCell<HashMap<SharedString, (Instant, usize)>> = RefCell::new(HashMap::new());
}

/// How many copies `id` has had, while its last one is still showing.
pub(crate) fn copied(id: &SharedString) -> Option<usize> {
    COPIED.with_borrow(|m| {
        m.get(id)
            .filter(|(at, _)| at.elapsed() < SHOWN)
            .map(|&(_, n)| n)
    })
}

/// Records a copy from `id`'s button, so [`copied`] shows it, and redraws once it has shown.
pub(crate) fn note_copy(id: SharedString, window: &mut Window, cx: &mut gpui::App) {
    let n = remember_copy(&id);
    // The view isn't known outside a draw, so redraw the window.
    window.refresh();
    // Back to the copy glyph once the tick has shown, unless another copy came since.
    window
        .spawn(cx, async move |cx| {
            cx.background_executor().timer(SHOWN).await;
            let last = COPIED.with_borrow(|m| m.get(&id).map(|&(_, n)| n));
            if last == Some(n) {
                let _ = cx.update(|window, _| window.refresh());
            }
        })
        .detach();
}

/// Counts a copy from `id`'s button and returns its number, for [`copied`].
pub(crate) fn remember_copy(id: &SharedString) -> usize {
    COPIED.with_borrow_mut(|m| {
        let e = m.entry(id.clone()).or_insert((Instant::now(), 0));
        *e = (Instant::now(), e.1 + 1);
        e.1
    })
}

/// The key a copy button's copies are counted under: its id and a hash of its text.
pub(crate) fn copy_key(id: &str, text: &str) -> SharedString {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    format!("{id}:{:016x}", hasher.finish()).into()
}

/// What a copy button in `look` leads with: the copy glyph in its ink, or, while copy `key`
/// shows, the tick popping in (green, or the accent's own ink on a Primary fill).
pub(crate) fn copy_glyph(key: &SharedString, look: Look) -> AnyElement {
    let size = look.size.icon();
    match copied(key) {
        Some(n) => {
            let ink = match look.style {
                Style::Primary => palette().accent_on,
                _ => palette().success,
            };
            crate::code_box::tick(key, n, size, rgb(ink).into())
        }
        None => crate::widgets::icons::line("copy-01", size, rgb(button::ink(look.style)).into())
            .into_any_element(),
    }
}

/// A copy button with words, the launcher's one kind: a button in `look` with the copy glyph and
/// `label`, which copies `text` and turns into a tick and "Copied" for a moment. No toast: the
/// button shows the copy itself. The press goes no further, so a tile it sits on keeps it.
pub(crate) fn copy_words(
    id: impl Into<SharedString>,
    label: SharedString,
    text: String,
    look: Look,
) -> Stateful<Div> {
    let id: SharedString = id.into();
    if look.disabled {
        return button::button(id, label, look.icon("copy-01"));
    }
    let key = copy_key(&id, &text);
    let label = match copied(&key) {
        Some(_) => SharedString::from(crate::i18n::tr("Copied")),
        None => label,
    };
    let glyph = copy_glyph(&key, look);
    button::button_led(id, Some(label), look, glyph).on_click(move |_, window, cx| {
        cx.stop_propagation();
        crate::selectable::clipboard::copy_quietly(
            cx,
            gpui::ClipboardItem::new_string(text.clone()),
        );
        note_copy(key.clone(), window, cx);
    })
}
