//! Sharing a profile as one file (#36).
//!
//! The file is the `.r2z` archive that r2modman and Gale also write: a mod list in `export.r2x`
//! and the settings under `config/`. Mods are never in it; every import downloads them from the
//! catalogs. A shared file was made by someone else, so nothing in it is trusted: it is read in
//! memory within fixed limits, only known kinds of settings files are kept, and an import always
//! builds a new profile.
use std::collections::{BTreeMap, HashSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use futures_util::{stream, StreamExt};
use regex::Regex;
use serde::{Deserialize, Serialize};

use super::{mod_installer, profile_manager};
use crate::error::{AppError, AppResult};
use crate::models::{
    profile::CatalogSource, thunderstore::ParsedDependency, InstalledMod, Profile,
    ThunderstorePackage,
};

const LIST_ENTRY: &str = "export.r2x";
const COMMUNITY: &str = "valheim";
/// Setup installs the loader, so it is never a regular mod in a Macheim profile.
const LOADER: &str = "denikson-BepInExPack_Valheim";
const CODE_PREFIX: &str = "#r2modman";
/// Name of the folder an import works in, next to `profiles`.
const WORK_PREFIX: &str = ".macheim-import-";

const MIB: u64 = 1024 * 1024;
const MAX_ARCHIVE_BYTES: u64 = 100 * MIB;
const MAX_FILE_BYTES: u64 = 10 * MIB;
const MAX_TOTAL_BYTES: u64 = 100 * MIB;
const MAX_ENTRIES: usize = 10_000;
const MAX_MODS: usize = 1_000;

const TEXT_TYPES: [&str; 15] = [
    "cfg", "json", "jsonc", "yml", "yaml", "txt", "ini", "toml", "xml", "csv", "tsv", "md", "lang",
    "properties", "conf",
];
const MEDIA_TYPES: [&str; 6] = ["png", "jpg", "jpeg", "ogg", "wav", "mp3"];

fn refused(reason: impl std::fmt::Display) -> AppError {
    AppError::Profile(format!("This file was not imported: {reason}. Nothing was changed."))
}

// ── What a profile file may hold ────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LeftOut {
    pub path: String,
    pub reason: String,
}

/// Why a file under `BepInEx/config` is not shared. Export and import follow the same rule.
fn not_shared(path: &str) -> Option<&'static str> {
    if path.split('/').any(|part| part.starts_with('.')) {
        return Some("hidden file");
    }
    if path.eq_ignore_ascii_case("BepInEx.cfg") {
        return Some("loader settings, set up on each computer");
    }
    if is_text(path) || has_type(path, &MEDIA_TYPES) {
        None
    } else {
        Some("not a settings file type")
    }
}

pub(crate) fn is_text(path: &str) -> bool {
    has_type(path, &TEXT_TYPES)
}

fn has_type(path: &str, types: &[&str]) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|e| types.iter().any(|known| e.eq_ignore_ascii_case(known)))
}

