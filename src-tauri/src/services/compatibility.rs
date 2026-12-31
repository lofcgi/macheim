//! Safe file replacement, and removal of the item patch that Macheim 1.1.0 to 1.4.3 installed.
use std::io::Write;
use std::path::Path;

use tracing::{info, warn};

use crate::error::{AppError, AppResult};

/// Folder of the retired item patch. It only ran on Valheim 0.221.12, and ShaderHelperForMac
/// now covers the items it was made for.
pub const RETIRED_PATCH_DIR: &str = "Macheim-ItemMaterialCompat";
const RETIRED_PATCH_FILES: [&str; 3] = [
    "plugins/Macheim-ItemMaterialCompat",
    "config/com.macheim.itemmaterialcompat.cfg",
    ".macheim-compatibility.json",
];

/// Stage and atomically replace one file.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> AppResult<()> {
    atomic_write_with(path, |file| Ok(file.write_all(bytes)?))
}

/// `write` gets a buffered file, for contents that are too large to put together in memory first.
pub fn atomic_write_with(
    path: &Path,
    write: impl FnOnce(&mut std::io::BufWriter<&mut std::fs::File>) -> AppResult<()>,
) -> AppResult<()> {
    let parent = path
        .parent()
        .ok_or_else(|| AppError::Mod("Missing parent directory".into()))?;
    reject_symlink_ancestors(path)?;
    std::fs::create_dir_all(parent)?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    let mut file = std::io::BufWriter::new(temp.as_file_mut());
    write(&mut file)?;
    file.flush()?;
    drop(file);
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|e| AppError::Io(e.error))?;
    Ok(())
}

pub fn reject_symlink_ancestors(path: &Path) -> AppResult<()> {
    for ancestor in path.ancestors() {
        // Standard macOS aliases to /private, not user-controlled mod symlinks.
        if ["/var", "/tmp", "/etc"]
            .iter()
            .any(|p| ancestor == Path::new(p))
        {
            continue;
        }
        if ancestor.is_symlink() {
            return Err(AppError::Mod(format!(
                "Refusing to replace a symlinked path: {}",
                ancestor.display()
            )));
        }
    }
    Ok(())
}

/// Move what the retired item patch left in a BepInEx folder to `.macheim-compat-backups`,
/// where older versions kept their copies too. The patch does nothing on current Valheim, so a
/// failure is logged and never blocks a launch or a profile switch.
pub fn remove_retired_patch(game_root: &Path) {
    let bepinex = game_root.join("BepInEx");
    let backup = bepinex.join(".macheim-compat-backups").join(format!(
        "retired-{}",
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));
    for name in RETIRED_PATCH_FILES {
        let path = bepinex.join(name);
        if path.symlink_metadata().is_err() {
            continue;
        }
        match move_into(&path, &backup) {
            Ok(()) => info!("Moved the retired item patch file {name} to {}", backup.display()),
            Err(e) => warn!("Could not remove the retired item patch file {name}: {e}"),
        }
    }
}

fn move_into(path: &Path, dir: &Path) -> AppResult<()> {
    reject_symlink_ancestors(path)?;
    reject_symlink_ancestors(dir)?;
    std::fs::create_dir_all(dir)?;
    std::fs::rename(path, dir.join(path.file_name().unwrap_or_default()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A BepInEx folder as 1.4.3 left it, with the patch active next to the user's own mods.
    fn installed_by_1_4_3() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for (path, bytes) in [
            ("plugins/Macheim-ItemMaterialCompat/Macheim.ItemMaterialCompat.dll", "patch"),
            ("config/com.macheim.itemmaterialcompat.cfg", "[General]"),
            (".macheim-compatibility.json", "{}"),
            ("plugins/Therzie-Wizardry/Wizardry.dll", "mod"),
            ("plugins/DrummerCraig-ShaderHelperForMac/ShaderHelperForMac.dll", "helper"),
            ("config/Therzie.Wizardry.cfg", "user settings"),
        ] {
            let path = root.path().join("BepInEx").join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
        root
    }

    fn files(dir: &Path) -> Vec<String> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                found.extend(files(&path));
            } else {
                found.push(path.file_name().unwrap().to_string_lossy().into_owned());
            }
        }
        found.sort();
        found
    }

    #[test]
    fn retired_patch_is_moved_out_and_the_users_files_stay() {
        let root = installed_by_1_4_3();
        let bepinex = root.path().join("BepInEx");
        remove_retired_patch(root.path());
        assert_eq!(files(&bepinex.join("plugins")), ["ShaderHelperForMac.dll", "Wizardry.dll"]);
        assert!(!bepinex.join("plugins").join(RETIRED_PATCH_DIR).exists());
        assert_eq!(files(&bepinex.join("config")), ["Therzie.Wizardry.cfg"]);
        assert_eq!(
            files(&bepinex.join(".macheim-compat-backups")),
            [
                ".macheim-compatibility.json",
                "Macheim.ItemMaterialCompat.dll",
                "com.macheim.itemmaterialcompat.cfg"
            ]
        );
        remove_retired_patch(root.path());
        assert_eq!(std::fs::read_dir(bepinex.join(".macheim-compat-backups")).unwrap().count(), 1);
    }

    #[test]
    fn nothing_is_created_when_the_patch_was_never_installed() {
        let root = tempfile::tempdir().unwrap();
        remove_retired_patch(root.path());
        std::fs::create_dir_all(root.path().join("BepInEx/plugins")).unwrap();
        remove_retired_patch(root.path());
        assert!(!root.path().join("BepInEx/.macheim-compat-backups").exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_patch_folder_is_left_alone_without_failing() {
        let root = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        std::fs::write(elsewhere.path().join("mine.dll"), b"mine").unwrap();
        let plugins = root.path().join("BepInEx/plugins");
        std::fs::create_dir_all(&plugins).unwrap();
        std::os::unix::fs::symlink(elsewhere.path(), plugins.join(RETIRED_PATCH_DIR)).unwrap();
        remove_retired_patch(root.path());
        assert!(plugins.join(RETIRED_PATCH_DIR).is_symlink());
        assert!(elsewhere.path().join("mine.dll").exists());
    }
}
