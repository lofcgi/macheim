use super::*;
use zip::write::SimpleFileOptions;

const LIST: &str = r#"
profileName: Friends
mods:
  - name: denikson-BepInExPack_Valheim
    version: { major: 5, minor: 4, patch: 2351 }
    enabled: true
  - name: Team-Library
    version:
      major: 1
      minor: 2
      patch: 3
    enabled: true
  - name: Team-Mod
    version:
      major: 2
      minor: 0
      patch: 0
    enabled: false
"#;

fn archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, data) in entries {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn error_of(bytes: &[u8]) -> String {
    let error = read_archive(bytes).expect_err("must be refused").to_string();
    assert!(error.contains("Nothing was changed"), "{error}");
    error
}

fn mod_zip(name: &str, version: &str) -> Vec<u8> {
    let manifest = serde_json::json!({"name": name, "version_number": version, "website_url": "", "description": "", "dependencies": []});
    archive(&[
        ("manifest.json", manifest.to_string().as_bytes()),
        ("plugins/new.dll", version.as_bytes()),
        ("config/shared.cfg", b"default of the mod"),
        ("config/only-default.cfg", b"default of the mod"),
    ])
}

fn package(source: CatalogSource, name: &str, versions: &[&str], needs: &[&str]) -> ThunderstorePackage {
    let versions: Vec<_> = versions
        .iter()
        .map(|v| serde_json::json!({"name": name, "full_name": format!("Team-{name}-{v}"), "version_number": v, "dependencies": needs, "download_url": format!("{name} {v}"), "downloads": 0, "description": "", "icon": "", "date_created": ""}))
        .collect();
    serde_json::from_value(serde_json::json!({"source": source, "name": name, "owner": "Team", "full_name": format!("Team-{name}"), "package_url": "", "date_updated": "", "is_deprecated": false, "rating_score": 0, "versions": versions})).unwrap()
}

fn installed(name: &str, version: &str, source: Option<CatalogSource>) -> InstalledMod {
    serde_json::from_value(serde_json::json!({"source": source, "name": name, "author": "Team", "full_name": format!("Team-{name}"), "version": version, "description": "", "enabled": true, "dependencies": ["denikson-BepInExPack_Valheim-5.4.2202"], "installed_at": ""})).unwrap()
}

async fn fake_download(url: String) -> AppResult<Vec<u8>> {
    let (name, version) = url.split_once(' ').unwrap();
    Ok(mod_zip(name, version))
}

fn write(path: PathBuf, data: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, data).unwrap();
}

/// Every file below a folder with its content, to compare states.
fn tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, found: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, found);
            } else {
                let name = path.strip_prefix(root).unwrap().to_string_lossy().into_owned();
                found.insert(name, std::fs::read(&path).unwrap());
            }
        }
    }
    let mut found = BTreeMap::new();
    if root.exists() {
        walk(root, root, &mut found);
    }
    found
}

