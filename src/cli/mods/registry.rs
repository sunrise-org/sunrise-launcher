//! `mods` against the Sunrise registry: finding a project, searching it and its collections,
//! installing (a data pack into worlds too), updating and reporting what has updates.
use super::*;

/// The registry's project by its id or slug. Its slugs mix `-` and `_` (`armor-hud`,
/// `shulker_tooltip`), so a slug typed with the other one finds it too.
pub(super) fn registry_project<'a>(
    index: &'a sunrise_launcher_smod::index_v2::Index,
    query: &str,
) -> Option<&'a sunrise_launcher_smod::index_v2::Project> {
    let swapped: String = query
        .chars()
        .map(|c| match c {
            '-' => '_',
            '_' => '-',
            c => c,
        })
        .collect();
    index
        .project(query)
        .or_else(|| index.project_by_slug(query))
        .or_else(|| index.project_by_slug(&swapped))
}

pub(super) fn search_registry(
    kind: Kind,
    text: Vec<String>,
    build: Option<&str>,
    as_json: bool,
) -> Result<(), Error> {
    if !matches!(kind, Kind::Mod | Kind::Modpack) {
        return Err(tr(
            "Sunrise's registry lists mods and modpacks: use --kind mod or --kind modpack.",
        )
        .into());
    }
    let catalog = sunrise::v2::index().map_err(|error| error.to_string())?;
    let text = text.join(" ").to_lowercase();
    if kind == Kind::Modpack {
        search_collections(&catalog.index.collections, &text, as_json);
        return Ok(());
    }
    let found: Vec<_> = catalog
        .index
        .projects
        .iter()
        .filter(|p| {
            [&p.name, &p.slug, &p.summary]
                .iter()
                .any(|field| field.to_lowercase().contains(&text))
        })
        .collect();
    if as_json {
        json(
            found
                .iter()
                .map(|p| {
                    serde_json::json!({
                        "id": p.id, "slug": p.slug, "title": p.name, "summary": p.summary,
                        "authors": p.authors, "downloads": p.downloads,
                        "fits": build.and_then(|b| fit_of(p, b)),
                    })
                })
                .collect(),
        );
    } else {
        for p in found {
            let fit = match build.map(|b| fit_of(p, b)) {
                Some(Some(true)) => format!("  · {}", tr("Fits this build")),
                Some(Some(false)) => format!("  · {}", tr("Not for this build")),
                Some(None) => format!("  · {}", tr("Not checked for this build yet")),
                None => String::new(),
            };
            println!(
                "{}  ({})  {}{fit}\n  {}",
                p.name,
                p.slug,
                p.authors.join(", "),
                p.summary
            );
        }
    }
    Ok(())
}

/// Whether a release of `p` fits `build`: true when one is listed as fitting it, false when every
/// release is listed as not, None when it isn't checked yet.
fn fit_of(p: &sunrise_launcher_smod::index_v2::Project, build: &str) -> Option<bool> {
    use sunrise_launcher_smod::index_v2::FitVerdict;
    let verdicts: Vec<FitVerdict> = p.releases.iter().map(|r| r.fit_verdict(build)).collect();
    if verdicts.contains(&FitVerdict::Fits) {
        Some(true)
    } else if !verdicts.is_empty() && verdicts.iter().all(|v| *v == FitVerdict::DoesNotFit) {
        Some(false)
    } else {
        None
    }
}

/// The registry's collections (its modpacks) whose name, id or summary holds `text`.
fn search_collections(
    collections: &[sunrise_launcher_smod::index_v2::Collection],
    text: &str,
    as_json: bool,
) {
    let found = collections.iter().filter(|c| {
        [&c.name, &c.id, &c.summary]
            .iter()
            .any(|field| field.to_lowercase().contains(text))
    });
    if as_json {
        json(
            found
                .map(|c| {
                    serde_json::json!({
                        "id": c.id, "title": c.name, "summary": c.summary,
                        "publisher": c.publisher, "mods": c.members.len(), "downloads": c.downloads,
                    })
                })
                .collect(),
        );
        return;
    }
    for c in found {
        let mods = match c.members.len() {
            1 => tr("1 mod").to_owned(),
            n => trf("{count} mods", &[("count", &n.to_string())]),
        };
        println!(
            "{}  ({})  {} · {mods}\n  {}",
            c.name, c.id, c.publisher, c.summary
        );
    }
}

pub(super) fn install_registry(
    instance: &instances::Instance,
    project: String,
    world: Option<String>,
    everything: bool,
    as_json: bool,
) -> Result<(), Error> {
    if world.is_some() {
        return Err(tr("Sunrise's registry lists only mods.").into());
    }
    if everything {
        return Err(tr("Registry mods must fit the profile's game build.").into());
    }
    let catalog = sunrise::v2::index().map_err(|error| error.to_string())?;
    let p = registry_project(&catalog.index, &project)
        .ok_or_else(|| trf("{mod} isn't in Sunrise's registry.", &[("mod", &project)]))?;
    let progress_line = progress(p.name.clone());
    let target = sunrise::Target::of(instance)?;
    let installed = sunrise::install_registry_v2(
        &target,
        target.identity(),
        vec![p.id.clone()],
        sunrise::V2InstallOptions::default(),
        || sunrise_launcher::managed_play::headless_first(instance),
        sunrise::V2Hooks {
            detail: None,
            install: sunrise::InstallHooks {
                progress: &|step| {
                    if let sunrise::InstallProgress::Downloading(f) = step {
                        progress_line(f);
                    }
                },
                continue_after_failure: &|_| false,
                cancellation: None,
            },
            choose_provider: None,
            confirm_publisher_change: None,
        },
    )
    .map_err(|error| error.to_string())?;
    let done = installed
        .added
        .iter()
        .chain(installed.updated.iter().map(|(_, entry)| entry));
    if as_json {
        json(done.map(entry_json).collect());
    } else {
        for e in done {
            println!("{} {}: {} ({})", e.title, e.number, e.file, e.checksum);
        }
    }
    Ok(())
}

