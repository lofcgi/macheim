use crate::{
    error::{AppError, AppResult},
    models::InstalledMod,
    services::{
        dependency_resolver, game_detector, mod_installer, profile_manager, thunderstore_client,
    },
    AppState,
};
use std::sync::Mutex;

#[derive(serde::Serialize)]
pub struct ModUpdate {
    pub(crate) full_name: String,
    name: String,
    pub(crate) current_version: String,
    pub(crate) latest_version: String,
}

async fn stage_plan<F, Fut>(
    profile: &crate::models::Profile,
    root: &std::path::Path,
    packages: &[crate::models::ThunderstorePackage],
    plan: Vec<dependency_resolver::ResolvedDependency>,
    download: F,
) -> AppResult<(crate::models::Profile, tempfile::TempDir)>
where
    F: Fn(String) -> Fut,
    Fut: std::future::Future<Output = AppResult<Vec<u8>>>,
{
    let stage = tempfile::tempdir()?;
    let mut staged_profile = profile.clone();
    let mut chosen = Vec::new();
    for dep in &plan {
        let p = packages.iter().find(|p| p.full_name == dep.full_name && p.source == dep.source)
            .ok_or_else(|| AppError::Mod(format!("Missing package {}", dep.full_name)))?;
        let v = p.versions.iter().find(|v| v.version_number == dep.version)
            .ok_or_else(|| AppError::Mod(format!("Missing version {} of {}", dep.version, dep.full_name)))?;
        chosen.push((dep, p, v));
    }
    // A few at a time: a big pack takes minutes one by one.
    use futures_util::StreamExt;
    let urls: Vec<String> = chosen.iter().map(|(_, _, v)| v.download_url.clone()).collect();
    let mut downloads = std::pin::pin!(futures_util::stream::iter(urls).map(&download).buffered(4));
    let named = |dep: &dependency_resolver::ResolvedDependency, e: AppError| match e {
        AppError::Network(e) => AppError::Network(format!("{} {}: {e}", dep.full_name, dep.version)),
        e => AppError::Mod(format!("{} {}: {e}", dep.full_name, dep.version)),
    };
    let archives = tempfile::tempdir()?;
    let archive = |n: usize| archives.path().join(n.to_string());
    for (n, (dep, ..)) in chosen.iter().enumerate() {
        let Some(bytes) = downloads.next().await else { break };
        std::fs::write(archive(n), bytes.map_err(|e| named(dep, e))?)?;
    }
    // Only now, because the downloads can take minutes: mods and settings that the user puts into
    // the game folder meanwhile have to stay.
    profile_manager::replace_bepinex_dirs(&root.join("BepInEx"), &stage.path().join("BepInEx"))?;
    for (n, (dep, p, v)) in chosen.into_iter().enumerate() {
        let bytes = std::fs::read(archive(n))?;
        std::fs::remove_file(archive(n))?;
        let previous = profile.mods.iter().find(|m| m.full_name == dep.full_name);
        let enabled = previous.is_none_or(|m| m.enabled);
        let mut result = mod_installer::stage_package(p, v, &bytes, stage.path(), enabled).map_err(|e| named(dep, e))?;
        result.keep_version = previous.is_some_and(|m| m.keep_version);
        staged_profile.mods.retain(|m| m.full_name != dep.full_name);
        staged_profile.mods.push(result);
    }
    Ok((staged_profile, stage))
}

/// Newer catalog versions, without the mods whose version the user keeps (#22).
pub(crate) fn available_updates(
    mods: &[InstalledMod],
    packages: &[crate::models::ThunderstorePackage],
) -> Vec<ModUpdate> {
    mods.iter()
        .filter_map(|m| {
            if m.keep_version
                || m.version == "0.0.0"
                || m.full_name == "denikson-BepInExPack_Valheim"
            {
                return None;
            }
            let p = thunderstore_client::find_package(packages, &m.full_name)?;
            if p.is_deprecated {
                return None;
            }
            let current = semver::Version::parse(&m.version).ok()?;
            // Betas (Hexium has them) are only for people who already use one.
            let latest = p.versions.iter().find(|v| !current.pre.is_empty() || !v.version_number.contains('-'))?;
            let next = semver::Version::parse(&latest.version_number).ok()?;
            (next > current).then(|| ModUpdate {
                full_name: m.full_name.clone(),
                name: m.name.clone(),
                current_version: m.version.clone(),
                latest_version: latest.version_number.clone(),
            })
        })
        .collect()
}

#[derive(serde::Serialize)]
pub struct UpdateCheck {
    updates: Vec<ModUpdate>,
    /// Mods whose authors go on in the other catalog.
    moved: Vec<crate::services::catalog_selection::Moved>,
    /// Mods that no author looks after any more.
    unsupported: Vec<String>,
}

