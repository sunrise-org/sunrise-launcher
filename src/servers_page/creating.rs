//! Creating a server: the Create dialog opened with its defaults and the worlds it offers, the
//! world file chosen and looked through, the server made from its answers once the EULA is
//! accepted, and an existing server folder added instead.
use super::dialog::{folder_name, Chosen, Found, Step};
use super::hosting::pick_world::PickWorld;
use super::*;

/// Whether the Create dialog's Create can be pressed, and if not, why.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Go {
    Ready,
    /// No world picked or chosen yet.
    NoWorld,
    /// The server's name is empty.
    NoName,
}

/// A world's game mode as the game's list says it (`Survival`, `Hardcore`...), as the server's
/// `game_mode` and whether it is hardcore.
fn server_mode(mode: &str) -> (&'static str, bool) {
    match mode {
        "Hardcore" | "hardcore" => ("survival", true),
        "Creative" | "creative" => ("creative", false),
        "Adventure" | "adventure" => ("adventure", false),
        "Spectator" | "spectator" => ("spectator", false),
        _ => ("survival", false),
    }
}

impl Launcher {
    /// Opens the Create dialog on its first step, the three ways to start.
    pub(super) fn open_create(&mut self, cx: &mut Context<Self>) {
        self.focus_handle(Field::Name, cx);
        self.servers.text(Field::Name).set(String::new());
        self.servers.selected = None;
        self.servers.text(Field::Seed).set(String::new());
        self.servers.text(Field::WorldSearch).set(String::new());
        // Nothing to run it with yet: said as the dialog opens, not after it is filled in.
        self.servers.problem = servers::create_blocked(self.selected().map(String::as_str));
        self.servers.create_scroll = Scrollbar::default();
        self.servers.create = Some(Create {
            step: Step::Start,
            mode: "survival",
            difficulty: "normal",
            pick: PickWorld::load(&self.instances.list),
            file: None,
            eula: false,
            eula_missing: false,
        });
    }

