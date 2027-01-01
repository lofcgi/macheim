//! Finding, reading and changing the settings files of mods.
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{json, Value};

use super::context::{quote, Context, Target};
use super::output::{count, one_line, size, Failure, Reply};
use super::undo;
use crate::error::AppResult;
use crate::services::compatibility::atomic_write;
use crate::services::config_editor::{parse_config_file, save_config_file, ConfigEntry, ConfigFile, ConfigSection};
use crate::services::profile_share::{clean_path, is_secret, is_text, looks_like_program};

const HIDDEN: &str = "<hidden by macheim-cli>";
const MAX_TEXT: u64 = 2 * 1024 * 1024;
const MAX_SHOWN: usize = 60_000;

/// Text settings below `BepInEx/config`, by their path in it.
fn files(target: &Target) -> AppResult<BTreeMap<String, PathBuf>> {
    fn collect(dir: &Path, prefix: &str, files: &mut BTreeMap<String, PathBuf>) -> AppResult<()> {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            let kind = entry.file_type()?;
            if kind.is_dir() && !name.starts_with('.') {
                collect(&entry.path(), &format!("{name}/"), files)?;
            } else if kind.is_file() && is_text(&name) {
                files.insert(name, entry.path());
            }
        }
        Ok(())
    }
    let mut found = BTreeMap::new();
    let config = target.bepinex().join("config");
    if config.exists() {
        collect(&config, "", &mut found)?;
    }
    Ok(found)
}

fn is_cfg(name: &str) -> bool {
    name.to_lowercase().ends_with(".cfg")
}

fn no_files(target: &Target) -> String {
    format!("Profile {} has no settings files yet. Most mods write theirs when the game first starts with them.", target.profile.name)
}

pub fn list(context: &Context) -> Result<Reply, Failure> {
    let target = context.target()?;
    let files = files(&target)?;
    if files.is_empty() {
        return Ok(Reply::new(json!({"profile": target.profile.name, "files": []}), no_files(&target)));
    }
    let mut text = format!("{} in profile {}\n", count(files.len(), "settings file"), target.profile.name);
    let mut list = Vec::new();
    for (name, path) in &files {
        let bytes = std::fs::metadata(path)?.len();
        text += &format!("\n{name}  ({})", size(bytes));
        list.push(json!({"file": name, "bytes": bytes, "editable_by_key": is_cfg(name)}));
    }
    Ok(Reply::new(json!({"profile": target.profile.name, "folder": target.bepinex().join("config"), "files": list}), text)
        .next(context.command_here("config find WORD"))
        .next(context.command_here("config show FILE")))
}

/// One file by its path, or by a part of its name that no other file has.
fn find_file(target: &Target, wanted: &str) -> Result<(String, PathBuf), Failure> {
    let files = files(target)?;
    if let Some(path) = files.get(wanted) {
        return Ok((wanted.into(), path.clone()));
    }
    let key = wanted.to_lowercase();
    let mut found: Vec<_> = files.iter().filter(|(name, _)| name.to_lowercase() == key).collect();
    if found.is_empty() {
        found = files.iter().filter(|(name, _)| name.to_lowercase().contains(&key)).collect();
    }
    match found[..] {
        [(name, path)] => Ok((name.clone(), path.clone())),
        [] if files.is_empty() => Err(Failure::new("no_such_file", no_files(target))),
        [] => Err(Failure::new("no_such_file", format!("No settings file is named \"{wanted}\". A mod writes its file when the game first starts with it."))
            .next("macheim-cli config list")),
        _ => {
            let names: Vec<_> = found.iter().map(|(name, _)| name.as_str()).collect();
            Err(Failure::new("ambiguous", format!("Several files match \"{wanted}\": {}", names.join(", "))).details(json!({"matches": names})))
        }
    }
}

fn read_text(path: &Path) -> Result<String, Failure> {
    let bytes = std::fs::metadata(path)?.len();
    if bytes > MAX_TEXT {
        return Err(Failure::new("too_large", format!("{} has {}. Open it in a text editor.", path.display(), size(bytes))));
    }
    String::from_utf8(std::fs::read(path)?).map_err(|_| Failure::new("damaged_file", format!("{} is not UTF-8 text.", path.display())))
}

fn shown_value(entry: &ConfigEntry, show_secrets: bool) -> &str {
    if !show_secrets && names_a_secret(&entry.key) && is_secret(&entry.key, &entry.value) { HIDDEN } else { &entry.value }
}

static SECRET_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)passw|passphrase|token|secret|api[ _-]?key|private[ _-]?key|webhook").unwrap());