#[tokio::test]
async fn a_friend_gets_the_same_versions_states_and_chosen_settings() {
    use CatalogSource::{Hexium, Thunderstore};
    let mine = tempfile::tempdir().unwrap();
    let bepinex = mine.path().join("BepInEx");
    write(bepinex.join("config/shared.cfg"), b"changed by me");
    write(bepinex.join("config/EpicLoot/patches/a.json"), b"{}");
    write(bepinex.join("config/server.cfg"), b"ServerPassword = hunter2");
    write(bepinex.join("config/BepInEx.cfg"), b"loader");
    write(bepinex.join("config/Cache/1.zz"), b"cache");
    write(bepinex.join("config/tool.dll"), b"MZ");
    write(bepinex.join("plugins/Handmade/a.dll"), b"MZ");
    let mut profile = Profile::new("Viking night".into(), "".into());
    profile.mods = vec![
        installed("Library", "1.2.3", Some(Thunderstore)),
        InstalledMod { enabled: false, ..installed("Off", "1.0.0", Some(Thunderstore)) },
        InstalledMod { keep_version: true, ..installed("Hex", "3.0.0", Some(Hexium)) },
    ];

    let preview = preview_export(&profile, &bepinex).unwrap();
    assert_eq!((preview.mods, preview.manual.clone()), (3, vec!["Handmade".to_string()]));
    let paths: Vec<_> = preview.files.iter().map(|f| (f.path.as_str(), f.warning.is_some())).collect();
    assert_eq!(paths, [("EpicLoot/patches/a.json", false), ("server.cfg", true), ("shared.cfg", false)]);
    let left_out: Vec<_> = preview.left_out.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(left_out, ["BepInEx.cfg", "Cache/1.zz", "tool.dll"]);

    let file = mine.path().join("Viking night.r2z");
    let before = tree(&bepinex);
    // Only files from the preview can be asked for, so nothing outside the settings leaks.
    for outside in ["../plugins/Handmade/a.dll", "BepInEx.cfg", "/etc/hosts"] {
        assert!(export(&profile, &bepinex, &[outside.into()], &file).is_err());
    }
    assert!(!file.exists());
    export(&profile, &bepinex, &["shared.cfg".into(), "EpicLoot/patches/a.json".into()], &file).unwrap();
    assert_eq!(tree(&bepinex), before);

    let shared = read_file(&file).unwrap();
    let packages = vec![
        package(Thunderstore, "Library", &["1.3.0", "1.2.3"], &[]),
        package(Thunderstore, "Off", &["1.0.0"], &[]),
        package(Thunderstore, "Hex", &["3.0.0"], &[]),
        package(Hexium, "Hex", &["3.1.0", "3.0.0"], &[]),
    ];
    let friend = tempfile::tempdir().unwrap();
    let profiles = friend.path().join("profiles");
    write(profiles.join("Viking night/profile.json"), b"the friend's own profile");
    let own = tree(&profiles);
    let preview = preview_import(&shared, 7, &packages, &profiles);
    assert_eq!((preview.id, preview.name.as_str()), (7, "Viking night 2"));
    assert_eq!(preview.manual, ["Handmade"]);
    assert!(preview.unavailable.is_empty() && preview.left_out.is_empty());

    // An existing profile is never written to.
    let taken = import(&shared, "Viking night", true, &packages, &profiles, fake_download, |_, _, _| {}).await;
    assert!(taken.unwrap_err().to_string().contains("already exists"));
    assert_eq!(tree(&profiles), own);

    let steps = std::cell::RefCell::new(vec![]);
    let result = import(&shared, &preview.name, true, &packages, &profiles, fake_download, |now, all, _| steps.borrow_mut().push((now, all))).await.unwrap();
    assert_eq!(*steps.borrow(), [(1, 3), (2, 3), (3, 3)]);
    assert!(result.failed.is_empty());
    assert_eq!(result.config_files, 2);
    let got: Vec<_> = result.profile.mods.iter().map(|m| (m.full_name.as_str(), m.version.as_str(), m.enabled, m.keep_version, m.source)).collect();
    assert_eq!(got, [
        ("Team-Library", "1.2.3", true, false, Some(Thunderstore)),
        ("Team-Off", "1.0.0", false, false, Some(Thunderstore)),
        ("Team-Hex", "3.0.0", true, true, Some(Hexium)),
    ]);
    let files = tree(&profiles.join("Viking night 2"));
    assert_eq!(files["BepInEx/plugins/Team-Library/new.dll"], b"1.2.3");
    assert_eq!(files["BepInEx/plugins_disabled/Team-Off/new.dll"], b"1.0.0");
    assert_eq!(files["BepInEx/config/shared.cfg"], b"changed by me");
    assert_eq!(files["BepInEx/config/only-default.cfg"], b"default of the mod");
    assert_eq!(files["BepInEx/config/EpicLoot/patches/a.json"], b"{}");
    assert!(!files.contains_key("BepInEx/config/server.cfg"));
    let saved: Profile = serde_json::from_slice(&files["profile.json"]).unwrap();
    assert_eq!((saved.name.as_str(), saved.mods.len()), ("Viking night 2", 3));
    assert_eq!(std::fs::read_dir(friend.path()).unwrap().count(), 1, "no work folder is left");
}

#[test]
fn the_list_is_what_r2modman_and_gale_read() {
    let mods = [installed("Library", "1.2.3", None), InstalledMod { enabled: false, ..installed("Hex", "3.0.0", Some(CatalogSource::Hexium)) }];
    let list: serde_json::Value = serde_json::from_slice(&list_file("123", &mods, &[]).unwrap()).unwrap();
    assert_eq!(list["profileName"], "123");
    assert_eq!(list["community"], "valheim");
    assert_eq!(list["mods"][0], serde_json::json!({"name": LOADER, "version": {"major": 5, "minor": 4, "patch": 2202}, "enabled": true, "source": "Thunderstore", "keepVersion": false}));
    assert_eq!(list["mods"][1]["name"], "Team-Library");
    assert_eq!(list["mods"][2]["source"], "Hexium");
    assert_eq!(list["mods"][2]["enabled"], false);
}

