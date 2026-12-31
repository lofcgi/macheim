use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tracing::info;

use crate::error::{AppError, AppResult};
use crate::models::Profile;
use crate::services::profile_share::{self, ExportPreview, ImportPreview, ImportResult};
use crate::services::{game_detector, profile_manager, thunderstore_client};
use crate::AppState;

/// List all profiles.
#[tauri::command]
pub async fn list_profiles(_state: tauri::State<'_, Mutex<AppState>>) -> AppResult<Vec<Profile>> {
    let profiles = profile_manager::list_profiles()?;
    Ok(profiles)
}

/// Create a new profile.
#[tauri::command]
pub async fn create_profile(
    name: String,
    description: Option<String>,
    catalog_source: Option<crate::models::profile::CatalogSource>,
    _state: tauri::State<'_, Mutex<AppState>>,
) -> AppResult<Profile> {
    info!("Command: create_profile({})", name);

    let desc = description.unwrap_or_default();
    let mut profile = profile_manager::create_profile(&name, &desc)?;
    profile.catalog_source = catalog_source.unwrap_or_default();
    profile_manager::save_profile(&profile)?;
    Ok(profile)
}

/// Switch to a different profile.
#[tauri::command]
pub async fn switch_profile(
    name: String,
    state: tauri::State<'_, Mutex<AppState>>,
) -> AppResult<Profile> {
    info!("Command: switch_profile({})", name);
    let _operation = crate::lock_operation(&state)?;
    crate::services::launcher::ensure_game_stopped()?;
    profile_manager::load_profile(&name)?;
    let current_profile = state
        .lock()
        .map_err(|e| AppError::Profile(e.to_string()))?
        .active_profile
        .clone();
    if current_profile == name {
        return profile_manager::load_profile(&name);
    }

    let game_path = {
        let state = state
            .lock()
            .map_err(|e| AppError::Profile(format!("Failed to lock state: {}", e)))?;
        state.game_path.clone()
    };

    if let Some(game_path) = &game_path {
        let game_root = game_detector::get_valheim_root(game_path);

        // Neither the outgoing nor the incoming profile should keep the retired item patch.
        crate::services::compatibility::remove_retired_patch(&game_root);
        // Save current profile state first
        {
            let state = state
                .lock()
                .map_err(|e| AppError::Profile(format!("Failed to lock state: {}", e)))?;
            let current_profile = state.active_profile.clone();
            profile_manager::save_game_state_to_profile(&current_profile, &game_root)?;
        }

        // Switch to new profile
        profile_manager::switch_profile(&name, &game_root)?;
        crate::services::compatibility::remove_retired_patch(&game_root);
        if let Err(error) = profile_manager::set_active_profile(&name, &game_root) {
            profile_manager::switch_profile(&current_profile, &game_root)?;
            profile_manager::set_active_profile(&current_profile, &game_root)?;
            return Err(error);
        }
    }

    let profile = profile_manager::load_profile(&name)?;

    // Update state
    let mut state = state
        .lock()
        .map_err(|e| AppError::Profile(format!("Failed to lock state: {}", e)))?;
    state.active_profile = name;
    state.thunderstore_cache = None;
    state.cache_updated_at = None;

    Ok(profile)
}

/// Delete a profile.
#[tauri::command]
pub async fn delete_profile(
    name: String,
    state: tauri::State<'_, Mutex<AppState>>,
) -> AppResult<()> {
    info!("Command: delete_profile({})", name);

    {
        let state = state
            .lock()
            .map_err(|e| AppError::Profile(format!("Failed to lock state: {}", e)))?;
        if state.active_profile == name {
            return Err(AppError::Profile(
                "Cannot delete the currently active profile. Switch to another profile first."
                    .to_string(),
            ));
        }
    }

    profile_manager::delete_profile(&name)?;
    Ok(())
}

/// Clone a profile.
#[tauri::command]
pub async fn clone_profile(
    source_name: String,
    new_name: String,
    _state: tauri::State<'_, Mutex<AppState>>,
) -> AppResult<Profile> {
    info!("Command: clone_profile({} -> {})", source_name, new_name);
    let profile = profile_manager::clone_profile(&source_name, &new_name)?;
    Ok(profile)
}

/// The mods and settings that sharing this profile would put in the file.
#[tauri::command]
pub async fn preview_profile_export(
    name: String,
    state: tauri::State<'_, Mutex<AppState>>,
) -> AppResult<ExportPreview> {
    let profile = profile_manager::load_profile(&name)?;
    profile_share::preview_export(&profile, &bepinex_of(&name, &state)?)
}