fn names_a_secret(key: &str) -> bool {
    SECRET_NAME.is_match(key)
}

/// The value after a name that sounds like a password or key, in any text format.
fn hide_secrets(text: &str) -> String {
    static VALUE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)([\w.\- ]{0,60}(?:passw|passphrase|token|secret|api[ _-]?key|private[ _-]?key|webhook)[\w.\- ]{0,60})(["']?\s*[:=]\s*["']?)([^"',}\s]+)"#).unwrap()
    });
    text.split_inclusive('\n')
        .map(|line| {
            if line.len() > 10_000 || !names_a_secret(line) || line.trim_start().starts_with('#') {
                return line.into();
            }
            VALUE.replace_all(line, |c: &regex::Captures| if is_secret(&c[1], &c[3]) { format!("{}{}{HIDDEN}", &c[1], &c[2]) } else { c[0].into() }).into_owned()
        })
        .collect()
}

fn entry_json(file: &str, section: &str, e: &ConfigEntry, show_secrets: bool) -> Value {
    json!({
        "file": file, "section": section, "key": e.key, "value": shown_value(e, show_secrets), "default": e.default_value,
        "type": e.setting_type, "allowed": e.acceptable_values, "range": e.acceptable_value_range, "description": e.description,
    })
}

fn entry_text(e: &ConfigEntry, show_secrets: bool) -> String {
    let mut notes = Vec::new();
    if let Some(default) = e.default_value.as_ref().filter(|d| **d != e.value) {
        notes.push(format!("default {}", if default.is_empty() { "empty" } else { default }));
    }
    notes.extend(e.acceptable_values.as_ref().map(|v| format!("one of {}", one_line(v, 200))));
    notes.extend(e.acceptable_value_range.as_ref().map(|r| r.to_lowercase()));
    let notes = if notes.is_empty() { String::new() } else { format!("   ({})", notes.join("; ")) };
    let about = e.description.as_ref().map(|d| format!("\n      {}", one_line(d, 200))).unwrap_or_default();
    format!("    {} = {}{notes}{about}\n", e.key, shown_value(e, show_secrets))
}

pub fn find(context: &Context, query: &str) -> Result<Reply, Failure> {
    let target = context.target()?;
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(str::to_owned).collect();
    let mut text = String::new();
    let mut found = Vec::new();
    let mut other_files = Vec::new();
    const LIMIT: usize = 40;
    for (name, path) in files(&target)? {
        let Ok(content) = read_text(&path) else { continue };
        if !is_cfg(&name) {
            let all = format!("{name}\n{content}").to_lowercase();
            if words.iter().all(|w| all.contains(w)) {
                other_files.push(name);
            }
            continue;
        }
        for section in parse_config_file(&path)?.sections {
            for e in section.entries {
                let all = format!("{name} {} {} {}", section.name, e.key, e.description.as_deref().unwrap_or_default()).to_lowercase();
                if words.iter().all(|w| all.contains(w)) {
                    if found.len() < LIMIT {
                        text += &format!("\n{name}  [{}]\n{}", section.name, entry_text(&e, false));
                    }
                    found.push(entry_json(&name, &section.name, &e, false));
                }
            }
        }
    }
    let total = found.len();
    found.truncate(LIMIT);
    let mut head = format!("{} for \"{query}\" in profile {}\n", count(total, "setting"), target.profile.name);
    if !other_files.is_empty() {
        head += &format!("Other files with these words: {}\n", other_files.join(", "));
    }
    let mut reply = Reply::new(json!({"profile": target.profile.name, "total": total, "settings": found, "other_files": other_files}), head + &text).third_party();
    if total > LIMIT {
        reply = reply.warn([format!("Only the first {LIMIT} are shown. Add a word, for example the mod's name.")]);
    }
    Ok(match total {
        0 => reply.next("Try one word, or the mod's name. A mod writes its settings when the game first starts with it."),
        _ => reply.next(context.command_here("config set FILE KEY VALUE --section SECTION")),
    })
}

