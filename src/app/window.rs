//! Opening the launcher's window.
use super::*;

/// The launcher's window: a new launcher's, or one for `launcher`, kept running without its window while a game it started ran (`background`).
pub(crate) fn open(cx: &mut App, launcher: Option<gpui::Entity<Launcher>>) -> gpui::Result<()> {
    let extent = size(px(1280.), px(800.));
    let bounds = Bounds::centered(None, extent, cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(800.), px(600.))),
            titlebar: Some(titlebar::options()),
            #[cfg(target_os = "linux")]
            window_decorations: Some(gpui::WindowDecorations::Client),
            app_id: Some(identity::APP_ID.into()),
            // A benchmark's window often starts unfocused (KDE), and GPUI draws those at most every 33 ms: it measures drawing, not that cap.
            inactive_frame_interval: if perf::Bench::wanted() {
                None
            } else {
                WindowOptions::default().inactive_frame_interval
            },
            // GPUI's power-saver cap (33 ms, ~21 fps at 60 Hz) made every animation stutter; what moves endlessly holds itself back instead (`motion::endless`).
            low_power_frame_interval: None,
            ..Default::default()
        },
        move |window, cx| {
            let shell = cx.new(|cx| match launcher {
                Some(launcher) => crate::window_root::Shell::around(launcher, window, cx),
                None => crate::window_root::Shell::new(window, cx),
            });
            super::background::remember(shell.read(cx).launcher(), cx);
            window.on_window_should_close(cx, |_, cx| !profile_delete::defer_shutdown(cx));
            shell
        },
    )?;
    Ok(())
}
