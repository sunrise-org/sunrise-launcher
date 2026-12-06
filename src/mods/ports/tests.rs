use super::*;

fn project(
    id: &str,
    mod_id: &str,
    name: &str,
    repo: (u64, &str),
    version: &str,
    fit: (&[&str], &[&str]),
) -> index_v2::Project {
    let (repo_id, repo_name) = repo;
    let (fits, does_not_fit) = fit;
    let slug = repo_name.rsplit('/').next().unwrap_or(mod_id);
    index_v2::Project {
        id: id.into(),
        slug: slug.into(),
        mod_id: mod_id.into(),
        kind: index_v2::Kind::Mod,
        name: name.into(),
        summary: format!("{name} from {repo_name}"),
        description: String::new(),
        authors: vec!["Author".into()],
        owners: vec!["owner".into()],
        license: "MIT".into(),
        homepage: None,
        issues: None,
        source: None,
        icon: format!("pages/{id}/{}.png", "a".repeat(64)),
        screenshots: vec![],
        categories: vec!["utility".into()],
        repository: index_v2::Repository {
            id: repo_id,
            name: repo_name.into(),
            path: ".".into(),
        },
        workflow: "sunrise-org/sunrise-mods/.github/workflows/release.yml".into(),
        releases: vec![index_v2::Release {
            version: version.into(),
            published: "2026-11-22".into(),
            sunrise: "26.3-0.1.0".into(),
            workflow: "sunrise-org/sunrise-mods/.github/workflows/release.yml@refs/tags/release-v1"
                .into(),
            repository: None,
            fits: fits.iter().map(|s| (*s).to_owned()).collect(),
            does_not_fit: does_not_fit.iter().map(|s| (*s).to_owned()).collect(),
            jar_unavailable: Vec::new(),
            dependency_unavailable: Vec::new(),
            file: index_v2::File {
                url: format!("https://example.invalid/{slug}-{version}.smod"),
                size: 128,
                sha256: "b".repeat(64),
                attestation: format!("https://example.invalid/{slug}-{version}.sigstore.json"),
            },
            dependencies: vec![],
        }],
        downloads: None,
        counter: None,
    }
}

fn index_with(projects: Vec<index_v2::Project>) -> index_v2::Index {
    index_v2::Index {
        schema: index_v2::SCHEMA,
        serial: 1,
        generated: "2026-11-22T00:00:00Z".into(),
        builds: vec![],
        categories: vec![index_v2::Category {
            id: "utility".into(),
            icon: "wrench".into(),
            kinds: vec![index_v2::Kind::Mod],
        }],
        projects,
        revoked: vec![],
        collections: Vec::new(),
    }
}

const BUILD: &str = "26.3-0.1.0";

fn port_index() -> index_v2::Index {
    index_with(vec![
        project(
            "jade0001",
            "jade",
            "Jade",
            (10, "joeypc6/sunrise-jade"),
            "26.3.8",
            (&[BUILD], &[]),
        ),
        project(
            "jade0002",
            "jade",
            "Jade",
            (20, "zekrenlight/jade-sunrise"),
            "1.4.2",
            (&[BUILD], &[]),
        ),
        project(
            "jade0003",
            "jade",
            "Jade",
            (30, "someone/jade-port"),
            "1.2.0",
            (&[], &[BUILD]),
        ),
        project(
            "solo0001",
            "frontier",
            "Frontier",
            (40, "Zekrenlight/frontier"),
            "1.2.0",
            (&[BUILD], &[]),
        ),
    ])
}

#[test]
fn discovery_prefers_installed_then_fit_then_downloads_then_update_date() {
    use crate::mods::model::discover_v2::cards;
    use std::collections::{HashMap, HashSet};

    let mut index = port_index();
    index.projects[0].downloads = Some(10);
    index.projects[1].downloads = Some(10);
    index.projects[1].releases[0].published = "2026-11-20".into();
    index.projects[2].downloads = Some(100);
    index.projects[2].releases[0].published = "2026-11-24".into();
    let local = LocalFits::default();
    let mut all = cards(&index, Some(BUILD), &str::to_owned, &local);

    // Search matched the unfitting port. Show the fitting port whose date breaks the tie.
    let matched = [2, 3];
    let select = |all: &[V2Card], installed| preferred_port_tiles(all, &matched, &installed);
    assert_eq!(
        select(&all, HashSet::new()),
        HashMap::from([(0, 2), (3, 0)])
    );
    all[1].downloads = Some(20);
    assert_eq!(
        select(&all, HashSet::new()),
        HashMap::from([(1, 2), (3, 0)])
    );
    assert_eq!(
        select(&all, HashSet::from(["jade0003"])),
        HashMap::from([(2, 2), (3, 0)])
    );
    assert_eq!(
        select(&all, HashSet::from(["sunrise-jade"])),
        HashMap::from([(0, 2), (3, 0)])
    );

    for card in &mut all[..3] {
        card.fit = CardFit::NoBuild;
    }
    assert_eq!(
        select(&all, HashSet::new()),
        HashMap::from([(2, 2), (3, 0)])
    );
}