pub fn show(context: &Context, file: &str, section: Option<&str>, changed: bool, show_secrets: bool) -> Result<Reply, Failure> {
    let target = context.target()?;
    let (name, path) = find_file(&target, file)?;
    if !is_cfg(&name) {
        let text = read_text(&path)?;
        let text = if show_secrets { text } else { hide_secrets(&text) };
        let cut = text.chars().count() > MAX_SHOWN;
        let shown: String = text.chars().take(MAX_SHOWN).collect();
        let reply = Reply::new(json!({"profile": target.profile.name, "file": name, "path": path, "text": shown, "cut": cut}), format!("{name}\n\n{shown}")).third_party();
        let reply = if cut { reply.warn([format!("Only the first part is shown. The whole file: {}", path.display())]) } else { reply };
        return Ok(reply.next(context.command_here(&format!("config write {} --from NEW_FILE", quote(&name)))));
    }
    read_text(&path)?;
    let config = parse_config_file(&path)?;
    let mut text = format!("{name}\n");
    let mut settings = Vec::new();
    for s in &config.sections {
        if section.is_some_and(|wanted| !s.name.to_lowercase().contains(&wanted.to_lowercase())) {
            continue;
        }
        let entries: Vec<_> = s.entries.iter().filter(|e| !changed || e.default_value.as_ref().is_some_and(|d| *d != e.value)).collect();
        if entries.is_empty() {
            continue;
        }
        text += &format!("\n  [{}]\n", s.name);
        for e in entries {
            text += &entry_text(e, show_secrets);
            settings.push(entry_json(&name, &s.name, e, show_secrets));
        }
    }
    if settings.is_empty() {
        text += "\n  Nothing matches.";
    }
    Ok(Reply::new(json!({"profile": target.profile.name, "file": name, "path": path, "settings": settings}), text)
        .third_party()
        .next(context.command_here(&format!("config set {} KEY VALUE", quote(&name)))))
}

/// The value as the mod will read it, or why the mod would not accept it.
fn check_value(entry: &ConfigEntry, value: &str) -> Result<String, String> {
    if value.contains(['\n', '\r']) {
        return Err("A value can't have line breaks. Write \\n instead.".into());
    }
    if value.contains(HIDDEN) {
        return Err("This is the text that stands for a hidden password, not a value.".into());
    }
    let mut value = value.trim().to_owned();
    match entry.setting_type.as_deref().unwrap_or_default() {
        "Boolean" => {
            value = match value.to_lowercase().as_str() {
                "true" | "on" | "yes" | "1" => "true".into(),
                "false" | "off" | "no" | "0" => "false".into(),
                _ => return Err("This setting is either true or false.".into()),
            }
        }
        "Int32" | "Int64" | "Int16" | "UInt32" | "Byte" if value.parse::<i64>().is_err() => return Err("This setting is a whole number.".into()),
        "Single" | "Double" | "Decimal" if !value.parse::<f64>().is_ok_and(f64::is_finite) => return Err("This setting is a number, for example 1.5.".into()),
        _ => {}
    }
    if let Some(allowed) = &entry.acceptable_values {
        let allowed: Vec<_> = allowed.split(',').map(str::trim).collect();
        let named = |part: &str| allowed.iter().find(|a| a.eq_ignore_ascii_case(part)).map(|a| a.to_string());
        // Flags take several names at once.
        value = value.split(',').map(|part| named(part.trim())).collect::<Option<Vec<_>>>().map(|parts| parts.join(", "))
            .ok_or_else(|| format!("Allowed values: {}", allowed.join(", ")))?;
    }
    if let Some((low, high)) = entry.acceptable_value_range.as_deref().and_then(|r| r.strip_prefix("From ")?.split_once(" to ")) {
        if let (Ok(low_n), Ok(high_n), Ok(n)) = (low.parse::<f64>(), high.parse::<f64>(), value.parse::<f64>()) {
            if !(low_n..=high_n).contains(&n) {
                return Err(format!("Allowed: from {low} to {high}."));
            }
        }
    }
    Ok(value)
}

