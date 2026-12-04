use std::path::{Path, PathBuf};
use std::process::Command;

use tracing::info;

use crate::error::{AppError, AppResult};

pub fn is_game_running() -> AppResult<bool> {
    #[cfg(target_os = "macos")]
    {
        let output = Command::new("pgrep").args(["-x", "Valheim"]).output()?;
        match output.status.code() {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(AppError::Mod(
                "Could not check whether Valheim is running.".into(),
            )),
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        Ok(false)
    }
}

pub fn ensure_game_stopped() -> AppResult<()> {
    if is_game_running()? {
        return Err(AppError::Mod(
            "Quit Valheim before changing mods, profiles or compatibility patches.".into(),
        ));
    }
    Ok(())
}

/// Check if running on Apple Silicon.
pub fn is_apple_silicon() -> bool {
    let output = Command::new("sysctl")
        .arg("-n")
        .arg("hw.optional.arm64")
        .output();

    match output {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            stdout.trim() == "1"
        }
        Err(_) => false,
    }
}

/// Read the CFBundleExecutable from the app's Info.plist.
pub fn get_bundle_executable(app_path: &Path) -> AppResult<String> {
    let info_plist = app_path.join("Contents/Info.plist");

    if !info_plist.exists() {
        return Err(AppError::GameNotFound(
            "Info.plist not found in app bundle".to_string(),
        ));
    }

    match plist::Value::from_file(&info_plist) {
        Ok(plist::Value::Dictionary(dict)) => {
            if let Some(plist::Value::String(executable)) = dict.get("CFBundleExecutable") {
                Ok(executable.clone())
            } else {
                Err(AppError::GameNotFound(
                    "CFBundleExecutable not found in Info.plist".to_string(),
                ))
            }
        }
        _ => Err(AppError::GameNotFound(
            "Failed to parse Info.plist".to_string(),
        )),
    }
}

/// Launch Valheim with BepInEx mod loader.
/// Replicates the exact method used by the working "Valheim Modded.app":
/// Opens Terminal.app and runs run_bepinex.sh there, creating a completely
/// independent process outside the Tauri app's process tree.
pub fn launch_modded(app_path: &Path, game_root: &Path) -> AppResult<()> {
    info!("Launching Valheim with BepInEx...");
    let app_store = super::game_detector::is_app_store_build(app_path);
    check_rosetta(is_apple_silicon(), rosetta_runs)?;

    // Find doorstop library (may be in root or doorstop_libs/)
    let doorstop = find_doorstop_lib(game_root)
        .or_else(|| find_doorstop_lib(&game_root.join("doorstop_libs")))
        .ok_or_else(|| {
            AppError::GameNotFound(
                "doorstop library not found. Please reinstall BepInEx.".to_string(),
            )
        })?;

    // Remove quarantine from doorstop library
    let _ = Command::new("xattr")
        .args(["-dr", "com.apple.quarantine"])
        .arg(&doorstop)
        .output();

    // Verified working method: arch -x86_64 + env + direct DYLD injection
    // This bypasses run_bepinex.sh (which has arm64 conflict) and injects directly.
    let executable_name = get_bundle_executable(app_path)?;
    let executable = app_path.join("Contents/MacOS").join(&executable_name);
    let preloader = game_root.join("BepInEx/core/BepInEx.Preloader.dll");

    if !executable.exists() || !preloader.exists() {
        return Err(AppError::GameNotFound(format!(
            "Missing files: exec={} preloader={}",
            executable.exists(),
            preloader.exists()
        )));
    }

    // Write launcher script for Terminal.app (completely independent process)
    let script_content = if app_store {
        // The App Store build signs in through Game Center, not Steam. Terminal must not
        // read or cd into Valheim's container, or macOS asks Terminal for access too.
        let work_dir = app_path.parent().unwrap_or(app_path);
        build_launch_script(work_dir, game_root, &preloader, &doorstop, &executable, &[], false)
    } else {
        let overlay_libs = steam_overlay_libs();
        if overlay_libs.is_empty() {
            info!("Steam overlay libraries not found; Shift+Tab overlay will be unavailable");
        }
        build_launch_script(game_root, game_root, &preloader, &doorstop, &executable, &overlay_libs, true)
    };
    let launcher_script = if app_store {
        super::thunderstore_client::get_app_data_dir().join("app-store-launch.sh")
    } else {
        game_root.join(".vmm_launch.sh")
    };
    std::fs::write(&launcher_script, &script_content)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&launcher_script)?.permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&launcher_script, perms)?;
    }

    Command::new("open")
        .arg("-a")
        .arg("Terminal")
        .arg(&launcher_script)
        .spawn()
        .map_err(|e| AppError::GameNotFound(format!("Failed to launch game: {}", e)))?;
    Ok(())
}