/// A program renamed to `something.cfg` is still a program.
pub(crate) fn looks_like_program(bytes: &[u8]) -> bool {
    const MACH_O: [[u8; 4]; 5] = [
        [0xfe, 0xed, 0xfa, 0xce],
        [0xfe, 0xed, 0xfa, 0xcf],
        [0xce, 0xfa, 0xed, 0xfe],
        [0xcf, 0xfa, 0xed, 0xfe],
        [0xca, 0xfe, 0xba, 0xbe],
    ];
    bytes.starts_with(b"MZ")
        || bytes.starts_with(b"\x7fELF")
        || bytes.starts_with(b"#!")
        || MACH_O.iter().any(|magic| bytes.starts_with(magic))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListFile {
    profile_name: String,
    mods: Vec<ListMod>,
    /// Gale names the game. r2modman does not.
    #[serde(default)]
    community: Option<String>,
    /// Written by Macheim: mods that no catalog can supply.
    #[serde(default)]
    not_shared: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListMod {
    name: String,
    #[serde(alias = "versionNumber")]
    version: ListVersion,
    #[serde(default = "enabled_by_default")]
    enabled: bool,
    /// `Thunderstore` or `Hexium`, the names Gale uses.
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    keep_version: bool,
    /// Written by Macheim for versions such as `1.0.0-beta.1+2`. Gale has `pre` for the beta part.
    #[serde(default)]
    full_version: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ListVersion {
    major: u64,
    minor: u64,
    patch: u64,
    #[serde(default)]
    pre: Option<String>,
}

fn enabled_by_default() -> bool {
    true
}

// ── Export ──────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
pub struct ExportFile {
    pub path: String,
    pub size: u64,
    /// Set when the file seems to hold a password, a key or a personal path.
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExportPreview {
    pub mods: usize,
    /// Mods installed by hand. The file can only name them.
    pub manual: Vec<String>,
    pub files: Vec<ExportFile>,
    pub left_out: Vec<LeftOut>,
}

/// What sharing this profile would put in the file. `bepinex` is the live folder for the active
/// profile and the saved one for any other.
pub fn preview_export(profile: &Profile, bepinex: &Path) -> AppResult<ExportPreview> {
    list_export(profile, bepinex, privacy_warning)
}

fn list_export(
    profile: &Profile,
    bepinex: &Path,
    warn: fn(&str) -> Option<String>,
) -> AppResult<ExportPreview> {
    let (mods, manual) = split_mods(profile, bepinex)?;
    let mut preview = ExportPreview { mods: mods.len(), manual, files: vec![], left_out: vec![] };
    let config = bepinex.join("config");
    if config.exists() {
        scan_configs(&config, "", &mut preview, warn)?;
    }
    preview.files.sort_by(|a, b| a.path.cmp(&b.path));
    preview.left_out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(preview)
}

fn split_mods(profile: &Profile, bepinex: &Path) -> AppResult<(Vec<InstalledMod>, Vec<String>)> {
    let mut profile = profile.clone();
    profile_manager::register_manual_mods(&mut profile, bepinex)?;
    let (mods, manual): (Vec<_>, Vec<_>) = profile
        .mods
        .into_iter()
        .filter(|m| m.full_name != LOADER)
        .partition(|m| m.version != "0.0.0" && semver::Version::parse(&m.version).is_ok());
    Ok((mods, manual.into_iter().map(|m| m.full_name).collect()))
}

fn scan_configs(
    dir: &Path,
    prefix: &str,
    preview: &mut ExportPreview,
    warn: fn(&str) -> Option<String>,
) -> AppResult<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = format!("{prefix}{}", entry.file_name().to_string_lossy());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            scan_configs(&entry.path(), &format!("{path}/"), preview, warn)?;
            continue;
        }
        let size = entry.metadata()?.len();
        let mut leave_out = |reason: &str| {
            preview.left_out.push(LeftOut { path: path.clone(), reason: reason.into() })
        };
        if !kind.is_file() {
            leave_out("link");
        } else if let Some(reason) = not_shared(&path) {
            leave_out(reason);
        } else if size > MAX_FILE_BYTES {
            leave_out("larger than 10 MB");
        } else {
            let bytes = std::fs::read(entry.path())?;
            if looks_like_program(&bytes) {
                leave_out("looks like a program");
            } else {
                let warning = if is_text(&path) { warn(&String::from_utf8_lossy(&bytes)) } else { None };
                preview.files.push(ExportFile { path, size, warning });
            }
        }
    }
    Ok(())
}

/// A hint for the person who shares, not a guarantee: the dialog asks them to check the rest.
pub(crate) fn privacy_warning(text: &str) -> Option<String> {
    // The full pattern is slow on megabytes of game data, so it only runs on lines with a hint.
    static HINT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)passw|passphrase|token|secret|api[ _-]?key|private[ _-]?key|webhook").unwrap()
    });
    static SECRET: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"(?i)["']?([\w.\- ]{0,60}(?:password|passwd|passphrase|token|secret|api[ _-]?key|private[ _-]?key|webhook)[\w.\- ]{0,60})["']?\s*[:=]\s*("[^"]*"|'[^']*'|[^\s,}\]][^,}\]]*)"#,
        )
        .unwrap()
    });
    static PERSONAL_PATH: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)(?:/Users/|/home/|[a-z]:\\{1,2}Users\\{1,2})[^/\\\s]").unwrap());
    static WEBHOOK: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)discord(?:app)?\.com/api/webhooks/\w").unwrap());

    let lines = || {
        text.lines()
            .map(str::trim)
            .filter(|line| !["#", ";", "//"].iter().any(|comment| line.starts_with(comment)))
    };
    for line in lines() {
        if !HINT.is_match(line) {
            continue;
        }
        if WEBHOOK.is_match(line) {
            return Some("Has a private Discord address (webhook)".into());
        }
        for found in SECRET.captures_iter(line) {
            let key = found[1].trim();
            let value = found[2].trim().trim_matches(['"', '\'']);
            if is_secret(key, value) {
                return Some(format!("May hold a password or key: {key}"));
            }
        }
    }
    lines()
        .any(|line| PERSONAL_PATH.is_match(line))
        .then(|| "Names a personal folder on this computer".into())
}