#[test]
fn versions_with_more_than_three_numbers_survive() {
    let mods = [installed("Pre", "0.1.34-alpha.1", Some(CatalogSource::Hexium)), installed("Plain", "0.1.34", None)];
    let list = list_file("A", &mods, &[]).unwrap();
    let value: serde_json::Value = serde_json::from_slice(&list).unwrap();
    assert_eq!(value["mods"][1]["version"], serde_json::json!({"major": 0, "minor": 1, "patch": 34, "pre": "alpha.1"}));
    assert_eq!(value["mods"][2]["version"], serde_json::json!({"major": 0, "minor": 1, "patch": 34}));
    assert!(value["mods"][2].get("fullVersion").is_none());
    let versions: Vec<_> = read_list(&list).unwrap().1.into_iter().map(|m| m.version).collect();
    assert_eq!(versions, ["0.1.34-alpha.1", "0.1.34"]);
    // Other apps change `version` and keep unknown fields, or someone writes nonsense.
    for other in ["9.9.9-alpha.1", "../x", ""] {
        let list = String::from_utf8(list.clone()).unwrap().replace("0.1.34-alpha.1", other);
        assert_eq!(read_list(list.as_bytes()).unwrap().1[0].version, "0.1.34");
    }
}

#[test]
fn reads_files_from_r2modman_and_gale() {
    let r2modman = read_archive(&archive(&[
        ("export.r2x", LIST.as_bytes()),
        ("config/", b""),
        ("config\\sub\\a.cfg", b"a"),
        ("doorstop_config.ini", b"x"),
        ("BepInEx/plugins/Team-Mod/texts.json", b"{}"),
    ])).unwrap();
    assert_eq!(r2modman.name, "Friends");
    let mods: Vec<_> = r2modman.mods.iter().map(|m| (m.full_name.as_str(), m.version.as_str(), m.enabled)).collect();
    assert_eq!(mods, [("Team-Library", "1.2.3", true), ("Team-Mod", "2.0.0", false)]);
    assert_eq!(r2modman.configs.keys().collect::<Vec<_>>(), ["sub/a.cfg"]);
    assert_eq!(r2modman.left_out.len(), 2);

    let gale = "profileName: Friends\ncommunity: valheim\nignoredUpdates: []\nmods:\n- name: Team-Hex\n  versionNumber:\n    major: 3\n    minor: 0\n    patch: 0\n    pre: beta.1\n  enabled: true\n  source: Hexium\n";
    let gale = read_archive(&archive(&[("export.r2x", gale.as_bytes()), ("BepInEx/config/b.yml", b"b")])).unwrap();
    assert_eq!((gale.mods[0].source, gale.mods[0].version.as_str()), (Some(CatalogSource::Hexium), "3.0.0-beta.1"));
    assert_eq!(gale.configs.keys().collect::<Vec<_>>(), ["b.yml"]);
}

#[test]
fn refuses_files_that_try_to_leave_the_folder() {
    for path in [
        "../evil.cfg", "config/../../evil.cfg", "config\\..\\..\\evil.cfg", "/tmp/evil.cfg", "\\evil.cfg",
        "C:\\evil.cfg", "config/C:evil.cfg", "BepInEx/config/../plugins/evil.cfg", "config/a\nb.cfg", "..",
    ] {
        let error = error_of(&archive(&[("export.r2x", LIST.as_bytes()), (path, b"x")]));
        assert!(error.contains("unsafe file path"), "{path}: {error}");
    }
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file("export.r2x", SimpleFileOptions::default()).unwrap();
    zip.write_all(LIST.as_bytes()).unwrap();
    zip.add_symlink("config/link.cfg", "/etc/hosts", SimpleFileOptions::default()).unwrap();
    assert!(error_of(&zip.finish().unwrap().into_inner()).contains("link"));
}

#[test]
fn leaves_programs_and_unknown_files_out() {
    let shared = read_archive(&archive(&[
        ("export.r2x", LIST.as_bytes()),
        ("config/ok.cfg", b"a = 1"),
        ("config/OK.cfg", b"a = 2"),
        ("config/evil.dll", b"MZ"),
        ("config/evil.DLL", b"MZ"),
        ("config/evil.cfg", b"MZ\x90\x00"),
        ("config/evil.json", b"\xcf\xfa\xed\xfe"),
        ("config/run.txt", b"#!/bin/sh"),
        ("config/run.command", b"echo"),
        ("config/noextension", b"x"),
        ("config/.hidden.cfg", b"x"),
        ("config/bepinex.cfg", b"x"),
        ("BepInEx/plugins/evil.dll", b"MZ"),
        ("BepInEx/patchers/evil.cfg", b"x"),
    ])).unwrap();
    assert_eq!(shared.configs.iter().collect::<Vec<_>>(), [(&"ok.cfg".to_string(), &b"a = 1".to_vec())]);
    assert_eq!(shared.left_out.len(), 12);
}

