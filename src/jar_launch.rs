//! The GUI bridge: preparation off the UI thread, one consent for the complete missing set.
use gpui::{AppContext, Context, PromptLevel, WindowId};
use std::{
    collections::VecDeque,
    path::PathBuf,
    process::Command,
    sync::mpsc::{self, Sender},
};
use sunrise_launcher::{
    backend::Msg,
    browser::sunrise,
    i18n::{tr, trf},
    jars::{self, Permission},
    launch::{self, Launch},
};
use sunrise_launcher_smod::manifest::JarRef;

pub fn client(
    mut command: Command,
    tag: String,
    launch: Launch,
    run: Option<Box<sunrise_launcher::instances::Instance>>,
    account: Option<String>,
    session_file: Option<PathBuf>,
    tx: Sender<Msg>,
) {
    std::thread::spawn(move || {
        let mut registry_notices = Vec::new();
        let prepared = sunrise::before_play(&mut command, &tag, &launch).and_then(|notices| {
            registry_notices = notices;
            with_consent(&tx, |permission| {
                jars::prepare_launch(&mut command, &launch, permission)
            })
            .map_err(|error| error.to_string())?;
            launch::wrap(command, &launch)
        });
        if let Err(mpsc::SendError(Msg::JarClient { session_file, .. })) = tx.send(Msg::JarClient {
            run,
            account,
            session_file,
            registry_notices,
            prepared: Box::new(prepared),
        }) {
            sunrise_launcher::account::discard_launch_session(session_file);
        }
    });
}

/// Used only from background jobs: the UI owns the one complete-set prompt.
pub fn with_consent<T>(tx: &Sender<Msg>, prepare: impl FnOnce(Permission<'_>) -> T) -> T {
    let ask = |missing: &[&JarRef]| {
        let (reply, answer) = mpsc::channel();
        let jars = missing.iter().map(|jar| (*jar).clone()).collect();
        tx.send(Msg::JarConsent { jars, reply }).is_ok() && answer.recv().unwrap_or(false)
    };
    prepare(Permission::Ask(&ask))
}

/// Jar download questions waiting for the player, from Play and from a hosted server's start,
/// asked one at a time: GPUI keeps one prompt per window, and a second would cancel the first.
#[derive(Default)]
pub(crate) struct Consents {
    waiting: VecDeque<(Vec<JarRef>, Sender<bool>)>,
    /// The window the first question is shown in, while it is.
    shown_in: Option<WindowId>,
}

impl Consents {
    /// Whether a question waits for the player.
    pub(crate) fn waiting(&self) -> bool {
        !self.waiting.is_empty()
    }
}

impl crate::Launcher {
    /// A worker's question, asked in its turn. Without a window it waits for one
    /// (`app::background` brings the window back for it).
    pub(crate) fn ask_consent(
        &mut self,
        jars: Vec<JarRef>,
        reply: Sender<bool>,
        cx: &mut Context<Self>,
    ) {
        self.consents.waiting.push_back((jars, reply));
        self.show_consent(cx);
    }

    /// Shows the first waiting question, unless one is showing or there's no window.
    pub(crate) fn show_consent(&mut self, cx: &mut Context<Self>) {
        if self.consents.shown_in.is_some() {
            return;
        }
        let Some((jars, _)) = self.consents.waiting.front() else {
            return;
        };
        let (message, detail) = describe(jars);
        let window = self.window;
        let Ok(answer) = cx.update_window(window, |_, window, cx| {
            window.prompt(
                PromptLevel::Warning,
                &message,
                Some(&detail),
                &[tr("Cancel"), tr("Download jars")],
                cx,
            )
        }) else {
            return;
        };
        let shown = window.window_id();
        self.consents.shown_in = Some(shown);
        cx.spawn(async move |this, cx| {
            let answer = answer.await.ok();
            let _ = this.update(cx, |launcher, cx| {
                launcher.consent_answered(shown, answer, cx)
            });
        })
        .detach();
    }

    fn consent_answered(&mut self, shown: WindowId, answer: Option<usize>, cx: &mut Context<Self>) {
        self.consents.shown_in = None;
        let still_open = cx
            .windows()
            .iter()
            .any(|window| window.window_id() == shown);
        let reply = match answer {
            Some(button) => Some(button == 1),
            // Dismissed in a window that's still there: declined.
            None if still_open => Some(false),
            // Its window closed first: kept, and asked again in the next window.
            None => None,
        };
        if let Some(yes) = reply {
            if let Some((_, waiting)) = self.consents.waiting.pop_front() {
                let _ = waiting.send(yes);
            }
        }
        self.show_consent(cx);
    }
}

/// The question's text and its detail, one paragraph per jar.
fn describe(jars: &[JarRef]) -> (String, String) {
    let message = trf(
        "Download {count} original Java jars from Modrinth?",
        &[("count", &jars.len().to_string())],
    );
    let mut detail = tr("Only assets and data are used; Java code is never run. Each file is checked against the manifest's SHA-512.").to_owned();
    for jar in jars {
        detail.push_str("\n\n");
        detail.push_str(&trf(
            "{id} {version}\nSHA-512: {hash}",
            &[
                ("id", jar.id()),
                ("version", jar.version()),
                ("hash", jar.sha512()),
            ],
        ));
    }
    (message, detail)
}