/// Game data is full of "tokens" with prices and labels, so only a password may be short.
pub(crate) fn is_secret(key: &str, value: &str) -> bool {
    let flag = ["true", "false", "null", "none"].iter().any(|v| value.eq_ignore_ascii_case(v));
    if value.is_empty() || flag || value.starts_with(['[', '{', '$']) {
        return false;
    }
    key.to_lowercase().contains("pass") || (value.len() >= 12 && !value.contains(char::is_whitespace))
}

/// Write the share file with only the settings the user ticked.
pub fn export(profile: &Profile, bepinex: &Path, selected: &[String], target: &Path) -> AppResult<()> {
    let (mods, manual) = split_mods(profile, bepinex)?;
    if mods.is_empty() {
        return Err(AppError::Profile(
            "This profile has no mods from Thunderstore or Hexium to share.".into(),
        ));
    }
    let selected: HashSet<_> = selected.iter().map(String::as_str).collect();
    // The user has seen the warnings already.
    let mut files = list_export(profile, bepinex, |_| None)?.files;
    files.retain(|file| selected.contains(file.path.as_str()));
    if files.len() != selected.len() {
        return Err(AppError::Profile(
            "The settings files changed. Open Share again and check the list.".into(),
        ));
    }
    if files.iter().map(|f| f.size).sum::<u64>() > MAX_TOTAL_BYTES {
        return Err(AppError::Profile(
            "The selected settings are larger than 100 MB. Choose fewer files.".into(),
        ));
    }

    let parent = target
        .parent()
        .ok_or_else(|| AppError::Profile("Choose a folder for the file.".into()))?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    {
        let mut zip = zip::ZipWriter::new(temp.as_file_mut());
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        zip.start_file(LIST_ENTRY, options)?;
        zip.write_all(&list_file(&profile.name, &mods, &manual)?)?;
        for file in &files {
            zip.start_file(format!("config/{}", file.path), options)?;
            zip.write_all(&std::fs::read(bepinex.join("config").join(&file.path))?)?;
        }
        zip.finish()?;
    }
    temp.as_file().sync_all()?;
    temp.persist(target).map_err(|e| AppError::Io(e.error))?;
    Ok(())
}

/// The same content as text for Thunderstore's profile codes.
pub fn code_body(profile: &Profile, bepinex: &Path, selected: &[String]) -> AppResult<String> {
    use base64::Engine;
    let work = tempfile::tempdir()?;
    let file = work.path().join("profile.r2z");
    export(profile, bepinex, selected, &file)?;
    let data = base64::engine::general_purpose::STANDARD.encode(std::fs::read(file)?);
    Ok(format!("{CODE_PREFIX}\n{data}"))
}

/// JSON is also YAML, and it leaves no doubt about which values are text.
fn list_file(name: &str, mods: &[InstalledMod], manual: &[String]) -> AppResult<Vec<u8>> {
    let entry = |name: &str, v: &semver::Version, enabled, source, keep_version| {
        let mut entry = serde_json::json!({
            "name": name,
            "version": {"major": v.major, "minor": v.minor, "patch": v.patch},
            "enabled": enabled,
            "source": match source { CatalogSource::Thunderstore => "Thunderstore", CatalogSource::Hexium => "Hexium" },
            "keepVersion": keep_version,
        });
        if !v.pre.is_empty() || !v.build.is_empty() {
            entry["version"]["pre"] = v.pre.as_str().into();
            entry["fullVersion"] = v.to_string().into();
        }
        entry
    };
    let mut list = Vec::new();
    // Other mod managers install the loader from the list too.
    let loader = mods
        .iter()
        .flat_map(|m| &m.dependencies)
        .filter_map(|d| ParsedDependency::parse(d))
        .filter(|d| d.full_name == LOADER)
        .filter_map(|d| semver::Version::parse(&d.version).ok())
        .max();
    if let Some(version) = loader {
        list.push(entry(LOADER, &version, true, CatalogSource::Thunderstore, false));
    }
    for m in mods {
        let version = semver::Version::parse(&m.version)
            .map_err(|_| AppError::Profile(format!("Unknown version of {}", m.full_name)))?;
        let source = m.source.unwrap_or_default();
        list.push(entry(&m.full_name, &version, m.enabled, source, m.keep_version));
    }
    Ok(serde_json::to_vec_pretty(&serde_json::json!({
        "profileName": name,
        "community": COMMUNITY,
        "mods": list,
        "notShared": manual,
    }))?)
}