#[test]
fn refuses_archives_that_unpack_to_too_much() {
    let zeros = vec![0u8; MAX_FILE_BYTES as usize];
    let names: Vec<_> = (0..11).map(|n| format!("config/{n}.txt")).collect();
    let mut entries = vec![("export.r2x", LIST.as_bytes())];
    entries.extend(names.iter().map(|name| (name.as_str(), zeros.as_slice())));
    let bomb = archive(&entries);
    assert!(bomb.len() < 200_000, "{} bytes", bomb.len());
    assert!(error_of(&bomb).contains("unpacks to more"));

    // One file that claims to hold 10 bytes.
    let mut liar = archive(&[("export.r2x", LIST.as_bytes()), ("config/big.txt", &[zeros.as_slice(), b"x"].concat())]);
    assert_eq!(read_archive(&liar).unwrap().left_out[0].reason, "larger than 10 MB");
    let header = (0..liar.len() - 4).rfind(|&i| liar[i..].starts_with(b"PK\x01\x02")).unwrap();
    liar[header + 24..header + 28].copy_from_slice(&10u32.to_le_bytes());
    assert!(error_of(&liar).contains("unpacks to more"));

    let names: Vec<_> = (0..=MAX_ENTRIES).map(|n| format!("config/{n}.txt")).collect();
    let many: Vec<_> = names.iter().map(|name| (name.as_str(), &b""[..])).collect();
    assert!(error_of(&archive(&many)).contains("too many files"));
}

#[test]
fn refuses_broken_or_hostile_mod_lists() {
    let one = |name: &str| format!("profileName: A\nmods:\n- name: {name}\n  version: {{major: 1, minor: 0, patch: 0}}\n");
    let twice = format!("{}- name: Team-Mod\n  version: {{major: 2, minor: 0, patch: 0}}\n", one("Team-Mod"));
    let many: String = (0..=MAX_MODS).map(|n| format!("- name: Team-M{n}\n  version: {{major: 1, minor: 0, patch: 0}}\n")).collect();
    let mut laughs = String::from("a0: &a0 [x, x, x, x, x, x, x, x, x]\n");
    for n in 1..12 {
        laughs += &format!("a{n}: &a{n} [{}]\n", vec![format!("*a{}", n - 1); 9].join(", "));
    }
    for (list, reason) in [
        (one("../../evil"), "unsafe name"),
        (one("Team/Mod"), "unsafe name"),
        (one("'.hidden'"), "unsafe name"),
        (twice, "twice"),
        (format!("profileName: A\nmods:\n{many}"), "too many mods"),
        (format!("community: lethal-company\n{}", one("Team-Mod")), "another game"),
        ("just text".into(), "cannot be read"),
        ("profileName: A".into(), "cannot be read"),
        (format!("{laughs}{}", one("Team-Mod")), "cannot be read"),
        (one("Team-Mod").replace("major: 1", "major: -1"), "cannot be read"),
    ] {
        let error = error_of(&archive(&[("export.r2x", list.as_bytes())]));
        assert!(error.contains(reason), "{reason}: {error}");
    }
    assert!(error_of(&archive(&[("config/a.cfg", b"x")])).contains("no mod list"));
    assert!(error_of(&archive(&[("export.r2x", LIST.as_bytes()), ("EXPORT.R2X", LIST.as_bytes())])).contains("two mod lists"));
    assert!(error_of(b"not a zip").contains("not a profile file"));
    assert!(read_file(Path::new("/tmp")).unwrap_err().to_string().contains("not a file"));
}

