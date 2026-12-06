use super::*;

#[cfg(test)]
mod tests;

impl Launcher {
    pub(super) fn frame_key_capture(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // An open menu that filters as it is typed in takes the keys first.
        if crate::widgets::dropdown::type_key(ev, window, cx) {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let k = &ev.keystroke;
        // Alt+Left goes back, unless a layer (a dialog, a sheet, the search) has the keys.
        if k.modifiers.alt && k.key == "left" && !self.layer_open() && self.go_back() {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let command = if cfg!(target_os = "macos") {
            k.modifiers.platform
        } else {
            k.modifiers.control
        };
        if !command || k.modifiers.shift || k.modifiers.alt {
            return;
        }
        match k.key.as_str() {
            "k" if self.toggle_search() => {}
            "b" if !self.layer_open() => self.toggle_sidebar(),
            "f" if self.focus_browse_search(window, cx) => {}
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn frame_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match ev.keystroke.key.as_str() {
            // Let the focused control handle a typed slash before offering it to Browse.
            "/" if matches!(self.ui.page, Page::Discover | Page::PackFind)
                && slash_focuses_search(
                    self.discover_search_focused(window),
                    self.discover_layer_open(),
                    ev.keystroke.modifiers,
                )
                && self.focus_browse_search(window, cx) => {}
            "tab" => {
                if ev.keystroke.modifiers.shift {
                    window.focus_prev(cx)
                } else {
                    window.focus_next(cx)
                }
            }
            "escape" if self.viewer_close(cx) => {}
            "left" if self.viewer_step(-1, cx) => {}
            "right" if self.viewer_step(1, cx) => {}
            "escape" if self.sign_in_screen.open && self.close_sign_in_menu() => {}
            "escape" if self.sign_in_screen.open => {
                self.cancel_sign_in();
                self.sign_in_screen.open = false;
            }
            "escape" if self.sheet_escape() => {}
            "escape" if self.instances.dialog.is_some() => {
                self.instance_escape();
            }
            "escape" if self.ui.page == Page::Hosting && self.hosting_escape() => {}
            "escape" if self.servers_escape() => {}
            // Ticked mods or packs: Escape clears them, Ctrl/Cmd+A ticks every row shown.
            "escape" | "a" if self.selection_key(ev, window) => {}
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

fn slash_focuses_search(editing: bool, layer_open: bool, modifiers: gpui::Modifiers) -> bool {
    !editing && !layer_open && !modifiers.modified()
}
