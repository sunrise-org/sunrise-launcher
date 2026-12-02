use super::*;

// Windows' process-entry stack is only 1 MiB. Keep the entire launcher, including CLI
// dispatch, on an explicitly sized stack instead of constructing startup frames there.
// GPUI initializes OLE, creates windows and pumps their messages on this same thread:
// no COM or GUI state is constructed on the entry thread that waits for it.
// 16 MiB is a generous reserve, sixteen times the 1 MiB default that the startup regression
// test constrains the entry thread to; Windows commits a thread stack only as it grows.
#[cfg(windows)]
pub(super) fn run() {
    let launcher = std::thread::Builder::new()
        .name("launcher".into())
        .stack_size(16 * 1024 * 1024)
        .spawn(run_launcher)
        .unwrap_or_else(|error| {
            sunrise_launcher::elog!(
                "{}",
                trf(
                    "Could not start the launcher: {error}",
                    &[("error", &error.to_string())],
                )
            );
            std::process::exit(1);
        });
    if let Err(payload) = launcher.join() {
        std::panic::resume_unwind(payload);
    }
}

// In particular, AppKit must stay on macOS's original main thread.
#[cfg(not(windows))]
pub(super) fn run() {
    run_launcher();
}

fn run_launcher() {
    sunrise_launcher_smod::holder::retain_capability();
    if let Err(error) = console::attach_for_cli() {
        sunrise_launcher::elog!(
            "{}",
            trf(
                "Could not restore the launcher's terminal streams: {error}",
                &[("error", &error.to_string())],
            )
        );
        std::process::exit(1);
    }
    if let Some(code) = sunrise_launcher::relocation::run_worker() {
        std::process::exit(code);
    }
    // A broken pointer may open Settings with Retry/Use the default folder; failing to
    // acquire the lease is different. Never run a writer while Move owns the data roots.
    if let Err(error) = sunrise_launcher::data_location::startup() {
        sunrise_launcher::elog!("{error}");
        std::process::exit(1);
    }
    // The player's language, as soon as their settings can be read: the update hand-off, the
    // installer, carry-over, the CLI and the MCP server all word their messages before the
    // window would set it. Carry-over may bring in a language; the window sets it again.
    sunrise_launcher::i18n::set(backend::Settings::load().language());
    // Windowless Windows installer commands, including the new binary's notice refresh, never
    // reach the CLI parser (so neither the MCP tools nor the completions list them).
    #[cfg(windows)]
    if let Some(code) = sunrise_launcher::installer::run_quiet() {
        std::process::exit(code);
    }
    // Initialize logging and clean up any leftover partial carry-over staging folder without
    // finishing it. Horizon data is never copied automatically at start; the window offers an
    // opt-in import after it opens.
    let location_error = sunrise_launcher::data_location::startup_error();
    if location_error.is_none() {
        let data = backend::data_dir();
        sunrise_launcher::launcher_log::init(&data.join("logs"));
        sunrise_launcher::carry_over::cleanup_partial_in(&data);
    }
    perf::process_started();
    backend::exe_path();
    if let Some(code) = sunrise_launcher::update_handoff::run() {
        std::process::exit(code);
    }
    #[cfg(windows)]
    backend::remove_replaced_binaries();
    backend::cleanup_launcher_updates();
    // What the launcher downloads goes through the player's proxy, if they set one: the parts
    // that build their own agents (`sunrise-port-pack`) are told before anything starts.
    sunrise_launcher::proxy::announce(sunrise_launcher::backend::Settings::load().proxy);
    // The setup wizard and `sunrise-launcher.exe uninstall` (what Control Panel runs) are windows,
    // not CLI commands: asked of the CLI parser first, `uninstall` was refused as an unknown
    // subcommand, with the error going to the console that Control Panel's start doesn't have.
    #[cfg(windows)]
    let setup_window = sunrise_launcher::installer::window_mode();
    #[cfg(not(windows))]
    let setup_window: Option<sunrise_launcher::setup_args::Mode> = None;
    #[cfg(windows)]
    if !cfg!(debug_assertions) && setup_window.is_none() {
        let _ = sunrise_launcher::installer::ensure_notices();
    }
    if setup_window.is_none() {
        if location_error.is_none() {
            backend::recover_game_installations();
            if let Err(error) = sunrise_launcher::instances::initialize_default() {
                sunrise_launcher::elog!("{error}");
            }
        }
        if let Some(code) = cli::run() {
            std::process::exit(code);
        }
        // A launcher of this data folder still running without its window, for a game it
        // started, shows that window instead: the game's Stop button and log are there.
        if location_error.is_none()
            && !perf::Bench::wanted()
            && crate::app::background::hand_over_to_windowless()
        {
            std::process::exit(0);
        }
    }
    // The GPU's texture limit, which caps the pictures made from disk (`picture_cache`).
    sunrise_launcher::pictures::probe_gpu_limit();
    let app = gpui_platform::application().with_assets(blocks::Assets);
    // The Dock icon of a launcher running without its window (macOS): the window again.
    app.on_reopen(crate::app::background::reopen_kept);
    // `move`: the closure owns `setup_window`; `run` wants it to outlive this frame.
    app.run(move |cx: &mut App| {
        cx.text_system()
            .add_fonts(vec![
                Cow::Borrowed(include_bytes!("../assets/fonts/Figtree-Regular.ttf")),
                Cow::Borrowed(include_bytes!("../assets/fonts/Figtree-Medium.ttf")),
                Cow::Borrowed(include_bytes!("../assets/fonts/Figtree-SemiBold.ttf")),
                Cow::Borrowed(include_bytes!("../assets/fonts/Figtree-Bold.ttf")),
                Cow::Borrowed(sunrise_launcher_theme::fonts::GEIST_MONO),
                Cow::Borrowed(sunrise_launcher_theme::fonts::BRICOLAGE_REGULAR),
                Cow::Borrowed(sunrise_launcher_theme::fonts::BRICOLAGE_MEDIUM),
                Cow::Borrowed(sunrise_launcher_theme::fonts::BRICOLAGE_SEMIBOLD),
                Cow::Borrowed(sunrise_launcher_theme::fonts::BRICOLAGE_BOLD),
                Cow::Borrowed(sunrise_launcher_theme::fonts::BRICOLAGE_DISPLAY_BOLD),
                Cow::Borrowed(sunrise_launcher_theme::fonts::BRICOLAGE_DISPLAY_SEMIBOLD),
                Cow::Borrowed(sunrise_launcher_theme::fonts::BRICOLAGE_HEADING_SEMIBOLD),
                Cow::Borrowed(sunrise_launcher_theme::fonts::GEIST_REGULAR),
                Cow::Borrowed(sunrise_launcher_theme::fonts::GEIST_MEDIUM),
                Cow::Borrowed(sunrise_launcher_theme::fonts::GEIST_SEMIBOLD),
            ])
            .expect("bundled fonts");
        cx.bind_keys(key_bindings());
        cx.on_action(|_: &Quit, cx| shut_down(cx));
        // AppKit's Dock Quit can reach this without the cancellable window-close hook.
        // The profile mover records its recovery location before touching the profile.
        cx.on_app_quit(|_| {
            sunrise_launcher::process::owned::stop_all();
            async {}
        })
        .detach();
        // The key press is being handled inside the window, so the window can only be
        // removed once that update has finished.
        cx.on_action(|_: &CloseWindow, cx| {
            if profile_delete::defer_shutdown(cx) {
                return;
            }
            cx.defer(|cx| {
                for window in cx.windows() {
                    crate::app::background::keep_if_playing_in(window, cx);
                    let _ = window.update(cx, |_, window, _| window.remove_window());
                }
            })
        });
        cx.set_menus(menus());
        // The setup exe (and `sunrise-launcher.exe uninstall`) opens its own window instead.
        #[cfg(windows)]
        if let Some(mode) = setup_window {
            setup_page::open(mode, cx);
            return;
        }
        #[cfg(not(windows))]
        let _ = setup_window;
        crate::app::window::open(cx, None);
        // A window closed while a game still needs the launcher leaves it running without one.
        cx.on_window_closed(|cx, _| {
            if !crate::app::background::is_windowless(cx) {
                shut_down(cx)
            }
        })
        .detach();
        cx.activate(true);
    });
}