#[tauri::command]
pub async fn check_mod_updates(
    state: tauri::State<'_, Mutex<AppState>>,
) -> AppResult<UpdateCheck> {
    let _operation = crate::lock_operation(&state)?;
    let name = state
        .lock()
        .map_err(|e| AppError::Mod(e.to_string()))?
        .active_profile
        .clone();
    let profile = profile_manager::load_profile(&name)?;
    let all_packages = thunderstore_client::fetch_all_catalogs(true).await?;
    let packages = crate::services::catalog_selection::select_catalog(&all_packages, &profile.mods, None);
    let updates = available_updates(&profile.mods, &packages);
    let (moved, unsupported) = crate::services::catalog_selection::abandoned(&profile.mods, &all_packages);
    state
        .lock()
        .map_err(|e| AppError::Mod(e.to_string()))?
        .thunderstore_cache = Some(all_packages);
    Ok(UpdateCheck { updates, moved, unsupported })
}

/// Stage the complete profile before replacing any live files. Never delete an
/// installed version just because the replacement download returned HTTP 200.
#[tauri::command]
pub async fn change_mod_version(
    full_name: String,
    version: String,
    source: Option<crate::models::profile::CatalogSource>,
    without_missing: Option<bool>,
    update_outdated: Option<bool>,
    state: tauri::State<'_, Mutex<AppState>>,
) -> AppResult<Vec<InstalledMod>> {
    change_versions(vec![(full_name, version)], None, source, false, without_missing, update_outdated, state).await
}

#[tauri::command]
pub async fn update_mods(
    targets: Vec<(String, String)>,
    profile_name: String,
    // Set when the user agreed to get these mods from the other catalog from now on.
    move_to: Option<crate::models::profile::CatalogSource>,
    without_missing: Option<bool>,
    update_outdated: Option<bool>,
    state: tauri::State<'_, Mutex<AppState>>,
) -> AppResult<Vec<InstalledMod>> {
    change_versions(targets, Some(profile_name), move_to, move_to.is_some(), without_missing, update_outdated, state).await
}

async fn change_versions(
    targets: Vec<(String, String)>,
    expected_profile: Option<String>,
    source: Option<crate::models::profile::CatalogSource>,
    change_source: bool,
    without_missing: Option<bool>,
    update_outdated: Option<bool>,
    state: tauri::State<'_, Mutex<AppState>>,
) -> AppResult<Vec<InstalledMod>> {
    let _operation = crate::lock_operation(&state)?;
    crate::services::launcher::ensure_game_stopped()?;
    if targets.is_empty() {
        return Err(AppError::Mod("No updates selected".into()));
    }
    let (path, name, packages) = {
        let s = state.lock().map_err(|e| AppError::Mod(e.to_string()))?;
        (
            s.game_path
                .clone()
                .ok_or_else(|| AppError::Mod("Game path not set".into()))?,
            s.active_profile.clone(),
            s.thunderstore_cache
                .clone()
                .ok_or_else(|| AppError::Mod("Refresh the catalog first".into()))?,
        )
    };
    let root = game_detector::get_valheim_root(&path);
    if expected_profile
        .as_ref()
        .is_some_and(|expected| expected != &name)
    {
        return Err(AppError::Mod(
            "Profile changed. Check updates again.".into(),
        ));
    }
    let profile = profile_manager::load_profile(&name)?;
    let mut planned = profile.clone();
    if let (true, Some(source)) = (change_source, source) {
        let names: Vec<_> = targets.iter().map(|(id, _)| id.as_str()).collect();
        planned.mods = crate::services::catalog_selection::with_source(&profile.mods, &names, source);
    }
    for (id, version) in &targets {
        crate::services::catalog_selection::validate_target_source(&planned.mods, id, source)?;
        // Only dependencies may fall back to the other catalog, not the mod that was asked for.
        if source.is_some_and(|source| !packages.iter().any(|p| p.full_name == *id && p.source == source && p.versions.iter().any(|v| v.version_number == *version))) {
            return Err(AppError::Mod(format!("{id} is unavailable from the selected source. Refresh the catalog.")));
        }
    }
    let (plan, outdated) = plan_with_updates(&planned, &packages, targets, &[], source)?;
    if !outdated.is_empty() && update_outdated != Some(true) {
        return Err(AppError::OutdatedMods(outdated));
    }
    let plan = plan.checked(without_missing)?;
    let profile = apply_plan(
        &profile,
        &root,
        &plan.packages,
        plan.steps,
        &[],
        |url| async move { thunderstore_client::download_mod_with_retry(&url).await },
        crate::services::launcher::ensure_game_stopped,
    )
    .await?;
    Ok(profile.mods)
}

