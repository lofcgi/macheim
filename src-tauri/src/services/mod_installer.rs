use std::path::Path;

use tracing::{debug, info};

use crate::error::{AppError, AppResult};
use crate::models::InstalledMod;
use crate::services::gatekeeper;
use crate::services::thunderstore_client;

/// Install a mod from a ZIP downloaded from Thunderstore.
/// Returns the InstalledMod metadata.
pub async fn install_mod(
    author: &str,
    name: &str,
    version: &str,
    download_url: &str,
    description: &str,
    icon: &str,
    dependencies: &[impl AsRef<str>],
    game_root: &Path,
) -> AppResult<InstalledMod> {
    let full_name = format!("{}-{}", author, name);
    info!("Installing mod: {} v{}", full_name, version);

    // Download the mod ZIP
    let zip_bytes = thunderstore_client::download_mod(download_url).await?;

    // Install from bytes
    install_mod_from_bytes(
        author,
        name,
        version,
        description,
        icon,
        dependencies,
        &zip_bytes,
        game_root,
    )
}

/// Install a mod from ZIP bytes (used by both direct install and dependency install).
pub fn install_mod_from_bytes(
    author: &str,
    name: &str,
    version: &str,
    description: &str,
    icon: &str,
    dependencies: &[impl AsRef<str>],
    zip_bytes: &[u8],
    game_root: &Path,
) -> AppResult<InstalledMod> {
    let full_name = format!("{}-{}", author, name);
    crate::services::profile_manager::validate_name(&full_name)?;
    crate::services::compatibility::reject_symlink_ancestors(&game_root.join("BepInEx"))?;

    // Extract ZIP to temp directory for analysis
    let temp_dir = tempfile::tempdir()?;
    extract_zip(zip_bytes, temp_dir.path())?;

    // Analyze the mod structure and copy to appropriate locations
    let bepinex_dir = game_root.join("BepInEx");
    install_mod_files(temp_dir.path(), &full_name, &bepinex_dir)?;

    // Remove quarantine from any .dylib files
    let plugins_dir = bepinex_dir.join("plugins").join(&full_name);
    if plugins_dir.exists() {
        gatekeeper::remove_quarantine_from_dylibs(&plugins_dir)?;
    }

    let installed = InstalledMod {
        source: None,
        full_name,
        author: author.to_string(),
        name: name.to_string(),
        version: version.to_string(),
        description: description.to_string(),
        enabled: true,
        dependencies: dependencies.iter().map(|d| d.as_ref().to_owned()).collect(),
        installed_at: chrono::Utc::now().to_rfc3339(),
        icon: icon.to_string(),
        keep_version: false,
    };

    info!(
        "Mod installed: {} v{}",
        installed.full_name, installed.version
    );
    Ok(installed)
}

/// Install files that no catalog describes. An earlier copy with the same name is replaced.
pub(crate) fn install_folder(full_name: &str, files: &Path, root: &Path) -> AppResult<()> {
    crate::services::profile_manager::validate_name(full_name)?;
    let bepinex = root.join("BepInEx");
    crate::services::compatibility::reject_symlink_ancestors(&bepinex)?;
    uninstall_mod(full_name, root)?;
    install_mod_files(files, full_name, &bepinex)?;
    let plugins = bepinex.join("plugins").join(full_name);
    if plugins.exists() {
        gatekeeper::remove_quarantine_from_dylibs(&plugins)?;
    }
    Ok(())
}

/// Copy an unpacked mod to where BepInEx looks for it. Like r2modman and Gale, this finds the
/// folders `plugins`, `patchers` and `config` at any depth, because many packages hold them
/// inside `BepInEx/`. Everything else keeps its place, next to the mod.
fn install_mod_files(unpacked: &Path, mod_name: &str, bepinex: &Path) -> AppResult<()> {
    place(unpacked, &bepinex.join("plugins").join(mod_name), mod_name, bepinex)
}

