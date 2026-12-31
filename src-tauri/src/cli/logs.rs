//! What went wrong the last time the game ran, and which mod it may come from.
use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::json;

use super::context::{plain, Context};
use super::output::{one_line, Failure, Reply};
use crate::models::InstalledMod;

const MAX_LOG: u64 = 64 * 1024 * 1024;
const MAX_SHOWN: usize = 25;
/// Where errors come from that no plugin wrote.
const GAME: &str = "Valheim";

#[derive(Debug)]
struct Problem {
    level: String,
    source: String,
    message: String,
    trace: Vec<String>,
    /// Plugins load one after another, so this one was at work when the line was written.
    while_loading: Option<String>,
    times: usize,
}

#[derive(Default, Debug)]
struct Log {
    game: Option<String>,
    loader: Option<String>,
    plugins: Option<usize>,
    loaded: usize,
    finished: bool,
    problems: Vec<Problem>,
}

impl Log {
    /// The index of this problem. The same one is only counted again.
    fn add(&mut self, level: &str, source: &str, message: String, loading: &Option<String>) -> usize {
        if let Some(i) = self.problems.iter().position(|p| p.source == source && p.message == message) {
            self.problems[i].times += 1;
            return i;
        }
        self.problems.push(Problem { level: level.to_lowercase(), source: source.into(), message, trace: vec![], while_loading: loading.clone(), times: 1 });
        self.problems.len() - 1
    }
}

impl Problem {
    /// The error ended a thread of the game. Whatever waits for that thread waits forever.
    fn can_hang(&self) -> bool {
        self.source == GAME && self.trace.iter().any(|line| line.contains("ThreadHelper.ThreadStart"))
    }

    /// Names from the game that a mod asked for and that are gone, as they are written in its DLL.
    fn gone(&self) -> Vec<String> {
        static MEMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:Field|Method) not found: .*?\.(\w+)\.\.?(\w+)(?:\(| Due to|$)").unwrap());
        static PATCHED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"DMD<(\w+)::").unwrap());
        let Some(c) = MEMBER.captures(&self.message) else { return vec![] };
        let patched = self.trace.iter().find_map(|line| PATCHED.captures(line)).map(|c| c[1].to_owned());
        [Some(c[1].to_owned()), (&c[2] != "ctor").then(|| c[2].to_owned()), patched].into_iter().flatten().collect()
    }
}

fn parse(text: &str, warnings: bool) -> Log {
    static LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\[(Message|Info|Warning|Error|Fatal|Debug) *: *(.*?)\] ?(.*)$").unwrap());
    static LOADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^Loading \[(.+?)\]").unwrap());
    static STAMP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d\d/\d\d/\d{4} \d\d:\d\d:\d\d: ").unwrap());
    // The game writes its own errors without a prefix.
    static RAW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:(?:\w+\.)*\w*Exception: |Desired shader compiler platform)").unwrap());
    let mut log = Log::default();
    let mut loading: Option<String> = None;
    let mut open: Option<usize> = None;
    for line in text.lines() {
        let Some(c) = LINE.captures(line) else {
            if line.trim().is_empty() {
                // The loader's messages can hold empty lines, the game's own end with one.
                open = open.filter(|i| log.problems[*i].source != GAME);
            } else if open.is_none_or(|i| log.problems[i].source == GAME) && RAW.is_match(line) {
                open = Some(log.add("error", GAME, line.trim().into(), &loading));
            } else if let Some(problem) = open.map(|i| &mut log.problems[i]) {
                // Stack traces follow their error without a prefix.
                if problem.times == 1 && problem.trace.len() < 12 {
                    problem.trace.push(line.trim().into());
                }
            }
            continue;
        };
        open = None;
        let (level, source) = (&c[1], c[2].trim());
        let message = STAMP.replace(&c[3], "").into_owned();
        if source == "BepInEx" {
            if let Some(name) = LOADING.captures(&message) {
                log.loaded += 1;
                loading = Some(name[1].to_owned());
            } else if let Some(version) = message.strip_prefix("BepInEx ") {
                log.loader.get_or_insert_with(|| version.split(" - ").next().unwrap_or(version).into());
            } else if let Some(n) = message.strip_suffix(" plugins to load").or_else(|| message.strip_suffix(" plugin to load")) {
                log.plugins = n.trim().parse().ok();
            } else if message.starts_with("Chainloader startup complete") {
                log.finished = true;
                loading = None;
            }
        }
        if let Some(version) = message.find("Valheim Version: ").or_else(|| message.find("Valheim version: ")).map(|i| &message[i + 17..]) {
            log.game.get_or_insert_with(|| version.split_whitespace().next().unwrap_or_default().into());
        }
        // The loader reports mods that it skips as warnings or errors, depending on its version.
        let skipped = source == "BepInEx" && (message.starts_with("Could not load") || message.starts_with("Skipping"));
        if !(matches!(level, "Error" | "Fatal") || skipped || (warnings && level == "Warning")) {
            continue;
        }
        open = Some(log.add(level, source, message, &loading));
    }
    log
}