pub fn set(context: &Context, file: &str, section: Option<&str>, key: &str, value: &str) -> Result<Reply, Failure> {
    let _lock = context.lock()?;
    let target = context.target()?;
    let (name, path) = find_file(&target, file)?;
    if !is_cfg(&name) {
        return Err(Failure::new("not_a_cfg_file", format!("{name} has no single settings to change. Replace the whole text instead."))
            .next(context.command_here(&format!("config show {}", quote(&name))))
            .next(context.command_here(&format!("config write {} --from NEW_FILE", quote(&name)))));
    }
    read_text(&path)?;
    let config = parse_config_file(&path)?;
    let same = |a: &str, b: &str| a.trim().eq_ignore_ascii_case(b.trim());
    let found: Vec<(&ConfigSection, &ConfigEntry)> = config.sections.iter()
        .filter(|s| section.is_none_or(|wanted| same(&s.name, wanted)))
        .flat_map(|s| s.entries.iter().filter(|e| same(&e.key, key)).map(move |e| (s, e)))
        .collect();
    let (section, entry) = match found[..] {
        [found] => found,
        [] => {
            let place = section.map(|s| format!(" in section [{s}]")).unwrap_or_default();
            return Err(Failure::new("no_such_setting", format!("{name} has no setting \"{key}\"{place}."))
                .next(context.command_here(&format!("config show {}", quote(&name)))));
        }
        _ => {
            let sections: Vec<_> = found.iter().map(|(s, _)| s.name.as_str()).collect();
            return Err(Failure::new("ambiguous", format!("\"{key}\" is in several sections. Add --section with one of: {}", sections.join(", ")))
                .details(json!({"sections": sections})));
        }
    };
    let value = check_value(entry, value).map_err(|why| {
        Failure::new("value_not_allowed", format!("{} can't be \"{}\". {why} Nothing was changed.", entry.key, one_line(value, 100)))
            .details(entry_json(&name, &section.name, entry, false))
    })?;
    let secret = names_a_secret(&entry.key);
    let show = |v: &str| if secret && is_secret(&entry.key, v) { HIDDEN.into() } else { v.to_owned() };
    let change = json!({"action": "set", "file": name, "section": section.name, "key": entry.key, "from": show(&entry.value), "to": show(&value)});
    let line = format!("  {name}  [{}]\n    {}: {} → {}", section.name, entry.key, show(&entry.value), show(&value));
    let changes = if value == entry.value { vec![] } else { vec![change] };
    let only = ConfigFile {
        path: config.path.clone(),
        filename: config.filename.clone(),
        sections: vec![ConfigSection { name: section.name.clone(), entries: vec![ConfigEntry { value, ..entry.clone() }] }],
    };
    let summary = format!("set {} in {name}, profile {}", entry.key, target.profile.name);
    finish(context, &target, changes, line, &summary, || save_config_file(&path, &only))
}

pub fn write(context: &Context, file: &str, from: &str) -> Result<Reply, Failure> {
    let mut bytes = Vec::new();
    if from == "-" {
        std::io::stdin().take(MAX_TEXT + 1).read_to_end(&mut bytes)?;
    } else {
        std::fs::File::open(from)?.take(MAX_TEXT + 1).read_to_end(&mut bytes)?;
    }
    if bytes.len() as u64 > MAX_TEXT || looks_like_program(&bytes) {
        return Err(Failure::new("not_settings", "The new text is larger than 2 MB or is a program. Nothing was changed."));
    }
    let new = String::from_utf8(bytes).map_err(|_| Failure::new("not_settings", "The new text is not UTF-8. Nothing was changed."))?;
    if new.contains(HIDDEN) {
        return Err(Failure::new("hidden_password", format!("The new text still has {HIDDEN} where a password was. Saving it would destroy the password."))
            .next("Read the file with --show-secrets, or change only the other lines in the file itself."));
    }
    let _lock = context.lock()?;
    let target = context.target()?;
    let (name, path) = match find_file(&target, file) {
        Ok(found) => found,
        Err(failure) if failure.code == "no_such_file" => {
            let name = clean_path(file)?;
            if name.is_empty() || !is_text(&name) {
                return Err(Failure::new("not_settings", "A settings file ends in .cfg, .json, .yml, .yaml, .txt, .toml, .ini, .xml, .csv or .md."));
            }
            let path = target.bepinex().join("config").join(&name);
            (name, path)
        }
        Err(failure) => return Err(failure),
    };
    if name.to_lowercase().ends_with(".json") {
        if let (Err(error), false) = (serde_json::from_str::<Value>(new.trim_start_matches('\u{feff}')), new.contains("//")) {
            return Err(Failure::new("not_settings", format!("The new text is not valid JSON: {error}. Nothing was changed.")));
        }
    }
    let old = if path.exists() { read_text(&path)? } else { String::new() };
    let (removed, added) = changed_lines(&old, &new);
    let action = if path.exists() { "replace_file" } else { "create_file" };
    let mut line = format!("  {} {name}: {} out, {} in\n", action.replace('_', " "), count(removed.len(), "line"), count(added.len(), "line"));
    for (sign, lines) in [("-", &removed), ("+", &added)] {
        for l in lines.iter().take(20) {
            line += &format!("    {sign} {}\n", one_line(&hide_secrets(l), 160));
        }
        if lines.len() > 20 {
            line += &format!("    {sign} … {} more\n", lines.len() - 20);
        }
    }
    let changes = if old == new && path.exists() { vec![] } else {
        vec![json!({"action": action, "file": name, "lines_removed": removed.len(), "lines_added": added.len()})]
    };
    let summary = format!("write {name}, profile {}", target.profile.name);
    let reply = finish(context, &target, changes, line, &summary, || atomic_write(&path, new.as_bytes()))?;
    Ok(if from == "-" && !context.yes { reply.warn(["The next command needs the same text on stdin again.".into()]) } else { reply })
}