#[test]
fn says_what_is_missing_and_who_needs_it() {
    use CatalogSource::{Hexium, Thunderstore};
    let source = |source| SharedMod { full_name: "Team-Moved".into(), version: "1.0.0".into(), enabled: true, keep_version: false, source };
    let mut shared = read_archive(&archive(&[("export.r2x", LIST.as_bytes())])).unwrap();
    shared.mods.push(SharedMod { full_name: "Nobody-Private".into(), ..source(None) });
    shared.mods.push(source(Some(Thunderstore)));
    let packages = [
        package(Thunderstore, "Library", &["1.3.0"], &[]),
        package(Thunderstore, "Mod", &["2.0.0"], &["Team-Library-1.0.0", "denikson-BepInExPack_Valheim-5.4.2202"]),
        package(Hexium, "Moved", &["1.0.0"], &[]),
    ];
    let (mods, unavailable) = plan(&shared, &packages);
    let mods: Vec<_> = mods.iter().map(|m| (m.full_name.as_str(), m.source, m.other_source)).collect();
    assert_eq!(mods, [("Team-Mod", Thunderstore, false), ("Team-Moved", Hexium, true)]);
    assert_eq!(unavailable[0].full_name, "Team-Library");
    assert_eq!(unavailable[0].reason, "this version is no longer offered");
    assert_eq!(unavailable[0].needed_by, ["Team-Mod"]);
    assert_eq!(unavailable[1].reason, "not on Thunderstore or Hexium");
    // A list from r2modman names no catalog, so nothing has moved.
    shared.mods = vec![source(None)];
    assert!(!plan(&shared, &packages).0[0].other_source);
}

#[tokio::test]
async fn a_lost_connection_creates_nothing_and_a_bad_package_is_named() {
    use CatalogSource::Thunderstore;
    let shared = read_archive(&archive(&[("export.r2x", LIST.as_bytes()), ("config/a.cfg", b"a")])).unwrap();
    let packages = [package(Thunderstore, "Library", &["1.2.3"], &[]), package(Thunderstore, "Mod", &["2.0.0"], &[])];
    let home = tempfile::tempdir().unwrap();
    let profiles = home.path().join("profiles");
    let offline = |url: String| async move {
        if url.starts_with("Mod") { Err(AppError::Network("offline".into())) } else { fake_download(url).await }
    };
    assert!(import(&shared, "New", true, &packages, &profiles, offline, |_, _, _| {}).await.is_err());
    assert_eq!(tree(home.path()), BTreeMap::new());
    assert_eq!(std::fs::read_dir(home.path()).unwrap().count(), 1);

    let wrong = |url: String| async move {
        if url.starts_with("Mod") { Ok(mod_zip("Other", "2.0.0")) } else { fake_download(url).await }
    };
    let result = import(&shared, "New", false, &packages, &profiles, wrong, |_, _, _| {}).await.unwrap();
    assert_eq!(result.profile.mods.len(), 1);
    assert_eq!(result.failed[0].full_name, "Team-Mod");
    assert_eq!(result.config_files, 0);
    let files = tree(&profiles.join("New"));
    assert!(!files.contains_key("BepInEx/config/a.cfg"));
    assert!(!files.keys().any(|f| f.contains("Team-Mod")));

    for name in ["", "../x", "a/b", ".x", " x"] {
        assert!(import(&shared, name, true, &packages, &profiles, fake_download, |_, _, _| {}).await.is_err());
    }
}

#[test]
fn only_old_import_folders_are_cleaned_up() {
    let dir = tempfile::tempdir().unwrap();
    for name in [".macheim-import-old/profile/a.dll", "profiles/Mine/profile.json", "deleted-profiles/x"] {
        write(dir.path().join(name), b"x");
    }
    std::os::unix::fs::symlink(dir.path().join("profiles"), dir.path().join(".macheim-import-link")).unwrap();
    remove_abandoned_imports(dir.path(), std::time::Duration::from_secs(60));
    assert!(dir.path().join(".macheim-import-old").exists(), "a running import is left alone");
    remove_abandoned_imports(dir.path(), std::time::Duration::ZERO);
    assert!(!dir.path().join(".macheim-import-old").exists());
    assert!(dir.path().join("profiles/Mine/profile.json").exists());
    assert!(dir.path().join("deleted-profiles/x").exists());
}

#[test]
fn a_new_profile_gets_a_safe_unused_name() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("Default")).unwrap();
    std::fs::create_dir(dir.path().join("Default 2")).unwrap();
    for (wanted, name) in [("Default", "Default 3"), ("../../x", "-..-x"), ("..", "Imported"), ("", "Imported"), ("a\nb", "ab"), (" My: list ", "My- list")] {
        assert_eq!(free_name(wanted, dir.path()), name);
        profile_manager::validate_name(name).unwrap();
    }
    let long = free_name(&"가".repeat(90), dir.path());
    assert!(long.len() <= 100 && profile_manager::validate_name(&long).is_ok());
}