/// What an often seen message means, in words that lead to a next step.
fn meaning(problem: &Problem) -> Option<&'static str> {
    let text = format!("{}\n{}", problem.message, problem.trace.join("\n"));
    let has = |part: &str| text.contains(part);
    Some(match () {
        _ if problem.can_hang() => "This stopped a part of the game that runs in the background, so the game can hang on a black or loading screen. A mod was made for another version of Valheim. Update it or turn it off.",
        _ if has("missing dependencies") => "This mod did not load because a mod it needs is missing, turned off or too old.",
        _ if has("incompatible with") => "This mod refuses to load together with the named one. Turn one of them off.",
        _ if has("newer version exists") => "The same mod is installed twice. Remove the older copy.",
        _ if has("Desired shader compiler platform") => "A mod's graphics were not made for Mac, so some of its things can look pink, white or invisible. ShaderHelperForMac fixes many of them on Apple Silicon.",
        _ if has("MissingMethodException") || has("MissingFieldException") || has("TypeLoadException") || has("Method not found") || has("Undefined target method") => {
            "A mod was made for another version of Valheim or of a library it uses. Update that mod, or turn it off until its author does."
        }
        _ if has("Could not load file or assembly") || has("FileNotFoundException") && has("Assembly") => "A library that a mod needs is missing.",
        _ if has("DirectoryNotFoundException") || has("Operation not permitted") || has("UnauthorizedAccessException") => "A mod could not read or write a file or folder.",
        _ => return None,
    })
}

/// Mods whose DLLs hold all of these names. Patches run under the game's own names, so a stack
/// trace doesn't tell whose they are.
fn holding(wanted: &[Vec<String>], mods: &[InstalledMod], bepinex: &Path) -> Vec<Vec<String>> {
    use regex::bytes::Regex;
    fn dlls(dir: &Path, found: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            match entry.file_type() {
                Ok(t) if t.is_dir() => dlls(&path, found),
                Ok(t) if t.is_file() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll")) => found.push(path),
                _ => {}
            }
        }
    }
    let wanted: Vec<Vec<Regex>> = wanted.iter().map(|words| words.iter().filter_map(|w| Regex::new(&regex::escape(w)).ok()).collect()).collect();
    let mut holders = vec![vec![]; wanted.len()];
    for m in mods.iter().filter(|m| m.enabled) {
        let mut files = Vec::new();
        for dir in ["plugins", "patchers"] {
            dlls(&bepinex.join(dir).join(&m.full_name), &mut files);
        }
        for file in files {
            let Ok(bytes) = std::fs::read(&file) else { continue };
            for (words, holders) in wanted.iter().zip(&mut holders) {
                if !words.is_empty() && !holders.contains(&m.full_name) && words.iter().all(|w| w.is_match(&bytes)) {
                    holders.push(m.full_name.clone());
                }
            }
        }
    }
    holders
}