fn place(source: &Path, others: &Path, mod_name: &str, bepinex: &Path) -> AppResult<()> {
    let mut entries = std::fs::read_dir(source)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|e| (e.path().is_dir(), e.file_name()));
    for entry in entries {
        let path = entry.path();
        if !path.is_dir() {
            let target = others.join(entry.file_name());
            crate::services::compatibility::reject_symlink_ancestors(&target)?;
            std::fs::create_dir_all(others)?;
            std::fs::copy(&path, target)?;
            continue;
        }
        match entry.file_name().to_string_lossy().to_lowercase().as_str() {
            "plugins" => copy_dir_contents(&path, &bepinex.join("plugins").join(mod_name))?,
            "patchers" => {
                remove_shared_patchers(&path, &bepinex.join("patchers"))?;
                copy_dir_contents(&path, &bepinex.join("patchers").join(mod_name))?;
            }
            "config" => copy_config_defaults(&path, &bepinex.join("config"))?,
            _ => place(&path, &others.join(entry.file_name()), mod_name, bepinex)?,
        }
    }
    Ok(())
}

/// Before 1.6.0 patchers of all mods lay together in `patchers`, where they stayed when their mod
/// was removed. A copy left there would be loaded a second time.
fn remove_shared_patchers(new: &Path, shared: &Path) -> AppResult<()> {
    for entry in std::fs::read_dir(new)? {
        let entry = entry?;
        let old = shared.join(entry.file_name());
        crate::services::compatibility::reject_symlink_ancestors(&old)?;
        if entry.path().is_dir() && old.is_dir() {
            remove_shared_patchers(&entry.path(), &old)?;
            if dir_is_empty(&old) {
                std::fs::remove_dir(&old)?;
            }
        } else if entry.path().is_file() && old.is_file() {
            std::fs::remove_file(&old)?;
        }
    }
    Ok(())
}

/// Install one downloaded package into a staged game root, after checking that the archive is
/// the package that was planned.
pub fn stage_package(
    p: &crate::models::ThunderstorePackage,
    v: &crate::models::thunderstore::PackageVersion,
    bytes: &[u8],
    root: &std::path::Path,
    enabled: bool,
) -> AppResult<InstalledMod> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
    let mut raw = Vec::new();
    std::io::Read::read_to_end(&mut archive.by_name("manifest.json")?, &mut raw)?;
    let manifest = crate::models::manifest::Manifest::from_slice(&raw)?;
    // Catalogs may add loader requirements absent from the upstream manifest.
    // Reject archive requirements not covered by the already validated plan.
    let covered = manifest.dependencies.iter().all(|dependency| {
        use crate::models::thunderstore::ParsedDependency;
        let Some(required) = ParsedDependency::parse(dependency) else {
            return false;
        };
        v.dependencies.iter().any(|entry| {
            let Some(planned) = ParsedDependency::parse(entry) else {
                return false;
            };
            planned.full_name == required.full_name
                && match (
                    semver::Version::parse(&planned.version),
                    semver::Version::parse(&required.version),
                ) {
                    (Ok(a), Ok(b)) => a >= b,
                    _ => false,
                }
        })
    });
    if manifest.name != p.name || manifest.version_number != v.version_number || !covered {
        return Err(AppError::Mod(
            "Downloaded manifest does not match the selected package/version/dependencies".into(),
        ));
    }
    uninstall_mod(&p.full_name, root)?;
    let mut result = install_mod_from_bytes(
        &p.owner,
        &p.name,
        &v.version_number,
        &v.description,
        &v.icon,
        &v.dependencies,
        bytes,
        root,
    )?;
    if !enabled && root.join("BepInEx/plugins").join(&p.full_name).exists() {
        toggle_mod(&p.full_name, false, root)?;
    }
    result.enabled = enabled;
    result.source = Some(p.source);
    Ok(result)
}

/// The folders that hold a mod's own files, and where they go while the mod is off.
const MOD_DIRS: [(&str, &str); 2] = [("plugins", "plugins_disabled"), ("patchers", "patchers_disabled")];

fn dir_is_empty(path: &Path) -> bool {
    std::fs::read_dir(path).map_or(true, |mut entries| entries.next().is_none())
}

/// Whether anything of an installed mod is there. Its files can go missing, for example after an
/// antivirus scan.
pub fn has_files(m: &InstalledMod, bepinex: &Path) -> bool {
    MOD_DIRS.iter().any(|(on, off)| {
        let path = bepinex.join(if m.enabled { on } else { off }).join(&m.full_name);
        path.is_file() || !dir_is_empty(&path)
    })
}

