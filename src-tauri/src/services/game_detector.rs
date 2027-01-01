use std::path::{Path, PathBuf};

use regex::Regex;
use tracing::{debug, info, warn};

use crate::error::{AppError, AppResult};

const VALHEIM_APP_ID: &str = "892970";
const VALHEIM_BUNDLE_ID: &str = "com.coffeestain.valheim-steam";
/// The Mac App Store build is sandboxed: it can only read files in its own bundle and
/// container, so BepInEx and mods have to live in the container instead of next to the app.
const APP_STORE_BUNDLE_ID: &str = "com.coffeestain.valheim";
const APP_STORE_ACCESS_DENIED: &str = "macOS blocked Macheim from Valheim's App Store data folder. \
     Allow it when macOS asks about accessing data from other apps, or give Macheim Full Disk Access \
     in System Settings > Privacy & Security, then try again. If Full Disk Access is already on, turn it \
     off and on again: updating macOS or Macheim can reset it.";

/// Detect the Valheim installation on macOS by scanning Steam library folders.
pub fn detect_valheim() -> AppResult<PathBuf> {
    info!("Detecting Valheim installation...");
    let saved = super::thunderstore_client::get_app_data_dir().join("game-path.json");
    if saved.exists() {
        let path: PathBuf = serde_json::from_slice(&std::fs::read(saved)?)?;
        return normalize_game_path(&path).map_err(|_| AppError::GameNotFound(
            "The saved Valheim location is unavailable. Connect its drive or select a new location; no other installation was selected automatically.".into()));
    }

    // 1. Try parsing Steam libraryfolders.vdf for all library paths
    let library_paths = get_steam_library_paths();

    for lib_path in &library_paths {
        debug!("Checking Steam library: {}", lib_path.display());

        // Check for Valheim app manifest
        let manifest = lib_path
            .join("steamapps")
            .join(format!("appmanifest_{}.acf", VALHEIM_APP_ID));
        if manifest.exists() {
            let valheim_path = lib_path
                .join("steamapps")
                .join("common")
                .join("Valheim")
                .join("valheim.app");

            if valheim_path.exists() {
                if validate_valheim_app(&valheim_path) {
                    info!("Found Valheim at: {}", valheim_path.display());
                    return Ok(valheim_path);
                } else {
                    warn!(
                        "Found valheim.app at {} but bundle ID doesn't match",
                        valheim_path.display()
                    );
                }
            }
        }
    }

    // 2. Try default Steam location directly
    let default_path = get_default_valheim_path();
    if default_path.exists() {
        if validate_valheim_app(&default_path) {
            info!("Found Valheim at default path: {}", default_path.display());
            return Ok(default_path);
        }
    }

    // 3. Try without .app extension (some installs have just the directory)
    for lib_path in &library_paths {
        let valheim_dir = lib_path.join("steamapps").join("common").join("Valheim");
        if valheim_dir.exists() && valheim_dir.is_dir() {
            // Check if there's a valheim.app inside
            let app_path = valheim_dir.join("valheim.app");
            if normalize_game_path(&app_path).is_ok() {
                info!("Found Valheim app bundle at: {}", app_path.display());
                return Ok(app_path);
            }
        }
    }

    // 4. Mac App Store build, only when no Steam copy was found
    if let Some(home) = dirs::home_dir() {
        for app in [
            PathBuf::from("/Applications/Valheim.app"),
            home.join("Applications/Valheim.app"),
        ] {
            if let Ok(path) = normalize_game_path(&app) {
                info!("Found App Store Valheim at: {}", path.display());
                return Ok(path);
            }
        }
    }

    Err(AppError::GameNotFound(
        "Could not find Valheim installation. Please ensure Valheim is installed via Steam or the Mac App Store."
            .to_string(),
    ))
}

fn bundle_id(app: &Path) -> Option<String> {
    match plist::Value::from_file(app.join("Contents/Info.plist")) {
        Ok(plist::Value::Dictionary(dict)) => dict
            .get("CFBundleIdentifier")
            .and_then(plist::Value::as_string)
            .map(str::to_owned),
        _ => None,
    }
}

pub fn is_app_store_build(game_path: &Path) -> bool {
    bundle_id(game_path).as_deref() == Some(APP_STORE_BUNDLE_ID)
}

fn app_store_mod_root(home: &Path) -> PathBuf {
    app_store_container(home).join("Macheim")
}

fn app_store_container(home: &Path) -> PathBuf {
    home.join("Library/Containers")
        .join(APP_STORE_BUNDLE_ID)
        .join("Data")
}

/// Create the folder BepInEx is installed into. For the App Store build that folder is
/// inside Valheim's container, which macOS creates the first time the game runs.
pub fn prepare_valheim_root(game_path: &PathBuf) -> AppResult<PathBuf> {
    let root = get_valheim_root(game_path);
    if !is_app_store_build(game_path) {
        return Ok(root);
    }
    let home = dirs::home_dir()
        .ok_or_else(|| AppError::GameNotFound("Could not find your home folder.".into()))?;
    prepare_app_store_root(&home).map_err(|e| explain_app_store_access(game_path, e))
}