// ── Reading a shared file ───────────────────────────────────────

#[derive(Debug, Clone)]
struct SharedMod {
    full_name: String,
    version: String,
    enabled: bool,
    keep_version: bool,
    source: Option<CatalogSource>,
}

/// A checked share file, held in memory between the preview and the import.
#[derive(Debug, Clone)]
pub struct SharedProfile {
    name: String,
    mods: Vec<SharedMod>,
    manual: Vec<String>,
    configs: BTreeMap<String, Vec<u8>>,
    left_out: Vec<LeftOut>,
}

pub fn read_file(path: &Path) -> AppResult<SharedProfile> {
    let file = std::fs::File::open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(refused("it is not a file"));
    }
    if metadata.len() > MAX_ARCHIVE_BYTES {
        return Err(refused("it is larger than 100 MB"));
    }
    let mut bytes = Vec::new();
    file.take(MAX_ARCHIVE_BYTES).read_to_end(&mut bytes)?;
    read_archive(&bytes)
}

/// The body that Thunderstore and Hexium return for a profile code.
pub fn read_code_body(body: &str) -> AppResult<SharedProfile> {
    use base64::Engine;
    let data: String = body
        .trim_start()
        .strip_prefix(CODE_PREFIX)
        .ok_or_else(|| refused("the code does not lead to a mod profile"))?
        .split_whitespace()
        .collect();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|_| refused("the profile behind the code is damaged"))?;
    read_archive(&bytes)
}

pub fn is_code(code: &str) -> bool {
    code.len() == 36
        && code.char_indices().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        })
}

fn read_archive(bytes: &[u8]) -> AppResult<SharedProfile> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|_| refused("it is not a profile file (.r2z)"))?;
    if archive.len() > MAX_ENTRIES {
        return Err(refused("it holds too many files"));
    }
    let mut list = None;
    let mut configs = BTreeMap::new();
    let mut left_out = Vec::new();
    let mut seen = HashSet::new();
    let mut remaining = MAX_TOTAL_BYTES;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|_| refused("part of it cannot be read"))?;
        let path = clean_path(entry.name())?;
        // Regular files, folders, or no type at all: some Windows tools write none.
        if !matches!(entry.unix_mode().unwrap_or(0) & 0o170000, 0 | 0o100000 | 0o040000) {
            return Err(refused(format!("{path} is a link or a special file")));
        }
        if entry.is_dir() || path.is_empty() {
            continue;
        }
        let is_list = path.eq_ignore_ascii_case(LIST_ENTRY);
        // r2modman writes `config/`, Gale writes `BepInEx/config/`.
        let config = path.strip_prefix("config/").or_else(|| path.strip_prefix("BepInEx/config/"));
        let mut leave_out = |path: &str, reason: &str| {
            left_out.push(LeftOut { path: path.into(), reason: reason.into() })
        };
        if !is_list {
            let Some(config) = config else {
                leave_out(&path, "outside the settings folder");
                continue;
            };
            if let Some(reason) = not_shared(config) {
                leave_out(config, reason);
                continue;
            }
            if entry.size() > MAX_FILE_BYTES {
                leave_out(config, "larger than 10 MB");
                continue;
            }
        }
        // The sizes in the archive are claims. Count what really comes out.
        let limit = MAX_FILE_BYTES.min(remaining);
        let mut data = Vec::new();
        entry
            .by_ref()
            .take(limit + 1)
            .read_to_end(&mut data)
            .map_err(|_| refused(format!("{path} is damaged")))?;
        if data.len() as u64 > limit {
            return Err(refused("it unpacks to more than Macheim accepts"));
        }
        remaining -= data.len() as u64;
        if is_list {
            if list.replace(data).is_some() {
                return Err(refused("it holds two mod lists"));
            }
            continue;
        }
        let config = config.unwrap_or_default();
        if looks_like_program(&data) {
            leave_out(config, "looks like a program");
        } else if !seen.insert(config.to_lowercase()) {
            leave_out(config, "same name as another file");
        } else {
            configs.insert(config.to_string(), data);
        }
    }
    let list = list.ok_or_else(|| refused("it has no mod list (export.r2x)"))?;
    let (name, mods, manual) = read_list(&list)?;
    Ok(SharedProfile { name, mods, manual, configs, left_out })
}