/// The log of the last start. The game's own log also has the errors that happen while playing;
/// BepInEx leaves those out of its file unless someone changed its settings.
fn last_log(root: &Path) -> Option<std::path::PathBuf> {
    let loader = root.join("BepInEx/LogOutput.log");
    let game = dirs::home_dir()?.join("Library/Logs/IronGate/Valheim/Player.log");
    let written = |path: &Path| std::fs::metadata(path).and_then(|m| m.modified()).ok();
    // A later start without mods, or one with another log file, says nothing about these mods.
    let same_start = match (written(&loader), written(&game)) {
        (Some(loader), Some(game)) => game + std::time::Duration::from_secs(120) >= loader,
        (None, _) => return None,
        _ => false,
    };
    let with_mods = || {
        let mut head = Vec::new();
        std::fs::File::open(&game).and_then(|f| f.take(1024 * 1024).read_to_end(&mut head)).is_ok()
            && String::from_utf8_lossy(&head).contains("BepInEx] Chainloader started")
    };
    Some(if same_start && with_mods() { game } else { loader })
}

/// Names a mod's log lines and stack traces may use: its package, folder and DLLs.
fn names(mods: &[InstalledMod], bepinex: &Path) -> Vec<(String, Vec<String>)> {
    fn dlls(dir: &Path, names: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                dlls(&path, names);
            } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll")) {
                names.extend(path.file_stem().map(|s| s.to_string_lossy().into_owned()));
            }
        }
    }
    mods.iter().filter(|m| m.enabled).map(|m| {
        let mut names = vec![m.name.clone()];
        for dir in ["plugins", "patchers"] {
            dlls(&bepinex.join(dir).join(&m.full_name), &mut names);
        }
        (m.full_name.clone(), names)
    }).collect()
}

fn suspects(problem: &Problem, names: &[(String, Vec<String>)]) -> Vec<String> {
    let same = |a: &str, b: &str| plain(a) == plain(b) && !plain(a).is_empty();
    let without_version = |text: &str| text.rsplit_once(' ').map_or(text.to_owned(), |(name, _)| name.to_owned());
    let mut found = Vec::new();
    let mut add = |test: &dyn Fn(&str) -> bool| {
        for (full_name, names) in names {
            if !found.contains(full_name) && names.iter().any(|n| test(n)) {
                found.push(full_name.clone());
            }
        }
    };
    add(&|n| same(n, &problem.source));
    // "Could not load [Name 1.2.3] because …"
    if let Some(name) = problem.message.split_once('[').and_then(|(_, rest)| rest.split_once(']')) {
        add(&|n| same(n, &without_version(name.0)));
    }
    // "  at Name.Class.Method (…)"
    add(&|n| n.len() > 3 && problem.trace.iter().any(|line| line.starts_with(&format!("{n}.")) || line.contains(&format!(" {n}."))));
    found.truncate(5);
    found
}

fn without_names(text: &str) -> String {
    static HOME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/Users/[^/\s]+").unwrap());
    static STEAM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"7656\d{13}").unwrap());
    STEAM.replace_all(&HOME.replace_all(text, "~"), "<steam id>").into_owned()
}