#[test]
fn warns_about_passwords_and_personal_paths_but_not_game_tokens() {
    for text in [
        "## text\nServer Password = abc", "{\"name\":\"x\",\"password\":\"abc\"}", "Password = 12345",
        "Token = abcdef0123456789", "api_key: 'abcdef0123456789'", "url = https://discord.com/api/webhooks/1/x",
        "Path = /Users/someone/Desktop", "Path = C:\\Users\\someone", r#""p": "C:\\Users\\someone""#,
    ] {
        assert!(privacy_warning(text).is_some(), "{text}");
    }
    for text in [
        "# Password = abc\nPassword = ", "Use Password = false", "\"ForestTokenCost\": 5", "\"SecretStash\": [",
        "\"mod_token\": \"Forest Bounty Token\"", "token: $item_foresttoken_name", "Path = BepInEx/config",
    ] {
        assert_eq!(privacy_warning(text), None, "{text}");
    }
}

#[test]
fn reads_what_a_profile_code_returns() {
    use base64::Engine;
    let data = base64::engine::general_purpose::STANDARD.encode(archive(&[("export.r2x", LIST.as_bytes())]));
    let shared = read_code_body(&format!("#r2modman\n{}\n{}\n", &data[..40], &data[40..])).unwrap();
    assert_eq!(shared.name, "Friends");
    assert!(read_code_body(&data).is_err());
    assert!(read_code_body("#r2modman\n%%%").is_err());
    assert!(is_code("01234567-89ab-cdef-0123-456789ABCDEF"));
    for code in ["", "../../package", "01234567-89ab-cdef-0123-456789abcde/", "0123456789abcdef0123456789abcdef0123"] {
        assert!(!is_code(code), "{code}");
    }
}

#[tokio::test]
#[ignore = "live catalogs and downloads; nothing is executed or installed outside a temp folder"]
async fn live_exact_versions_come_from_both_catalogs() {
    use super::super::thunderstore_client::{download_mod_with_retry, fetch_all_catalogs};
    use CatalogSource::{Hexium, Thunderstore};
    let packages = fetch_all_catalogs(true).await.unwrap();
    let older = |name: &str, source| {
        let p = packages.iter().find(|p| p.full_name == name && p.source == source).unwrap();
        let v = &p.versions[1.min(p.versions.len() - 1)];
        let mut m = installed(&p.name, &v.version_number, Some(source));
        m.full_name = p.full_name.clone();
        m
    };
    let only_hexium = packages
        .iter()
        .find(|p| p.source == Hexium && p.versions.len() > 1 && !packages.iter().any(|o| o.source == Thunderstore && o.full_name == p.full_name))
        .unwrap();
    let prerelease = packages
        .iter()
        .find(|p| p.source == Hexium && p.full_name != only_hexium.full_name && p.versions.len() > 1 && p.versions[1].version_number.contains('-'))
        .unwrap();
    let mut profile = Profile::new("Live".into(), "".into());
    profile.mods = vec![
        older("ValheimModding-Jotunn", Thunderstore),
        InstalledMod { enabled: false, ..older("Azumatt-AzuCraftyBoxes", Thunderstore) },
        older(&only_hexium.full_name, Hexium),
        older(&prerelease.full_name, Hexium),
    ];
    let home = tempfile::tempdir().unwrap();
    write(home.path().join("mine/config/a.cfg"), b"mine");
    let file = home.path().join("live.r2z");
    export(&profile, &home.path().join("mine"), &["a.cfg".into()], &file).unwrap();
    let shared = read_file(&file).unwrap();
    let profiles = home.path().join("profiles");
    let result = import(&shared, "Live", true, &packages, &profiles, |url| async move { download_mod_with_retry(&url).await }, |_, _, _| {}).await.unwrap();
    assert!(result.failed.is_empty(), "{:?}", result.failed);
    for (sent, got) in profile.mods.iter().zip(&result.profile.mods) {
        assert_eq!((&sent.full_name, &sent.version, sent.enabled, sent.source), (&got.full_name, &got.version, got.enabled, got.source));
        let dir = if got.enabled { "plugins" } else { "plugins_disabled" };
        let files = tree(&profiles.join("Live/BepInEx").join(dir).join(&got.full_name));
        assert!(files.keys().any(|f| f.ends_with(".dll")), "{} {:?}", got.full_name, files.keys());
        println!("{} {} {:?} enabled={} files={}", got.full_name, got.version, got.source.unwrap(), got.enabled, files.len());
    }
}
