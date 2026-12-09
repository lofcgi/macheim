use std::sync::Mutex;

use tracing::info;

use crate::error::{AppError, AppResult};
use crate::services::{game_detector, launcher};
use crate::AppState;

/// Launch Valheim with BepInEx (modded). `native` runs the Apple Silicon build without
/// Rosetta; otherwise the Intel build runs through Rosetta.
#[tauri::command]
pub async fn launch_modded(
    native: Option<bool>,
    state: tauri::State<'_, Mutex<AppState>>,
) -> AppResult<()> {
    let native = native.unwrap_or(false);
    info!("Command: launch_modded(native: {native})");
    let _operation = crate::lock_operation(&state)?;
    launcher::ensure_game_stopped()?;

    let game_path = {
        let state = state
            .lock()
            .map_err(|e| AppError::GameNotFound(format!("Failed to lock state: {}", e)))?;
        state
            .game_path
            .clone()
            .ok_or_else(|| AppError::GameNotFound("Game path not set".to_string()))?
    };

    let game_root = game_detector::get_valheim_root(&game_path);
    let name = state
        .lock()
        .map_err(|e| AppError::Profile(e.to_string()))?
        .active_profile
        .clone();
    let profile = crate::services::profile_manager::load_profile(&name)?;
    crate::services::compatibility::reconcile(&profile, &game_root)?;
    launcher::launch_modded(&game_path, &game_root, native)
}

/// Whether to offer the native (no Rosetta) launch: only Apple Silicon has one.
#[tauri::command]
pub async fn native_launch_available() -> AppResult<bool> {
    Ok(launcher::is_apple_silicon())
}

/// Launch Valheim vanilla (via Steam, no mods).
#[tauri::command]
pub async fn launch_vanilla(state: tauri::State<'_, Mutex<AppState>>) -> AppResult<()> {
    info!("Command: launch_vanilla");
    let game_path = state
        .lock()
        .map_err(|e| AppError::GameNotFound(format!("Failed to lock state: {}", e)))?
        .game_path
        .clone();
    launcher::launch_vanilla(game_path.as_deref())
}