/// Uninstall a mod by removing its files.
pub fn uninstall_mod(mod_full_name: &str, game_root: &Path) -> AppResult<()> {
    crate::services::profile_manager::validate_name(mod_full_name)?;
    for dir in MOD_DIRS.iter().flat_map(|(on, off)| [on, off]) {
        let path = game_root.join("BepInEx").join(dir).join(mod_full_name);
        if !path.exists() {
            continue;
        }
        crate::services::compatibility::reject_symlink_ancestors(&path)?;
        if path.is_file() {
            std::fs::remove_file(&path)?;
        } else {
            std::fs::remove_dir_all(&path)?;
        }
        debug!("Removed {}", path.display());
    }
    info!("Mod uninstalled: {}", mod_full_name);
    Ok(())
}

/// Enable or disable a mod by moving its folders. Returns whether it is on now.
pub fn toggle_mod(mod_full_name: &str, enable: bool, game_root: &Path) -> AppResult<bool> {
    crate::services::profile_manager::validate_name(mod_full_name)?;
    let bepinex = game_root.join("BepInEx");
    let mut found = false;
    let mut moves = Vec::new();
    for (on, off) in MOD_DIRS {
        let (from, to) = if enable { (off, on) } else { (on, off) };
        let (from, to) = (bepinex.join(from).join(mod_full_name), bepinex.join(to).join(mod_full_name));
        found |= from.exists() || to.exists();
        if from.exists() {
            if to.exists() {
                return Err(both_copies());
            }
            moves.push((from, to));
        }
    }
    if !found {
        return Err(AppError::Mod(format!("Mod '{mod_full_name}' files not found")));
    }
    for (from, to) in moves {
        std::fs::create_dir_all(to.parent().unwrap_or(&bepinex))?;
        move_dir(&from, &to)?;
    }
    info!("{} mod: {}", if enable { "Enabled" } else { "Disabled" }, mod_full_name);
    Ok(enable)
}

fn both_copies() -> AppError {
    AppError::Mod("Both enabled and disabled copies exist. Back them up and resolve the conflict first.".into())
}

/// Get list of installed mods by scanning the BepInEx/plugins directory.
pub fn scan_installed_mods(game_root: &Path) -> AppResult<Vec<String>> {
    let plugins_dir = game_root.join("BepInEx").join("plugins");
    let mut mods = Vec::new();

    if plugins_dir.exists() {
        for entry in std::fs::read_dir(&plugins_dir)? {
            let entry = entry?;
            if entry.path().is_dir() {
                let name = entry.file_name().to_string_lossy().to_string();
                // Skip internal BepInEx directories
                if !name.starts_with('.') {
                    mods.push(name);
                }
            }
        }
    }

    Ok(mods)
}

// --- Helper functions ---

pub(crate) fn extract_zip(zip_bytes: &[u8], target: &Path) -> AppResult<()> {
    let cursor = std::io::Cursor::new(zip_bytes);
    let mut archive = zip::ZipArchive::new(cursor)?;

    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let outpath = target.join(file.mangled_name());

        if file.is_dir() {
            std::fs::create_dir_all(&outpath)?;
        } else {
            if let Some(parent) = outpath.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut outfile = std::fs::File::create(&outpath)?;
            std::io::copy(&mut file, &mut outfile)?;
        }
    }

    Ok(())
}

fn copy_dir_contents(src: &Path, dst: &Path) -> AppResult<()> {
    crate::services::compatibility::reject_symlink_ancestors(dst)?;
    if !src.is_dir() {
        return Ok(());
    }

    std::fs::create_dir_all(dst)?;

    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        crate::services::compatibility::reject_symlink_ancestors(&dst_path)?;

        if src_path.is_dir() {
            copy_dir_contents(&src_path, &dst_path)?;
        } else {
            std::fs::copy(&src_path, &dst_path)?;
        }
    }

    Ok(())
}

fn move_dir(src: &Path, dst: &Path) -> AppResult<()> {
    crate::services::compatibility::reject_symlink_ancestors(src)?;
    crate::services::compatibility::reject_symlink_ancestors(dst)?;
    if dst.exists() {
        return Err(both_copies());
    }
    // Try rename first (fast, same filesystem)
    if std::fs::rename(src, dst).is_ok() {
        return Ok(());
    }

    // Fallback: copy then remove
    if src.is_file() {
        std::fs::copy(src, dst)?;
        std::fs::remove_file(src)?;
    } else {
        copy_dir_contents(src, dst)?;
        std::fs::remove_dir_all(src)?;
    }
    Ok(())
}

