use crate::error::{AppError, AppResult};
use crate::models::thunderstore::ParsedDependency;
use crate::models::{InstalledMod, ThunderstorePackage};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, serde::Serialize)]
pub struct ResolvedDependency {
    pub source: crate::models::profile::CatalogSource,
    pub full_name: String,
    pub author: String,
    pub name: String,
    pub version: String,
    pub download_url: String,
    pub description: String,
    pub icon: String,
}

fn invalid(message: impl Into<String>) -> AppError {
    AppError::DependencyResolution(message.into())
}

/// Validate the final profile, not just the first level of the selected mods.
/// Existing dependencies are never silently upgraded or enabled.
pub fn resolve_plan(
    targets: &[(String, String)],
    packages: &[ThunderstorePackage],
    installed: &[InstalledMod],
) -> AppResult<Vec<ResolvedDependency>> {
    struct Planner<'a> {
        packages: &'a [ThunderstorePackage],
        installed: &'a [InstalledMod],
        selected: HashMap<String, String>,
        choices: HashMap<String, String>,
        visiting: HashSet<String>,
        done: HashSet<String>,
        result: Vec<ResolvedDependency>,
    }
    impl Planner<'_> {
        fn visit(&mut self, id: &str, required: Option<&str>) -> AppResult<()> {
            // BepInEx is managed by setup, outside regular plugin transactions.
            if id == "denikson-BepInExPack_Valheim" {
                return Ok(());
            }
            let existing = self.installed.iter().find(|m| m.full_name == id);
            if required.is_some() && existing.is_some_and(|m| !m.enabled) {
                return Err(invalid(format!(
                    "Enable dependency {id} first. No files were changed."
                )));
            }
            let version = self
                .selected
                .get(id)
                .cloned()
                .or_else(|| existing.map(|m| m.version.clone()))
                .or_else(|| self.choices.get(id).cloned())
                .or_else(|| required.map(str::to_owned))
                .ok_or_else(|| invalid(format!("No version selected for {id}")))?;
            if let Some(required) = required {
                let actual = semver::Version::parse(&version).map_err(|_| {
                    invalid(format!(
                        "Cannot verify installed version of {id}: {version}"
                    ))
                })?;
                let minimum = semver::Version::parse(required)
                    .map_err(|_| invalid(format!("Invalid dependency version {id}-{required}")))?;
                if actual < minimum {
                    return Err(invalid(format!("Dependency conflict: {id} needs at least {required}, but {version} is selected/installed. Update it explicitly first or include it in the batch. No files were changed.")));
                }
            }
            // Mods may name each other. All of them are staged together, so the order is no problem.
            if self.visiting.contains(id) || self.done.contains(id) {
                return Ok(());
            }
            if self.visiting.len() >= 128 {
                return Err(invalid("Dependency graph exceeds the safe depth limit"));
            }
            self.choices.insert(id.into(), version.clone());
            self.visiting.insert(id.into());
            let download = self.selected.contains_key(id) || existing.is_none();
            let (dependencies, resolved) = if download {
                let mut candidates = self.packages.iter().filter(|p| p.full_name == id).peekable();
                if candidates.peek().is_none() {
                    return Err(invalid(format!(
                        "Package {id} is missing from this profile's catalog"
                    )));
                }
                let mut matches = candidates.filter_map(|p| {
                    let v = p.versions.iter().find(|v| v.version_number == version)?;
                    Some((p, v))
                });
                let (p, v) = matches.next().ok_or_else(|| {
                    invalid(format!("Required version {version} of {id} is unavailable"))
                })?;
                if matches.next().is_some() {
                    return Err(invalid(format!("Choose a source for {id}: install this dependency explicitly from Thunderstore or Hexium first. No files were changed.")));
                }
                (
                    v.dependencies.clone(),
                    Some(ResolvedDependency {
                        source: p.source,
                        full_name: id.into(),
                        author: p.owner.clone(),
                        name: p.name.clone(),
                        version: version.clone(),
                        download_url: v.download_url.clone(),
                        description: v.description.clone(),
                        icon: v.icon.clone(),
                    }),
                )
            } else {
                (existing.unwrap().dependencies.iter().map(|d| d.as_str().into()).collect(), None)
            };
            for dependency in dependencies {
                let parsed = ParsedDependency::parse(&dependency)
                    .ok_or_else(|| invalid(format!("Malformed dependency {dependency} in {id}")))?;
                self.visit(&parsed.full_name, Some(&parsed.version))?;
            }
            self.visiting.remove(id);
            self.done.insert(id.into());
            if let Some(resolved) = resolved {
                self.result.push(resolved);
            }
            Ok(())
        }
    }
    let mut selected = HashMap::new();
    for (id, version) in targets {
        if selected.insert(id.clone(), version.clone()).is_some() {
            return Err(invalid(format!("Duplicate update target {id}")));
        }
    }
    let mut planner = Planner {
        packages,
        installed,
        selected,
        choices: HashMap::new(),
        visiting: HashSet::new(),
        done: HashSet::new(),
        result: vec![],
    };
    // A target's own pins come first: a modpack lists every mod at the version
    // its author tested, so those beat the older pins its mods carry. Without
    // this, whichever mod is visited first fixes a shared library's version
    // and a later, higher pin fails as a conflict.
    for (id, version) in targets {
        let pins = packages
            .iter()
            .filter(|p| &p.full_name == id)
            .flat_map(|p| p.versions.iter().filter(|v| &v.version_number == version))
            .flat_map(|v| v.dependencies.iter())
            .filter_map(|dependency| ParsedDependency::parse(dependency));
        for pin in pins {
            planner.choices.entry(pin.full_name).or_insert(pin.version);
        }
    }
    // Every pin is only a minimum, so of all pins for a library that isn't installed yet the
    // highest one fits all mods. Libraries that are installed, or that the user chose a version
    // for, are never raised here: `visit` reports those as a conflict.
    let mut stack = targets.to_vec();
    let mut seen = HashSet::new();
    let raise = |choices: &mut HashMap<String, String>, dependency: &ParsedDependency| {
        let version = |text: &str| semver::Version::parse(text).ok();
        let choice = choices.entry(dependency.full_name.clone()).or_insert_with(|| dependency.version.clone());
        if version(&dependency.version).zip(version(choice)).is_some_and(|(required, chosen)| required > chosen) {
            *choice = dependency.version.clone();
        }
    };
    for m in installed.iter().filter(|m| m.enabled) {
        for dependency in m.dependencies.iter().filter_map(|d| ParsedDependency::parse(d)) {
            raise(&mut planner.choices, &dependency);
            stack.push((dependency.full_name, dependency.version));
        }
    }
    while let Some((id, version)) = stack.pop() {
        if !seen.insert((id.clone(), version.clone())) {
            continue;
        }
        let dependencies = packages
            .iter()
            .filter(|p| p.full_name == id)
            .flat_map(|p| p.versions.iter().filter(|v| v.version_number == version))
            .flat_map(|v| v.dependencies.iter())
            .filter_map(|dependency| ParsedDependency::parse(dependency));
        for dependency in dependencies {
            raise(&mut planner.choices, &dependency);
            stack.push((dependency.full_name, dependency.version));
        }
    }
    for (id, _) in targets {
        planner.visit(id, None)?;
    }
    for m in installed.iter().filter(|m| m.enabled) {
        planner.visit(&m.full_name, None)?;
    }
    Ok(planner.result)
}

