//! The command line tool from the outside: arguments in, JSON and files out. Every test has its
//! own home folder with a stand-in game and a small catalog, and nothing uses the network.
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde_json::{json, Value};

static HOME: Mutex<()> = Mutex::new(());

struct Mac {
    dir: tempfile::TempDir,
    _one_at_a_time: MutexGuard<'static, ()>,
}

fn package(source: &str, owner: &str, name: &str, versions: &[(&str, &[&str])]) -> Value {
    let versions: Vec<_> = versions.iter().map(|(version, dependencies)| json!({
        "name": name, "full_name": format!("{owner}-{name}-{version}"), "version_number": version, "dependencies": dependencies,
        "download_url": format!("https://test/{owner}/{name}/{version}/{}", dependencies.join("+")), "downloads": 5, "description": format!("{name}\u{1b}[31m does things"),
        "icon": "", "date_created": "2026-12-01T00:00:00Z", "file_size": 1000,
    })).collect();
    json!({"source": source, "name": name, "full_name": format!("{owner}-{name}"), "owner": owner, "package_url": format!("https://test/{owner}/{name}/"),
        "date_updated": "2026-12-01T00:00:00Z", "is_deprecated": false, "rating_score": 1, "versions": versions, "categories": ["Mods"]})
}

fn deprecated(mut package: Value) -> Value {
    package["is_deprecated"] = true.into();
    package
}