fn copy_config_defaults(src: &Path, dst: &Path) -> AppResult<()> {
    crate::services::compatibility::reject_symlink_ancestors(dst)?;
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let dest = dst.join(entry.file_name());
        crate::services::compatibility::reject_symlink_ancestors(&dest)?;
        if entry.path().is_dir() {
            copy_config_defaults(&entry.path(), &dest)?;
        } else if !dest.exists() {
            std::fs::copy(entry.path(), dest)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reinstall_preserves_existing_config_values() {
        let source = tempfile::tempdir().unwrap();
        let game = tempfile::tempdir().unwrap();
        std::fs::create_dir(source.path().join("config")).unwrap();
        std::fs::write(source.path().join("config/custom.cfg"), b"new defaults").unwrap();
        std::fs::create_dir(game.path().join("config")).unwrap();
        std::fs::write(game.path().join("config/custom.cfg"), b"user edits").unwrap();
        install_mod_files(source.path(), "Test-Mod", game.path()).unwrap();
        assert_eq!(
            std::fs::read(game.path().join("config/custom.cfg")).unwrap(),
            b"user edits"
        );
    }

    #[test]
    fn toggles_loose_manual_dll_without_overwriting_conflicts() {
        let game = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(game.path().join("BepInEx/plugins")).unwrap();
        std::fs::write(game.path().join("BepInEx/plugins/Loose.dll"), b"manual").unwrap();
        assert!(!toggle_mod("Loose.dll", false, game.path()).unwrap());
        assert!(toggle_mod("Loose.dll", true, game.path()).unwrap());
        std::fs::write(
            game.path().join("BepInEx/plugins_disabled/Loose.dll"),
            b"conflict",
        )
        .unwrap();
        assert!(toggle_mod("Loose.dll", false, game.path()).is_err());
        assert_eq!(
            std::fs::read(game.path().join("BepInEx/plugins/Loose.dll")).unwrap(),
            b"manual"
        );
    }

    #[test]
    fn installs_root_plugin_and_assets_alongside_config() {
        let source = tempfile::tempdir().unwrap();
        let destination = tempfile::tempdir().unwrap();
        let source = source.path();
        std::fs::create_dir(source.join("config")).unwrap();
        std::fs::write(source.join("config/translation.yml"), "name: test").unwrap();
        std::fs::write(source.join("Wizardry.dll"), b"plugin").unwrap();
        std::fs::write(source.join("wizardry.bundle"), b"assets").unwrap();
        std::fs::write(source.join("manifest.json"), "{}").unwrap();

        install_mod_files(source, "Therzie-Wizardry", destination.path()).unwrap();

        let plugin = destination.path().join("plugins/Therzie-Wizardry");
        assert_eq!(
            std::fs::read(plugin.join("Wizardry.dll")).unwrap(),
            b"plugin"
        );
        assert_eq!(
            std::fs::read(plugin.join("wizardry.bundle")).unwrap(),
            b"assets"
        );
        assert!(destination.path().join("config/translation.yml").is_file());
        assert!(!plugin.join("config").exists());
        assert!(plugin.join("manifest.json").exists());
    }

    #[test]
    fn keeps_standard_plugin_and_patcher_routes() {
        let source = tempfile::tempdir().unwrap();
        let destination = tempfile::tempdir().unwrap();
        for dir in ["plugins", "patchers", "config"] {
            std::fs::create_dir(source.path().join(dir)).unwrap();
        }
        std::fs::write(source.path().join("plugins/Main.dll"), b"main").unwrap();
        std::fs::write(source.path().join("patchers/Patcher.dll"), b"patcher").unwrap();
        std::fs::write(source.path().join("config/test.cfg"), b"config").unwrap();
        std::fs::write(source.path().join("Helper.dll"), b"helper").unwrap();

        install_mod_files(source.path(), "Test-Mod", destination.path()).unwrap();

        assert!(destination
            .path()
            .join("plugins/Test-Mod/Main.dll")
            .is_file());
        assert!(destination
            .path()
            .join("plugins/Test-Mod/Helper.dll")
            .is_file());
        assert!(destination.path().join("patchers/Test-Mod/Patcher.dll").is_file());
        assert!(destination.path().join("config/test.cfg").is_file());
        assert!(!destination
            .path()
            .join("plugins/Test-Mod/patchers")
            .exists());
    }

    fn files(dir: &Path) -> Vec<String> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().is_dir() {
                found.extend(files(&entry.path()).into_iter().map(|f| format!("{name}/{f}")));
            } else {
                found.push(name);
            }
        }
        found.sort();
        found
    }

    fn unpack(paths: &[&str]) -> tempfile::TempDir {
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for path in paths {
            zip.start_file(*path, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(path.as_bytes()).unwrap();
        }
        let dir = tempfile::tempdir().unwrap();
        extract_zip(&zip.finish().unwrap().into_inner(), dir.path()).unwrap();
        dir
    }

    /// The layouts of popular packages.
    #[test]
    fn finds_the_folders_at_any_depth() {
        for (package, expected) in [
            // www_Day_Dream-CessilCellsCeaChells
            (vec!["manifest.json", "BepInEx/patchers/Cells/Cells.dll"], vec!["patchers/A-B/Cells/Cells.dll", "plugins/A-B/manifest.json"]),
            // Modpacks with settings
            (vec!["Bepinex/config/a.cfg", "Bepinex/Config/sub/b.yml"], vec!["config/a.cfg", "config/sub/b.yml"]),
            // ishid4-BetterArchery
            (vec!["BetterArchery/plugins/Better.dll", "BetterArchery/plugins/recipes.json"], vec!["plugins/A-B/Better.dll", "plugins/A-B/recipes.json"]),
            // HappyDragoon-DragoonCapes, packed with Windows paths
            (vec!["plugins\\Capes.dll", "plugins\\Assets\\icon.png"], vec!["plugins/A-B/Assets/icon.png", "plugins/A-B/Capes.dll"]),
            // Files that r2modman would put into one folder, where the last one wins
            (vec!["B.dll", "Texts/English/t.json", "Texts/Turkish/t.json"], vec!["plugins/A-B/B.dll", "plugins/A-B/Texts/English/t.json", "plugins/A-B/Texts/Turkish/t.json"]),
        ] {
            let bepinex = tempfile::tempdir().unwrap();
            install_mod_files(unpack(&package).path(), "A-B", bepinex.path()).unwrap();
            assert_eq!(files(bepinex.path()), expected);
        }
    }

    #[test]
    fn patchers_go_off_and_away_with_their_mod() {
        let game = tempfile::tempdir().unwrap();
        let bepinex = game.path().join("BepInEx");
        std::fs::create_dir_all(bepinex.join("patchers/Shared")).unwrap();
        for old in ["Patcher.dll", "Shared/Deep.dll", "Other.dll"] {
            std::fs::write(bepinex.join("patchers").join(old), b"from an older Macheim").unwrap();
        }
        install_folder("A-B", unpack(&["patchers/Patcher.dll", "patchers/Shared/Deep.dll"]).path(), game.path()).unwrap();
        assert_eq!(files(&bepinex), ["patchers/A-B/Patcher.dll", "patchers/A-B/Shared/Deep.dll", "patchers/Other.dll"]);

        let mut installed: InstalledMod = serde_json::from_value(serde_json::json!({"full_name":"A-B","author":"A","name":"B","version":"1.0.0","description":"","enabled":true,"dependencies":[],"installed_at":""})).unwrap();
        assert!(has_files(&installed, &bepinex));
        assert!(!toggle_mod("A-B", false, game.path()).unwrap());
        assert_eq!(files(&bepinex.join("patchers")), ["Other.dll"]);
        assert!(!has_files(&installed, &bepinex));
        installed.enabled = false;
        assert!(has_files(&installed, &bepinex));
        assert!(toggle_mod("A-B", true, game.path()).unwrap());
        uninstall_mod("A-B", game.path()).unwrap();
        assert_eq!(files(&bepinex), ["patchers/Other.dll"]);
        assert!(toggle_mod("A-B", true, game.path()).is_err());
    }
}
