use std::sync::Mutex;

use tracing::{info, warn};

use crate::error::{AppError, AppResult};
use crate::services::bepinex_installer::{self, BepInExStatus};
use crate::services::game_detector;
use crate::services::profile_manager;
use crate::services::thunderstore_client;
use crate::AppState;

/// Install BepInEx to the Valheim directory.
#[tauri::command]
pub async fn install_bepinex(state: tauri::State<'_, Mutex<AppState>>) -> AppResult<BepInExStatus> {
    info!("Command: install_bepinex");
    let _operation = crate::lock_operation(&state)?;
    crate::services::launcher::ensure_game_stopped()?;

    let game_path = {
        let s = state
            .lock()
            .map_err(|e| AppError::BepInEx(format!("Failed to lock state: {}", e)))?;
        s.game_path
            .clone()
            .ok_or_else(|| AppError::BepInEx("Game path not set. Detect game first.".to_string()))?
    };

    // The shared loader is independent of browsing filters and duplicate catalogs.
    let packages = vec![thunderstore_client::fetch_bepinex_package().await?];

    let game_root = game_detector::prepare_valheim_root(&game_path)?;
    let first_setup = profile_manager::is_first_setup(&game_root);

    bepinex_installer::install_bepinex(&game_root, &packages)
        .await
        .map_err(|e| game_detector::explain_app_store_access(&game_path, e))?;

    let status = bepinex_installer::check_bepinex_status(&game_root);

    // Update state
    let mut s = state
        .lock()
        .map_err(|e| AppError::BepInEx(format!("Failed to lock state: {}", e)))?;
    s.bepinex_installed = status.installed;

    // Remember the profile that this session's mods go to. Without this the next start can't
    // tell which profile they belong to (#37).
    if first_setup && profile_manager::load_profile(&s.active_profile).is_ok_and(|p| p.mods.is_empty()) {
        if let Err(e) = profile_manager::set_active_profile(&s.active_profile, &game_root) {
            warn!("Could not record the active profile after setup: {e}");
        }
    }

    Ok(status)
}

/// Get current BepInEx installation status.
#[tauri::command]
pub async fn get_bepinex_status(
    state: tauri::State<'_, Mutex<AppState>>,
) -> AppResult<BepInExStatus> {
    let state = state
        .lock()
        .map_err(|e| AppError::BepInEx(format!("Failed to lock state: {}", e)))?;

    let game_path = state
        .game_path
        .as_ref()
        .ok_or_else(|| AppError::BepInEx("Game path not set".to_string()))?;

    let game_root = game_detector::get_valheim_root(game_path);
    Ok(bepinex_installer::check_bepinex_status(&game_root))
}

/// Uninstall BepInEx from the Valheim directory.
#[tauri::command]
pub async fn uninstall_bepinex(
    state: tauri::State<'_, Mutex<AppState>>,
) -> AppResult<BepInExStatus> {
    info!("Command: uninstall_bepinex");
    let _operation = crate::lock_operation(&state)?;
    crate::services::launcher::ensure_game_stopped()?;

    let game_path = {
        let state = state
            .lock()
            .map_err(|e| AppError::BepInEx(format!("Failed to lock state: {}", e)))?;
        state
            .game_path
            .clone()
            .ok_or_else(|| AppError::BepInEx("Game path not set".to_string()))?
    };

    let game_root = game_detector::get_valheim_root(&game_path);
    bepinex_installer::uninstall_bepinex(&game_root)?;

    let status = bepinex_installer::check_bepinex_status(&game_root);

    let mut state = state
        .lock()
        .map_err(|e| AppError::BepInEx(format!("Failed to lock state: {}", e)))?;
    state.bepinex_installed = status.installed;

    Ok(status)
}
