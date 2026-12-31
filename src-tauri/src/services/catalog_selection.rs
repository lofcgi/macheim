use std::collections::{HashMap, HashSet};

use crate::{error::{AppError, AppResult}, models::{InstalledMod, ThunderstorePackage, profile::CatalogSource}};

/// An installed identity keeps its origin even when another catalog has a newer copy.
/// For new dependencies, prefer the explicitly selected root's catalog. The other catalog
/// only adds what that one lacks: whole packages, or single versions that a modpack pins.
/// Batch ambiguity is an error in the dependency planner, not an arbitrary first match.
pub fn select_catalog(
    packages: &[ThunderstorePackage],
    installed: &[InstalledMod],
    preferred: Option<CatalogSource>,
) -> Vec<ThunderstorePackage> {
    let installed: HashMap<_, _> = installed.iter().map(|m| (m.full_name.as_str(), m)).collect();
    let mut preferred_versions: HashMap<&str, HashSet<&str>> = HashMap::new();
    for p in packages.iter().filter(|p| Some(p.source) == preferred) {
        preferred_versions.entry(&p.full_name).or_default().extend(p.versions.iter().map(|v| v.version_number.as_str()));
    }
    packages.iter().filter_map(|p| {
        if let Some(m) = installed.get(p.full_name.as_str()) {
            return (m.source == Some(p.source)).then(|| p.clone());
        }
        match preferred_versions.get(p.full_name.as_str()) {
            Some(known) if Some(p.source) != preferred => {
                let mut p = p.clone();
                p.versions.retain(|v| !known.contains(v.version_number.as_str()));
                (!p.versions.is_empty()).then_some(p)
            }
            _ => Some(p.clone()),
        }
    }).collect()
}

pub fn validate_target_source(installed: &[InstalledMod], name: &str, requested: Option<CatalogSource>) -> AppResult<()> {
    if let Some(m) = installed.iter().find(|m| m.full_name == name) {
        if m.source.is_none() {
            return Err(AppError::Mod(format!("{name} has an unknown/manual source. Back it up and remove it explicitly before installing a catalog version.")));
        }
        if requested.is_some() && requested != m.source {
            return Err(AppError::Mod(format!("{name} is already installed from {:?}. Switching sources is not automatic; keep that source or back up and uninstall it first.", m.source.unwrap())));
        }
    }
    Ok(())
}

/// A mod whose author gave up its copy in one catalog and goes on in the other.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Moved {
    pub full_name: String,
    pub name: String,
    pub current_version: String,
    pub latest_version: String,
    pub source: CatalogSource,
}

/// Mods that get no more updates where they came from. The first list goes on in the other catalog,
/// the second (full names) is not supported anywhere. Macheim only shows this: the same name in the
/// other catalog is strong evidence, not proof, so the user decides.
pub fn abandoned(installed: &[InstalledMod], packages: &[ThunderstorePackage]) -> (Vec<Moved>, Vec<String>) {
    let mut copies: HashMap<&str, Vec<&ThunderstorePackage>> = HashMap::new();
    for p in packages.iter().filter(|p| !p.versions.is_empty()) {
        copies.entry(&p.full_name).or_default().push(p);
    }
    let (mut moved, mut unsupported) = (Vec::new(), Vec::new());
    for m in installed.iter().filter(|m| !m.keep_version && m.version != "0.0.0") {
        let (Some(origin), Some(copies)) = (m.source, copies.get(m.full_name.as_str())) else { continue };
        if copies.iter().any(|p| p.source == origin && !p.is_deprecated) {
            continue;
        }
        let version = |v: &str| semver::Version::parse(v).ok();
        let other = copies.iter().find(|p| p.source != origin && !p.is_deprecated && version(&p.versions[0].version_number) >= version(&m.version));
        match other {
            Some(p) => moved.push(Moved {
                full_name: m.full_name.clone(),
                name: m.name.clone(),
                current_version: m.version.clone(),
                latest_version: p.versions[0].version_number.clone(),
                source: p.source,
            }),
            None if copies.iter().all(|p| p.is_deprecated) => unsupported.push(m.full_name.clone()),
            None => {}
        }
    }
    (moved, unsupported)
}

