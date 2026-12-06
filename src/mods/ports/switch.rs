//! Find the reviewed alternatives and what the selected profile can do with them.
use super::*;

pub(super) fn other_ports_for(
    index: &index_v2::Index,
    current_project_id: &str,
    mod_id: &str,
    installed: Option<&InstalledPort>,
    build_id: Option<&str>,
    local: &LocalFits,
) -> Vec<OtherPortOption> {
    let mut alternatives: Vec<_> = index
        .projects_for_mod(mod_id)
        .filter(|project| {
            project.id != current_project_id
                && matches!(
                    project.kind,
                    index_v2::Kind::Mod | index_v2::Kind::NativeMod
                )
        })
        .filter_map(|project| other_port(index, project, installed, build_id, local))
        .collect();
    alternatives.sort_by(|a, b| {
        (b.action == PortAction::Installed)
            .cmp(&(a.action == PortAction::Installed))
            .then_with(|| b.fit.fits().cmp(&a.fit.fits()))
            .then_with(|| {
                a.publisher_repo
                    .to_lowercase()
                    .cmp(&b.publisher_repo.to_lowercase())
            })
            .then_with(|| a.project_id.cmp(&b.project_id))
    });
    alternatives
}

fn other_port(
    index: &index_v2::Index,
    project: &index_v2::Project,
    installed: Option<&InstalledPort>,
    build_id: Option<&str>,
    local: &LocalFits,
) -> Option<OtherPortOption> {
    let mut releases: Vec<_> = project.releases.iter().collect();
    releases.sort_by(|a, b| compare_releases_newest_first(a, b));
    let (fit, _) = project_fit(
        index,
        project,
        &releases,
        build_id,
        &crate::sheets::build_name,
        local,
    );
    if matches!(fit, CardFit::Revoked(_)) {
        return None;
    }
    let version = fit.fitting_version().or_else(|| {
        releases
            .iter()
            .find(|r| index.revoked(&project.id, Some(&r.file.sha256)).is_none())
            .map(|r| r.version.as_str())
    })?;
    let action = match installed {
        Some(current) if current.project_id == project.id => PortAction::Installed,
        _ if !fit.fits() => PortAction::Unavailable,
        Some(current) => PortAction::Switch(PortSwitch {
            mod_id: project.mod_id.clone(),
            mod_name: project.name.clone(),
            from_repo: current.repo.clone(),
            from_version: current.version.clone(),
            to_project_id: project.id.clone(),
            to_repo: project.repository.name.clone(),
            to_version: version.to_owned(),
        }),
        None => PortAction::Install,
    };
    Some(OtherPortOption {
        project_id: project.id.clone(),
        publisher_repo: project.repository.name.clone(),
        version: version.to_owned(),
        fit,
        action,
    })
}