/// Modded play runs Valheim's x86_64 slice, so Apple Silicon needs Rosetta. Without it
/// the Terminal launcher only prints "Bad CPU type in executable".
fn check_rosetta(
    apple_silicon: bool,
    rosetta_runs: impl FnOnce() -> AppResult<bool>,
) -> AppResult<()> {
    if !apple_silicon || rosetta_runs()? {
        return Ok(());
    }
    Err(AppError::Mod(
        "Rosetta is not installed. Modded Valheim runs through Rosetta on Apple Silicon. \
         Install it in Terminal with `softwareupdate --install-rosetta --agree-to-license`, \
         then press Play Modded again."
            .into(),
    ))
}

fn rosetta_runs() -> AppResult<bool> {
    let status = Command::new("/usr/bin/arch")
        .args(["-x86_64", "/usr/bin/true"])
        .status()?;
    Ok(status.success())
}

/// Steam injects these into games it starts itself. Play Modded starts Valheim directly,
/// so without them Shift+Tab never opens the Steam overlay.
fn steam_overlay_libs() -> Vec<PathBuf> {
    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    let steam_bin =
        home.join("Library/Application Support/Steam/Steam.AppBundle/Steam/Contents/MacOS");
    ["steamloader.dylib", "gameoverlayrenderer.dylib"]
        .iter()
        .map(|name| steam_bin.join(name))
        .filter(|path| path.exists())
        .collect()
}

fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', "'\\''"))
}