#[test]
fn discovery_sorts_the_chosen_port_among_the_other_tiles() {
    use crate::mods::model::discover_v2::{cards, discover, sort_discover, V2Filters, V2Sort};
    use std::collections::HashSet;

    let mut index = port_index();
    index.projects[0].downloads = Some(10);
    index.projects[1].downloads = Some(40);
    index.projects[1].releases[0].published = "2026-11-20".into();
    index.projects[3].downloads = Some(20);
    index.projects[3].releases[0].published = "2026-11-21".into();
    let cards = cards(&index, Some(BUILD), &str::to_owned, &LocalFits::default());
    for (sort, expected) in [(V2Sort::Downloads, [1, 3]), (V2Sort::Updated, [3, 1])] {
        let filters = V2Filters {
            sort,
            ..Default::default()
        };
        let matching = discover(&cards, &filters);
        let tiles = preferred_port_tiles(&cards, &matching, &HashSet::new());
        assert_eq!(
            sort_discover(&cards, &filters, &[], tiles.keys().copied()),
            expected
        );
    }
    let filters = V2Filters {
        text: "zekrenlight".into(),
        ..Default::default()
    };
    let words = ["zekrenlight".into()];
    let matching = discover(&cards, &filters);
    let tiles = preferred_port_tiles(&cards, &matching, &HashSet::new());
    assert_eq!(
        sort_discover(&cards, &filters, &words, tiles.keys().copied()),
        [3, 1]
    );
}

#[test]
fn uninstalled_mod_page_lists_fitting_and_unfitting_alternatives() {
    let index = port_index();
    let local = LocalFits::default();
    let other = other_ports_for(&index, "jade0001", "jade", None, Some(BUILD), &local);
    assert_eq!(other.len(), 2);
    assert_eq!(other[0].publisher_repo, "zekrenlight/jade-sunrise");
    assert_eq!(other[0].version, "1.4.2");
    assert!(other[0].fit.fits());
    assert_eq!(other[0].action, PortAction::Install);
    assert_eq!(other[1].publisher_repo, "someone/jade-port");
    assert_eq!(other[1].version, "1.2.0");
    assert!(matches!(other[1].fit, CardFit::DoesNotFit { .. }));
    assert_eq!(other[1].action, PortAction::Unavailable);
    assert!(other_ports_for(&index, "solo0001", "frontier", None, Some(BUILD), &local).is_empty());
}

#[test]
fn other_ports_use_the_installed_provider_for_switch_requests() {
    let index = port_index();
    let local = LocalFits::default();
    let installed = InstalledPort {
        project_id: "jade0001".into(),
        version: "26.3.7".into(),
        repo: "joeypc6/sunrise-jade".into(),
    };
    // The open page is a third port. The switch must replace the profile's actual provider.
    let other = other_ports_for(
        &index,
        "jade0003",
        "jade",
        Some(&installed),
        Some(BUILD),
        &local,
    );
    assert_eq!(other.len(), 2);
    assert_eq!(other[0].project_id, "jade0001");
    assert_eq!(other[0].action, PortAction::Installed);
    let PortAction::Switch(request) = &other[1].action else {
        panic!("expected provider switch");
    };
    assert_eq!(request.mod_id, "jade");
    assert_eq!(request.from_repo, "joeypc6/sunrise-jade");
    assert_eq!(request.from_version, "26.3.7");
    assert_eq!(request.to_project_id, "jade0002");
    assert_eq!(request.to_repo, "zekrenlight/jade-sunrise");
    assert_eq!(request.to_version, "1.4.2");
}