pub fn show(context: &Context, warnings: bool) -> Result<Reply, Failure> {
    let game = context.game()?;
    let Some(path) = last_log(&game.root) else {
        return Err(Failure::new("no_log", "There is no log yet. Valheim has not run with mods since BepInEx was installed.")
            .next(context.command("play")));
    };
    let metadata = std::fs::metadata(&path)?;
    let mut bytes = Vec::new();
    std::fs::File::open(&path)?.take(MAX_LOG).read_to_end(&mut bytes)?;
    let mut log = parse(&String::from_utf8_lossy(&bytes), warnings);
    log.problems.sort_by_key(|p| !p.can_hang());
    let written = metadata.modified().ok().map(chrono::DateTime::<chrono::Local>::from);
    let target = context.target_named(context.active().as_deref()).ok();
    let mods = target.as_ref().map(|t| names(&t.profile.mods, &t.bepinex())).unwrap_or_default();

    let when = written.map(|t| t.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default();
    let mut text = format!(
        "Log of {when}: Valheim {}, BepInEx {}, {} of {} plugins loaded{}\n",
        log.game.as_deref().unwrap_or("?"), log.loader.as_deref().unwrap_or("?"), log.loaded,
        log.plugins.map_or("?".into(), |n| n.to_string()), if log.finished { "" } else { ", loading did not finish" },
    );
    let total = log.problems.len();
    if total == 0 {
        text += "\nNo errors.";
    }
    let mut found: Vec<_> = log.problems.iter().take(MAX_SHOWN).map(|p| suspects(p, &mods)).collect();
    let gone: Vec<_> = log.problems.iter().zip(&found).map(|(p, found)| if found.is_empty() { p.gone() } else { vec![] }).collect();
    if let Some(target) = target.as_ref().filter(|_| gone.iter().any(|words| !words.is_empty())) {
        for (found, holders) in found.iter_mut().zip(holding(&gone, &target.profile.mods, &target.bepinex())) {
            if (1..=5).contains(&holders.len()) {
                *found = holders;
            }
        }
    }
    let mut list = Vec::new();
    let mut by_mod: BTreeMap<String, usize> = BTreeMap::new();
    for (problem, suspects) in log.problems.iter().zip(found) {
        for m in &suspects {
            // What can hang the game comes before what is only written often.
            *by_mod.entry(m.clone()).or_default() += if problem.can_hang() { 1_000_000 } else { problem.times };
        }
        let message = without_names(&one_line(&problem.message, 400));
        let trace: Vec<_> = problem.trace.iter().take(6).map(|l| without_names(&one_line(l, 200))).collect();
        text += &format!("\n{} from {}{}: {message}\n", problem.level, problem.source, if problem.times > 1 { format!(", {} times", problem.times) } else { String::new() });
        for line in trace.iter().take(3) {
            text += &format!("    {line}\n");
        }
        if !suspects.is_empty() {
            text += &format!("  May come from: {}\n", suspects.join(", "));
        } else if let Some(name) = &problem.while_loading {
            text += &format!("  Written while {name} was loading\n");
        }
        if let Some(meaning) = meaning(problem) {
            text += &format!("  {meaning}\n");
        }
        list.push(json!({
            "level": problem.level, "from": problem.source, "message": message, "times": problem.times, "trace": trace,
            "may_come_from": suspects, "while_loading": problem.while_loading, "can_hang_the_game": problem.can_hang(), "meaning": meaning(problem),
        }));
    }
    let mut reply = Reply::new(json!({
        "log": path, "written": written.map(|t| t.to_rfc3339()), "valheim": log.game, "loader": log.loader,
        "plugins_found": log.plugins, "plugins_loaded": log.loaded, "loading_finished": log.finished, "total": total, "problems": list,
    }), text).third_party();
    if total > MAX_SHOWN {
        reply = reply.warn([format!("Only the first {MAX_SHOWN} of {total} are shown.")]);
    }
    let changed = target.as_ref().and_then(|t| chrono::DateTime::parse_from_rfc3339(&t.profile.updated_at).ok());
    if let (Some(changed), Some(written)) = (changed, written) {
        if changed > written {
            reply = reply.warn(["The profile was changed after this log was written. Start the game once more to see whether the errors are still there.".into()]);
        }
    }
    if metadata.len() > MAX_LOG {
        reply = reply.warn(["The log is very long. Only its first part was read.".into()]);
    }
    if let Some((worst, _)) = by_mod.iter().max_by_key(|(_, times)| **times) {
        reply = reply.next(context.command(&format!("update {worst}"))).next(format!("{}  (to see whether the error goes away)", context.command(&format!("disable {worst}"))));
    }
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;
    const LOG: &str = "[Message:   BepInEx] BepInEx 5.4.23.6 - Valheim (1/1/2026)\n\
        [Info   :   BepInEx] 3 plugins to load\n\
        [Info   :   BepInEx] Loading [Epic Loot 0.12.1] (randyknapp.mods.epicloot)\n\
        [Error  : Unity Log] Desired shader compiler platform 14 is not available in shader blob\n\
        [Error  : Unity Log] Desired shader compiler platform 14 is not available in shader blob\n\
        [Error  :   BepInEx] Could not load [Better Boats 1.0.0] because it has missing dependencies: some.library\n\
        [Info   : Unity Log] 12/31/2026 18:13:46: Valheim Version: 1.0.32 (network version 36)\n\
        [Error  : Unity Log] MissingMethodException: Method not found: void .Player.Foo()\n\
        Stack trace:\n\
        BoatPlugin.Patch.Postfix (Player __instance) (at <abc>:0)\n\
        \n\
        [Warning:Epic Loot] something small in /Users/someone/x\n\
        [Message:   BepInEx] Chainloader startup complete\n";
    fn installed() -> Vec<(String, Vec<String>)> {
        vec![("Team-BetterBoats".into(), vec!["BetterBoats".into(), "BoatPlugin".into()]), ("RandyKnapp-EpicLoot".into(), vec!["EpicLoot".into()])]
    }
    #[test]
    fn reads_a_real_shaped_log() {
        let log = parse(LOG, false);
        assert_eq!((log.game.as_deref(), log.loader.as_deref(), log.plugins, log.loaded, log.finished), (Some("1.0.32"), Some("5.4.23.6"), Some(3), 1, true));
        assert_eq!(log.problems.len(), 3);
        assert_eq!(log.problems[0].times, 2);
        assert_eq!(log.problems[0].while_loading.as_deref(), Some("Epic Loot 0.12.1"));
        assert_eq!(suspects(&log.problems[1], &installed()), ["Team-BetterBoats"]);
        assert_eq!(suspects(&log.problems[2], &installed()), ["Team-BetterBoats"], "from the stack trace");
        assert!(log.problems.iter().all(|p| meaning(p).is_some()));
        assert_eq!(parse(LOG, true).problems.len(), 4);
    }
    /// Shortened from a real start that hung on a black screen.
    const GAME_LOG: &str = "[Message:   BepInEx] Chainloader started\n\
        [Info   :   BepInEx] Loading [Spawn That 1.2.18] (asharppen.valheim.spawn_that)\n\
        MissingMethodException: Method not found: void .ConsoleCommand..ctor(string,string,Terminal/ConsoleEvent,bool)\n\
        \x20 at SpawnThat.Startup.RegisterCommands () [0x00000] in <1fe9>:0 \n\
        UnityEngine.GameObject:AddComponent(Type)\n\
        \n\
        Desired shader compiler platform 14 is not available in shader blob\n\
        [Message:   BepInEx] Chainloader startup complete\n\
        12/31/2026 20:33:41: Builder started\n\
        MissingFieldException: Field not found: Heightmap/Biome[] .HMBuildData.m_cornerBiomes Due to: Could not find field in class\n\
        \x20 at (wrapper dynamic-method) HeightmapBuilder.DMD<HeightmapBuilder::Build>(HeightmapBuilder,HeightmapBuilder/HMBuildData)\n\
        \x20 at HeightmapBuilder.BuildThread () [0x00078] in <7376>:0 \n\
        \x20 at System.Threading.ThreadHelper.ThreadStart () [0x00008] in <a5b0>:0 \n\
        UnityEngine.DebugLogHandler:LogException(Exception, Object)\n\
        \n\
        MissingMethodException: Method not found: void .ConsoleCommand..ctor(string,string,Terminal/ConsoleEvent,bool)\n";
    #[test]
    fn finds_the_mod_that_hangs_the_game() {
        let log = parse(GAME_LOG, false);
        assert_eq!(log.problems.iter().map(|p| p.times).collect::<Vec<_>>(), [2, 1, 1]);
        assert_eq!(log.problems[0].gone(), ["ConsoleCommand"]);
        let hang = &log.problems[2];
        assert!(hang.can_hang() && !log.problems[0].can_hang());
        assert!(meaning(hang).unwrap().contains("hang"));
        assert_eq!(hang.gone(), ["HMBuildData", "m_cornerBiomes", "HeightmapBuilder"]);

        let dir = tempfile::tempdir().unwrap();
        let mods: Vec<InstalledMod> = [("Team-Ice", "HeightmapBuilder\0HMBuildData\0m_cornerBiomes\0"), ("Team-Spawns", "m_cornerBiomes\0")].iter().map(|(name, text)| {
            let folder = dir.path().join("plugins").join(name);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("x.dll"), text).unwrap();
            serde_json::from_value(json!({"full_name": name, "author": "Team", "name": "x", "version": "1.0.0", "description": "", "enabled": true, "dependencies": [], "installed_at": ""})).unwrap()
        }).collect();
        assert_eq!(holding(&[hang.gone(), vec![]], &mods, dir.path()), [vec!["Team-Ice".to_string()], vec![]]);
    }
    #[test]
    fn personal_names_stay_out() {
        assert_eq!(without_names("/Users/someone/x Steam_76561190000000000"), "~/x Steam_<steam id>");
    }
}