fn build_launch_script(
    work_dir: &Path,
    game_root: &Path,
    preloader: &Path,
    doorstop: &Path,
    executable: &Path,
    overlay_libs: &[PathBuf],
    steam: bool,
) -> String {
    let insert_libraries = std::iter::once(doorstop)
        .chain(overlay_libs.iter().map(PathBuf::as_path))
        .map(shell_quote)
        .collect::<Vec<_>>()
        .join(":");
    // Valheim reads its app id from SteamAppId or steam_appid.txt. Without either,
    // Steam init fails ("Using steam APPID:0") and the modded game quits after loading.
    // The other Steam* variables match what Steam sets when it starts the game itself.
    let (open_steam, steam_env) = if steam {
        (
            "open /Applications/Steam.app\n",
            "  SteamAppId=892970 \\\n  SteamGameId=892970 \\\n  SteamOverlayGameId=892970 \\\n  SteamEnv=1 \\\n  SteamClientLaunch=1 \\\n",
        )
    } else {
        ("", "")
    };
    format!(
        r#"#!/bin/bash
set -e
cd {work_dir}
{open_steam}arch -x86_64 env \
{steam_env}  DOORSTOP_ENABLED=1 \
  DOORSTOP_TARGET_ASSEMBLY={preloader} \
  DYLD_LIBRARY_PATH={game_root} \
  DYLD_INSERT_LIBRARIES={insert_libraries} \
  {executable} -console
"#,
        work_dir = shell_quote(work_dir),
        game_root = shell_quote(game_root),
        preloader = shell_quote(preloader),
        executable = shell_quote(executable),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn console_flag_and_apostrophe_paths_survive_script_generation() {
        let p = Path::new("/Volumes/Alice's Games/Valheim");
        let script = build_launch_script(p, p, p, p, p, &[], true);
        assert!(script.contains("'\\''"));
        assert!(script.contains(" -console\n"));
        assert!(script.contains("arch -x86_64 env"));
        assert_eq!(shell_quote(Path::new("/tmp/$value")), "'/tmp/$value'");
    }

    #[test]
    fn launch_script_passes_steam_app_id() {
        let p = Path::new("/Games/Valheim");
        let script = build_launch_script(p, p, p, p, p, &[], true);
        assert!(script.contains("  SteamAppId=892970 \\\n"));
        assert!(script.contains("  SteamGameId=892970 \\\n"));
    }

    #[test]
    fn launch_script_injects_steam_overlay_after_doorstop() {
        let p = Path::new("/Games/Valheim");
        let overlay = [
            PathBuf::from("/Steam/steamloader.dylib"),
            PathBuf::from("/Steam/gameoverlayrenderer.dylib"),
        ];
        let script = build_launch_script(p, p, p, Path::new("/Games/doorstop.dylib"), p, &overlay, true);
        assert!(script.contains(
            "  DYLD_INSERT_LIBRARIES='/Games/doorstop.dylib':'/Steam/steamloader.dylib':'/Steam/gameoverlayrenderer.dylib' \\\n"
        ));
        assert!(script.contains("  SteamOverlayGameId=892970 \\\n"));
    }

    #[test]
    fn launch_script_without_steam_overlay_injects_only_doorstop() {
        let p = Path::new("/Games/Valheim");
        let script = build_launch_script(p, p, p, Path::new("/Games/doorstop.dylib"), p, &[], true);
        assert!(script.contains("  DYLD_INSERT_LIBRARIES='/Games/doorstop.dylib' \\\n"));
    }

    #[test]
    fn app_store_script_skips_steam_and_stays_out_of_the_container() {
        let container = Path::new("/Users/me/Library/Containers/com.coffeestain.valheim/Data/Macheim");
        let script = build_launch_script(
            Path::new("/Applications"),
            container,
            &container.join("BepInEx/core/BepInEx.Preloader.dll"),
            &container.join("libdoorstop.dylib"),
            Path::new("/Applications/Valheim.app/Contents/MacOS/Valheim"),
            &[],
            false,
        );
        assert!(!script.contains("Steam"));
        assert!(script.contains("\ncd '/Applications'\narch -x86_64 env \\\n  DOORSTOP_ENABLED=1 \\\n"));
        assert!(script.contains(
            "  DYLD_INSERT_LIBRARIES='/Users/me/Library/Containers/com.coffeestain.valheim/Data/Macheim/libdoorstop.dylib' \\\n"
        ));
        assert!(script.ends_with("  '/Applications/Valheim.app/Contents/MacOS/Valheim' -console\n"));
    }

    #[test]
    fn steam_script_is_unchanged_by_the_app_store_option() {
        let p = Path::new("/Games/Valheim");
        let script = build_launch_script(p, p, p, p, p, &[], true);
        assert!(script.contains(
            "cd '/Games/Valheim'\nopen /Applications/Steam.app\narch -x86_64 env \\\n  SteamAppId=892970 \\\n  SteamGameId=892970 \\\n  SteamOverlayGameId=892970 \\\n  SteamEnv=1 \\\n  SteamClientLaunch=1 \\\n  DOORSTOP_ENABLED=1 \\\n"
        ));
    }

    #[test]
    fn missing_rosetta_on_apple_silicon_explains_install_command() {
        let err = check_rosetta(true, || Ok(false)).unwrap_err();
        assert!(err
            .to_string()
            .contains("softwareupdate --install-rosetta --agree-to-license"));
    }

    #[test]
    fn rosetta_check_is_skipped_on_intel() {
        assert!(check_rosetta(false, || panic!("Intel Macs run x86_64 natively")).is_ok());
    }
}

/// Launch Valheim vanilla (without mods): the App Store build directly, otherwise via Steam.
pub fn launch_vanilla(app_path: Option<&Path>) -> AppResult<()> {
    if let Some(app) = app_path.filter(|app| super::game_detector::is_app_store_build(app)) {
        info!("Launching App Store Valheim vanilla...");
        Command::new("open")
            .arg(app)
            .spawn()
            .map_err(|e| AppError::GameNotFound(format!("Failed to launch Valheim: {}", e)))?;
        return Ok(());
    }
    info!("Launching Valheim vanilla via Steam...");

    Command::new("open")
        .arg("steam://rungameid/892970")
        .spawn()
        .map_err(|e| AppError::GameNotFound(format!("Failed to launch Steam: {}", e)))?;

    info!("Valheim vanilla launch initiated");
    Ok(())
}

/// Find the doorstop library in a directory.
fn find_doorstop_lib(dir: &Path) -> Option<PathBuf> {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Some(name) = path.file_name() {
                let name_str = name.to_string_lossy();
                if name_str.starts_with("libdoorstop") && name_str.ends_with(".dylib") {
                    return Some(path);
                }
            }
        }
    }
    None
}