fn prepare_app_store_root(home: &Path) -> AppResult<PathBuf> {
    if !app_store_container(home).is_dir() {
        return Err(AppError::GameNotFound(
            "Valheim's App Store data folder doesn't exist yet. Start Valheim once from Launchpad, quit it, then try again.".into(),
        ));
    }
    let root = app_store_mod_root(home);
    std::fs::create_dir_all(&root)?;
    Ok(root)
}

/// macOS asks before one app touches another sandboxed app's container. A refusal
/// surfaces as a bare "Operation not permitted", so say what to allow instead.
pub fn explain_app_store_access(game_path: &Path, err: AppError) -> AppError {
    match err {
        AppError::Io(e)
            if e.kind() == std::io::ErrorKind::PermissionDenied
                && is_app_store_build(game_path) =>
        {
            AppError::BepInEx(APP_STORE_ACCESS_DENIED.into())
        }
        other => other,
    }
}

/// Accept only a real Valheim app, its containing folder, or a Steam library.
/// Never accept an arbitrary directory as a BepInEx installation target.
pub fn normalize_game_path(path: &std::path::Path) -> AppResult<PathBuf> {
    let candidates = [
        path.to_path_buf(),
        path.join("valheim.app"),
        path.join("Valheim.app"),
        path.join("steamapps/common/Valheim/valheim.app"),
    ];
    for candidate in candidates {
        if candidate.extension().is_none_or(|ext| ext != "app") {
            continue;
        }
        let plist = candidate.join("Contents/Info.plist");
        if let Ok(plist::Value::Dictionary(dict)) = plist::Value::from_file(plist) {
            let id = dict
                .get("CFBundleIdentifier")
                .and_then(plist::Value::as_string);
            let executable = dict
                .get("CFBundleExecutable")
                .and_then(plist::Value::as_string);
            if (id == Some(VALHEIM_BUNDLE_ID) || id == Some(APP_STORE_BUNDLE_ID))
                && executable.is_some_and(|exe| {
                    !exe.contains('/')
                        && !exe.contains('\\')
                        && candidate.join("Contents/MacOS").join(exe).is_file()
                })
            {
                return Ok(std::fs::canonicalize(candidate)?);
            }
        }
    }
    Err(AppError::GameNotFound("Select valheim.app, its containing Valheim folder, or its Steam library. The selected location is not a valid Steam or Mac App Store Valheim installation.".into()))
}

pub fn save_game_path(path: &std::path::Path) -> AppResult<()> {
    super::compatibility::atomic_write(
        &super::thunderstore_client::get_app_data_dir().join("game-path.json"),
        &serde_json::to_vec(path)?,
    )
}

/// Get the root directory containing the valheim.app (or the game dir itself).
/// This is where BepInEx files go. For the App Store build it is inside Valheim's container.
pub fn get_valheim_root(game_path: &PathBuf) -> PathBuf {
    if is_app_store_build(game_path) {
        if let Some(home) = dirs::home_dir() {
            return app_store_mod_root(&home);
        }
    }
    if game_path.extension().map(|e| e == "app").unwrap_or(false) {
        // game_path is valheim.app, parent is the Valheim root
        game_path.parent().unwrap_or(game_path).to_path_buf()
    } else {
        game_path.clone()
    }
}

/// Parse Steam's libraryfolders.vdf to find all Steam library paths.
fn get_steam_library_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();

    // Default Steam path
    if let Some(home) = dirs::home_dir() {
        let default_steam = home.join("Library/Application Support/Steam");
        if default_steam.exists() {
            paths.push(default_steam.clone());
        }

        let vdf_path = default_steam.join("steamapps/libraryfolders.vdf");
        if vdf_path.exists() {
            if let Ok(content) = std::fs::read_to_string(&vdf_path) {
                let parsed = parse_vdf_paths(&content);
                for p in parsed {
                    let path = PathBuf::from(p);
                    if path.exists() && !paths.contains(&path) {
                        paths.push(path);
                    }
                }
            }
        }
    }

    paths
}