/// The same mods as if these had been installed from `source`, to plan a move.
pub fn with_source(installed: &[InstalledMod], names: &[&str], source: CatalogSource) -> Vec<InstalledMod> {
    installed.iter().cloned().map(|mut m| {
        if m.source.is_some() && names.contains(&m.full_name.as_str()) {
            m.source = Some(source);
        }
        m
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn package(source: CatalogSource) -> ThunderstorePackage {
        serde_json::from_value(serde_json::json!({"source":source,"name":"Mod","owner":"Team","full_name":"Team-Mod","package_url":"","date_updated":"","is_deprecated":false,"rating_score":0,"versions":[]})).unwrap()
    }
    fn installed(source: Option<CatalogSource>) -> InstalledMod {
        serde_json::from_value(serde_json::json!({"source":source,"name":"Mod","author":"Team","full_name":"Team-Mod","version":"1.0.0","description":"","enabled":true,"dependencies":[],"installed_at":""})).unwrap()
    }
    #[test]
    fn pins_updates_and_never_substitutes_missing_origin() {
        use CatalogSource::*;
        let entries = vec![package(Thunderstore), package(Hexium)];
        let mods = vec![installed(Some(Hexium))];
        assert_eq!(select_catalog(&entries, &mods, Some(Thunderstore))[0].source, Hexium);
        assert!(select_catalog(&entries[..1], &mods, None).is_empty());
        assert!(validate_target_source(&mods, "Team-Mod", Some(Thunderstore)).is_err());
        assert!(validate_target_source(&[installed(None)], "Team-Mod", Some(Hexium)).is_err());
    }
    #[test]
    fn explicit_root_preference_deduplicates_without_hiding_unique_dependencies() {
        use CatalogSource::*;
        let mut unique = package(Hexium); unique.full_name = "Team-Unique".into();
        let entries = vec![package(Thunderstore), package(Hexium), unique];
        let selected = select_catalog(&entries, &[], Some(Thunderstore));
        assert_eq!(selected.len(), 2);
        assert_eq!(selected[0].source, Thunderstore);
        assert_eq!(selected[1].source, Hexium);
        assert_eq!(select_catalog(&entries, &[], None).len(), 3);
    }
    #[test]
    fn other_catalog_only_adds_versions_the_preferred_one_lacks() {
        use CatalogSource::*;
        let with = |source, versions: &[&str]| {
            let mut p = package(source);
            p.versions = versions.iter().map(|v| serde_json::from_value(serde_json::json!({"name":"Mod","full_name":format!("Team-Mod-{v}"),"description":"","icon":"","version_number":v,"dependencies":[],"download_url":"","downloads":0,"date_created":"","website_url":"","is_active":true})).unwrap()).collect();
            p
        };
        let entries = vec![with(Hexium, &["1.6.6", "1.6.5"]), with(Thunderstore, &["1.6.7", "1.6.6"])];
        let versions = |p: &ThunderstorePackage| p.versions.iter().map(|v| v.version_number.clone()).collect::<Vec<_>>();
        let selected = select_catalog(&entries, &[], Some(Hexium));
        assert_eq!((selected[0].source, versions(&selected[0])), (Hexium, vec!["1.6.6".into(), "1.6.5".into()]));
        assert_eq!((selected[1].source, versions(&selected[1])), (Thunderstore, vec!["1.6.7".to_string()]));
        // An installed mod never changes its origin, even when only the other catalog has a version.
        let selected = select_catalog(&entries, &[installed(Some(Hexium))], Some(Hexium));
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].source, Hexium);
    }
    #[test]
    fn notices_a_mod_that_goes_on_in_the_other_catalog() {
        use CatalogSource::*;
        let with = |source, version: &str, deprecated| {
            let mut p = package(source);
            p.is_deprecated = deprecated;
            p.versions = vec![serde_json::from_value(serde_json::json!({"name":"Mod","full_name":"","description":"","icon":"","version_number":version,"dependencies":[],"download_url":"","downloads":0,"date_created":""})).unwrap()];
            p
        };
        let mine = [installed(Some(Thunderstore))];
        let (moved, unsupported) = abandoned(&mine, &[with(Thunderstore, "1.0.0", true), with(Hexium, "1.2.0", false)]);
        assert_eq!((moved.len(), moved[0].latest_version.as_str(), moved[0].source), (1, "1.2.0", Hexium));
        assert!(unsupported.is_empty());
        assert_eq!(with_source(&mine, &["Team-Mod"], Hexium)[0].source, Some(Hexium));
        // Still supported where it is, older over there, or nowhere supported
        assert_eq!(abandoned(&mine, &[with(Thunderstore, "1.0.0", false), with(Hexium, "1.2.0", false)]), (vec![], vec![]));
        assert_eq!(abandoned(&mine, &[with(Thunderstore, "1.0.0", true), with(Hexium, "0.9.0", false)]), (vec![], vec![]));
        assert_eq!(abandoned(&mine, &[with(Thunderstore, "1.0.0", true)]), (vec![], vec!["Team-Mod".to_string()]));
        // A kept version and a mod added by hand are the user's business.
        let mut kept = installed(Some(Thunderstore));
        kept.keep_version = true;
        assert_eq!(abandoned(&[kept, installed(None)], &[with(Thunderstore, "1.0.0", true)]), (vec![], vec![]));
    }
    #[test]
    fn legacy_profiles_pin_to_old_catalog_without_relabeling_manual_mods() {
        let mut profile = crate::models::Profile::new("Test".into(), "".into());
        profile.catalog_source = CatalogSource::Hexium;
        profile.mods = vec![installed(None), installed(Some(CatalogSource::Thunderstore))];
        let mut manual = installed(None); manual.version = "0.0.0".into();
        profile.mods.push(manual);
        profile.pin_legacy_sources();
        assert_eq!(profile.mods[0].source, Some(CatalogSource::Hexium));
        assert_eq!(profile.mods[1].source, Some(CatalogSource::Thunderstore));
        assert_eq!(profile.mods[2].source, None);
    }
}