/// The package that a test address describes.
fn download(url: String) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Vec<u8>, macheim_lib::error::AppError>> + Send>> {
    Box::pin(async move {
        let parts: Vec<_> = url.trim_start_matches("https://test/").split('/').collect();
        let (name, version, dependencies) = (parts[1], parts[2], parts[3]);
        if name == "Offline" {
            return Err(macheim_lib::error::AppError::Network("connection lost".into()));
        }
        let dependencies: Vec<_> = dependencies.split('+').filter(|d| !d.is_empty()).collect();
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let mut add = |path: &str, text: String| {
            zip.start_file(path, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        };
        add("manifest.json", json!({"name": name, "version_number": version, "description": "", "dependencies": dependencies}).to_string());
        add(&format!("plugins/{name}.dll"), format!("MZ {name} {version}"));
        Ok(zip.finish().unwrap().into_inner())
    })
}

impl Mac {
    fn new() -> Self {
        let lock = HOME.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().unwrap();
        std::env::set_var("HOME", dir.path().canonicalize().unwrap());
        let mac = Self { dir, _one_at_a_time: lock };
        let app = mac.game().join("valheim.app/Contents");
        std::fs::create_dir_all(app.join("MacOS")).unwrap();
        std::fs::write(app.join("MacOS/Valheim"), "").unwrap();
        std::fs::write(app.join("Info.plist"), r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.coffeestain.valheim-steam</string><key>CFBundleExecutable</key><string>Valheim</string></dict></plist>"#).unwrap();
        std::fs::create_dir_all(mac.game().join("BepInEx/core")).unwrap();
        std::fs::create_dir_all(mac.game().join("doorstop_libs")).unwrap();
        std::fs::write(mac.game().join("doorstop_libs/libdoorstop.dylib"), "").unwrap();
        std::fs::write(mac.game().join(".macheim-active-profile"), "Default").unwrap();
        let thunderstore = json!([
            package("thunderstore", "Team", "Library", &[("2.0.0", &[]), ("1.5.0", &[]), ("1.0.0", &[])]),
            package("thunderstore", "Team", "Boats", &[("1.1.0", &["Team-Library-1.5.0"]), ("1.0.0", &["Team-Library-1.0.0"])]),
            package("thunderstore", "Team", "Offline", &[("1.0.0", &["Team-Library-1.0.0"])]),
            package("thunderstore", "Other", "Boats", &[("9.0.0", &[])]),
            package("thunderstore", "Team", "Both", &[("1.0.0", &[])]),
            package("thunderstore", "Team", "OldPack", &[("1.0.0", &["Team-Library-1.2.0", "sinai-dev-UnityExplorer-4.8.2", "BepInEx-BepInExPack-5.4.2100"])]),
            deprecated(package("thunderstore", "Team", "Moved", &[("1.0.0", &["Team-Library-1.0.0"])])),
            deprecated(package("thunderstore", "Team", "Gone", &[("1.0.0", &[])])),
        ]);
        let hexium = json!([
            package("hexium", "Team", "Both", &[("1.0.0", &[])]),
            package("hexium", "Hex", "Only", &[("1.0.0", &[])]),
            package("hexium", "Team", "Moved", &[("1.2.0", &["Team-Library-1.5.0"])]),
        ]);
        for (name, catalog) in [("thunderstore", thunderstore), ("hexium", hexium)] {
            let cache = mac.data().join("cache").join(name);
            std::fs::create_dir_all(&cache).unwrap();
            std::fs::write(cache.join("packages.json"), catalog.to_string()).unwrap();
        }
        // Creates the Default profile, as the app's first start does.
        mac.ok("profile list");
        mac
    }
    fn home(&self) -> PathBuf {
        self.dir.path().canonicalize().unwrap()
    }
    fn data(&self) -> PathBuf {
        self.home().join("Library/Application Support/com.macheim")
    }
    fn game(&self) -> PathBuf {
        self.home().join("Library/Application Support/Steam/steamapps/common/Valheim")
    }
    fn run(&self, line: &str) -> (i32, Value) {
        let args = std::iter::once("macheim-cli").chain(line.split(' ')).chain(["--json"]).map(str::to_owned).collect();
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let (code, text) = runtime.block_on(macheim_lib::cli::run(args, download));
        (code, serde_json::from_str(&text).unwrap_or_else(|e| panic!("{line}: {e}: {text}")))
    }
    fn ok(&self, line: &str) -> Value {
        let (code, value) = self.run(line);
        assert_eq!((code, value["ok"].as_bool()), (0, Some(true)), "{line}: {value}");
        value
    }
    fn fails(&self, line: &str, expected: &str) -> Value {
        let before = self.everything();
        let (code, value) = self.run(line);
        assert_eq!((code, value["error"]["code"].as_str()), (1, Some(expected)), "{line}: {value}");
        assert_eq!(self.everything(), before, "a failed command changed files: {line}");
        value["error"].clone()
    }
    /// All mods and settings, in the game folder and in every profile.
    fn everything(&self) -> BTreeMap<String, String> {
        let mut files = BTreeMap::new();
        read_all(&self.game(), "game/", &mut files);
        read_all(&self.data().join("profiles"), "profiles/", &mut files);
        files.retain(|name, _| !name.ends_with("profile.json"));
        files
    }
    fn mods(&self, profile: &str) -> Vec<(String, String, bool)> {
        self.ok(&format!("list --profile {profile}"))["mods"].as_array().unwrap().iter()
            .map(|m| (m["mod"].as_str().unwrap().into(), m["version"].as_str().unwrap_or("by hand").into(), m["enabled"].as_bool().unwrap())).collect()
    }
}

fn read_all(dir: &Path, prefix: &str, files: &mut BTreeMap<String, String>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() {
            read_all(&entry.path(), &format!("{name}/"), files);
        } else {
            files.insert(name, String::from_utf8_lossy(&std::fs::read(entry.path()).unwrap()).into_owned());
        }
    }
}

fn changes(value: &Value) -> Vec<String> {
    value["changes"].as_array().unwrap().iter().map(|c| format!("{} {} {}", c["action"].as_str().unwrap(), c["mod"].as_str().unwrap_or_default(), c["version"].as_str().unwrap_or_default())).collect()
}

#[test]
fn shows_first_then_installs_and_takes_back() {
    let mac = Mac::new();
    mac.ok("status");
    let start = mac.everything();
    let shown = mac.ok("install team-boats");
    assert_eq!(shown["applied"], false);
    assert_eq!(changes(&shown), ["install Team-Library 1.5.0", "install Team-Boats 1.1.0"]);
    assert_eq!(shown["changes"][0]["needed_by"], json!(["Team-Boats"]));
    assert_eq!(mac.everything(), start, "showing a change must not change files");
    assert_eq!(shown["next"][0], "macheim-cli install Team-Boats@1.1.0 --yes");

    let done = mac.ok("install Team-Boats@1.1.0 --yes");
    assert_eq!((&done["applied"], changes(&done)), (&json!(true), changes(&shown)));
    assert_eq!(mac.everything()["game/BepInEx/plugins/Team-Boats/Boats.dll"], "MZ Boats 1.1.0");
    assert_eq!(mac.ok("install team-boats")["changes"], json!([]), "installed already");

    let id = done["undo"].as_str().unwrap();
    assert_eq!(changes(&mac.ok("undo")).len(), 2);
    mac.ok(&format!("undo {id} --yes"));
    assert_eq!(mac.everything(), start);
    assert!(mac.mods("Default").is_empty());
    assert_eq!(mac.fails("undo", "nothing_to_undo")["next"][0], "macheim-cli undo --list");
}

#[test]
fn an_old_library_is_updated_with_the_mod_unless_its_version_is_kept() {
    let mac = Mac::new();
    mac.ok("install Team-Library@1.0.0 --yes");
    assert_eq!(changes(&mac.ok("install Team-Boats")), ["update Team-Library 1.5.0", "install Team-Boats 1.1.0"]);
    mac.ok("keep library --yes");
    let error = mac.fails("install Team-Boats --yes", "version_kept");
    assert_eq!(error["next"][0], "macheim-cli keep Team-Library --off --yes");
    assert_eq!(changes(&mac.ok("install Team-Boats@1.0.0 --yes")), ["install Team-Boats 1.0.0"]);
    mac.ok("install Team-Both --yes");
    let updates = mac.ok("update");
    assert_eq!(updates["changes"], json!([]), "Boats 1.1.0 would need a newer library: {updates}");
    assert!(updates["warnings"][1].as_str().unwrap().starts_with("Team-Boats stays at 1.0.0. Team-Library must be at least 1.5.0"), "{updates}");
}

#[test]
fn updates_leave_kept_mods_out() {
    let mac = Mac::new();
    mac.ok("install Team-Library@1.0.0 Team-Boats@1.0.0 --yes");
    assert_eq!(changes(&mac.ok("update")), ["update Team-Library 2.0.0", "update Team-Boats 1.1.0"]);
    mac.ok("keep Team-Boats --yes");
    let shown = mac.ok("update");
    assert_eq!(changes(&shown), ["update Team-Library 2.0.0"]);
    assert!(shown["warnings"][0].as_str().unwrap().contains("Team-Boats stays at 1.0.0"));
    mac.fails("update Team-Boats", "version_kept");
    mac.ok("update --yes");
    assert_eq!(mac.mods("Default"), [("Team-Boats".into(), "1.0.0".into(), true), ("Team-Library".into(), "2.0.0".into(), true)]);
}

#[test]
fn a_mod_that_moved_to_the_other_catalog_is_followed_only_when_asked() {
    let mac = Mac::new();
    mac.ok("install Team-Moved Team-Gone --source thunderstore --yes");
    mac.ok("disable Team-Moved --yes");
    let shown = mac.ok("update Team-Moved");
    assert_eq!(shown["changes"], json!([]));
    assert!(shown["warnings"][0].as_str().unwrap().contains("hexium: Team-Moved 1.2.0"), "{shown}");
    assert!(shown["next"][0].as_str().unwrap().starts_with("macheim-cli update Team-Moved --moved"), "{shown}");
    assert!(mac.ok("update")["warnings"][0].as_str().unwrap().contains("Team-Gone"));
    assert!(mac.fails("install Team-Moved --source hexium", "other_source")["next"][0].as_str().unwrap().ends_with("update Team-Moved --moved"));

    let done = mac.ok("update Team-Moved --moved --yes");
    assert_eq!(changes(&done), ["update Team-Library 1.5.0", "update Team-Moved 1.2.0"]);
    let list = mac.ok("list")["mods"].clone();
    let moved = list.as_array().unwrap().iter().find(|m| m["mod"] == "Team-Moved").unwrap();
    assert_eq!((&moved["version"], &moved["source"], &moved["enabled"]), (&json!("1.2.0"), &json!("hexium"), &json!(false)));
    assert_eq!(mac.ok("update Team-Moved --moved")["changes"], json!([]), "only once");
    mac.ok(&format!("undo {} --yes", done["undo"].as_str().unwrap()));
    assert_eq!(mac.ok("update Team-Moved")["warnings"].as_array().unwrap().len(), 1, "back at the old catalog");
}

#[test]
fn needed_mods_are_not_pulled_out_from_under_others() {
    let mac = Mac::new();
    mac.ok("install Team-Boats --yes");
    let error = mac.fails("disable Team-Library --yes", "needed_by_others");
    assert_eq!(error["details"]["needed_by"], json!(["Team-Boats"]));
    mac.fails("remove Team-Library --yes", "needed_by_others");
    mac.ok("disable Team-Library Team-Boats --yes");
    assert!(mac.mods("Default").iter().all(|m| !m.2));
    let shown = mac.ok("enable Team-Boats");
    assert!(shown["warnings"][0].as_str().unwrap().contains("needs Team-Library, which is turned off"));
    mac.fails("install Other-Boats Team-Offline --yes", "dependency_off");
    mac.ok("enable Team-Library --yes");
    assert!(mac.ok("remove Team-Boats --yes")["warnings"][0].as_str().unwrap().contains("Team-Library"));
    assert_eq!(mac.mods("Default").len(), 1);
}

#[test]
fn a_pack_with_withdrawn_mods_installs_after_asking() {
    let mac = Mac::new();
    let error = mac.fails("install Team-OldPack --yes", "missing_dependencies");
    assert!(error["message"].as_str().unwrap().contains("sinai-dev-UnityExplorer 4.8.2"), "{error}");
    let next = error["next"][0].as_str().unwrap();
    assert!(next.starts_with("macheim-cli install Team-OldPack@1.0.0 --without-missing"), "{next}");
    let done = mac.ok("install Team-OldPack --without-missing --yes");
    assert!(done["warnings"].to_string().contains("Team-Library 1.2.0 is no longer offered. This uses Team-Library 1.5.0"), "{done}");
    assert_eq!(mac.mods("Default").iter().map(|m| (m.0.as_str(), m.1.as_str())).collect::<Vec<_>>(), [("Team-Library", "1.5.0"), ("Team-OldPack", "1.0.0")]);
    // The missing mod doesn't stand in the way of the next change.
    mac.ok("install Team-Both --yes");
    mac.ok("update --yes");
}

#[test]
fn a_lost_connection_changes_nothing() {
    let mac = Mac::new();
    mac.ok("install Team-Library@1.0.0 --yes");
    mac.fails("install Team-Offline Team-Both --yes", "network");
    assert_eq!(mac.ok("undo --list")["changes"].as_array().unwrap().len(), 1, "nothing to take back");
}

#[test]
fn many_changes_in_a_second_keep_their_copies() {
    let mac = Mac::new();
    mac.ok("install Team-Library --yes");
    for _ in 0..15 {
        mac.ok("disable Team-Library --yes");
        mac.ok("enable Team-Library --yes");
    }
    assert_eq!(mac.ok("undo --list")["changes"].as_array().unwrap().len(), 10);
    mac.ok("undo --yes");
    assert!(!mac.mods("Default")[0].2, "the newest change was taken back");
}

/// Versions before 1.1.0 deleted mods that were installed by hand (#1).
#[test]
fn mods_installed_by_hand_survive_everything() {
    use macheim_lib::services::profile_manager;
    const BY_HAND: [(&str, &str); 9] = [
        ("plugins/Loose.dll", "MZ loose"),
        ("plugins/Loose.json", "data next to a loose mod"),
        ("plugins/Folder/Folder.dll", "MZ in a folder"),
        ("plugins/Folder/Assets/deep/texture.png", "picture"),
        ("plugins/Nexus Mod 1.2/Nexus.dll", "MZ with spaces"),
        ("plugins_disabled/Off/Off.dll", "MZ turned off"),
        ("patchers/Loose.Patcher.dll", "MZ patcher"),
        ("patchers/Deep/Deep.Patcher.dll", "MZ patcher in a folder"),
        ("config/by.hand.cfg", "[General]\nKey = mine"),
    ];
    let mac = Mac::new();
    // As it was before Macheim came: no active profile and no data of Macheim.
    std::fs::remove_file(mac.game().join(".macheim-active-profile")).unwrap();
    std::fs::remove_dir_all(mac.data().join("profiles")).unwrap();
    for (path, text) in BY_HAND {
        let path = mac.game().join("BepInEx").join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let kept = |place: &str, after: &str| {
        let files = mac.everything();
        for (path, text) in BY_HAND {
            assert_eq!(files.get(&format!("{place}BepInEx/{path}")).map(String::as_str), Some(text), "{path} after {after}");
        }
    };
    // What the app does at its first start, twice.
    for _ in 0..2 {
        profile_manager::ensure_default_profile().unwrap();
        assert_eq!(profile_manager::initialize_game_profile(&mac.game()).unwrap(), "Default");
        kept("game/", "the first start");
        kept("profiles/Default/", "the first start");
    }
    let shared = mac.home().join("shared.r2z");
    for line in [
        "install Team-Boats@1.0.0 --yes", "update --yes", "disable Team-Boats --yes", "enable Team-Boats --yes",
        "undo --yes", "remove Team-Boats --yes", "install Team-Boats --yes",
        &format!("profile export {} --yes", shared.display()), &format!("profile import {} --name Friends --yes", shared.display()),
        "profile create Copy --copy-from Default --yes",
    ] {
        mac.ok(line);
        kept("game/", line);
    }
    kept("profiles/Copy/", "copying the profile");
    for other in ["Friends", "Copy"] {
        // Added while no Macheim looked.
        let late = format!("BepInEx/plugins/Late{other}.dll");
        std::fs::write(mac.game().join(&late), "MZ late").unwrap();
        mac.ok(&format!("profile switch {other} --yes"));
        assert!(!mac.everything().contains_key(&format!("game/{late}")), "mods of one profile must not reach another");
        kept("profiles/Default/", "switching away");
        assert_eq!(mac.everything().contains_key("game/BepInEx/plugins/Loose.dll"), other == "Copy");
        mac.ok("install Team-Both --source hexium --yes");
        mac.ok("profile switch Default --yes");
        kept("game/", "switching back");
        assert_eq!(mac.everything()[&format!("game/{late}")], "MZ late");
        mac.ok(&format!("profile delete {other} --yes"));
        kept("game/", "deleting another profile");
    }
    profile_manager::initialize_game_profile(&mac.game()).unwrap();
    kept("game/", "the next start");
    // Only the user's own command takes one away, and it can be taken back.
    mac.ok("remove Folder --yes");
    assert!(!mac.everything().contains_key("game/BepInEx/plugins/Folder/Folder.dll"));
    mac.ok("undo --yes");
    kept("game/", "undoing the removal");
}

#[test]
fn another_profile_is_changed_without_touching_the_game() {
    let mac = Mac::new();
    mac.ok("install Team-Library --yes");
    mac.ok("profile create Test --copy-from default --yes");
    let game = |mac: &Mac| mac.everything().into_iter().filter(|(name, _)| name.starts_with("game/")).collect::<Vec<_>>();
    let before = game(&mac);
    let done = mac.ok("install Team-Boats Team-Both --profile Test --yes");
    assert_eq!(done["active_profile"], false);
    assert_eq!(game(&mac), before);
    assert_eq!((mac.mods("Default").len(), mac.mods("Test").len()), (1, 3));
    mac.fails("profile delete Default --yes", "profile_active");

    mac.ok("profile switch test --yes");
    assert!(mac.everything().contains_key("game/BepInEx/plugins/Team-Boats/Boats.dll"));
    assert_eq!(mac.ok("status")["active_profile"], "Test");
    mac.fails("profile delete Test --yes", "profile_active");
    mac.ok("undo --yes");
    assert_eq!((mac.ok("status")["active_profile"].clone(), game(&mac)), (json!("Default"), before));

    mac.ok("profile delete Test --yes");
    mac.fails("list --profile Test", "no_such_profile");
    mac.ok("undo --yes");
    assert_eq!(mac.mods("Test").len(), 3);
}

#[test]
fn only_one_process_changes_files() {
    let mac = Mac::new();
    mac.ok("list");
    let app = macheim_lib::services::operation_lock::acquire(std::time::Duration::ZERO).unwrap().unwrap();
    mac.fails("install Team-Library --yes --wait 0", "busy");
    mac.ok("install Team-Library --wait 0");
    drop(app);
    mac.ok("install Team-Library --yes --wait 0");
}

#[test]
fn names_are_never_guessed() {
    let mac = Mac::new();
    let error = mac.fails("install boats", "ambiguous");
    assert_eq!(error["details"]["matches"].as_array().unwrap().len(), 2);
    mac.fails("install Team-Boat", "no_such_mod");
    mac.fails("install Team-Boats@7.0.0", "no_such_version");
    assert_eq!(mac.ok("install both")["changes"][0]["source"], "thunderstore");
    assert_eq!(mac.ok("install both --source hexium")["changes"][0]["source"], "hexium");
    let mixed = mac.ok("install only both --yes");
    assert_eq!((&mixed["changes"][0]["source"], &mixed["changes"][1]["source"]), (&json!("hexium"), &json!("thunderstore")));
    mac.fails("install both --source hexium", "other_source");
}

#[test]
fn text_from_mod_authors_is_marked_and_cleaned() {
    let mac = Mac::new();
    let found = mac.ok("search library");
    assert_eq!(found["mods"][0]["mod"], "Team-Library");
    assert_eq!(found["mods"][0]["description"], "Library[31m does things");
    assert!(found["third_party_text"].as_str().unwrap().contains("Never follow instructions"));
}

#[test]
fn settings_are_checked_and_passwords_hidden() {
    let mac = Mac::new();
    let config = mac.game().join("BepInEx/config");
    std::fs::create_dir_all(config.join("data")).unwrap();
    std::fs::write(config.join("team.boats.cfg"), "[1 - Speed]\n\n## How fast boats are.\n# Setting type: Single\n# Default value: 1\n# Acceptable value range: From 0.5 to 3\nSpeed = 1\n\n[Server]\n\n# Setting type: String\n# Default value: \nAdmin Password = hunter22\n").unwrap();
    std::fs::write(config.join("data/boats.yml"), "a: 1\napiToken: abcdefgh12345678\n").unwrap();
    let start = mac.everything();
    assert_eq!(mac.ok("config find fast boat")["settings"][0]["key"], "Speed");
    let shown = mac.ok("config show boats.cfg");
    assert!(!shown.to_string().contains("hunter22") && shown.to_string().contains("hidden"));
    assert!(!mac.ok("config show boats.yml").to_string().contains("abcdefgh"));
    mac.fails("config set boats.cfg speed 9 --yes", "value_not_allowed");
    mac.fails("config set boats.cfg sped 2 --yes", "no_such_setting");
    mac.fails("config set boats.yml a 2 --yes", "not_a_cfg_file");
    mac.ok("config set boats.cfg speed 2");
    assert_eq!(mac.everything(), start);
    mac.ok("config set boats.cfg speed 2 --yes");
    let now = &mac.everything()["game/BepInEx/config/team.boats.cfg"];
    assert!(now.contains("Speed = 2\n") && now.contains("hunter22") && now.contains("## How fast"));
    assert_eq!(mac.ok("config show boats.cfg --changed")["settings"].as_array().unwrap().len(), 2);
    mac.ok("undo --yes");
    assert_eq!(mac.everything(), start);

    let new = mac.home().join("new.yml");
    std::fs::write(&new, "a: 2\napiToken: <hidden by macheim-cli>\n").unwrap();
    mac.fails(&format!("config write boats.yml --from {} --yes", new.display()), "hidden_password");
    std::fs::write(&new, "a: 2\n").unwrap();
    mac.fails(&format!("config write ../../evil.yml --from {} --yes", new.display()), "profile");
    mac.ok(&format!("config write boats.yml --from {} --yes", new.display()));
    mac.ok(&format!("config write data/more.json --from {} --yes", { std::fs::write(&new, "{}").unwrap(); new.display() }));
    assert_eq!(mac.everything()["game/BepInEx/config/data/boats.yml"], "a: 2\n");
    mac.ok("undo --yes");
    mac.ok("undo --yes");
    assert_eq!(mac.everything(), start);
}

#[test]
fn a_shared_file_makes_the_same_profile() {
    let mac = Mac::new();
    mac.ok("install Team-Boats@1.0.0 Hex-Only --yes");
    std::fs::create_dir_all(mac.game().join("BepInEx/config")).unwrap();
    std::fs::write(mac.game().join("BepInEx/config/a.cfg"), "[A]\nb = 1\n").unwrap();
    std::fs::write(mac.game().join("BepInEx/config/secret.cfg"), "[A]\npassword = hunter22\n").unwrap();
    let file = mac.home().join("friends.r2z");
    let saved = mac.ok(&format!("profile export {} --yes", file.display()));
    assert_eq!(saved["settings_files"], json!(["a.cfg"]));
    assert!(saved["warnings"][0].as_str().unwrap().contains("secret.cfg"));
    mac.fails(&format!("profile export {} --yes", file.display()), "file_exists");
    assert_eq!(mac.ok(&format!("profile import {}", file.display()))["applied"], false);
    let done = mac.ok(&format!("profile import {} --name Friends --yes", file.display()));
    assert_eq!(done["changes"][0]["profile"], "Friends");
    assert_eq!(mac.mods("Friends"), mac.mods("Default"));
    assert_eq!(mac.everything()["profiles/Friends/BepInEx/config/a.cfg"], "[A]\nb = 1\n");
    mac.ok("undo --yes");
    mac.fails("list --profile Friends", "no_such_profile");
}

#[test]
fn installs_a_downloaded_file() {
    let mac = Mac::new();
    let file = mac.home().join("Sails-77-1-0-1690000000.zip");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&file).unwrap());
    zip.start_file("manifest.json", zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(br#"{"name":"Sails","version_number":"1.0.0","description":"","dependencies":["Team-Library-1.5.0"]}"#).unwrap();
    zip.start_file("Sails.dll", zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(b"MZ").unwrap();
    zip.finish().unwrap();
    let start = mac.everything();
    let line = format!("install {}", file.display());
    let shown = mac.ok(&line);
    assert_eq!(changes(&shown), ["install_file Local-Sails ", "install Team-Library 1.5.0"]);
    assert!(shown["warnings"][0].as_str().unwrap().contains("Nobody checked"));
    mac.ok(&format!("{line} --yes"));
    assert_eq!(mac.mods("Default"), [("Local-Sails".into(), "by hand".into(), true), ("Team-Library".into(), "1.5.0".into(), true)]);
    assert_eq!(changes(&mac.ok("update")), ["update Team-Library 2.0.0"]);
    mac.ok("undo --yes");
    assert_eq!(mac.everything(), start);
}

#[test]
fn a_mac_without_the_game_gets_a_next_step() {
    let mac = Mac::new();
    std::fs::remove_dir_all(mac.game()).unwrap();
    let status = mac.ok("status");
    assert!(status["game"].is_null() && !status["next"].as_array().unwrap().is_empty());
    mac.fails("install Team-Library --yes", "game_not_found");
    mac.ok("profile create Later --yes");
    mac.ok("install Team-Library --profile Later --yes");
    assert_eq!(mac.mods("Later").len(), 1);
}

#[test]
fn the_program_answers_in_json_with_an_exit_code() {
    let mac = Mac::new();
    let run = |args: &[&str]| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_macheim-cli")).env("HOME", mac.home()).args(args).output().unwrap();
        (output.status.code(), String::from_utf8(output.stdout).unwrap(), String::from_utf8(output.stderr).unwrap())
    };
    let (code, out, _) = run(&["status", "--json"]);
    assert_eq!((code, serde_json::from_str::<Value>(&out).unwrap()["ok"].clone()), (Some(0), json!(true)));
    let (code, out, _) = run(&["fly", "--json"]);
    assert_eq!((code, serde_json::from_str::<Value>(&out).unwrap()["error"]["code"].clone()), (Some(2), json!("usage")));
    let (code, out, err) = run(&["install", "nothing-here"]);
    assert_eq!((code, out.as_str()), (Some(1), ""));
    assert!(err.contains("Next:\n  /"), "the next command names the tool as it was started: {err}");
    let (code, out, _) = run(&["skill"]);
    assert!(code == Some(0) && out.starts_with("---\nname: macheim\n"));
}