    /// Asks for a world file or folder, and takes it as the new server's world.
    pub(super) fn pick_create_world(&mut self, cx: &mut Context<Self>) {
        let pick = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: true,
            multiple: false,
            prompt: Some(tr("Add world").into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = pick.await {
                if let Some(path) = paths.into_iter().next() {
                    let _ = this.update(cx, |this, cx| {
                        this.choose_create_file(path, cx);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    /// `path` is the world file: it is looked through in the background, and what is found names
    /// the server.
    pub(super) fn choose_create_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let Some(c) = self.servers.create.as_mut() else {
            return;
        };
        c.step = Step::File;
        c.file = Some(Chosen {
            path: path.clone(),
            found: None,
        });
        let look = path.clone();
        let task = cx
            .background_executor()
            .spawn(async move { Found::of(&look) });
        cx.spawn(async move |this, cx| {
            let found = task.await;
            let _ = this.update(cx, |this, cx| {
                let Some(file) = this
                    .servers
                    .create
                    .as_mut()
                    .and_then(|c| c.file.as_mut())
                    .filter(|f| f.path == path)
                else {
                    return;
                };
                let name = found
                    .name()
                    .map_or_else(|| folder_name(&path), str::to_string);
                file.found = Some(found);
                this.servers.text(Field::Name).set(name);
                cx.notify();
            });
        })
        .detach();
    }

    /// Create was pressed: a server folder chosen is added as it is; otherwise the EULA is asked
    /// first, then the server is made from the screen shown. Either way the dialog closes as the
    /// work starts, and the Hosting page shows it under way (its name stays in the name field
    /// until the next dialog opens, which waits for this one's server).
    pub(super) fn create_server(&mut self) {
        if self.servers.creating || self.create_go() != Go::Ready {
            return;
        }
        let Some(c) = self.servers.create.as_mut() else {
            return;
        };
        let server_dir = c
            .file
            .as_ref()
            .filter(|f| c.step == Step::File && matches!(f.found, Some(Found::Server { .. })))
            .map(|f| f.path.clone());
        if let Some(dir) = server_dir {
            return self.add_existing(dir);
        }
        if !c.eula {
            c.eula_missing = true;
            return;
        }
        let Some(spec) = self.create_spec() else {
            return;
        };
        let tag = self.selected().cloned();
        let tx = self.servers.tx.clone();
        self.servers.creating = true;
        self.servers.problem = None;
        self.servers.job_log.clear();
        std::thread::spawn(move || {
            let lines = tx.clone();
            let log = move |l: String| {
                let _ = lines.send(Event::Line(l));
            };
            let _ = tx.send(Event::Created(servers::create(&spec, tag.as_deref(), &log)));
        });
        self.servers.create = None;
    }

    /// Whether Create can be pressed on the screen shown: see [`Servers::create_go`].
    pub(super) fn create_go(&self) -> Go {
        self.servers.create_go()
    }

    /// The new server, from the screen shown: see [`Servers::create_spec`]. The player is on its
    /// list and runs it.
    fn create_spec(&self) -> Option<NewServer> {
        let players: Vec<String> = own_name(&self.accounts).into_iter().collect();
        self.servers.create_spec(players)
    }

    /// A folder with a server.toml joins the list; a vanilla server folder is set up first (its
    /// server.properties becomes server.toml; its world, lists and EULA stay).
    fn add_existing(&mut self, dir: PathBuf) {
        let typed = self.servers.value(Field::Name).trim().to_string();
        let name = if typed.is_empty() {
            folder_name(&dir)
        } else {
            typed
        };
        // The Hosting page names the server being added from the field.
        self.servers.text(Field::Name).set(name.clone());
        let tag = self.selected().cloned();
        let tx = self.servers.tx.clone();
        self.servers.creating = true;
        self.servers.problem = None;
        self.servers.job_log.clear();
        std::thread::spawn(move || {
            let result = (|| {
                if servers::program().is_none() {
                    let tag =
                        tag.ok_or_else(|| Problem::plain(tr("Install a Sunrise version first.")))?;
                    servers::set_up(&tag).map_err(Problem::plain)?;
                }
                if !dir.join("server.toml").is_file() {
                    servers::run(&dir, &["init", "--yes"])?;
                }
                let entry = Entry {
                    name,
                    dir,
                    host: None,
                };
                servers::add(entry.clone()).map_err(Problem::plain)?;
                Ok(entry)
            })();
            let _ = tx.send(Event::Created(result));
        });
        self.servers.create = None;
    }
}

impl Servers {
    /// Whether Create can be pressed on the screen shown: a world is needed (picked, or a file
    /// that holds one), and a name, except for a server folder, which keeps its own.
    pub(super) fn create_go(&self) -> Go {
        let Some(c) = self.create.as_ref() else {
            return Go::NoWorld;
        };
        let found = c.file.as_ref().and_then(|f| f.found.as_ref());
        let world = match c.step {
            Step::Start => false,
            Step::New => true,
            Step::Mine => c.pick.picked_world().is_some(),
            Step::File => found.is_some_and(|f| *f != Found::Nothing),
        };
        let adding = c.step == Step::File && matches!(found, Some(Found::Server { .. }));
        if !world {
            Go::NoWorld
        } else if !adding && self.value(Field::Name).trim().is_empty() {
            Go::NoName
        } else {
            Go::Ready
        }
    }

    /// The new server, from the screen shown: a new world's seed and rules, or the world picked
    /// or chosen with its own game mode. `players` join its list as operators.
    fn create_spec(&self, players: Vec<String>) -> Option<NewServer> {
        let c = self.create.as_ref()?;
        let ((game_mode, hardcore), world) = match c.step {
            Step::New => (
                server_mode(c.mode),
                World::New {
                    seed: self.value(Field::Seed).trim().to_string(),
                },
            ),
            Step::Mine => {
                let w = c.pick.picked_world()?;
                (server_mode(w.mode), World::Copy(w.path.clone()))
            }
            Step::File => {
                let file = c.file.as_ref()?;
                let mode = match &file.found {
                    Some(Found::World { mode, .. }) => mode,
                    _ => "survival",
                };
                (server_mode(mode), World::Import(file.path.clone()))
            }
            Step::Start => return None,
        };
        Some(NewServer {
            name: self.value(Field::Name).trim().to_string(),
            world,
            game_mode: game_mode.into(),
            difficulty: if hardcore { "hard" } else { c.difficulty }.into(),
            operators: players.clone(),
            players,
            hardcore,
            eula: c.eula,
            ..NewServer::default()
        })
    }
}

#[cfg(test)]
mod tests;
