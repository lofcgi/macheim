//! Install a mod from a `.zip` or `.dll` file on this Mac, for example one from Nexus Mods.
//! The profile lists it like a mod that was copied in by hand: without updates and sharing.
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use super::{mod_installer, profile_manager};
use crate::error::{AppError, AppResult};
use crate::models::manifest::Manifest;
use crate::models::InstalledMod;

const MAX_BYTES: u64 = 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 20_000;

/// A checked file, not installed yet.
#[derive(Debug, Clone, Serialize)]
pub struct LocalMod {
    pub full_name: String,
    /// Only what the file says about itself. Nothing checks it.
    pub version: Option<String>,
    pub description: String,
    pub dependencies: Vec<String>,
    /// The programs inside. The game runs them with the user's rights.
    pub dlls: Vec<String>,
    pub file: PathBuf,
}

impl LocalMod {
    /// How the profile lists it. Version 0.0.0 marks mods that no catalog knows.
    pub fn as_installed(&self) -> InstalledMod {
        let (author, name) = self.full_name.split_once('-').unwrap_or(("Local", &self.full_name));
        InstalledMod {
            source: None,
            full_name: self.full_name.clone(),
            author: author.into(),
            name: name.into(),
            version: "0.0.0".into(),
            description: format!(
                "Installed from the file {}{}. No automatic updates.",
                self.file.file_name().unwrap_or_default().to_string_lossy(),
                self.version.as_ref().map(|v| format!(" (version {v})")).unwrap_or_default(),
            ),
            enabled: true,
            dependencies: self.dependencies.clone(),
            installed_at: chrono::Utc::now().to_rfc3339(),
            icon: String::new(),
            keep_version: false,
        }
    }
}

fn refused(reason: impl std::fmt::Display) -> AppError {
    AppError::Mod(format!("This file was not installed: {reason}. Nothing was changed."))
}

fn has_type(path: &Path, wanted: &str) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(wanted))
}

pub fn is_mod_file(path: &Path) -> bool {
    (has_type(path, "zip") || has_type(path, "dll")) && path.is_file()
}

pub fn read(path: &Path) -> AppResult<LocalMod> {
    let file = std::fs::canonicalize(path)?;
    let stem = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    if std::fs::metadata(&file)?.len() > MAX_BYTES {
        return Err(refused("it is larger than 1 GB"));
    }
    if has_type(&file, "dll") {
        let mut head = [0; 2];
        std::fs::File::open(&file)?.read_exact(&mut head).map_err(|_| refused("it is empty"))?;
        if &head != b"MZ" {
            return Err(refused("it is not a .NET program (.dll)"));
        }
        let dll = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        return named(&stem, None, LocalMod { full_name: String::new(), version: None, description: String::new(), dependencies: vec![], dlls: vec![dll], file });
    }
    if !has_type(&file, "zip") {
        return Err(refused("choose a .zip or .dll file. Unpack .rar and .7z files first"));
    }
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&file)?).map_err(|_| refused("it is not a readable ZIP file"))?;
    if archive.len() > MAX_ENTRIES {
        return Err(refused("it holds too many files"));
    }
    let mut total = 0;
    let mut dlls = Vec::new();
    let mut manifest = None;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let Some(name) = entry.enclosed_name() else {
            return Err(refused("it holds an unsafe file path"));
        };
        if entry.is_symlink() {
            return Err(refused("it holds a link"));
        }
        total += entry.size();
        if total > MAX_BYTES {
            return Err(refused("it unpacks to more than 1 GB"));
        }
        let lower = name.to_string_lossy().to_lowercase();
        if lower.ends_with("bepinex.preloader.dll") || lower.ends_with("libdoorstop.dylib") {
            return Err(refused("it holds BepInEx itself, which Macheim installs in setup"));
        }
        if has_type(&name, "dll") {
            dlls.push(name.to_string_lossy().into_owned());
        }
        if name == Path::new("manifest.json") {
            let mut raw = Vec::new();
            entry.by_ref().take(1024 * 1024).read_to_end(&mut raw)?;
            manifest = Manifest::from_slice(&raw).ok();
        }
    }
    if dlls.is_empty() {
        return Err(refused("it holds no mod (.dll)"));
    }
    let local = LocalMod {
        full_name: String::new(),
        version: manifest.as_ref().map(|m| m.version_number.clone()),
        description: manifest.as_ref().map(|m| m.description.clone()).unwrap_or_default(),
        dependencies: manifest.as_ref().map(|m| m.dependencies.clone()).unwrap_or_default(),
        dlls,
        file,
    };
    named(&stem, manifest.map(|m| m.name), local)
}

