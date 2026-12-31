use std::sync::Mutex;

use tracing::info;

use crate::error::{AppError, AppResult};
use crate::services::{game_detector, launcher};
use crate::AppState;

/// Launch Valheim with BepInEx (modded). `native` true runs the Apple Silicon build without
/// Rosetta, false the Intel build through Rosetta. Without it, the game runs without Rosetta
/// if it can. Returns whether it does.
#[tauri::command]
pub async fn launch_modded(
    native: Option<bool>,
    state: tauri::State<'_, Mutex<AppState>>,
) -> AppResult<bool> {
    info!("Command: launch_modded(native: {native:?})");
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
    crate::services::compatibility::remove_retired_patch(&game_root);
    launcher::launch_modded(&game_path, &game_root, native)
}

/// Whether to offer the native (no Rosetta) launch: only Apple Silicon has one.
#[tauri::command]
pub async fn native_launch_available() -> AppResult<bool> {
    Ok(launcher::is_apple_silicon())
}

/// Whether Play Modded would start the game without Rosetta. False until the game is found.
#[tauri::command]
pub async fn native_launch_ready(state: tauri::State<'_, Mutex<AppState>>) -> AppResult<bool> {
    let game_path = state
        .lock()
        .map_err(|e| AppError::GameNotFound(format!("Failed to lock state: {}", e)))?
        .game_path
        .clone();
    Ok(game_path.is_some_and(|app| launcher::native_ready(&app, &game_detector::get_valheim_root(&app))))
}

/// Mods that fail without Rosetta, if Play Modded leaves Rosetta out.
#[tauri::command]
pub async fn mods_that_need_rosetta(state: tauri::State<'_, Mutex<AppState>>) -> AppResult<Vec<String>> {
    let game_path = state
        .lock()
        .map_err(|e| AppError::GameNotFound(format!("Failed to lock state: {}", e)))?
        .game_path
        .clone();
    Ok(game_path.map_or_else(Vec::new, |app| {
        let root = game_detector::get_valheim_root(&app);
        if launcher::native_ready(&app, &root) { launcher::intel_only_mods(&root) } else { vec![] }
    }))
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