/// Save a profile as a file for other people, with only the settings the user ticked.
#[tauri::command]
pub async fn export_profile(
    name: String,
    path: PathBuf,
    files: Vec<String>,
    state: tauri::State<'_, Mutex<AppState>>,
) -> AppResult<()> {
    info!("Command: export_profile({name}, {} settings files)", files.len());
    let _operation = crate::lock_operation(&state)?;
    let profile = profile_manager::load_profile(&name)?;
    profile_share::export(&profile, &bepinex_of(&name, &state)?, &files, &path)
}

/// The active profile lives in the game folder until the next switch.
fn bepinex_of(name: &str, state: &Mutex<AppState>) -> AppResult<PathBuf> {
    let state = state.lock().map_err(|e| AppError::Profile(e.to_string()))?;
    Ok(match &state.game_path {
        Some(path) if state.active_profile == name => {
            game_detector::get_valheim_root(path).join("BepInEx")
        }
        _ => profile_manager::get_profile_dir(name).join("BepInEx"),
    })
}

/// Read a shared file or profile code and show what importing it would do. Changes nothing.
#[tauri::command]
pub async fn preview_profile_import(
    path: Option<PathBuf>,
    code: Option<String>,
    state: tauri::State<'_, Mutex<AppState>>,
) -> AppResult<ImportPreview> {
    info!("Command: preview_profile_import");
    let shared = match (path, code) {
        (Some(path), None) => profile_share::read_file(&path)?,
        (None, Some(code)) => {
            profile_share::read_code_body(&thunderstore_client::fetch_profile_code(code.trim()).await?)?
        }
        _ => return Err(AppError::Profile("Choose a file or enter a code.".into())),
    };
    let profiles = profile_manager::get_profiles_dir();
    let mut packages = thunderstore_client::fetch_all_catalogs(false).await?;
    if !profile_share::preview_import(&shared, 0, &packages, &profiles).unavailable.is_empty() {
        // The saved catalog can be older than a mod that was just published.
        packages = thunderstore_client::fetch_all_catalogs(true).await?;
    }
    let mut state = state.lock().map_err(|e| AppError::Profile(e.to_string()))?;
    let id = state.shared_profile.as_ref().map_or(1, |(id, _)| id.wrapping_add(1));
    let preview = profile_share::preview_import(&shared, id, &packages, &profiles);
    state.shared_profile = Some((id, Arc::new(shared)));
    state.thunderstore_cache = Some(packages);
    Ok(preview)
}

/// Create a new profile from the previewed file. The active profile and the game stay as they are.
#[tauri::command]
pub async fn import_profile(
    id: u32,
    name: String,
    with_configs: bool,
    state: tauri::State<'_, Mutex<AppState>>,
    app: tauri::AppHandle,
) -> AppResult<ImportResult> {
    info!("Command: import_profile({name}, settings={with_configs})");
    let _operation = crate::lock_operation(&state)?;
    let (shared, packages) = {
        let state = state.lock().map_err(|e| AppError::Profile(e.to_string()))?;
        let shared = state.shared_profile.as_ref().filter(|(shown, _)| *shown == id);
        match (shared, &state.thunderstore_cache) {
            (Some((_, shared)), Some(packages)) => (shared.clone(), packages.clone()),
            _ => return Err(AppError::Profile("Open the shared file again.".into())),
        }
    };
    let progress = |current: usize, total: usize, mod_name: &str| {
        super::mods::emit_progress(&app, "installing", mod_name, current, total, 0, None, "Installing shared profile");
    };
    let result = profile_share::import(
        &shared,
        name.trim(),
        with_configs,
        &packages,
        &profile_manager::get_profiles_dir(),
        |url| async move { thunderstore_client::download_mod_with_retry(&url).await },
        progress,
    )
    .await;
    let stage = if result.is_ok() { "done" } else { "failed" };
    super::mods::emit_progress(&app, stage, "", 0, 0, 0, None, "Profile imported");
    if result.is_ok() {
        cancel_profile_import(id, state).await?;
    }
    result
}

/// Forget the previewed file.
#[tauri::command]
pub async fn cancel_profile_import(
    id: u32,
    state: tauri::State<'_, Mutex<AppState>>,
) -> AppResult<()> {
    let mut state = state.lock().map_err(|e| AppError::Profile(e.to_string()))?;
    if state.shared_profile.as_ref().is_some_and(|(shown, _)| *shown == id) {
        state.shared_profile = None;
    }
    Ok(())
}

/// Get the currently active profile name.
#[tauri::command]
pub async fn get_active_profile(state: tauri::State<'_, Mutex<AppState>>) -> AppResult<String> {
    let state = state
        .lock()
        .map_err(|e| AppError::Profile(format!("Failed to lock state: {}", e)))?;
    Ok(state.active_profile.clone())
}