/// What is left after dropping the lines both texts start and end with.
fn changed_lines<'a>(old: &'a str, new: &'a str) -> (Vec<&'a str>, Vec<&'a str>) {
    let (mut old, mut new): (Vec<_>, Vec<_>) = (old.lines().collect(), new.lines().collect());
    let start = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    old.drain(..start);
    new.drain(..start);
    let end = old.iter().rev().zip(new.iter().rev()).take_while(|(a, b)| a == b).count();
    old.truncate(old.len() - end);
    new.truncate(new.len() - end);
    (old, new)
}

fn finish(context: &Context, target: &Target, changes: Vec<Value>, line: String, summary: &str, make: impl FnOnce() -> AppResult<()>) -> Result<Reply, Failure> {
    let name = &target.profile.name;
    if changes.is_empty() {
        return Ok(Reply::new(json!({"applied": false, "profile": name, "changes": []}), "Nothing to change: it already has this value."));
    }
    let mut undo_id = None;
    if context.yes {
        let undo = undo::before_files(target, &["config"], summary)?;
        if let Err(error) = make() {
            undo.discard();
            return Err(error.into());
        }
        undo_id = Some(undo.id);
    }
    let head = if context.yes { "Changed" } else { "This would change" };
    let mut reply = Reply::new(json!({"applied": context.yes, "profile": name, "active_profile": target.live, "changes": changes, "undo": undo_id}), format!("{head} profile {name}\n{line}"));
    if target.live && crate::services::launcher::is_game_running()? {
        reply = reply.warn(["Valheim is running. It may only use this after a restart, and it may write its own values over it.".into()]);
    }
    Ok(match undo_id {
        Some(id) => reply.next(format!("{}  (takes this back)", context.command(&format!("undo {id} --yes")))),
        None => reply.next(context.same_with_yes()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entry(kind: &str, allowed: Option<&str>, range: Option<&str>) -> ConfigEntry {
        ConfigEntry { key: "K".into(), value: "".into(), setting_type: Some(kind.into()), default_value: None, description: None, acceptable_values: allowed.map(Into::into), acceptable_value_range: range.map(Into::into) }
    }
    #[test]
    fn values_are_checked_like_the_mod_would() {
        let ok = |e: &ConfigEntry, v: &str| check_value(e, v).ok();
        assert_eq!(ok(&entry("Boolean", None, None), "ON").as_deref(), Some("true"));
        assert_eq!(ok(&entry("Boolean", None, None), "maybe"), None);
        assert_eq!(ok(&entry("Int32", None, None), "1.5"), None);
        assert_eq!(ok(&entry("Single", None, Some("From 0.25 to 4")), "4.5"), None);
        assert_eq!(ok(&entry("Single", None, Some("From 0.25 to 4")), "2").as_deref(), Some("2"));
        assert_eq!(ok(&entry("Mode", Some("Off, Normal, Strong"), None), "strong").as_deref(), Some("Strong"));
        assert_eq!(ok(&entry("Flags", Some("None, Debug, Info"), None), "debug,info").as_deref(), Some("Debug, Info"));
        assert_eq!(ok(&entry("Mode", Some("Off, Normal"), None), "On"), None);
        assert_eq!(ok(&entry("String", None, None), "a\nb = c"), None);
        assert_eq!(ok(&entry("String", None, None), HIDDEN), None);
    }
    #[test]
    fn passwords_are_hidden_in_any_format() {
        let text = "{\"serverPassword\": \"hunter22\", \"name\": \"x\"}\napiToken = abcdefghijkl123\ntokens: 5\n# password = example123456\n";
        let hidden = hide_secrets(text);
        assert!(!hidden.contains("hunter22") && !hidden.contains("abcdefghijkl123"), "{hidden}");
        assert!(hidden.contains("\"name\": \"x\"") && hidden.contains("tokens: 5"));
    }
    #[test]
    fn only_the_different_middle_is_listed() {
        assert_eq!(changed_lines("a\nb\nc", "a\nx\ny\nc"), (vec!["b"], vec!["x", "y"]));
        assert_eq!(changed_lines("a\na", "a"), (vec!["a"], vec![]));
    }
}