/// Name it after the package inside, or after the file without the numbers that Nexus Mods adds.
fn named(stem: &str, package: Option<String>, mut local: LocalMod) -> AppResult<LocalMod> {
    static NEXUS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:[-_ ]v?\d[\w.]*)+(?: ?\(\d+\))?$").unwrap());
    let author = package.as_ref().and_then(|name| stem.strip_suffix(&format!("-{}", local.version.as_deref()?))?.strip_suffix(&format!("-{name}")));
    let name = package.clone().unwrap_or_else(|| NEXUS.replace(stem, "").into_owned());
    let name: String = name.chars().filter(|c| c.is_alphanumeric() || "_- .".contains(*c)).collect();
    let name = name.trim_matches([' ', '.', '-']).replace([' ', '-'], "_");
    if name.is_empty() {
        return Err(refused("its name has no letters or numbers"));
    }
    local.full_name = format!("{}-{name}", author.unwrap_or("Local"));
    profile_manager::validate_name(&local.full_name)?;
    Ok(local)
}

/// Put the mod into the folder that holds `BepInEx`, replacing an earlier copy of the same name.
pub fn stage(local: &LocalMod, root: &Path) -> AppResult<InstalledMod> {
    let work = tempfile::tempdir()?;
    let unpacked = work.path().join("mod");
    std::fs::create_dir(&unpacked)?;
    if has_type(&local.file, "dll") {
        std::fs::copy(&local.file, unpacked.join(local.file.file_name().unwrap_or_default()))?;
    } else {
        mod_installer::extract_zip(&std::fs::read(&local.file)?, &unpacked)?;
    }
    let source = bepinex_folder(&unpacked, 3).unwrap_or(unpacked);
    mod_installer::install_folder(&local.full_name, &source, root)?;
    Ok(local.as_installed())
}

/// Some archives hold the whole path from the game folder down.
fn bepinex_folder(dir: &Path, depth: usize) -> Option<PathBuf> {
    let folders: Vec<_> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    folders
        .iter()
        .find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("BepInEx")))
        .cloned()
        .or_else(|| (depth > 0).then(|| folders.iter().find_map(|p| bepinex_folder(p, depth - 1))).flatten())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip(dir: &Path, name: &str, files: &[(&str, &[u8])]) -> PathBuf {
        let path = dir.join(name);
        let mut writer = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        for (name, data) in files {
            writer.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap();
        path
    }

    #[test]
    fn installs_the_usual_layouts() {
        let dir = tempfile::tempdir().unwrap();
        let layouts: [(&str, &[(&str, &[u8])], &str, &str); 4] = [
            ("Better Boats-1234-1-0-2-1690000000.zip", &[("BetterBoats.dll", b"MZ")], "Local-Better_Boats", "BetterBoats.dll"),
            ("Boats v2.zip", &[("Boats/Boats.dll", b"MZ"), ("Boats/data.json", b"{}")], "Local-Boats", "Boats/data.json"),
            ("Deep.zip", &[("Valheim/BepInEx/plugins/Deep/Deep.dll", b"MZ"), ("Valheim/BepInEx/config/deep.cfg", b"a")], "Local-Deep", "Deep/Deep.dll"),
            ("Team-Mod-1.2.3.zip", &[("manifest.json", br#"{"name":"Mod","version_number":"1.2.3","description":"d","dependencies":["A-B-1.0.0"]}"#), ("plugins/Mod.dll", b"MZ")], "Team-Mod", "Mod.dll"),
        ];
        for (file, files, full_name, expected) in layouts {
            let root = tempfile::tempdir().unwrap();
            let local = read(&zip(dir.path(), file, files)).unwrap();
            assert_eq!(local.full_name, full_name);
            let installed = stage(&local, root.path()).unwrap();
            assert_eq!((installed.version.as_str(), installed.source), ("0.0.0", None), "never updated or shared");
            assert!(root.path().join("BepInEx/plugins").join(full_name).join(expected).is_file(), "{file}");
        }
        let local = read(&dir.path().join("Team-Mod-1.2.3.zip")).unwrap();
        assert_eq!((local.version.as_deref(), local.dependencies.len()), (Some("1.2.3"), 1));
        let dll = dir.path().join("Solo.dll");
        std::fs::write(&dll, b"MZ..").unwrap();
        let root = tempfile::tempdir().unwrap();
        stage(&read(&dll).unwrap(), root.path()).unwrap();
        assert!(root.path().join("BepInEx/plugins/Local-Solo/Solo.dll").is_file());
    }

    #[test]
    fn refuses_what_is_not_a_mod() {
        let dir = tempfile::tempdir().unwrap();
        for (name, files) in [
            ("texture.zip", &[("a.png", b"x".as_slice())][..]),
            ("loader.zip", &[("BepInEx/core/BepInEx.Preloader.dll", b"MZ".as_slice())][..]),
            ("escape.zip", &[("../../evil.dll", b"MZ".as_slice())][..]),
        ] {
            assert!(read(&zip(dir.path(), name, files)).is_err(), "{name}");
        }
        for (name, data) in [("fake.dll", b"#!/bin/sh".as_slice()), ("a.rar", b"Rar!"), ("broken.zip", b"PK")] {
            let path = dir.path().join(name);
            std::fs::write(&path, data).unwrap();
            assert!(read(&path).is_err(), "{name}");
        }
    }
}
