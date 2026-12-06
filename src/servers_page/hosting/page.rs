//! One hosted server's page within Hosting: its header
//! (`banner.rs`), then its sections down the left (`sections.rs`) beside the open one: Overview
//! (`overview.rs`), Console, Players, World, Settings and Backups. It is built as the profile page
//! is, so the two read as one family.
use super::*;

impl Launcher {
    /// Escape closes the card menu or its dialog, the World and Backups sections' dialogs, the
    /// Create dialog, or takes back a delete that was being confirmed.
    pub(crate) fn hosting_escape(&mut self) -> bool {
        if self.servers.menu.take().is_some() {
            crate::widgets::tooltip::menus_changed();
            return true;
        }
        if self.servers.dialog.take().is_some()
            || self.servers.world.escape()
            || self.servers.backup_ask.take().is_some()
        {
            return true;
        }
        if self.servers.confirm_delete {
            self.servers.confirm_delete = false;
            return true;
        }
        if self.servers.create.is_none() {
            return false;
        }
        // The Create dialog's EULA question goes first, then a profile's worlds back to the
        // profiles.
        if let Some(c) = self.servers.create.as_mut() {
            let mine = c.step == crate::servers_page::dialog::Step::Mine;
            if std::mem::take(&mut c.eula_missing) || (mine && c.pick.back()) {
                return true;
            }
        }
        self.servers.create = None;
        self.servers.problem = None;
        true
    }

    /// Whether Hosting has an open server to show.
    pub(crate) fn hosted_open(&self) -> bool {
        self.servers
            .open
            .as_ref()
            .is_some_and(|dir| self.servers.list.iter().any(|e| &e.dir == dir))
    }

    /// The open server's name, for the page's title.
    pub(crate) fn hosted_title(&self) -> String {
        let open = self.servers.open.as_ref();
        self.servers
            .list
            .iter()
            .find(|e| Some(&e.dir) == open)
            .map(|e| e.name.clone())
            .unwrap_or_default()
    }

    /// Opens Hosting at the list of servers.
    pub(crate) fn show_hosting_list(&mut self) {
        if self.servers.open.is_some() {
            self.leave_hosted();
        }
        self.navigate(crate::frame::Page::Hosting);
    }

    /// Back to the Hosting list, where the server's card is.
    pub(crate) fn leave_hosted(&mut self) {
        self.servers.open = None;
        self.servers.close_layers();
        self.servers.reset_public_lookup();
        self.servers.polled = None;
        self.servers.problem = None;
        self.servers.note = None;
    }

    /// The whole page: the header across the top, and under it the sections beside the open
    /// one's content, which alone scrolls.
    pub(crate) fn hosting(&mut self, cx: &mut Context<Self>) -> AnyElement {
        self.load_hosted();
        let open = self
            .servers
            .open
            .clone()
            .filter(|dir| self.servers.list.iter().any(|e| &e.dir == dir));
        let Some(dir) = open else {
            return self.hosting_list(cx).into_any_element();
        };
        let status = self.servers.status();
        let banner = self.host_banner(&dir, &status, cx);
        let sections = self.host_sections(&status, cx);
        let content = self.host_server(&dir, &status, cx);
        let inset = if self.host_compact() { 20. } else { 32. };
        let column = crate::scrollbar::Scrollbar::page("host")
            .wrap(
                div()
                    .id("alt-hosting-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(inset))
                    // Every section starts at the same height under the banner's hairline.
                    .pt(px(24.))
                    .pb(px(self.room_under(24.)))
                    .child(content.max_w(px(1180.))),
                &self.theme,
            )
            .flex_1()
            .min_w_0()
            .min_h_0();
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .text_color(rgb(palette().text))
            .child(banner)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(sections)
                    .child(column),
            )
            .into_any_element()
    }

    /// The page at a small window (800 × 600): tighter margins and a narrower name column.
    pub(super) fn host_compact(&self) -> bool {
        self.window_width < 1000.
    }

    /// The Servers page's fixes; preparing the game files is Play's work in this look.
    pub(super) fn host_fix(&mut self, fix: Fix, cx: &mut Context<Self>) {
        match fix {
            Fix::Prepare if !self.selected().is_some_and(|tag| backend::is_prepared(tag)) => {
                self.servers.problem = None;
                self.servers.create = None;
                self.navigate(crate::frame::Page::Home);
                self.play_from_home();
            }
            fix => self.fix(fix, cx),
        }
    }

    /// The open section. What the server has to say floats in the dock over the page's foot
    /// (`notices.rs`), so a notice coming or going never moves the section.
    fn host_server(&mut self, dir: &Path, status: &Status, cx: &mut Context<Self>) -> Div {
        match self.servers.tab {
            Tab::Overview => self.host_overview(dir, status, cx),
            Tab::Console => self.host_console(status.running(), cx),
            Tab::Players => self.host_players(dir, status, cx),
            Tab::World => self.host_world(dir, status, cx),
            Tab::Settings => self.host_settings(status, cx),
            Tab::Backups => self.host_backups(status, cx),
        }
    }
}