pub fn resolve_dependencies(
    target: &str,
    version: &str,
    packages: &[ThunderstorePackage],
    installed: &[InstalledMod],
) -> AppResult<Vec<ResolvedDependency>> {
    Ok(
        resolve_plan(&[(target.into(), version.into())], packages, installed)?
            .into_iter()
            .filter(|p| p.full_name != target)
            .collect(),
    )
}

/// An installed mod that is too old for a change, while the user keeps its version.
#[derive(Debug)]
pub struct Kept {
    pub full_name: String,
    pub version: String,
    pub needed: String,
}

impl std::fmt::Display for Kept {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} must be at least {} for this, but its version is kept at {}.", self.full_name, self.needed, self.version)
    }
}

/// Adds the installed mods that are too old for `targets` and `needed` (what mods from files name) to
/// the targets, in the version they need, and returns their names.
pub fn raise_outdated(
    targets: &mut Vec<(String, String)>,
    packages: &[ThunderstorePackage],
    installed: &[InstalledMod],
    needed: &[String],
) -> Result<Vec<String>, Kept> {
    let version = |v: &str| semver::Version::parse(v).ok();
    let mut raised = Vec::new();
    'again: for _ in 0..1000 {
        let mut seen = HashSet::new();
        let mut queue: Vec<ParsedDependency> = Vec::new();
        let needs = |id: &str, wanted: &str| -> Vec<ParsedDependency> {
            packages.iter().filter(|p| p.full_name == id).flat_map(|p| &p.versions).filter(|v| v.version_number == wanted)
                .flat_map(|v| &v.dependencies).filter_map(|d| ParsedDependency::parse(d)).collect()
        };
        for (id, wanted) in targets.iter() {
            queue.extend(needs(id, wanted));
        }
        queue.extend(needed.iter().filter_map(|d| ParsedDependency::parse(d)));
        while let Some(dependency) = queue.pop() {
            if !seen.insert((dependency.full_name.clone(), dependency.version.clone())) || dependency.full_name == "denikson-BepInExPack_Valheim" {
                continue;
            }
            let have = installed.iter().find(|m| m.full_name == dependency.full_name);
            let chosen = targets.iter().position(|(id, _)| *id == dependency.full_name);
            let Some(m) = have else {
                queue.extend(needs(&dependency.full_name, &dependency.version));
                continue;
            };
            let current = chosen.map_or(m.version.as_str(), |i| targets[i].1.as_str());
            let (Some(current), Some(least)) = (version(current), version(&dependency.version)) else { continue };
            if m.source.is_none() || current >= least || !m.enabled {
                continue;
            }
            if m.keep_version {
                return Err(Kept { full_name: m.full_name.clone(), version: m.version.clone(), needed: dependency.version });
            }
            match chosen {
                // The user asked for this older version: let the planner report the conflict.
                Some(_) if !raised.contains(&m.full_name) => continue,
                Some(i) => targets[i].1 = dependency.version,
                None => {
                    raised.push(m.full_name.clone());
                    targets.push((m.full_name.clone(), dependency.version));
                }
            }
            continue 'again;
        }
        break;
    }
    Ok(raised)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_catalog_entries_must_not_pick_the_first_download() {
        let a = package("A", vec![]);
        assert!(resolve_plan(&[("Team-A".into(), "1.0.0".into())], &[a.clone(), a], &[]).is_err());
    }
    fn package(name: &str, deps: Vec<&str>) -> ThunderstorePackage {
        serde_json::from_value(serde_json::json!({
            "name":name,"full_name":format!("Team-{name}"),"owner":"Team","package_url":"",
            "date_updated":"","is_deprecated":false,"rating_score":0,
            "versions":[{"name":name,"full_name":format!("Team-{name}-1.0.0"),"version_number":"1.0.0",
            "dependencies":deps,"download_url":"","downloads":0,"description":"","icon":"","date_created":""}]
        })).unwrap()
    }
    fn installed(name: &str, version: &str, enabled: bool, deps: Vec<&str>) -> InstalledMod {
        InstalledMod {
            source: None,
            full_name: format!("Team-{name}"),
            name: name.into(),
            author: "Team".into(),
            version: version.into(),
            enabled,
            dependencies: deps.into_iter().map(str::to_owned).collect(),
            description: String::new(),
            icon: String::new(),
            installed_at: String::new(),
            keep_version: false,
        }
    }
    #[test]
    fn installed_mods_that_are_too_old_for_a_pack_are_raised_with_what_they_need() {
        let listed = |name: &str, version: &str, deps: Vec<&str>| {
            let mut p = package(name, deps);
            p.versions[0].version_number = version.into();
            p
        };
        let all = vec![
            listed("Pack", "1.0.0", vec!["Team-Old-1.2.0", "Team-New-1.0.0", "Team-Off-2.0.0", "Team-Later-1.0.0"]),
            listed("Old", "1.2.0", vec!["Team-Library-3.0.0"]),
            listed("New", "1.0.0", vec![]),
            listed("Library", "3.0.0", vec![]),
        ];
        let mut mods = vec![
            installed("Old", "1.1.0", true, vec![]),
            installed("Library", "2.0.0", true, vec![]),
            installed("Off", "1.0.0", false, vec![]),
            installed("Later", "1.5.0", true, vec![]),
        ];
        for m in &mut mods {
            m.source = Some(crate::models::profile::CatalogSource::Thunderstore);
        }
        let pack = || vec![("Team-Pack".to_string(), "1.0.0".to_string())];
        let mut targets = pack();
        assert_eq!(raise_outdated(&mut targets, &all, &mods, &[]).unwrap(), ["Team-Old", "Team-Library"]);
        assert_eq!(targets[1..], [("Team-Old".into(), "1.2.0".into()), ("Team-Library".into(), "3.0.0".into())]);
        // A mod whose version the user keeps stops it.
        mods[1].keep_version = true;
        let kept = raise_outdated(&mut pack(), &all, &mods, &[]).unwrap_err();
        assert_eq!(kept.to_string(), "Team-Library must be at least 3.0.0 for this, but its version is kept at 2.0.0.");
    }
    #[test]
    fn a_pinned_version_missing_from_the_packs_catalog_comes_from_the_other_one() {
        use crate::models::profile::CatalogSource::{Hexium, Thunderstore};
        let listed = |name: &str, source, version: &str, deps: Vec<&str>| {
            let mut p = package(name, deps);
            p.source = source;
            p.versions[0].version_number = version.into();
            p
        };
        // As in #35: the pack is on Hexium and pins a version that only Thunderstore has.
        let all = vec![
            listed("Pack", Hexium, "1.0.0", vec!["Team-Pieces-1.6.7", "Team-Both-1.0.0"]),
            listed("Pieces", Hexium, "1.6.6", vec![]),
            listed("Pieces", Thunderstore, "1.6.7", vec!["Team-Both-1.0.0"]),
            listed("Both", Thunderstore, "1.0.0", vec![]),
            listed("Both", Hexium, "1.0.0", vec![]),
        ];
        let targets = [("Team-Pack".to_string(), "1.0.0".to_string())];
        let selected = crate::services::catalog_selection::select_catalog(&all, &[], Some(Hexium));
        let plan = resolve_plan(&targets, &selected, &[]).unwrap();
        let source = |name: &str| {
            let p = plan.iter().find(|p| p.full_name == format!("Team-{name}")).unwrap();
            (p.source, p.version.as_str())
        };
        assert_eq!(source("Pack"), (Hexium, "1.0.0"));
        assert_eq!(source("Pieces"), (Thunderstore, "1.6.7"));
        assert_eq!(source("Both"), (Hexium, "1.0.0"));
        // Without a chosen source, a version that both catalogs have is still ambiguous.
        let error = resolve_plan(&targets, &all, &[]).unwrap_err().to_string();
        assert!(error.contains("Choose a source for Team-Both"), "{error}");
        // A version that neither has is still an error.
        assert!(resolve_plan(&targets, &selected[..2], &[]).is_err());
    }
    #[test]
    fn missing_dependencies_are_errors_not_successful_partial_plans() {
        assert!(resolve_dependencies(
            "Team-A",
            "1.0.0",
            &[package("A", vec!["Missing-Mod-1.0.0"])],
            &[]
        )
        .is_err());
    }
    #[test]
    fn unavailable_pinned_version_is_never_replaced_with_latest() {
        assert!(resolve_dependencies("Team-A", "0.9.0", &[package("A", vec![])], &[]).is_err());
    }
    #[test]
    fn the_highest_minimum_version_fits_all_mods() {
        let mut d = package("D", vec![]);
        let mut v = d.versions[0].clone();
        v.version_number = "2.0.0".into();
        d.versions.push(v);
        let packages = vec![
            package("A", vec!["Team-B-1.0.0", "Team-C-1.0.0"]),
            package("B", vec!["Team-D-1.0.0"]),
            package("C", vec!["Team-D-2.0.0"]),
            d,
        ];
        let versions = |installed: &[InstalledMod]| resolve_dependencies("Team-A", "1.0.0", &packages, installed)
            .map(|plan| plan.into_iter().map(|p| format!("{} {}", p.name, p.version)).collect::<Vec<_>>());
        assert_eq!(versions(&[]).unwrap(), ["D 2.0.0", "B 1.0.0", "C 1.0.0"]);
        // An installed version is only changed when the user asks for it.
        assert!(versions(&[installed("D", "1.0.0", true, vec![])]).is_err());
        assert_eq!(versions(&[installed("D", "2.0.0", true, vec![])]).unwrap(), ["B 1.0.0", "C 1.0.0"]);
        // What an installed mod needs counts too.
        assert_eq!(versions(&[installed("X", "1.0.0", true, vec!["Team-D-2.0.0"])]).unwrap()[0], "D 2.0.0");
        let chosen = [("Team-A".to_string(), "1.0.0".to_string()), ("Team-D".to_string(), "1.0.0".to_string())];
        assert!(resolve_plan(&chosen, &packages, &[]).unwrap_err().to_string().contains("Dependency conflict"));
    }
    #[test]
    fn mods_that_name_each_other_are_installed_together() {
        let packages = vec![
            package("A", vec!["Team-B-1.0.0"]),
            package("B", vec!["Team-C-1.0.0"]),
            package("C", vec!["Team-B-1.0.0"]),
        ];
        assert_eq!(resolve_dependencies("Team-A", "1.0.0", &packages, &[]).unwrap().len(), 2);
    }
    #[test]
    fn rejects_old_or_disabled_transitive_dependency() {
        let packages = vec![
            package("A", vec!["Team-B-1.0.0"]),
            package("B", vec!["Team-C-2.0.0"]),
        ];
        for c in [
            installed("C", "1.0.0", true, vec![]),
            installed("C", "2.0.0", false, vec![]),
        ] {
            assert!(resolve_dependencies("Team-A", "1.0.0", &packages, &[c]).is_err());
        }
    }
    #[test]
    fn rejects_reverse_dependency_breakage() {
        assert!(resolve_plan(
            &[("Team-D".into(), "1.0.0".into())],
            &[package("D", vec![])],
            &[
                installed("A", "1.0.0", true, vec!["Team-D-2.0.0"]),
                installed("D", "2.0.0", true, vec![])
            ]
        )
        .is_err());
    }
    #[test]
    fn batch_validates_final_versions_and_orders_dependencies_first() {
        let packages = vec![package("A", vec!["Team-B-1.0.0"]), package("B", vec![])];
        let result = resolve_plan(
            &[
                ("Team-A".into(), "1.0.0".into()),
                ("Team-B".into(), "1.0.0".into()),
            ],
            &packages,
            &[installed("B", "0.9.0", true, vec![])],
        )
        .unwrap();
        assert_eq!(
            result
                .iter()
                .map(|p| p.full_name.as_str())
                .collect::<Vec<_>>(),
            vec!["Team-B", "Team-A"]
        );
    }
    #[test]
    fn modpack_pins_win_over_older_transitive_pins() {
        // Like a Gale modpack: it lists every mod, and two of them pin older
        // versions of a shared library than the pack itself does.
        let mut d = package("D", vec![]);
        for n in ["1.1.0", "1.2.0"] {
            let mut v = d.versions[0].clone();
            v.version_number = n.into();
            d.versions.push(v);
        }
        let packages = vec![
            package("Pack", vec!["Team-B-1.0.0", "Team-C-1.0.0", "Team-D-1.2.0"]),
            package("B", vec!["Team-D-1.0.0"]),
            package("C", vec!["Team-D-1.1.0"]),
            d,
        ];
        let plan = resolve_dependencies("Team-Pack", "1.0.0", &packages, &[]).unwrap();
        let d = plan.iter().find(|p| p.full_name == "Team-D").unwrap();
        assert_eq!(d.version, "1.2.0");
    }
    #[test]
    fn direct_pin_is_raised_by_a_higher_transitive_pin() {
        let mut d = package("D", vec![]);
        let mut v = d.versions[0].clone();
        v.version_number = "1.2.0".into();
        d.versions.push(v);
        let packages = vec![
            package("T", vec!["Team-B-1.0.0", "Team-D-1.0.0"]),
            package("B", vec!["Team-D-1.2.0"]),
            d,
        ];
        let plan = resolve_dependencies("Team-T", "1.0.0", &packages, &[]).unwrap();
        let d = plan.iter().find(|p| p.full_name == "Team-D").unwrap();
        assert_eq!(d.version, "1.2.0");
    }
    #[test]
    fn malformed_dependencies_are_errors() {
        assert!(
            resolve_dependencies("Team-A", "1.0.0", &[package("A", vec!["invalid"])], &[]).is_err()
        );
    }
}