pub(super) fn install_datapack(
    instance: &instances::Instance,
    game: &str,
    source: &dyn Source,
    p: &sunrise_launcher::browser::Project,
    world: String,
    everything: bool,
    as_json: bool,
) -> Result<(), Error> {
    let profile = sunrise_launcher::managed_play::Profile::open_selected(instance)?;
    let world = sunrise_launcher::worlds::find(profile.home(), &world)?;
    let done = installed::install_datapack(
        source,
        p,
        everything,
        &world.path,
        game,
        &progress(p.title.clone()),
    )?;
    if as_json {
        json(serde_json::json!({
            "world": world.folder, "file": done.pack.file, "version": done.number,
            "runs": done.coverage.read, "not_read": done.coverage.unread,
        }));
    } else {
        println!(
            "{} {} is in {}'s data packs as {}: the game turns it on when the world \
                         opens. {}",
            p.title,
            done.number,
            world.name,
            done.pack.file,
            done.coverage.summary()
        );
    }
    Ok(())
}

pub(super) fn update_registry(
    instance: &instances::Instance,
    identity: Result<sunrise_launcher::profile_txn::Identity, Error>,
    project: &Option<String>,
    chosen: &[&installed::Entry],
    registry: &dyn Fn(&installed::Entry) -> bool,
    confirm_world_loss: bool,
    as_json: bool,
) -> Result<(), Error> {
    if project.is_some()
        && chosen
            .iter()
            .all(|entry| entry.kind == Kind::Mod && !registry(entry))
    {
        return Err(tr("Only Sunrise registry mods can be updated by this command.").into());
    }
    let ids = chosen
        .iter()
        .copied()
        .filter(|e| registry(e))
        .map(|e| e.project.clone())
        .collect::<Vec<_>>();
    if !ids.is_empty() {
        let requested = if project.is_some() {
            sunrise::UpdateRequest::Strict(ids)
        } else {
            sunrise::UpdateRequest::Bulk(ids)
        };
        let target = sunrise::Target::of(instance)?;
        let result = sunrise::update_registry_v2(
            &target,
            identity?,
            requested,
            sunrise::V2InstallOptions::default(),
            || sunrise_launcher::managed_play::headless_first(instance),
            sunrise::V2Hooks {
                detail: None,
                install: mutation_hooks(),
                choose_provider: None,
                confirm_publisher_change: None,
            },
            &|impact| approve_mod_change(impact, confirm_world_loss),
        )
        .map_err(|e| match e {
            sunrise::InstallError::Cancelled => tr("Nothing was updated.").into(),
            e => e.to_string(),
        })?;
        if as_json {
            json(result.updated.iter().map(|(_, e)| entry_json(e)).collect());
        } else if result.updated.is_empty() && result.added.is_empty() {
            println!("{}", tr("No registry updates available."));
        } else {
            for e in result.updated.iter().map(|(_, e)| e).chain(&result.added) {
                println!("{} {}: {}", e.title, e.number, e.file);
            }
        }
    }
    Ok(())
}

pub(super) fn report_updates(
    chosen: Vec<&installed::Entry>,
    checked: Option<(sunrise::v2::Catalog, Option<String>)>,
    home: &Path,
    game: &str,
    check: bool,
) -> Result<(), Error> {
    for e in chosen {
        use installed::PackUpdate;
        let status = if e.kind != Kind::Mod {
            installed::update_pack(home, e, game, check, &line)?
        } else if let Some((catalog, build)) = &checked {
            let Some(project) = sunrise::v2::installed_project(&catalog.index, e) else {
                if e.mod_id.is_none() {
                    println!("{}", installed::old_registry_pack(&e.title));
                } else {
                    println!(
                        "{}",
                        trf("{mod} isn't in Sunrise's registry.", &[("mod", &e.title)])
                    );
                }
                continue;
            };
            let unfit = build
                .as_deref()
                .map(sunrise::known_unfit_updates)
                .unwrap_or_default();
            build
                .as_deref()
                .and_then(|build| {
                    sunrise::v2::newer_release(&catalog.index, project, &e.version, build, &unfit)
                })
                .map_or(PackUpdate::Current, |r| {
                    PackUpdate::Available(r.version.clone())
                })
        } else {
            continue;
        };
        match status {
            PackUpdate::Current => println!("{} {}: up to date.", e.title, e.number),
            PackUpdate::Available(number) => {
                println!("{} {}: {number} is available.", e.title, e.number)
            }
            PackUpdate::Updated(entries) => {
                for done in entries {
                    println!("{} {}: {}", done.title, done.number, done.file);
                }
            }
        }
    }
    Ok(())
}
