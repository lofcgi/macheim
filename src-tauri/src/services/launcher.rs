use std::path::{Path, PathBuf};
use std::process::Command;

use tracing::info;

use crate::error::{AppError, AppResult};

/// Unity makes the folder that holds the game app its working directory, whatever folder it
/// was started from. For Steam that is where BepInEx is. For the App Store build it is
/// /Applications, which the sandbox can't write to, so mods that open paths like
/// "BepInEx/config/data" fail. This BepInEx patcher moves the game into its mod folder.
const WORKING_DIRECTORY_PATCHER: &str =
    "BepInEx/patchers/Macheim-WorkingDirectory/Macheim.WorkingDirectory.dll";
const WORKING_DIRECTORY_DLL: &[u8] =
    include_bytes!("../../resources/app-store/Macheim.WorkingDirectory.dll");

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
    let output = Command::new("/usr/sbin/sysctl")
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
///
/// `native` asks for one way: true without Rosetta, false with it. None takes the faster one,
/// without Rosetta, wherever it works. Returns whether the game runs without Rosetta.
pub fn launch_modded(app_path: &Path, game_root: &Path, native: Option<bool>) -> AppResult<bool> {
    let native = native.unwrap_or_else(|| native_ready(app_path, game_root));
    info!("Launching Valheim with BepInEx (native: {native})...");
    let app_store = super::game_detector::is_app_store_build(app_path);
    if app_store {
        prepare_app_store_launch(game_root)
            .map_err(|e| super::game_detector::explain_app_store_access(app_path, e))?;
    }

    let doorstop = find_doorstop(game_root).ok_or_else(|| {
        AppError::GameNotFound("doorstop library not found. Please reinstall BepInEx.".to_string())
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
    if native {
        check_native(
            is_apple_silicon(),
            has_arm64_slice(&doorstop)?,
            has_arm64_slice(&executable)?,
        )?;
    } else {
        check_rosetta(is_apple_silicon(), rosetta_runs)?;
    }

    // Write launcher script for Terminal.app (completely independent process)
    let script_content = if app_store {
        // The App Store build signs in through Game Center, not Steam. Terminal must not
        // read or cd into Valheim's container, or macOS asks Terminal for access too.
        // The game's own working directory is set by the patcher, not by this folder.
        let work_dir = app_path.parent().unwrap_or(app_path);
        build_launch_script(work_dir, game_root, &preloader, &doorstop, &executable, &[], false, native)
    } else {
        let overlay_libs = steam_overlay_libs();
        if overlay_libs.is_empty() {
            info!("Steam overlay libraries not found; Shift+Tab overlay will be unavailable");
        }
        build_launch_script(
            game_root,
            game_root,
            &preloader,
            &doorstop,
            &executable,
            &overlay_libs,
            true,
            native,
        )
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
    Ok(native)
}

/// Whether Valheim can run without Rosetta here. Play Modded starts it that way then.
pub fn native_ready(app_path: &Path, game_root: &Path) -> bool {
    is_apple_silicon() && files_run_natively(app_path, game_root)
}

fn files_run_natively(app_path: &Path, game_root: &Path) -> bool {
    let arm64 = |file: Option<PathBuf>| file.is_some_and(|f| has_arm64_slice(&f).unwrap_or(false));
    let executable = get_bundle_executable(app_path).ok().map(|name| app_path.join("Contents/MacOS").join(name));
    arm64(find_doorstop(game_root)) && arm64(executable)
}

/// Install the working-directory patcher into the App Store build's mod folder.
fn prepare_app_store_launch(game_root: &Path) -> AppResult<()> {
    // Without access to the container every file in it looks missing, and the launch would
    // ask to reinstall BepInEx. Report the refusal itself instead.
    match std::fs::read_dir(game_root) {
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => return Err(e.into()),
        _ => {}
    }
    if !game_root.join("BepInEx/core").is_dir() {
        return Ok(()); // launch_modded reports the missing BepInEx.
    }
    let patcher = game_root.join(WORKING_DIRECTORY_PATCHER);
    if std::fs::read(&patcher).is_ok_and(|bytes| bytes == WORKING_DIRECTORY_DLL) {
        return Ok(());
    }
    super::compatibility::atomic_write(&patcher, WORKING_DIRECTORY_DLL)
}

/// The x86_64 slice of Valheim needs Rosetta on Apple Silicon. Without it the Terminal
/// launcher only prints "Bad CPU type in executable".
fn check_rosetta(
    apple_silicon: bool,
    rosetta_runs: impl FnOnce() -> AppResult<bool>,
) -> AppResult<()> {
    if !apple_silicon || rosetta_runs()? {
        return Ok(());
    }
    Err(AppError::Mod(
        "Rosetta is not installed, and this way of starting Valheim needs it. Start it without \
         Rosetta, which needs BepInExPack 5.4.2360 or newer (Update BepInEx in Settings), or \
         install Rosetta in Terminal with `softwareupdate --install-rosetta --agree-to-license` \
         and try again."
            .into(),
    ))
}

/// Native play runs Valheim's arm64 slice. BepInExPack 5.4.2360 was the first to ship a
/// Doorstop with an arm64 slice; an older one can't be injected into an arm64 process.
fn check_native(apple_silicon: bool, doorstop_arm64: bool, game_arm64: bool) -> AppResult<()> {
    if !apple_silicon {
        return Err(AppError::Mod(
            "Only Apple Silicon Macs can start Valheim without Rosetta. Use Play Modded instead.".into(),
        ));
    }
    if !doorstop_arm64 {
        return Err(AppError::Mod(
            "Your BepInEx is too old to run without Rosetta. Click Update BepInEx in Settings \
             (BepInExPack 5.4.2360 or newer), then try again."
                .into(),
        ));
    }
    if !game_arm64 {
        return Err(AppError::Mod(
            "This Valheim build has no Apple Silicon version. Use Play Modded instead.".into(),
        ));
    }
    Ok(())
}

/// Mods with a Mac library that has no Apple Silicon version. Without Rosetta the game starts as
/// usual and only the log says that such a mod failed, so the user has to hear it from Macheim.
pub fn intel_only_mods(game_root: &Path) -> Vec<String> {
    let mut mods = std::collections::BTreeSet::new();
    for folder in ["BepInEx/plugins", "BepInEx/patchers"] {
        for entry in std::fs::read_dir(game_root.join(folder)).into_iter().flatten().flatten() {
            // Some mods ship one file per processor, in folders like osx-x64 and osx-arm64.
            let mut libraries = std::collections::HashMap::new();
            let mut pending = vec![entry.path()];
            while let Some(path) = pending.pop() {
                let Ok(kind) = std::fs::symlink_metadata(&path) else { continue };
                if kind.is_dir() {
                    pending.extend(std::fs::read_dir(&path).into_iter().flatten().flatten().map(|e| e.path()));
                } else if kind.is_file() && path.extension().is_none_or(|e| e == "dylib" || e == "so" || e == "bundle") {
                    let cpus = mach_o_cpus(&path).unwrap_or_default();
                    if cpus.contains(&CPU_TYPE_ARM64) || cpus.contains(&CPU_TYPE_X86_64) {
                        *libraries.entry(path.file_name().map(ToOwned::to_owned)).or_insert(false) |= cpus.contains(&CPU_TYPE_ARM64);
                    }
                }
            }
            if libraries.values().any(|arm64| !arm64) {
                mods.insert(entry.file_name().to_string_lossy().into_owned());
            }
        }
    }
    mods.into_iter().collect()
}

const CPU_TYPE_X86_64: u32 = 0x0100_0007;
const CPU_TYPE_ARM64: u32 = 0x0100_000c;

/// True when a Mach-O file, thin or universal, contains an arm64 slice.
pub fn has_arm64_slice(path: &Path) -> std::io::Result<bool> {
    Ok(mach_o_cpus(path)?.contains(&CPU_TYPE_ARM64))
}

/// The processors a Mach-O file was built for, none for any other file. Reads the header
/// itself because `lipo` needs the Xcode command line tools.
fn mach_o_cpus(path: &Path) -> std::io::Result<Vec<u32>> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut header = [0u8; 8];
    file.read_exact(&mut header)?;
    let word = |bytes: &[u8]| u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    match word(&header[0..4]) {
        magic @ (0xcafe_babe | 0xcafe_babf) => {
            let entry_size = if magic == 0xcafe_babe { 20 } else { 32 };
            let count = word(&header[4..8]).min(32) as usize;
            let mut table = vec![0u8; count * entry_size];
            file.read_exact(&mut table)?;
            Ok(table.chunks(entry_size).map(word).collect())
        }
        // A thin 64-bit Mach-O stores its magic and CPU type little-endian.
        0xcffa_edfe => Ok(vec![u32::from_le_bytes([header[4], header[5], header[6], header[7]])]),
        _ => Ok(vec![]),
    }
}

fn rosetta_runs() -> AppResult<bool> {
    let status = Command::new("/usr/bin/arch")
        .args(["-x86_64", "/usr/bin/true"])
        .stderr(std::process::Stdio::null())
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
    native: bool,
) -> String {
    let arch = if native { "-arm64" } else { "-x86_64" };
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
{open_steam}arch {arch} env \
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
        let script = build_launch_script(p, p, p, p, p, &[], true, false);
        assert!(script.contains("'\\''"));
        assert!(script.contains(" -console\n"));
        assert!(script.contains("arch -x86_64 env"));
        assert_eq!(shell_quote(Path::new("/tmp/$value")), "'/tmp/$value'");
    }

    #[test]
    fn launch_script_passes_steam_app_id() {
        let p = Path::new("/Games/Valheim");
        let script = build_launch_script(p, p, p, p, p, &[], true, false);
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
        let script = build_launch_script(p, p, p, Path::new("/Games/doorstop.dylib"), p, &overlay, true, false);
        assert!(script.contains(
            "  DYLD_INSERT_LIBRARIES='/Games/doorstop.dylib':'/Steam/steamloader.dylib':'/Steam/gameoverlayrenderer.dylib' \\\n"
        ));
        assert!(script.contains("  SteamOverlayGameId=892970 \\\n"));
    }

    #[test]
    fn launch_script_without_steam_overlay_injects_only_doorstop() {
        let p = Path::new("/Games/Valheim");
        let script = build_launch_script(p, p, p, Path::new("/Games/doorstop.dylib"), p, &[], true, false);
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
    fn app_store_launch_installs_and_repairs_the_working_directory_patcher() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        prepare_app_store_launch(&root).unwrap();
        assert!(!root.join("BepInEx").exists(), "nothing to patch before BepInEx is installed");

        std::fs::create_dir_all(root.join("BepInEx/core")).unwrap();
        prepare_app_store_launch(&root).unwrap();
        let patcher = root.join(WORKING_DIRECTORY_PATCHER);
        assert_eq!(std::fs::read(&patcher).unwrap(), WORKING_DIRECTORY_DLL);

        std::fs::write(&patcher, b"older version").unwrap();
        prepare_app_store_launch(&root).unwrap();
        assert_eq!(std::fs::read(&patcher).unwrap(), WORKING_DIRECTORY_DLL);
    }

    #[cfg(unix)]
    #[test]
    fn app_store_launch_reports_lost_access_instead_of_missing_bepinex() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let set_mode = |mode| {
            std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(mode)).unwrap()
        };
        set_mode(0o000);
        let result = prepare_app_store_launch(dir.path());
        set_mode(0o700);
        assert!(matches!(
            result,
            Err(AppError::Io(e)) if e.kind() == std::io::ErrorKind::PermissionDenied
        ));
    }

    #[test]
    fn steam_script_is_unchanged_by_the_app_store_option() {
        let p = Path::new("/Games/Valheim");
        let script = build_launch_script(p, p, p, p, p, &[], true, false);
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

    #[test]
    fn native_script_runs_the_arm64_slice_with_the_same_injection() {
        let p = Path::new("/Games/Valheim");
        let overlay = [PathBuf::from("/Steam/gameoverlayrenderer.dylib")];
        let native = build_launch_script(p, p, p, Path::new("/Games/doorstop.dylib"), p, &overlay, true, true);
        let rosetta = build_launch_script(p, p, p, Path::new("/Games/doorstop.dylib"), p, &overlay, true, false);
        assert!(native.contains("\narch -arm64 env \\\n"));
        assert!(!native.contains("x86_64"));
        assert_eq!(native.replace("arch -arm64", "arch -x86_64"), rosetta);
    }

    #[test]
    fn native_launch_explains_each_missing_requirement() {
        assert!(check_native(true, true, true).is_ok());
        assert!(check_native(false, true, true).unwrap_err().to_string().contains("Apple Silicon Macs"));
        assert!(check_native(true, false, true).unwrap_err().to_string().contains("Update BepInEx"));
        assert!(check_native(true, true, false).unwrap_err().to_string().contains("no Apple Silicon version"));
    }

    /// A game folder with only the files that decide how the game starts.
    fn game(executable: &[u32], doorstop: Option<&[u32]>) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let contents = dir.path().join("valheim.app/Contents");
        std::fs::create_dir_all(contents.join("MacOS")).unwrap();
        std::fs::write(contents.join("Info.plist"), "<plist version=\"1.0\"><dict><key>CFBundleExecutable</key><string>Valheim</string></dict></plist>").unwrap();
        std::fs::write(contents.join("MacOS/Valheim"), fat_header(executable)).unwrap();
        if let Some(cpu_types) = doorstop {
            std::fs::write(dir.path().join("libdoorstop.dylib"), fat_header(cpu_types)).unwrap();
        }
        dir
    }

    #[test]
    fn play_modded_leaves_rosetta_out_only_when_the_game_and_bepinex_allow_it() {
        const INTEL: u32 = 0x0100_0007;
        const ARM64: u32 = 0x0100_000c;
        let runs = |dir: &tempfile::TempDir| files_run_natively(&dir.path().join("valheim.app"), dir.path());
        assert!(runs(&game(&[INTEL, ARM64], Some(&[INTEL, ARM64]))));
        assert!(!runs(&game(&[INTEL, ARM64], Some(&[INTEL]))), "BepInEx from before 5.4.2360");
        assert!(!runs(&game(&[INTEL], Some(&[INTEL, ARM64]))), "an Intel-only Valheim");
        assert!(!runs(&game(&[INTEL, ARM64], None)), "no BepInEx");
        let ready = game(&[INTEL, ARM64], Some(&[INTEL, ARM64]));
        assert_eq!(native_ready(&ready.path().join("valheim.app"), ready.path()), is_apple_silicon(), "never on an Intel Mac");
    }

    #[test]
    fn names_the_mods_that_need_rosetta() {
        let dir = tempfile::tempdir().unwrap();
        let thin = |cpu: u32| [0xcffa_edfe_u32.to_be_bytes(), cpu.to_le_bytes()].concat();
        let file = |path: &str, bytes: &[u8]| {
            let path = dir.path().join("BepInEx").join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        };
        assert!(intel_only_mods(dir.path()).is_empty(), "no mods yet");
        file("plugins/Team-Both/libboth.dylib", &fat_header(&[CPU_TYPE_X86_64, CPU_TYPE_ARM64]));
        file("plugins/Team-Split/osx-x64/libsplit.dylib", &thin(CPU_TYPE_X86_64));
        file("plugins/Team-Split/osx-arm64/libsplit.dylib", &thin(CPU_TYPE_ARM64));
        file("plugins/Team-Windows/Mod.dll", b"MZ\x90\0\x03\0\0\0");
        file("plugins/Team-Windows/assets", b"UnityFS\0\0");
        file("plugins/Team-Windows/tiny", b"x");
        file("plugins_disabled/Team-Off/liboff.dylib", &thin(CPU_TYPE_X86_64));
        assert!(intel_only_mods(dir.path()).is_empty());
        file("plugins/Team-Intel/native/libintel.dylib", &thin(CPU_TYPE_X86_64));
        file("plugins/Team-Intel/libboth.dylib", &fat_header(&[CPU_TYPE_X86_64, CPU_TYPE_ARM64]));
        file("plugins/loose.dylib", &fat_header(&[CPU_TYPE_X86_64]));
        file("patchers/Team-Patcher/Plugin.bundle/Contents/MacOS/Plugin", &thin(CPU_TYPE_X86_64));
        assert_eq!(intel_only_mods(dir.path()), ["Team-Intel", "Team-Patcher", "loose.dylib"]);
    }

    fn fat_header(cpu_types: &[u32]) -> Vec<u8> {
        let mut bytes = 0xcafe_babe_u32.to_be_bytes().to_vec();
        bytes.extend((cpu_types.len() as u32).to_be_bytes());
        for cpu in cpu_types {
            bytes.extend(cpu.to_be_bytes());
            bytes.extend([0u8; 16]);
        }
        bytes
    }

    #[test]
    fn finds_arm64_slices_in_thin_and_universal_mach_o_files() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str, bytes: Vec<u8>| {
            let path = dir.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            has_arm64_slice(&path).unwrap()
        };
        const X86_64: u32 = 0x0100_0007;
        const ARM64: u32 = 0x0100_000c;
        assert!(file("universal", fat_header(&[X86_64, ARM64])));
        assert!(!file("old-doorstop", fat_header(&[X86_64])));
        let thin = |cpu: u32| [0xcffa_edfe_u32.to_be_bytes(), cpu.to_le_bytes()].concat();
        assert!(file("thin-arm64", thin(ARM64)));
        assert!(!file("thin-x86_64", thin(X86_64)));
        assert!(!file("script", b"#!/bin/sh\necho hi\n".to_vec()));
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

/// Doorstop sits in doorstop_libs/ in current packs and in the game root in old ones.
/// Prefer doorstop_libs/: updating BepInEx replaces that copy, not a stale root one.
pub fn find_doorstop(game_root: &Path) -> Option<PathBuf> {
    find_doorstop_lib(&game_root.join("doorstop_libs")).or_else(|| find_doorstop_lib(game_root))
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
