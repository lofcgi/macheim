use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub mod cli;
pub mod commands;
pub mod error;
pub mod models;
pub mod services;

use models::ThunderstorePackage;

/// Migrate app data from old directory name to new one.
fn migrate_app_data_dir() {
    let home = match dirs::home_dir() {
        Some(h) => h,
        None => return,
    };
    let old = home.join("Library/Application Support/com.valheim-mod-manager");
    let new = home.join("Library/Application Support/com.macheim");
    if old.exists() && !new.exists() {
        if let Err(e) = std::fs::rename(&old, &new) {
            tracing::warn!("Failed to migrate app data: {}", e);
        } else {
            tracing::info!("Migrated app data from {:?} to {:?}", old, new);
        }
    }
}

/// Global application state shared across Tauri commands.
pub struct AppState {
    pub operation_lock: Arc<tokio::sync::Mutex<()>>,
    /// Path to the Valheim app bundle (e.g., .../Valheim/valheim.app)
    pub game_path: Option<PathBuf>,
    /// Whether BepInEx is currently installed
    pub bepinex_installed: bool,
    /// Name of the currently active mod profile
    pub active_profile: String,
    /// Cached Thunderstore package data
    pub thunderstore_cache: Option<Vec<ThunderstorePackage>>,
    /// When the Thunderstore cache was last updated
    pub cache_updated_at: Option<chrono::DateTime<chrono::Utc>>,
    /// The shared profile the user is looking at, with the id of its preview
    pub shared_profile: Option<(u32, Arc<services::profile_share::SharedProfile>)>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            operation_lock: Arc::new(tokio::sync::Mutex::new(())),
            game_path: None,
            bepinex_installed: false,
            active_profile: "Default".to_string(),
            thunderstore_cache: None,
            cache_updated_at: None,
            shared_profile: None,
        }
    }
}

pub struct OperationGuard {
    _in_app: tokio::sync::OwnedMutexGuard<()>,
    _on_disk: services::operation_lock::OperationLock,
}

/// Serialize filesystem mutations across async commands and with the command line tool; never
/// hold the state lock over I/O awaits.
pub fn lock_operation(state: &Mutex<AppState>) -> error::AppResult<OperationGuard> {
    let lock = state
        .lock()
        .map_err(|e| error::AppError::Mod(e.to_string()))?
        .operation_lock
        .clone();
    let in_app = lock.try_lock_owned().map_err(|_| {
        error::AppError::Mod(
            "Another operation is in progress. Please wait for it to finish.".into(),
        )
    })?;
    // macheim-cli needs milliseconds for most changes, and minutes only while it downloads.
    let on_disk = services::operation_lock::acquire(std::time::Duration::from_secs(3))?.ok_or_else(|| {
        error::AppError::Mod(
            "Another Macheim window or macheim-cli is changing mods. Please wait for it to finish."
                .into(),
        )
    })?;
    // The live files now belong to another profile than the one on screen.
    if let Some(name) = adopt_active_profile(state)? {
        return Err(error::AppError::Profile(format!(
            "The active profile was changed to \"{name}\" outside this window. Nothing was changed here. Check the list and try again."
        )));
    }
    Ok(OperationGuard { _in_app: in_app, _on_disk: on_disk })
}

/// Follow a profile switch made by the command line tool. Returns the new name if it changed.
pub fn adopt_active_profile(state: &Mutex<AppState>) -> error::AppResult<Option<String>> {
    let mut state = state
        .lock()
        .map_err(|e| error::AppError::Profile(e.to_string()))?;
    let Some(path) = &state.game_path else {
        return Ok(None);
    };
    let root = services::game_detector::get_valheim_root(path);
    match services::profile_manager::read_active_profile(&root) {
        Some(name) if name != state.active_profile => {
            state.active_profile = name.clone();
            Ok(Some(name))
        }
        _ => Ok(None),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Initialize tracing for structured logging
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    // Migrate app data from old name if needed
    migrate_app_data_dir();

    tracing::info!("Starting Macheim");

    // Ensure the default profile exists
    if let Err(e) = services::profile_manager::ensure_default_profile() {
        tracing::warn!("Failed to create default profile: {}", e);
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(Mutex::new(AppState::default()))
        .invoke_handler(tauri::generate_handler![
            // Game detection
            commands::game::detect_game,
            commands::game::get_game_status,
            commands::game::set_game_path,
            // BepInEx management
            commands::bepinex::install_bepinex,
            commands::bepinex::get_bepinex_status,
            commands::bepinex::uninstall_bepinex,
            // Thunderstore
            commands::thunderstore::fetch_packages,
            commands::thunderstore::saved_packages,
            commands::thunderstore::search_packages,
            commands::thunderstore::get_package_details,
            services::download_settings::get_download_cdn,
            services::download_settings::set_download_cdn,
            // Mod management
            commands::mods::install_mod,
            commands::mods::uninstall_mod,
            commands::mods::toggle_mod,
            commands::mods::set_keep_version,
            commands::mods::get_installed_mods,
            commands::mods::install_modpack,
            commands::mods::sync_mods,
            commands::mods::list_unmanaged_mods,
            commands::updates::check_mod_updates,
            commands::updates::change_mod_version,
            commands::updates::update_mods,
            commands::updates::preview_local_mod,
            commands::updates::install_local_mod,
            // Profiles
            commands::profiles::list_profiles,
            commands::profiles::create_profile,
            commands::profiles::switch_profile,
            commands::profiles::delete_profile,
            commands::profiles::clone_profile,
            commands::profiles::preview_profile_export,
            commands::profiles::export_profile,
            commands::profiles::create_profile_code,
            commands::profiles::preview_profile_import,
            commands::profiles::import_profile,
            commands::profiles::cancel_profile_import,
            commands::profiles::get_active_profile,
            // Config editor
            commands::config::get_config_files,
            commands::config::get_config,
            commands::config::save_config,
            // Backups
            commands::backup::create_backup,
            commands::backup::list_backups,
            commands::backup::restore_backup,
            // AI agents
            commands::agents::get_agent_setup,
            commands::agents::install_agent_skill,
            // Launch
            commands::launch::launch_modded,
            commands::launch::launch_vanilla,
            commands::launch::native_launch_available,
            commands::launch::native_launch_ready,
            commands::launch::mods_that_need_rosetta,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
