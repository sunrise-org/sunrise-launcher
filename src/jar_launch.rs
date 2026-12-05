//! The GUI bridge: preparation off the UI thread, one consent for the complete missing set.
use gpui::{AppContext, Context, PromptLevel};
use std::{
    collections::VecDeque,
    path::PathBuf,
    process::Command,
    sync::mpsc::{self, Sender},
    time::Duration,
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

/// How long a question whose prompt went without an answer waits before it's shown again.
const ASK_AGAIN: Duration = Duration::from_secs(2);

/// Jar download questions from Play and a hosted server's start, asked one at a time: GPUI keeps one prompt per window.
#[derive(Default)]
pub(crate) struct Consents {
    waiting: VecDeque<(Vec<JarRef>, Sender<bool>)>,
    /// The number of the showing of the first question under way: only its own prompt answers it.
    shown: Option<u64>,
    showings: u64,
}

impl Consents {
    /// Whether a question waits for the player.
    pub(crate) fn waiting(&self) -> bool {
        !self.waiting.is_empty()
    }
}

impl crate::Launcher {
    /// A worker's question, asked in its turn. Without a window it waits for one (`app::background` brings it back).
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
        if self.consents.shown.is_some() {
            return;
        }
        let Some((jars, _)) = self.consents.waiting.front() else {
            return;
        };
        let (message, detail) = describe(jars);
        let Ok(answer) = cx.update_window(self.window, |_, window, cx| {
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
        self.consents.showings += 1;
        let showing = self.consents.showings;
        self.consents.shown = Some(showing);
        cx.spawn(async move |this, cx| {
            let answer = answer.await.ok();
            let _ = this.update(cx, |launcher, cx| {
                launcher.consent_answered(showing, answer, cx)
            });
        })
        .detach();
    }

    /// The prompt of `showing` ended: with the player's choice, or without one, and then it's asked again.
    fn consent_answered(&mut self, showing: u64, answer: Option<usize>, cx: &mut Context<Self>) {
        if self.consents.shown != Some(showing) {
            return;
        }
        self.consents.shown = None;
        let Some(button) = answer else {
            // Lost, not declined: its window closed, another prompt took its place, or the system's dialog failed.
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(ASK_AGAIN).await;
                let _ = this.update(cx, |launcher, cx| launcher.show_consent(cx));
            })
            .detach();
            return;
        };
        if let Some((_, waiting)) = self.consents.waiting.pop_front() {
            let _ = waiting.send(button == 1);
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
