//! Opening the launcher's window.
use super::*;

/// The launcher's window: a new launcher's, or one for `launcher`, kept running without its window
/// while a game it started ran (`background`).
pub(crate) fn open(cx: &mut App, launcher: Option<gpui::Entity<Launcher>>) {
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
            // GPUI draws a window without focus at most every 33 ms to save energy. A
            // benchmark's window often starts without it (KDE keeps focus from windows
            // a background process opens), and it measures drawing, not that limit.
            inactive_frame_interval: if perf::Bench::wanted() {
                None
            } else {
                WindowOptions::default().inactive_frame_interval
            },
            // GPUI also draws at most every 33 ms under the system's power-saver profile,
            // which a 60 Hz panel rounds up to every third refresh: ~21 fps, so every
            // animation (a picture growing out of its tile most of all) stuttered. The
            // window only draws while something moves, so a transition at the display's
            // rate costs little; what moves for as long as it is shown (a shuttle, a
            // pulse, rain) holds itself back instead (`motion::endless`).
            low_power_frame_interval: None,
            ..Default::default()
        },
        move |window, cx| {
            let shell = cx.new(|cx| match launcher {
                Some(launcher) => crate::window_root::Shell::around(launcher, window, cx),
                None => crate::window_root::Shell::new(window, cx),
            });
            // The shell itself, not read through the window: GPUI holds the window while it asks.
            let root = shell.clone();
            window.on_window_should_close(cx, move |_, cx| {
                if profile_delete::defer_shutdown(cx) {
                    return false;
                }
                super::background::keep_if_playing(root.read(cx).launcher(), cx);
                true
            });
            shell
        },
    )
    .expect("window");
}