/// Simple regex-based parser for Valve's VDF format to extract "path" values.
fn parse_vdf_paths(content: &str) -> Vec<String> {
    let mut result = Vec::new();

    // Match lines like: "path"		"/path/to/library"
    let re = Regex::new(r#""path"\s+"([^"]+)""#).unwrap();
    for cap in re.captures_iter(content) {
        if let Some(m) = cap.get(1) {
            result.push(m.as_str().to_string());
        }
    }

    result
}

/// Default Valheim path on macOS
fn get_default_valheim_path() -> PathBuf {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/Users"));
    home.join("Library/Application Support/Steam/steamapps/common/Valheim/valheim.app")
}

/// Validate the app bundle by checking Info.plist for the correct CFBundleIdentifier.
fn validate_valheim_app(app_path: &PathBuf) -> bool {
    normalize_game_path(app_path).is_ok()
}

/// Get the game status information for the frontend.
#[derive(Debug, Clone, serde::Serialize)]
pub struct GameStatus {
    pub installed: bool,
    pub game_path: Option<String>,
    pub bepinex_path: Option<String>,
    pub bepinex_installed: bool,
    pub active_profile: String,
}

pub fn get_game_status_info(
    game_path: &Option<PathBuf>,
    bepinex_installed: bool,
    active_profile: &str,
) -> GameStatus {
    match game_path {
        Some(path) => GameStatus {
            installed: true,
            game_path: Some(path.display().to_string()),
            bepinex_path: Some(get_valheim_root(path).join("BepInEx").display().to_string()),
            bepinex_installed,
            active_profile: active_profile.to_string(),
        },
        None => GameStatus {
            installed: false,
            game_path: None,
            bepinex_path: None,
            bepinex_installed: false,
            active_profile: "Default".to_string(),
        },
    }
}

/// Try to read the game version from Info.plist
fn read_game_version(app_path: &PathBuf) -> Option<String> {
    let info_plist = app_path.join("Contents/Info.plist");
    if !info_plist.exists() {
        return None;
    }

    match plist::Value::from_file(&info_plist) {
        Ok(plist::Value::Dictionary(dict)) => {
            if let Some(plist::Value::String(version)) = dict.get("CFBundleShortVersionString") {
                Some(version.clone())
            } else if let Some(plist::Value::String(version)) = dict.get("CFBundleVersion") {
                Some(version.clone())
            } else {
                None
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_external_paths_and_rejects_unrelated_folders() {
        let drive = tempfile::tempdir().unwrap();
        let root = drive
            .path()
            .join("External Library/steamapps/common/Valheim");
        let app = root.join("valheim.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        assert!(normalize_game_path(&root).is_err());
        std::fs::write(app.join("Contents/MacOS/Valheim"), b"fixture").unwrap();
        let mut dict = plist::Dictionary::new();
        dict.insert("CFBundleIdentifier".into(), VALHEIM_BUNDLE_ID.into());
        dict.insert("CFBundleExecutable".into(), "Valheim".into());
        plist::Value::Dictionary(dict)
            .to_file_xml(app.join("Contents/Info.plist"))
            .unwrap();
        let canonical = std::fs::canonicalize(&app).unwrap();
        assert_eq!(normalize_game_path(&app).unwrap(), canonical);
        assert_eq!(normalize_game_path(&root).unwrap(), canonical);
        assert_eq!(
            normalize_game_path(&drive.path().join("External Library")).unwrap(),
            canonical
        );
        assert!(normalize_game_path(drive.path()).is_err());
        assert_eq!(
            get_valheim_root(&canonical),
            std::fs::canonicalize(root).unwrap()
        );
        assert!(!is_app_store_build(&canonical));
    }

    fn fake_app(dir: &Path, bundle_id: &str) -> PathBuf {
        let app = dir.join("Valheim.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::write(app.join("Contents/MacOS/Valheim"), b"fixture").unwrap();
        let mut dict = plist::Dictionary::new();
        dict.insert("CFBundleIdentifier".into(), bundle_id.into());
        dict.insert("CFBundleExecutable".into(), "Valheim".into());
        plist::Value::Dictionary(dict)
            .to_file_xml(app.join("Contents/Info.plist"))
            .unwrap();
        app
    }

    #[test]
    fn app_store_build_is_accepted_and_keeps_mods_in_its_container() {
        let dir = tempfile::tempdir().unwrap();
        let app = normalize_game_path(&fake_app(dir.path(), APP_STORE_BUNDLE_ID)).unwrap();
        assert!(is_app_store_build(&app));
        let home = dirs::home_dir().unwrap();
        assert_eq!(
            get_valheim_root(&app),
            home.join("Library/Containers/com.coffeestain.valheim/Data/Macheim")
        );
        assert!(normalize_game_path(&fake_app(&dir.path().join("other"), "com.example.game")).is_err());
    }

    #[test]
    fn app_store_root_needs_the_container_macos_creates_on_first_launch() {
        let home = tempfile::tempdir().unwrap();
        let err = prepare_app_store_root(home.path()).unwrap_err();
        assert!(err.to_string().contains("Start Valheim once"));
        assert!(!home.path().join("Library/Containers").exists());

        std::fs::create_dir_all(app_store_container(home.path())).unwrap();
        let root = prepare_app_store_root(home.path()).unwrap();
        assert!(root.is_dir());
        assert!(root.ends_with("com.coffeestain.valheim/Data/Macheim"));
    }

    #[test]
    fn permission_denied_in_the_container_explains_what_to_allow() {
        let dir = tempfile::tempdir().unwrap();
        let denied = || AppError::Io(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        let app_store = fake_app(dir.path(), APP_STORE_BUNDLE_ID);
        assert!(explain_app_store_access(&app_store, denied())
            .to_string()
            .contains("turn it off and on again"));
        let steam = fake_app(&dir.path().join("steam"), VALHEIM_BUNDLE_ID);
        assert!(matches!(explain_app_store_access(&steam, denied()), AppError::Io(_)));
    }
}
