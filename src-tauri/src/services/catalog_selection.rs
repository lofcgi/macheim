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