/// A relative path with `/` separators, or an error for anything that tries to leave the folder.
pub(crate) fn clean_path(name: &str) -> AppResult<String> {
    let name = name.replace('\\', "/");
    let unsafe_part = |part: &str| {
        part == ".." || part.len() > 255 || part.contains(':') || part.chars().any(char::is_control)
    };
    if name.starts_with('/') || name.len() > 900 || name.split('/').any(unsafe_part) {
        return Err(refused("it holds an unsafe file path"));
    }
    let parts: Vec<_> = name.split('/').filter(|part| !part.is_empty() && *part != ".").collect();
    Ok(parts.join("/"))
}

fn read_list(bytes: &[u8]) -> AppResult<(String, Vec<SharedMod>, Vec<String>)> {
    let text = std::str::from_utf8(bytes).map_err(|_| refused("its mod list is not text"))?;
    let text = text.trim_start_matches('\u{feff}');
    let options = serde_saphyr::options! {
        budget: serde_saphyr::budget! { max_anchors: 0, max_aliases: 0, max_depth: 16, max_nodes: 100_000, },
    };
    let list: ListFile = serde_saphyr::from_str_with_options(text, options)
        .map_err(|_| refused("its mod list cannot be read"))?;
    if list.community.as_deref().is_some_and(|game| !game.eq_ignore_ascii_case(COMMUNITY)) {
        return Err(refused("it is for another game"));
    }
    if list.mods.len() > MAX_MODS || list.not_shared.len() > MAX_MODS {
        return Err(refused("it lists too many mods"));
    }
    let mut seen = HashSet::new();
    let mut mods = Vec::new();
    for m in list.mods {
        profile_manager::validate_name(&m.name)
            .map_err(|_| refused("its mod list holds an unsafe name"))?;
        if !seen.insert(m.name.clone()) {
            return Err(refused(format!("it lists {} twice", m.name)));
        }
        if m.name == LOADER {
            continue;
        }
        let source = m.source.as_deref().and_then(|s| match s.to_lowercase().as_str() {
            "thunderstore" => Some(CatalogSource::Thunderstore),
            "hexium" => Some(CatalogSource::Hexium),
            _ => None,
        });
        let ListVersion { major, minor, patch, pre } = m.version;
        let version = m
            .full_version
            .or_else(|| Some(format!("{major}.{minor}.{patch}-{}", pre?)))
            .and_then(|full| semver::Version::parse(&full).ok())
            .filter(|v| (v.major, v.minor, v.patch) == (major, minor, patch))
            .unwrap_or_else(|| semver::Version::new(major, minor, patch));
        mods.push(SharedMod {
            full_name: m.name,
            version: version.to_string(),
            enabled: m.enabled,
            keep_version: m.keep_version,
            source,
        });
    }
    let mut manual = list.not_shared;
    manual.retain(|name| profile_manager::validate_name(name).is_ok());
    Ok((list.profile_name, mods, manual))
}

