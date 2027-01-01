use super::{
    compatibility::{atomic_write, reject_symlink_ancestors, remove_retired_patch, RETIRED_PATCH_DIR},
    thunderstore_client,
};
use crate::error::{AppError, AppResult};
use crate::models::{InstalledMod, Profile};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use tracing::warn;

pub(crate) const SYNC_DIRS: [&str; 5] = ["plugins", "patchers", "config", "plugins_disabled", "patchers_disabled"];
const ACTIVE_MARKER: &str = ".macheim-active-profile";

pub fn validate_name(name: &str) -> AppResult<()> {
    if name.is_empty()
        || name.len() > 120
        || name.starts_with('.')
        || name.trim() != name
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c, '/' | '\\' | ':'))
    {
        return Err(AppError::Profile("Use a nonempty name without path separators, a leading dot or surrounding spaces (max 120 bytes).".into()));
    }
    Ok(())
}
pub fn get_profiles_dir() -> PathBuf {
    thunderstore_client::get_app_data_dir().join("profiles")
}
pub fn get_profile_dir(name: &str) -> PathBuf {
    get_profiles_dir().join(name)
}
pub fn ensure_default_profile() -> AppResult<()> {
    if !get_profile_dir("Default").exists() {
        create_profile("Default", "Default mod profile")?;
    }
    Ok(())
}
pub fn create_profile(name: &str, description: &str) -> AppResult<Profile> {
    validate_name(name)?;
    let dir = get_profile_dir(name);
    reject_symlink_ancestors(&dir)?;
    std::fs::create_dir_all(get_profiles_dir())?;
    std::fs::create_dir(&dir)?;
    for sub in SYNC_DIRS {
        std::fs::create_dir_all(dir.join("BepInEx").join(sub))?;
    }
    let profile = Profile::new(name.into(), description.into());
    save_profile(&profile)?;
    Ok(profile)
}
pub fn load_profile(name: &str) -> AppResult<Profile> {
    validate_name(name)?;
    let path = get_profile_dir(name).join("profile.json");
    reject_symlink_ancestors(&path)?;
    let mut profile: Profile = serde_json::from_slice(&std::fs::read(path)?)?;
    profile.pin_legacy_sources();
    if profile.name != name {
        return Err(AppError::Profile(
            "Profile metadata name does not match its directory.".into(),
        ));
    }
    for m in &profile.mods {
        validate_name(&m.full_name)?;
    }
    Ok(profile)
}
pub fn save_profile(profile: &Profile) -> AppResult<()> {
    validate_name(&profile.name)?;
    for m in &profile.mods {
        validate_name(&m.full_name)?;
    }
    atomic_write(
        &get_profile_dir(&profile.name).join("profile.json"),
        &serde_json::to_vec_pretty(profile)?,
    )
}
pub fn list_profiles() -> AppResult<Vec<Profile>> {
    ensure_default_profile()?;
    let mut profiles = Vec::new();
    for entry in std::fs::read_dir(get_profiles_dir())? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            let name = entry.file_name().to_string_lossy().into_owned();
            match load_profile(&name) {
                Ok(p) => profiles.push(p),
                Err(e) => warn!("Cannot load profile {}: {}", name, e),
            }
        }
    }
    profiles.sort_by_key(|p| (p.name != "Default", p.name.clone()));
    Ok(profiles)
}
/// Returns where the files went. They can be moved back.
pub fn delete_profile(name: &str) -> AppResult<PathBuf> {
    validate_name(name)?;
    if name == "Default" {
        return Err(AppError::Profile(
            "Cannot delete the default profile".into(),
        ));
    }
    load_profile(name)?;
    let archive = thunderstore_client::get_app_data_dir().join("deleted-profiles");
    std::fs::create_dir_all(&archive)?;
    let archived = archive.join(format!(
        "{}-{}",
        name,
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));
    std::fs::rename(get_profile_dir(name), &archived)?;
    Ok(archived)
}
pub fn clone_profile(source_name: &str, new_name: &str) -> AppResult<Profile> {
    let mut profile = load_profile(source_name)?;
    validate_name(new_name)?;
    let target = get_profile_dir(new_name);
    if target.exists() {
        return Err(AppError::Profile("Profile already exists".into()));
    }
    copy_dir_recursive(&get_profile_dir(source_name), &target)?;
    profile.name = new_name.into();
    profile.description = format!("Cloned from {}", source_name);
    profile.touch();
    save_profile(&profile)?;
    Ok(profile)
}
/// The profile whose mods are in the game folder, if it was recorded and still exists.
pub fn read_active_profile(root: &Path) -> Option<String> {
    let name = std::fs::read_to_string(root.join(ACTIVE_MARKER)).ok()?;
    load_profile(name.trim()).ok().map(|profile| profile.name)
}
pub fn set_active_profile(name: &str, root: &Path) -> AppResult<()> {
    validate_name(name)?;
    atomic_write(&root.join(ACTIVE_MARKER), name.as_bytes())
}
/// Legacy releases had no active marker. Preserve ambiguous live files in a new
/// recovery profile instead of importing another profile's contents into Default.
pub fn initialize_game_profile(root: &Path) -> AppResult<String> {
    remove_retired_patch(root);
    if let Ok(name) = std::fs::read_to_string(root.join(ACTIVE_MARKER)) {
        let name = name.trim();
        if load_profile(name).is_ok() {
            import_existing_mods(name, root)?;
            return Ok(name.into());
        }
        return Err(AppError::Profile("The saved active profile is missing or invalid. Restore that profile before continuing; game files were not changed.".into()));
    }
    let profiles = list_profiles()?;
    let name = if let Some(name) = only_possible_profile(&profiles, &root.join("BepInEx")) {
        name
    } else if (has_live_data(root) && profiles.len() > 1) || profiles.iter().any(|p| !p.mods.is_empty()) {
        let name = format!(
            "Recovered-{}",
            chrono::Utc::now().format("%Y%m%d-%H%M%S-%f")
        );
        let mut recovered = create_profile(&name, "Preserved live installation from an older release with no saved active profile. Existing profiles were not overwritten.")?;
        recovered.mods = known_live_mods(&profiles, &root.join("BepInEx"))?;
        save_profile(&recovered)?;
        name
    } else {
        "Default".into()
    };
    import_existing_mods(&name, root)?;
    set_active_profile(&name, root)?;
    Ok(name)
}
fn has_live_data(root: &Path) -> bool {
    SYNC_DIRS.iter().any(|s| {
        std::fs::read_dir(root.join("BepInEx").join(s)).is_ok_and(|mut e| e.next().is_some())
    })
}
/// Setup detects the game before BepInEx exists, so the first session starts without an active
/// marker. This says whether installing BepInEx now starts from nothing and may write one.
pub fn is_first_setup(root: &Path) -> bool {
    root.join(ACTIVE_MARKER).symlink_metadata().is_err() && !has_live_data(root)
}
/// Without a marker the live files are still unambiguous when there is a single profile and all
/// of its mods are live. Versions before 1.4.4 left setup in that state, and the next start then
/// moved the user to a `Recovered-…` profile (#37).
fn only_possible_profile(profiles: &[Profile], bepinex: &Path) -> Option<String> {
    let [profile] = profiles else { return None };
    let live = |m: &InstalledMod| {
        let dir = if m.enabled { "plugins" } else { "plugins_disabled" };
        bepinex.join(dir).join(&m.full_name).exists()
    };
    (!profile.mods.is_empty() && profile.mods.iter().all(live)).then(|| profile.name.clone())
}
/// Save the live files to `current`, then put the files of `next` in the game folder.
pub fn change_active_profile(current: &str, next: &str, root: &Path) -> AppResult<()> {
    // Neither the outgoing nor the incoming profile should keep the retired item patch.
    remove_retired_patch(root);
    save_game_state_to_profile(current, root)?;
    switch_profile(next, root)?;
    remove_retired_patch(root);
    if let Err(error) = set_active_profile(next, root) {
        switch_profile(current, root)?;
        set_active_profile(current, root)?;
        return Err(error);
    }
    Ok(())
}
pub fn switch_profile(name: &str, root: &Path) -> AppResult<()> {
    load_profile(name)?;
    replace_bepinex_dirs(
        &get_profile_dir(name).join("BepInEx"),
        &root.join("BepInEx"),
    )
}
pub fn save_game_state_to_profile(name: &str, root: &Path) -> AppResult<()> {
    let mut profile = load_profile(name)?;
    let source = root.join("BepInEx");
    if !source.exists() {
        return Ok(());
    }
    register_manual_mods(&mut profile, &source)?;
    replace_bepinex_dirs(&source, &get_profile_dir(name).join("BepInEx"))?;
    profile.touch();
    save_profile(&profile)
}
pub fn import_existing_mods(name: &str, root: &Path) -> AppResult<Vec<String>> {
    let mut profile = load_profile(name)?;
    let added = register_manual_mods(&mut profile, &root.join("BepInEx"))?;
    if root.join("BepInEx").exists() {
        replace_bepinex_dirs(
            &root.join("BepInEx"),
            &get_profile_dir(name).join("BepInEx"),
        )?;
    }
    profile.touch();
    save_profile(&profile)?;
    Ok(added)
}
/// Mod folders kept no manifest before 1.6.0, so a recovery profile can only learn a live
/// mod's version, icon and source from the profiles that installed it. When
/// they disagree, the live version is unknown and the mod stays unverified.
fn known_live_mods(profiles: &[Profile], bepinex: &Path) -> AppResult<Vec<InstalledMod>> {
    let mut known: Vec<InstalledMod> = Vec::new();
    for (dir, enabled) in [("plugins", true), ("plugins_disabled", false)] {
        let path = bepinex.join(dir);
        if !path.exists() {
            continue;
        }
        for entry in std::fs::read_dir(path)? {
            let name = entry?.file_name().to_string_lossy().into_owned();
            if known.iter().any(|m| m.full_name == name) {
                continue;
            }
            let mut matches = profiles
                .iter()
                .flat_map(|p| &p.mods)
                .filter(|m| m.full_name == name && m.version != "0.0.0");
            let Some(first) = matches.next() else {
                continue;
            };
            if matches.any(|m| m.version != first.version || m.source != first.source) {
                continue;
            }
            known.push(InstalledMod {
                enabled,
                ..first.clone()
            });
        }
    }
    Ok(known)
}
pub(crate) fn register_manual_mods(profile: &mut Profile, bepinex: &Path) -> AppResult<Vec<String>> {
    let mut tracked: HashSet<_> = profile.mods.iter().map(|m| m.full_name.clone()).collect();
    profile.mods.retain(|m| m.full_name != RETIRED_PATCH_DIR);
    let mut added = Vec::new();
    for (dir, enabled) in [("plugins", true), ("plugins_disabled", false)] {
        let path = bepinex.join(dir);
        if !path.exists() {
            continue;
        }
        for entry in std::fs::read_dir(path)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let ty = entry.file_type()?;
            if name.starts_with('.') || name == RETIRED_PATCH_DIR || tracked.contains(&name) {
                continue;
            }
            if !(ty.is_dir()
                || (ty.is_file()
                    && entry
                        .path()
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("dll"))))
            {
                continue;
            }
            // Mods written for Windows make folders like "Skies\skybox" while the game runs. They
            // stay where they are, and must not keep Macheim from opening.
            if validate_name(&name).is_err() {
                tracing::warn!("Not listed as a mod: {name:?}");
                continue;
            }
            let (author, mod_name) = name.split_once('-').unwrap_or(("Unknown", &name));
            profile.mods.push(InstalledMod {
                source: None,
                full_name: name.clone(),
                author: author.into(),
                name: mod_name.into(),
                version: "0.0.0".into(),
                description: "Manually installed (version unverified)".into(),
                enabled,
                dependencies: vec![],
                installed_at: chrono::Utc::now().to_rfc3339(),
                icon: String::new(),
                keep_version: false,
            });
            tracked.insert(name.clone());
            added.push(name);
        }
    }
    Ok(added)
}
pub fn add_mod_to_profile(name: &str, installed: InstalledMod) -> AppResult<()> {
    let mut p = load_profile(name)?;
    p.mods.retain(|m| m.full_name != installed.full_name);
    p.mods.push(installed);
    p.touch();
    save_profile(&p)
}
pub fn remove_mod_from_profile(name: &str, full_name: &str) -> AppResult<()> {
    let mut p = load_profile(name)?;
    p.mods.retain(|m| m.full_name != full_name);
    p.touch();
    save_profile(&p)
}
pub fn update_mod_enabled(name: &str, full_name: &str, enabled: bool) -> AppResult<()> {
    let mut p = load_profile(name)?;
    if let Some(m) = p.mods.iter_mut().find(|m| m.full_name == full_name) {
        m.enabled = enabled;
    }
    p.touch();
    save_profile(&p)
}
pub fn set_keep_version(name: &str, full_name: &str, keep: bool) -> AppResult<()> {
    let mut p = load_profile(name)?;
    let m = p
        .mods
        .iter_mut()
        .find(|m| m.full_name == full_name)
        .ok_or_else(|| AppError::Mod(format!("{full_name} is not in this profile")))?;
    m.keep_version = keep;
    p.touch();
    save_profile(&p)
}
/// Stage every directory before replacing any data. Restore outgoing directories
/// on rename failure; retain recovery files if rollback itself cannot complete.
pub(crate) fn replace_bepinex_dirs(source: &Path, target: &Path) -> AppResult<()> {
    replace_dirs(source, target, &SYNC_DIRS)
}
pub(crate) fn replace_dirs(source: &Path, target: &Path, dirs: &[&str]) -> AppResult<()> {
    reject_symlink_ancestors(source)?;
    reject_symlink_ancestors(target)?;
    std::fs::create_dir_all(target)?;
    let stage = tempfile::Builder::new()
        .prefix(".macheim-stage-")
        .tempdir_in(target)?;
    for sub in dirs {
        reject_symlink_ancestors(&target.join(sub))?;
        let incoming = stage.path().join(format!("new-{}", sub));
        if source.join(sub).exists() {
            copy_dir_recursive(&source.join(sub), &incoming)?;
        } else {
            std::fs::create_dir(&incoming)?;
        }
    }
    let mut moved = Vec::new();
    let result: AppResult<()> = (|| {
        for sub in dirs {
            let dest = target.join(sub);
            let old = stage.path().join(format!("old-{}", sub));
            if dest.exists() {
                std::fs::rename(&dest, &old)?;
            }
            moved.push(sub);
            std::fs::rename(stage.path().join(format!("new-{}", sub)), &dest)?;
        }
        Ok(())
    })();
    if let Err(error) = result {
        let mut rollback_failed = false;
        for sub in moved.into_iter().rev() {
            let dest = target.join(sub);
            if dest.exists()
                && std::fs::rename(&dest, stage.path().join(format!("failed-{}", sub))).is_err()
            {
                rollback_failed = true;
                continue;
            }
            let old = stage.path().join(format!("old-{}", sub));
            if old.exists() && std::fs::rename(old, dest).is_err() {
                rollback_failed = true;
            }
        }
        if rollback_failed {
            let recovery = stage.keep();
            return Err(AppError::Profile(format!(
                "{}; recovery files retained at {}",
                error,
                recovery.display()
            )));
        }
        return Err(error);
    }
    Ok(())
}
fn copy_dir_recursive(source: &Path, target: &Path) -> AppResult<()> {
    reject_symlink_ancestors(source)?;
    reject_symlink_ancestors(target)?;
    std::fs::create_dir_all(target)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let src = entry.path();
        if entry.file_type()?.is_symlink() {
            return Err(AppError::Profile(format!(
                "Back up or resolve this symlink before switching profiles: {}",
                src.display()
            )));
        }
        let dst = target.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_recursive(&src, &dst)?;
        } else {
            std::fs::copy(src, dst)?;
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_paths_and_empty_profile_names() {
        for name in [
            "",
            "..",
            "../Default",
            "/tmp/data",
            "a/b",
            "a\\b",
            ".hidden",
            " Default ",
        ] {
            assert!(validate_name(name).is_err());
        }
        assert!(validate_name("RelicHeim-Mac-Test").is_ok());
    }
    #[test]
    fn round_trip_preserves_loose_disabled_and_config_files() {
        let game = tempfile::tempdir().unwrap();
        let saved = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(game.path().join("plugins/Manual")).unwrap();
        std::fs::write(game.path().join("plugins/Manual/mod.dll"), b"manual").unwrap();
        std::fs::write(game.path().join("plugins/Loose.dll"), b"loose").unwrap();
        std::fs::create_dir_all(game.path().join("plugins_disabled/Disabled")).unwrap();
        std::fs::write(
            game.path().join("plugins_disabled/Disabled/mod.dll"),
            b"disabled",
        )
        .unwrap();
        std::fs::create_dir_all(game.path().join("config")).unwrap();
        std::fs::write(game.path().join("config/custom.cfg"), b"custom").unwrap();
        let mut p = Profile::new("Test".into(), "".into());
        assert_eq!(register_manual_mods(&mut p, game.path()).unwrap().len(), 3);
        assert!(
            !p.mods
                .iter()
                .find(|m| m.full_name == "Disabled")
                .unwrap()
                .enabled
        );
        replace_bepinex_dirs(game.path(), saved.path()).unwrap();
        let restored = tempfile::tempdir().unwrap();
        replace_bepinex_dirs(saved.path(), restored.path()).unwrap();
        assert_eq!(
            std::fs::read(restored.path().join("plugins/Loose.dll")).unwrap(),
            b"loose"
        );
        assert_eq!(
            std::fs::read(restored.path().join("config/custom.cfg")).unwrap(),
            b"custom"
        );
    }
    #[test]
    fn recovery_keeps_metadata_other_profiles_agree_on() {
        let live = tempfile::tempdir().unwrap();
        for dir in ["plugins/Team-Known", "plugins/Team-Disputed", "plugins/Manual", "plugins_disabled/Team-Off"] {
            std::fs::create_dir_all(live.path().join(dir)).unwrap();
        }
        let tracked = |name: &str, version: &str| InstalledMod {
            source: Some(crate::models::profile::CatalogSource::Hexium),
            full_name: name.into(),
            author: "Team".into(),
            name: name.trim_start_matches("Team-").into(),
            version: version.into(),
            description: "From the catalog".into(),
            enabled: true,
            dependencies: vec!["Team-Lib-1.0.0".into()],
            installed_at: "2026-10-01T00:00:00Z".into(),
            icon: "https://example.invalid/icon.png".into(),
            keep_version: false,
        };
        let mut default = Profile::new("Default".into(), "".into());
        default.mods = vec![tracked("Team-Known", "1.2.0"), tracked("Team-Disputed", "1.0.0"), tracked("Team-Off", "3.1.0")];
        let mut other = Profile::new("Other".into(), "".into());
        other.mods = vec![tracked("Team-Known", "1.2.0"), tracked("Team-Disputed", "2.0.0")];

        let mut recovered = Profile::new("Recovered".into(), "".into());
        recovered.mods = known_live_mods(&[default, other], live.path()).unwrap();
        register_manual_mods(&mut recovered, live.path()).unwrap();
        let find = |name: &str| recovered.mods.iter().find(|m| m.full_name == name).unwrap();

        let known = find("Team-Known");
        assert_eq!((known.version.as_str(), known.icon.as_str()), ("1.2.0", "https://example.invalid/icon.png"));
        assert_eq!(known.source, Some(crate::models::profile::CatalogSource::Hexium));
        assert_eq!(known.dependencies, vec!["Team-Lib-1.0.0".to_string()]);
        let off = find("Team-Off");
        assert_eq!((off.version.as_str(), off.enabled), ("3.1.0", false));
        for unverified in ["Team-Disputed", "Manual"] {
            let m = find(unverified);
            assert_eq!((m.version.as_str(), m.source), ("0.0.0", None));
        }
        assert_eq!(recovered.mods.len(), 4);
    }
    #[test]
    fn a_folder_that_cannot_be_a_mod_name_is_left_alone() {
        let game = tempfile::tempdir().unwrap();
        for folder in ["plugins/Skies", "plugins/Skies\\skybox", "plugins/Trailing ", "plugins_disabled/a:b"] {
            std::fs::create_dir_all(game.path().join(folder)).unwrap();
        }
        let mut profile = Profile::new("Default".into(), "".into());
        assert_eq!(register_manual_mods(&mut profile, game.path()).unwrap(), ["Skies"]);
        assert_eq!(profile.mods.len(), 1);
        assert!(game.path().join("plugins/Skies\\skybox").is_dir());
    }
    #[test]
    fn a_single_profile_whose_mods_are_all_live_is_not_recovered() {
        let game = tempfile::tempdir().unwrap();
        let bepinex = game.path().join("BepInEx");
        std::fs::create_dir_all(bepinex.join("plugins/Team-On")).unwrap();
        std::fs::create_dir_all(bepinex.join("plugins_disabled/Team-Off")).unwrap();
        let mut default = Profile::new("Default".into(), "".into());
        assert_eq!(only_possible_profile(std::slice::from_ref(&default), &bepinex), None);
        register_manual_mods(&mut default, &bepinex).unwrap();
        assert_eq!(default.mods.len(), 2);
        let one = std::slice::from_ref(&default);
        assert_eq!(only_possible_profile(one, &bepinex).as_deref(), Some("Default"));

        let two = [default.clone(), Profile::new("Other".into(), "".into())];
        assert_eq!(only_possible_profile(&two, &bepinex), None, "either profile could own the files");
        std::fs::remove_dir(bepinex.join("plugins/Team-On")).unwrap();
        assert_eq!(only_possible_profile(one, &bepinex), None, "a tracked mod is not live");
    }
    #[test]
    fn first_setup_is_only_a_game_folder_without_marker_and_mods() {
        let game = tempfile::tempdir().unwrap();
        assert!(is_first_setup(game.path()));
        std::fs::create_dir_all(game.path().join("BepInEx/plugins/Manual")).unwrap();
        assert!(!is_first_setup(game.path()), "existing mods need the recovery check");
        std::fs::remove_dir_all(game.path().join("BepInEx")).unwrap();
        set_active_profile("Default", game.path()).unwrap();
        assert!(!is_first_setup(game.path()));
    }
    #[test]
    fn missing_disabled_folder_does_not_resurrect_mods() {
        let game = tempfile::tempdir().unwrap();
        let saved = tempfile::tempdir().unwrap();
        std::fs::create_dir(saved.path().join("plugins_disabled")).unwrap();
        std::fs::write(saved.path().join("plugins_disabled/Old.dll"), b"old").unwrap();
        replace_bepinex_dirs(game.path(), saved.path()).unwrap();
        assert!(!saved.path().join("plugins_disabled/Old.dll").exists());
    }
    #[cfg(unix)]
    #[test]
    fn failed_staging_leaves_live_data_intact() {
        let source = tempfile::tempdir().unwrap();
        let live = tempfile::tempdir().unwrap();
        std::fs::create_dir(source.path().join("plugins")).unwrap();
        std::os::unix::fs::symlink("/missing", source.path().join("plugins/Unsafe")).unwrap();
        std::fs::create_dir(live.path().join("plugins")).unwrap();
        std::fs::write(live.path().join("plugins/Original.dll"), b"preserve").unwrap();
        assert!(replace_bepinex_dirs(source.path(), live.path()).is_err());
        assert_eq!(
            std::fs::read(live.path().join("plugins/Original.dll")).unwrap(),
            b"preserve"
        );
    }
}