/// What a mod file on this Mac holds and what installing it would add.
#[derive(serde::Serialize)]
pub struct LocalModPreview {
    #[serde(flatten)]
    file: crate::services::local_mod::LocalMod,
    /// Mods from the catalogs that it needs, with the updates below.
    needs: Vec<dependency_resolver::ResolvedDependency>,
    /// Installed mods that are too old for it, such as `Team-Mod 1.0.0 → 1.2.0`.
    updates: Vec<String>,
    /// Mods that it needs and that no catalog offers any more.
    missing: Vec<String>,
    /// The version of the same mod that it would replace.
    replaces: Option<String>,
}

#[tauri::command]
pub async fn preview_local_mod(
    path: std::path::PathBuf,
    state: tauri::State<'_, Mutex<AppState>>,
) -> AppResult<LocalModPreview> {
    let file = crate::services::local_mod::read(&path)?;
    let name = state.lock().map_err(|e| AppError::Mod(e.to_string()))?.active_profile.clone();
    let profile = profile_manager::load_profile(&name)?;
    let catalogs = thunderstore_client::fetch_all_catalogs(false).await?;
    let (plan, updates) = plan_file(&profile, &catalogs, &file)?;
    let replaces = profile.mods.iter().find(|m| m.full_name == file.full_name).map(|m| m.version.clone());
    Ok(LocalModPreview { file, needs: plan.steps, updates, missing: plan.gaps.missing, replaces })
}

#[tauri::command]
pub async fn install_local_mod(
    path: std::path::PathBuf,
    profile_name: String,
    state: tauri::State<'_, Mutex<AppState>>,
) -> AppResult<Vec<InstalledMod>> {
    let catalogs = thunderstore_client::fetch_all_catalogs(false).await?;
    let _operation = crate::lock_operation(&state)?;
    crate::services::launcher::ensure_game_stopped()?;
    let (game, name) = {
        let s = state.lock().map_err(|e| AppError::Mod(e.to_string()))?;
        (s.game_path.clone().ok_or_else(|| AppError::Mod("Game path not set".into()))?, s.active_profile.clone())
    };
    if name != profile_name {
        return Err(AppError::Mod("Profile changed. Open the file again.".into()));
    }
    let file = crate::services::local_mod::read(&path)?;
    let profile = profile_manager::load_profile(&name)?;
    let (plan, _) = plan_file(&profile, &catalogs, &file)?;
    let profile = apply_plan(
        &profile,
        &game_detector::get_valheim_root(&game),
        &plan.packages,
        plan.steps,
        &[file],
        |url| async move { thunderstore_client::download_mod_with_retry(&url).await },
        crate::services::launcher::ensure_game_stopped,
    )
    .await?;
    Ok(profile.mods)
}

fn plan_file(
    profile: &crate::models::Profile,
    catalogs: &[crate::models::ThunderstorePackage],
    file: &crate::services::local_mod::LocalMod,
) -> AppResult<(Plan, Vec<String>)> {
    let mut with_file = profile.clone();
    with_file.mods.retain(|m| m.full_name != file.full_name);
    with_file.mods.push(file.as_installed());
    plan_with_updates(&with_file, catalogs, vec![], std::slice::from_ref(file), Some(crate::models::profile::CatalogSource::Thunderstore))
}

/// Like `plan_versions`, with updates for installed mods that are too old for the new ones. It names
/// them too, because the window shows them before anything happens.
fn plan_with_updates(
    profile: &crate::models::Profile,
    catalogs: &[crate::models::ThunderstorePackage],
    mut targets: Vec<(String, String)>,
    files: &[crate::services::local_mod::LocalMod],
    preferred: Option<crate::models::profile::CatalogSource>,
) -> AppResult<(Plan, Vec<String>)> {
    use crate::services::catalog_selection::{mend, select_catalog};
    let packages = select_catalog(catalogs, &profile.mods, preferred);
    let (offered, _) = mend(&packages, &profile.mods, &targets);
    let needed: Vec<_> = files.iter().flat_map(|f| f.dependencies.iter().cloned()).collect();
    let raised = dependency_resolver::raise_outdated(&mut targets, &offered, &profile.mods, &needed)
        .map_err(|kept| AppError::Mod(format!("{kept} Allow updates for it in Installed Mods first. Nothing was changed.")))?;
    let plan = plan_versions(profile, catalogs, &targets, files, preferred)?;
    let version = |list: &[(String, String)], id: &String| list.iter().find(|(name, _)| name == id).map(|(_, v)| v.clone()).unwrap_or_default();
    let installed: Vec<_> = profile.mods.iter().map(|m| (m.full_name.clone(), m.version.clone())).collect();
    let outdated = raised.iter().map(|id| format!("{id} {} → {}", version(&installed, id), version(&targets, id))).collect();
    Ok((plan, outdated))
}