// ── Import ──────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
pub struct PlannedMod {
    pub full_name: String,
    pub version: String,
    pub enabled: bool,
    pub keep_version: bool,
    pub source: CatalogSource,
    /// The sender had it from the other catalog, which no longer offers this version.
    pub other_source: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unavailable {
    pub full_name: String,
    pub version: String,
    pub reason: String,
    pub needed_by: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportPreview {
    pub id: u32,
    pub name: String,
    pub mods: Vec<PlannedMod>,
    pub unavailable: Vec<Unavailable>,
    pub manual: Vec<String>,
    pub config_files: Vec<String>,
    pub config_bytes: u64,
    pub left_out: Vec<LeftOut>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportResult {
    pub profile: Profile,
    pub config_files: usize,
    /// Mods whose download did not match the catalog entry. Everything else was installed.
    pub failed: Vec<Unavailable>,
}

pub fn preview_import(
    shared: &SharedProfile,
    id: u32,
    packages: &[ThunderstorePackage],
    profiles_dir: &Path,
) -> ImportPreview {
    let (mods, unavailable) = plan(shared, packages);
    ImportPreview {
        id,
        name: free_name(&shared.name, profiles_dir),
        mods,
        unavailable,
        manual: shared.manual.clone(),
        config_files: shared.configs.keys().cloned().collect(),
        config_bytes: shared.configs.values().map(|data| data.len() as u64).sum(),
        left_out: shared.left_out.clone(),
    }
}

fn find<'a>(
    packages: &'a [ThunderstorePackage],
    full_name: &str,
    version: &str,
    source: CatalogSource,
) -> Option<(&'a ThunderstorePackage, &'a crate::models::thunderstore::PackageVersion)> {
    let package = packages.iter().find(|p| p.full_name == full_name && p.source == source)?;
    let version = package.versions.iter().find(|v| v.version_number == version)?;
    Some((package, version))
}

/// The exact versions of the list, not the newest ones and not extra dependencies: the friend
/// gets the same state. Both catalogs are searched, the sender's own first.
fn plan(
    shared: &SharedProfile,
    packages: &[ThunderstorePackage],
) -> (Vec<PlannedMod>, Vec<Unavailable>) {
    use CatalogSource::{Hexium, Thunderstore};
    let mut mods = Vec::new();
    let mut unavailable = Vec::new();
    let mut dependencies = Vec::new();
    for m in &shared.mods {
        let order = match m.source {
            Some(Hexium) => [Hexium, Thunderstore],
            _ => [Thunderstore, Hexium],
        };
        let found = order.into_iter().find_map(|source| find(packages, &m.full_name, &m.version, source));
        if let Some((package, version)) = found {
            dependencies.push((&m.full_name, &version.dependencies));
            mods.push(PlannedMod {
                full_name: m.full_name.clone(),
                version: m.version.clone(),
                enabled: m.enabled,
                keep_version: m.keep_version,
                source: package.source,
                other_source: m.source.is_some_and(|source| source != package.source),
            });
            continue;
        }
        let known = packages.iter().any(|p| p.full_name == m.full_name);
        unavailable.push(Unavailable {
            full_name: m.full_name.clone(),
            version: m.version.clone(),
            reason: if known { "this version is no longer offered" } else { "not on Thunderstore or Hexium" }.into(),
            needed_by: vec![],
        });
    }
    for missing in &mut unavailable {
        missing.needed_by = dependencies
            .iter()
            .filter(|(_, needs)| {
                needs
                    .iter()
                    .filter_map(|d| ParsedDependency::parse(d))
                    .any(|d| d.full_name == missing.full_name)
            })
            .map(|(name, _)| name.to_string())
            .collect();
    }
    (mods, unavailable)
}

/// The sender's profile name, made safe and unused.
fn free_name(wanted: &str, profiles_dir: &Path) -> String {
    let mut name: String = wanted
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | ':') { '-' } else { c })
        .filter(|c| !c.is_control())
        .collect();
    while name.len() > 100 {
        name.pop();
    }
    let name = name.trim_start_matches(['.', ' ']).trim();
    let name = if name.is_empty() { "Imported" } else { name };
    let taken = |name: &str| profiles_dir.join(name).symlink_metadata().is_ok();
    if !taken(name) {
        return name.into();
    }
    (2..)
        .map(|n| format!("{name} {n}"))
        .find(|name| !taken(name))
        .unwrap_or_default()
}