pub(crate) struct Plan {
    /// The catalogs as they are, to check the downloads against.
    pub packages: Vec<crate::models::ThunderstorePackage>,
    pub steps: Vec<dependency_resolver::ResolvedDependency>,
    pub gaps: crate::services::catalog_selection::Gaps,
}

impl Plan {
    /// Mods that are no longer offered only stay out when the user agreed to that.
    fn checked(self, without_missing: Option<bool>) -> AppResult<Self> {
        if self.gaps.missing.is_empty() || without_missing == Some(true) {
            return Ok(self);
        }
        Err(AppError::MissingDependencies(self.gaps.missing))
    }
}

/// What installing or changing `targets` in this profile would download. Changes nothing.
/// `preferred` is the catalog for mods that both offer and that are not installed yet.
pub(crate) fn plan_versions(
    profile: &crate::models::Profile,
    catalogs: &[crate::models::ThunderstorePackage],
    targets: &[(String, String)],
    files: &[crate::services::local_mod::LocalMod],
    preferred: Option<crate::models::profile::CatalogSource>,
) -> AppResult<Plan> {
    for (id, _) in targets {
        profile_manager::validate_name(id)?;
        if id == "denikson-BepInExPack_Valheim" {
            return Err(AppError::Mod(
                "Use the BepInEx installer in setup; the loader is not a regular plugin.".into(),
            ));
        }
        crate::services::catalog_selection::validate_target_source(&profile.mods, id, None)?;
    }
    use crate::services::catalog_selection::{mend, select_catalog, Offered};
    let packages = select_catalog(catalogs, &profile.mods, preferred);
    let (mended, mods) = mend(&packages, &profile.mods, targets);
    let steps = dependency_resolver::resolve_plan(targets, &mended, &mods)?;
    let needed = steps.iter().filter_map(|step| {
        packages.iter().filter(|p| p.full_name == step.full_name && p.source == step.source)
            .flat_map(|p| &p.versions).find(|v| v.version_number == step.version)
    }).flat_map(|v| v.dependencies.iter().map(|d| &**d)).chain(files.iter().flat_map(|f| f.dependencies.iter().map(|d| &**d)));
    let gaps = Offered::new(&packages, &profile.mods).gaps(needed);
    Ok(Plan { packages, steps, gaps })
}