/// Build the new profile next to the others and move it into place only when it is complete.
/// The game folder and the existing profiles are not touched.
pub async fn import<F, Fut>(
    shared: &SharedProfile,
    name: &str,
    with_configs: bool,
    packages: &[ThunderstorePackage],
    profiles_dir: &Path,
    download: F,
    progress: impl Fn(usize, usize, &str),
) -> AppResult<ImportResult>
where
    F: Fn(String) -> Fut,
    Fut: std::future::Future<Output = AppResult<Vec<u8>>>,
{
    profile_manager::validate_name(name)?;
    let target = profiles_dir.join(name);
    let ensure_free = || {
        if target.symlink_metadata().is_ok() {
            return Err(AppError::Profile(format!(
                "A profile named \"{name}\" already exists. Choose another name."
            )));
        }
        Ok(())
    };
    ensure_free()?;
    super::compatibility::reject_symlink_ancestors(profiles_dir)?;
    std::fs::create_dir_all(profiles_dir)?;
    let data_dir = profiles_dir.parent().unwrap_or(profiles_dir);
    remove_abandoned_imports(data_dir, std::time::Duration::from_secs(24 * 60 * 60));
    let work = tempfile::Builder::new().prefix(WORK_PREFIX).tempdir_in(data_dir)?;
    let stage = work.path().join("profile");
    for sub in profile_manager::SYNC_DIRS {
        std::fs::create_dir_all(stage.join("BepInEx").join(sub))?;
    }
    // Before the mods: an installer only fills in settings that are not there yet.
    let configs = if with_configs { Some(&shared.configs) } else { None };
    for (path, data) in configs.into_iter().flatten() {
        write_config(&stage.join("BepInEx/config"), path, data)?;
    }

    let (mods, _) = plan(shared, packages);
    let mut profile = Profile::new(name.into(), "Imported from a shared file".into());
    let mut failed = Vec::new();
    let total = mods.len();
    let download = &download;
    let pending: Vec<_> = mods
        .iter()
        .map(|m| async move {
            let (package, version) = find(packages, &m.full_name, &m.version, m.source)
                .ok_or_else(|| AppError::Mod(format!("{} is no longer in the catalog", m.full_name)))?;
            let bytes = download(version.download_url.clone()).await?;
            AppResult::Ok((m, package, version, bytes))
        })
        .collect();
    let mut downloads = std::pin::pin!(stream::iter(pending).buffered(4));
    while let Some(downloaded) = downloads.next().await {
        // A lost connection ends the import with nothing created, so it can simply be repeated.
        let (m, package, version, bytes) = downloaded?;
        progress(profile.mods.len() + failed.len() + 1, total, &m.full_name);
        match mod_installer::stage_package(package, version, &bytes, &stage, m.enabled) {
            Ok(mut installed) => {
                installed.keep_version = m.keep_version;
                profile.mods.push(installed);
            }
            Err(error) => {
                tracing::warn!("Could not install {} from a shared profile: {error}", m.full_name);
                mod_installer::uninstall_mod(&m.full_name, &stage)?;
                failed.push(Unavailable {
                    full_name: m.full_name.clone(),
                    version: m.version.clone(),
                    reason: error.to_string(),
                    needed_by: vec![],
                });
            }
        }
    }
    if total > 0 && profile.mods.is_empty() {
        return Err(AppError::Profile(format!(
            "None of the mods could be installed ({}). No profile was created.",
            failed.first().map(|f| f.reason.as_str()).unwrap_or_default()
        )));
    }
    std::fs::write(stage.join("profile.json"), serde_json::to_vec_pretty(&profile)?)?;
    ensure_free()?;
    std::fs::rename(&stage, &target)?;
    Ok(ImportResult { profile, config_files: configs.map_or(0, |c| c.len()), failed })
}

/// Quitting during an import leaves its half-built folder behind, which can be large.
fn remove_abandoned_imports(data_dir: &Path, older_than: std::time::Duration) {
    let Ok(entries) = std::fs::read_dir(data_dir) else { return };
    for entry in entries.flatten() {
        let ours = entry.file_name().to_string_lossy().starts_with(WORK_PREFIX);
        let folder = entry.file_type().is_ok_and(|t| t.is_dir());
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|time| time.elapsed().is_ok_and(|age| age >= older_than));
        if ours && folder && old {
            if let Err(error) = std::fs::remove_dir_all(entry.path()) {
                tracing::warn!("Could not remove an abandoned import: {error}");
            }
        }
    }
}

/// `create_new` never follows a link and never replaces a file, even when two names only differ
/// in a way the disk ignores.
fn write_config(root: &Path, path: &str, data: &[u8]) -> AppResult<()> {
    let target: PathBuf = root.join(path);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)
        .map_err(|e| refused(format!("the settings file {path} cannot be written ({e})")))?
        .write_all(data)?;
    Ok(())
}

#[cfg(test)]
#[path = "profile_share_tests.rs"]
mod tests;