/// Download and stage a plan, add mods from files, then replace the files in `root` (the folder that holds this
/// profile's `BepInEx`) and save the profile. `ready` runs again right before the replacement.
pub(crate) async fn apply_plan<F, Fut>(
    original: &crate::models::Profile,
    root: &std::path::Path,
    packages: &[crate::models::ThunderstorePackage],
    plan: Vec<dependency_resolver::ResolvedDependency>,
    files: &[crate::services::local_mod::LocalMod],
    download: F,
    ready: impl Fn() -> AppResult<()>,
) -> AppResult<crate::models::Profile>
where
    F: Fn(String) -> Fut,
    Fut: std::future::Future<Output = AppResult<Vec<u8>>>,
{
    let (mut profile, stage) = stage_plan(original, root, packages, plan, download).await?;
    for file in files {
        let installed = crate::services::local_mod::stage(file, stage.path())?;
        profile.mods.retain(|m| m.full_name != file.full_name);
        profile.mods.push(installed);
    }
    ready()?;
    let recovery = tempfile::Builder::new()
        .prefix(".macheim-update-recovery-")
        .tempdir_in(root)?;
    profile_manager::replace_bepinex_dirs(&root.join("BepInEx"), &recovery.path().join("BepInEx"))?;
    std::fs::write(
        recovery.path().join("profile.json"),
        serde_json::to_vec_pretty(original)?,
    )?;
    profile_manager::replace_bepinex_dirs(&stage.path().join("BepInEx"), &root.join("BepInEx"))?;
    profile.touch();
    if let Err(error) = profile_manager::save_profile(&profile) {
        if let Err(rollback) = profile_manager::replace_bepinex_dirs(
            &recovery.path().join("BepInEx"),
            &root.join("BepInEx"),
        ) {
            let retained = recovery.keep();
            return Err(AppError::Mod(format!(
                "{error}; rollback failed: {rollback}. Recovery retained at {}",
                retained.display()
            )));
        }
        return Err(error);
    }
    Ok(profile)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::mod_installer::stage_package;
    use std::io::Write;
    #[test]
    fn the_window_knows_the_sentences_it_asks_about() {
        // src/lib/tauri.ts looks for it, and src/lib/tauri.test.ts has the same text.
        let error = AppError::MissingDependencies(vec!["Team-Gone 1.0.0".into(), "Team-Lost 2.0.0".into()]);
        let tests = include_str!("../../../src/lib/tauri.test.ts");
        assert!(tests.contains(&error.to_string()));
        let error = AppError::OutdatedMods(vec!["Team-Old 1.0.0 → 2.0.0".into(), "Team-Older 0.9.0 → 1.1.0".into()]);
        assert!(tests.contains(&error.to_string()));
    }
    /// Run with HOME set to a folder where Macheim saved the lists of both catalogs.
    #[test]
    #[ignore = "plans every package of the saved catalogs"]
    fn every_package_can_be_planned_or_says_why() {
        use crate::models::profile::CatalogSource::{Hexium, Thunderstore};
        use crate::services::catalog_selection::{mend, select_catalog, Offered};
        let (catalogs, _) = thunderstore_client::saved_catalogs().expect("no saved lists");
        for source in [Thunderstore, Hexium] {
            let packages = select_catalog(&catalogs, &[], Some(source));
            let started = std::time::Instant::now();
            let everything: Vec<_> = packages.iter().map(|p| (p.full_name.clone(), String::new())).collect();
            let (mended, _) = mend(&packages, &[], &everything);
            let took = started.elapsed();
            let offered = Offered::new(&packages, &[]);
            let listed: Vec<_> = catalogs.iter().filter(|p| p.source == source).collect();
            let outcomes: Vec<(String, u64)> = std::thread::scope(|scope| {
                let part = |list: &[&crate::models::ThunderstorePackage]| list.iter().map(|p| {
                    let targets = [(p.full_name.clone(), p.versions[0].version_number.clone())];
                    let before = dependency_resolver::resolve_plan(&targets, &packages, &[]).is_ok();
                    let after = match dependency_resolver::resolve_plan(&targets, &mended, &[]) {
                        Err(e) => e.to_string().split_whitespace().take(5).collect::<Vec<_>>().join(" ") + " " + &p.full_name,
                        Ok(steps) => {
                            let needed = steps.iter().filter_map(|s| packages.iter().filter(|p| p.full_name == s.full_name && p.source == s.source)
                                .flat_map(|p| &p.versions).find(|v| v.version_number == s.version)).flat_map(|v| v.dependencies.iter().map(|d| &**d));
                            let gaps = offered.gaps(needed);
                            if !gaps.missing.is_empty() { "asks to go on without a mod".into() } else if !gaps.replaced.is_empty() { "uses a newer version".into() } else { "as written".into() }
                        }
                    };
                    (format!("{} -> {after}", if before { "worked" } else { "refused" }), p.versions.iter().map(|v| v.downloads as u64).sum())
                }).collect::<Vec<_>>();
                let handles: Vec<_> = listed.chunks(listed.len() / 10 + 1).map(|chunk| scope.spawn(move || part(chunk))).collect();
                handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
            });
            let mut counts = std::collections::BTreeMap::<_, (usize, u64)>::new();
            for (outcome, downloads) in outcomes {
                let entry = counts.entry(outcome).or_default();
                entry.0 += 1;
                entry.1 += downloads;
            }
            println!("{source:?}: {} packages, repaired in {took:?}", listed.len());
            counts.iter().for_each(|(outcome, (n, downloads))| println!("  {n:6} ({downloads} downloads) {outcome}"));
        }
    }
    #[tokio::test]
    async fn mixed_install_stages_both_origins_and_single_shared_dependency() {
        use crate::models::profile::CatalogSource::{Hexium, Thunderstore};
        let mut a = package();
        a.source = Hexium;
        a.versions[0].dependencies = vec!["Team-Other-2.0.0".into(), "denikson-BepInExPack_Valheim-5.4.2351".into()];
        let mut b = package();
        b.source = Thunderstore; b.name = "Other".into(); b.full_name = "Team-Other".into();
        b.versions[0].dependencies = vec!["denikson-BepInExPack_Valheim-5.4.2351".into()];
        b.versions[0].download_url = "other".into();
        let profile = crate::models::Profile::new("Mixed".into(), "".into());
        let packages = crate::services::catalog_selection::select_catalog(&[a,b], &[], Some(Hexium));
        let plan = dependency_resolver::resolve_plan(&[("Team-Mod".into(), "2.0.0".into())], &packages, &[]).unwrap();
        assert_eq!(plan.len(), 2);
        let root = tempfile::tempdir().unwrap();
        let (installed, stage) = stage_plan(&profile, root.path(), &packages, plan, |url| async move { Ok(archive(if url == "other" { "Other" } else { "Mod" })) }).await.unwrap();
        assert_eq!(installed.mods.len(), 2);
        assert_eq!(installed.mods[0].source, Some(Thunderstore));
        assert_eq!(installed.mods[1].source, Some(Hexium));
        assert!(stage.path().join("BepInEx/plugins/Team-Other/new.dll").exists());
        assert!(stage.path().join("BepInEx/plugins/Team-Mod/new.dll").exists());
        assert!(!root.path().join("BepInEx").exists());
        let mut conflict = installed.mods.clone(); conflict[0].version = "1.0.0".into();
        assert!(dependency_resolver::resolve_plan(&[("Team-Mod".into(), "2.0.0".into())], &packages, &conflict).is_err());
    }
    fn package() -> crate::models::ThunderstorePackage {
        serde_json::from_value(serde_json::json!({"name":"Mod","owner":"Team","full_name":"Team-Mod","package_url":"","date_updated":"","is_deprecated":false,"rating_score":0,
          "versions":[{"name":"Mod","full_name":"Team-Mod-2.0.0","version_number":"2.0.0","dependencies":[],"download_url":"","downloads":0,"description":"","icon":"","date_created":""}]})).unwrap()
    }
    fn archive(name: &str) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("manifest.json", options).unwrap();
        zip.write_all(
            format!(
                r#"{{"name":"{name}","version_number":"2.0.0","description":"","dependencies":[]}}"#
            )
            .as_bytes(),
        )
        .unwrap();
        zip.start_file("plugins/new.dll", options).unwrap();
        zip.write_all(b"new").unwrap();
        zip.finish().unwrap().into_inner()
    }
    #[tokio::test]
    async fn second_download_failure_leaves_live_profile_and_files_untouched() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("BepInEx/plugins/Team-Mod");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("old.dll"), b"original").unwrap();
        let mut a = package();
        a.versions[0].download_url = "first".into();
        let mut b = package();
        b.name = "Other".into();
        b.full_name = "Team-Other".into();
        b.versions[0].download_url = "second".into();
        let packages = vec![a, b];
        let profile = crate::models::Profile::new("Test".into(), "".into());
        let before = serde_json::to_vec(&profile).unwrap();
        for bad_zip in [false, true] {
            let plan = dependency_resolver::resolve_plan(
                &[
                    ("Team-Mod".into(), "2.0.0".into()),
                    ("Team-Other".into(), "2.0.0".into()),
                ],
                &packages,
                &[],
            )
            .unwrap();
            let result = stage_plan(&profile, root.path(), &packages, plan, |url| async move {
                if url == "first" {
                    Ok(archive("Mod"))
                } else if bad_zip {
                    Ok(b"<html>blocked</html>".to_vec())
                } else {
                    Err(AppError::Network("simulated blocked download".into()))
                }
            })
            .await;
            assert!(result.is_err());
            assert_eq!(std::fs::read(folder.join("old.dll")).unwrap(), b"original");
            assert!(!folder.join("new.dll").exists());
            assert_eq!(serde_json::to_vec(&profile).unwrap(), before);
        }
    }
    #[tokio::test]
    async fn what_the_user_adds_to_the_game_folder_during_the_download_stays() {
        let root = tempfile::tempdir().unwrap();
        let game = root.path().join("BepInEx");
        std::fs::create_dir_all(game.join("config")).unwrap();
        std::fs::write(game.join("config/a.cfg"), "Speed = 1").unwrap();
        let packages = vec![package()];
        let profile = crate::models::Profile::new("Test".into(), "".into());
        let plan = dependency_resolver::resolve_plan(&[("Team-Mod".into(), "2.0.0".into())], &packages, &[]).unwrap();
        let (_, stage) = stage_plan(&profile, root.path(), &packages, plan, |_| async {
            std::fs::create_dir_all(game.join("plugins/ByHand")).unwrap();
            std::fs::write(game.join("plugins/ByHand/hand.dll"), "hand").unwrap();
            std::fs::write(game.join("config/a.cfg"), "Speed = 2").unwrap();
            Ok(archive("Mod"))
        }).await.unwrap();
        let next = stage.path().join("BepInEx");
        assert!(next.join("plugins/Team-Mod/new.dll").exists());
        assert_eq!(std::fs::read_to_string(next.join("plugins/ByHand/hand.dll")).unwrap(), "hand");
        assert_eq!(std::fs::read_to_string(next.join("config/a.cfg")).unwrap(), "Speed = 2");
    }
    #[test]
    fn mismatched_manifest_dependencies_are_rejected_before_removal() {
        let root = tempfile::tempdir().unwrap();
        let p = package();
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        zip.start_file("manifest.json", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(br#"{"name":"Mod","version_number":"2.0.0","description":"","dependencies":["Team-Missing-1.0.0"]}"#).unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        assert!(stage_package(&p, &p.versions[0], &bytes, root.path(), true).is_err());
    }
    #[test]
    fn catalog_can_add_requirements_to_upstream_manifest() {
        let root = tempfile::tempdir().unwrap();
        let mut p = package();
        p.versions[0].dependencies = vec!["denikson-BepInExPack_Valheim-5.4.2351".into()];
        assert!(stage_package(&p, &p.versions[0], &archive("Mod"), root.path(), true).is_ok());
    }
    #[test]
    fn manifest_with_utf8_bom_is_accepted() {
        // Issue #25: Thunderstore archives such as ASharpPen-Drop_That 3.1.6 and Jotunn 2.30.2 ship a BOM.
        let root = tempfile::tempdir().unwrap();
        let p = package();
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("manifest.json", options).unwrap();
        zip.write_all(b"\xEF\xBB\xBF{\r\n\"name\":\"Mod\",\"version_number\":\"2.0.0\",\"description\":\"\",\"dependencies\":[]}").unwrap();
        zip.start_file("plugins/new.dll", options).unwrap();
        zip.write_all(b"new").unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        stage_package(&p, &p.versions[0], &bytes, root.path(), true).unwrap();
        assert!(root.path().join("BepInEx/plugins/Team-Mod/new.dll").exists());
    }
    #[test]
    fn invalid_download_does_not_remove_old_files() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("BepInEx/plugins/Team-Mod");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("old.dll"), b"original").unwrap();
        let p = package();
        assert!(stage_package(
            &p,
            &p.versions[0],
            b"<html>blocked</html>",
            root.path(),
            true
        )
        .is_err());
        assert_eq!(std::fs::read(folder.join("old.dll")).unwrap(), b"original");
    }
    #[tokio::test]
    async fn a_kept_version_is_not_offered_and_survives_an_explicit_version_change() {
        let mut p = package();
        let mut old = p.versions[0].clone();
        old.version_number = "1.0.0".into();
        p.versions.push(old);
        let packages = [p];
        let mut profile = crate::models::Profile::new("Test".into(), "".into());
        profile.mods = vec![serde_json::from_value(serde_json::json!({"source":"thunderstore","full_name":"Team-Mod","author":"Team","name":"Mod","version":"1.0.0","description":"","enabled":true,"dependencies":[],"installed_at":""})).unwrap()];
        let offered = available_updates(&profile.mods, &packages);
        assert_eq!((offered.len(), offered[0].latest_version.as_str()), (1, "2.0.0"));
        // A beta is offered only to those who use one.
        let mut with_beta = packages.clone();
        with_beta[0].versions.insert(0, with_beta[0].versions[0].clone());
        with_beta[0].versions[0].version_number = "2.1.0-beta.2".into();
        assert_eq!(available_updates(&profile.mods, &with_beta)[0].latest_version, "2.0.0");
        profile.mods[0].version = "2.1.0-beta.1".into();
        assert_eq!(available_updates(&profile.mods, &with_beta)[0].latest_version, "2.1.0-beta.2");
        profile.mods[0].version = "1.0.0".into();
        profile.mods[0].keep_version = true;
        assert!(available_updates(&profile.mods, &packages).is_empty());

        let root = tempfile::tempdir().unwrap();
        let plan = dependency_resolver::resolve_plan(&[("Team-Mod".into(), "2.0.0".into())], &packages, &profile.mods).unwrap();
        let (next, _stage) = stage_plan(&profile, root.path(), &packages, plan, |_| async { Ok(archive("Mod")) }).await.unwrap();
        assert_eq!((next.mods[0].version.as_str(), next.mods[0].keep_version), ("2.0.0", true));
    }
    #[test]
    fn staged_update_preserves_config_disabled_state_and_unrelated_mods() {
        let root = tempfile::tempdir().unwrap();
        for folder in ["plugins/Manual", "plugins_disabled/Team-Mod", "config"] {
            std::fs::create_dir_all(root.path().join("BepInEx").join(folder)).unwrap();
        }
        std::fs::write(
            root.path().join("BepInEx/plugins/Manual/manual.dll"),
            b"manual",
        )
        .unwrap();
        std::fs::write(
            root.path()
                .join("BepInEx/plugins_disabled/Team-Mod/old.dll"),
            b"old",
        )
        .unwrap();
        std::fs::write(
            root.path().join("BepInEx/config/custom.cfg"),
            b"user values",
        )
        .unwrap();
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for (name, data) in [
            (
                "manifest.json",
                r#"{"name":"Mod","version_number":"2.0.0","description":"","dependencies":[]}"#,
            ),
            ("plugins/new.dll", "new"),
            ("config/custom.cfg", "defaults"),
        ] {
            zip.start_file(name, options).unwrap();
            zip.write_all(data.as_bytes()).unwrap();
        }
        let bytes = zip.finish().unwrap().into_inner();
        let p = package();
        assert!(
            !stage_package(&p, &p.versions[0], &bytes, root.path(), false)
                .unwrap()
                .enabled
        );
        assert!(!root
            .path()
            .join("BepInEx/plugins_disabled/Team-Mod/old.dll")
            .exists());
        assert!(root
            .path()
            .join("BepInEx/plugins_disabled/Team-Mod/new.dll")
            .exists());
        assert!(root
            .path()
            .join("BepInEx/plugins/Manual/manual.dll")
            .exists());
        assert_eq!(
            std::fs::read(root.path().join("BepInEx/config/custom.cfg")).unwrap(),
            b"user values"
        );
    }
    #[tokio::test]
    #[ignore = "downloads a public Hexium package to an isolated temporary directory; never runs it"]
    async fn live_hexium_package_stages_without_touching_game() {
        let packages =
            thunderstore_client::fetch_catalog(crate::models::profile::CatalogSource::Hexium, true)
                .await
                .unwrap();
        let p = thunderstore_client::find_package(&packages, "ValheimModding-Jotunn").unwrap();
        let v = &p.versions[0];
        let bytes = thunderstore_client::download_mod(&v.download_url)
            .await
            .unwrap();
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
        let mut raw = Vec::new();
        std::io::Read::read_to_end(&mut archive.by_name("manifest.json").unwrap(), &mut raw).unwrap();
        let manifest = crate::models::manifest::Manifest::from_slice(&raw).unwrap();
        println!(
            "Catalog dependencies: {:?}; archive dependencies: {:?}",
            v.dependencies, manifest.dependencies
        );
        let root = tempfile::tempdir().unwrap();
        let installed = mod_installer::stage_package(p, v, &bytes, root.path(), false).unwrap();
        assert!(!installed.enabled);
        assert!(root
            .path()
            .join("BepInEx/plugins_disabled/ValheimModding-Jotunn")
            .is_dir());
        println!(
            "Staged {} {} in a temporary directory only",
            p.full_name, v.version_number
        );
    }

    #[tokio::test]
    #[ignore = "downloads both catalogs and two public packages into isolated staging; never executes mods"]
    async fn live_mixed_catalog_staging() {
        use crate::models::profile::CatalogSource::{Hexium, Thunderstore};
        let all = thunderstore_client::fetch_all_catalogs(true).await.unwrap();
        println!("Mixed catalog: {} Thunderstore, {} Hexium", all.iter().filter(|p| p.source == Thunderstore).count(), all.iter().filter(|p| p.source == Hexium).count());
        for p in all.iter().filter(|p| p.name.to_lowercase().contains("transmog")) {
            println!("Transmog listing: {} {:?} {}", p.full_name, p.source, p.versions[0].version_number);
        }
        let root = tempfile::tempdir().unwrap();
        let mut profile = crate::models::Profile::new("LiveMixedQA".into(), "".into());
        for (name, source) in [("ValheimModding-Jotunn", Hexium), ("Alpus-Transmog", Thunderstore)] {
            let p = all.iter().find(|p| p.full_name == name && p.source == source).expect("live QA package exists");
            let selected = crate::services::catalog_selection::select_catalog(&all, &profile.mods, Some(source));
            let plan = dependency_resolver::resolve_plan(&[(name.into(), p.versions[0].version_number.clone())], &selected, &profile.mods).unwrap();
            let (next, stage) = stage_plan(&profile, root.path(), &selected, plan, |url| async move { thunderstore_client::download_mod(&url).await }).await.unwrap();
            profile_manager::replace_bepinex_dirs(&stage.path().join("BepInEx"), &root.path().join("BepInEx")).unwrap();
            profile = next;
            println!("Staged {name} from {source:?} into temporary mixed profile");
        }
        assert!(profile.mods.iter().any(|m| m.source == Some(Hexium)));
        assert!(profile.mods.iter().any(|m| m.source == Some(Thunderstore)));
        let roundtrip: crate::models::Profile = serde_json::from_slice(&serde_json::to_vec(&profile).unwrap()).unwrap();
        assert_eq!(roundtrip.mods.len(), profile.mods.len());
    }
}
