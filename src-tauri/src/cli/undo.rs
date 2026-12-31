//! A copy of what a change replaces, so that it can be taken back. On the usual APFS disk the
//! copies share their data with the originals and take almost no space.
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::context::{Context, Target};
use super::mods::{describe, difference};
use super::output::{count, Failure, Reply};
use crate::error::AppResult;
use crate::models::Profile;
use crate::services::{compatibility::atomic_write, profile_manager, thunderstore_client};

const KEEP: usize = 10;
/// Another disk can't share data with the originals, so each copy takes its full size there.
const KEEP_ON_OTHER_DISK: usize = 3;

#[derive(Serialize, Deserialize)]
struct Record {
    id: String,
    summary: String,
    change: Change,
    /// This change took back another one.
    #[serde(default)]
    undoes: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Change {
    /// These folders of `BepInEx`, and the mod list, as they were before.
    Files { profile: String, dirs: Vec<String> },
    Switched { from: String, to: String },
    Created { profile: String },
    Deleted { profile: String, moved_to: PathBuf },
}

/// Written before the change, dropped again if the change fails.
pub struct Undo {
    pub id: String,
    dir: PathBuf,
}

fn folder() -> PathBuf {
    thunderstore_client::get_app_data_dir().join("undo")
}

fn write(change: Change, summary: &str, undoes: Option<String>, keep: usize) -> AppResult<Undo> {
    std::fs::create_dir_all(folder())?;
    // The order of the IDs is the order of the changes, also when a script makes many in a second.
    let id = loop {
        let id = chrono::Local::now().format("%Y%m%d-%H%M%S-%3f").to_string();
        match std::fs::create_dir(folder().join(&id)) {
            Ok(()) => break id,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => std::thread::sleep(std::time::Duration::from_millis(1)),
            Err(error) => return Err(error.into()),
        }
    };
    let dir = folder().join(&id);
    let record = Record { id: id.clone(), summary: summary.into(), change, undoes };
    atomic_write(&dir.join("undo.json"), &serde_json::to_vec_pretty(&record)?)?;
    remove_old(keep, &id);
    Ok(Undo { id, dir })
}

pub fn before_files(target: &Target, dirs: &[&str], summary: &str) -> AppResult<Undo> {
    before_files_as(target, dirs, summary, None)
}

fn before_files_as(target: &Target, dirs: &[&str], summary: &str, undoes: Option<String>) -> AppResult<Undo> {
    let change = Change::Files { profile: target.profile.name.clone(), dirs: dirs.iter().map(|d| d.to_string()).collect() };
    let undo = write(change, summary, undoes, kept_for(&target.root))?;
    let copied = profile_manager::load_profile(&target.profile.name).and_then(|saved| {
        std::fs::write(undo.dir.join("profile.json"), serde_json::to_vec_pretty(&saved)?)?;
        profile_manager::replace_dirs(&target.bepinex(), &undo.dir.join("BepInEx"), dirs)
    });
    match copied {
        Ok(()) => Ok(undo),
        Err(error) => {
            undo.discard();
            Err(error)
        }
    }
}

pub fn switched(from: &str, to: &str) -> AppResult<Undo> {
    write(Change::Switched { from: from.into(), to: to.into() }, &format!("switch from {from} to {to}"), None, KEEP)
}

pub fn created(profile: &str) -> AppResult<Undo> {
    write(Change::Created { profile: profile.into() }, &format!("create profile {profile}"), None, KEEP)
}

pub fn deleted(profile: &str, moved_to: PathBuf) -> AppResult<Undo> {
    write(Change::Deleted { profile: profile.into(), moved_to }, &format!("delete profile {profile}"), None, KEEP)
}

impl Undo {
    /// The copied `BepInEx` folder.
    pub fn files(&self) -> PathBuf {
        self.dir.join("BepInEx")
    }

    /// The change did not happen, so there is nothing to take back.
    pub fn discard(self) {
        if let Err(error) = std::fs::remove_dir_all(&self.dir) {
            tracing::warn!("Could not remove an unused undo copy: {error}");
        }
    }
}

fn kept_for(root: &Path) -> usize {
    use std::os::unix::fs::MetadataExt;
    let disk = |path: &Path| std::fs::metadata(path).map(|m| m.dev()).ok();
    if disk(root) == disk(&thunderstore_client::get_app_data_dir()) { KEEP } else { KEEP_ON_OTHER_DISK }
}

/// Newest first. Folders without a readable record are not ours to touch.
fn records() -> Vec<Record> {
    let Ok(entries) = std::fs::read_dir(folder()) else { return vec![] };
    let mut records: Vec<Record> = entries
        .flatten()
        .filter_map(|entry| {
            let record: Record = serde_json::from_slice(&std::fs::read(entry.path().join("undo.json")).ok()?).ok()?;
            (entry.file_name().to_str() == Some(record.id.as_str())).then_some(record)
        })
        .collect();
    records.sort_by(|a, b| b.id.cmp(&a.id));
    records
}

fn remove_old(keep: usize, current: &str) {
    // A clock that was set back must not make the current copy the oldest.
    for record in records().into_iter().skip(keep).filter(|r| r.id != current) {
        if let Err(error) = std::fs::remove_dir_all(folder().join(&record.id)) {
            tracing::warn!("Could not remove an old undo copy: {error}");
        }
    }
}

/// Repeating `undo` walks further back: changes already taken back are not offered again.
fn newest(records: &[Record]) -> Option<&Record> {
    let undone: Vec<_> = records.iter().filter_map(|r| r.undoes.as_ref()).collect();
    records.iter().find(|r| r.undoes.is_none() && !undone.contains(&&r.id))
}

pub fn list() -> Result<Reply, Failure> {
    let records = records();
    let undone = |id: &String| records.iter().any(|r| r.undoes.as_ref() == Some(id));
    let mut text = String::from("Changes that can be taken back, newest first\n");
    let mut list = Vec::new();
    for r in &records {
        text += &format!("\n{}  {}{}", r.id, r.summary, if undone(&r.id) { "  [taken back]" } else { "" });
        list.push(json!({"id": r.id, "summary": r.summary, "taken_back": undone(&r.id)}));
    }
    if records.is_empty() {
        text = "No changes to take back.".into();
    }
    Ok(Reply::new(json!({"changes": list}), text))
}

pub fn undo(context: &Context, id: Option<&str>) -> Result<Reply, Failure> {
    let _lock = context.lock()?;
    let records = records();
    let record = match id {
        Some(id) => records.iter().find(|r| r.id == id),
        None => newest(&records),
    };
    let Some(record) = record else {
        return Err(Failure::new("nothing_to_undo", match id {
            Some(id) => format!("There is no change with the ID {id}."),
            None => "There is no change to take back. Changes made in the app are not in this list.".into(),
        }).next(context.command("undo --list")));
    };
    let active = context.active();
    let summary = format!("undo of {} ({})", record.id, record.summary);
    let done = |changes: Vec<serde_json::Value>, lines: String, new: Option<String>| {
        let head = if context.yes { "Took back" } else { "This would take back" };
        let reply = Reply::new(
            json!({"applied": context.yes, "takes_back": {"id": record.id, "summary": record.summary}, "changes": changes, "undo": new}),
            format!("{head}: {}\n{lines}", record.summary),
        );
        if context.yes { reply } else { reply.next(context.command(&format!("undo {} --yes", record.id))) }
    };
    match &record.change {
        Change::Files { profile, dirs } => {
            let target = context.target_named(Some(profile))?;
            let warnings = context.check_stopped(&target)?;
            let saved = folder().join(&record.id);
            let before: Profile = serde_json::from_slice(&std::fs::read(saved.join("profile.json"))?)
                .map_err(crate::error::AppError::from)?;
            let dirs: Vec<_> = dirs.iter().map(String::as_str).filter(|d| profile_manager::SYNC_DIRS.contains(d)).collect();
            // A changed setting leaves the mod list alone.
            let with_mods = dirs.len() != 1;
            let mut changes = if with_mods { difference(&target.profile.mods, &before.mods) } else { vec![] };
            if dirs.contains(&"config") {
                for file in changed_files(&target.bepinex().join("config"), &saved.join("BepInEx/config"))? {
                    changes.push(json!({"action": "restore_settings", "file": file}));
                }
            }
            let new = if context.yes {
                let undo = before_files_as(&target, &dirs, &summary, Some(record.id.clone()))?;
                let result = (|| {
                    target.ready()?;
                    profile_manager::replace_dirs(&saved.join("BepInEx"), &target.bepinex(), &dirs)?;
                    let mut profile = Profile { mods: if with_mods { before.mods.clone() } else { target.profile.mods.clone() }, ..target.profile.clone() };
                    profile.touch();
                    profile_manager::save_profile(&profile).inspect_err(|_| {
                        let _ = profile_manager::replace_dirs(&undo.dir.join("BepInEx"), &target.bepinex(), &dirs);
                    })
                })();
                if let Err(error) = result {
                    undo.discard();
                    return Err(error.into());
                }
                Some(undo.id)
            } else {
                None
            };
            let mut lines = describe(&changes);
            if changes.is_empty() {
                lines = "Nothing differs from that state.".into();
            }
            Ok(done(changes, lines, new).warn(warnings))
        }
        Change::Switched { from, to } => {
            if active.as_ref() != Some(to) {
                return Err(Failure::new("changed_since", format!("The active profile is no longer {to}, so there is nothing to switch back."))
                    .next(context.command("profile list")));
            }
            let game = context.game()?;
            if context.yes {
                crate::services::launcher::ensure_game_stopped()?;
                profile_manager::change_active_profile(to, from, &game.root)?;
            }
            let new = context.yes.then(|| write(Change::Switched { from: to.clone(), to: from.clone() }, &summary, Some(record.id.clone()), KEEP)).transpose()?;
            Ok(done(vec![json!({"action": "switch_profile", "from": to, "to": from})], format!("  switch back to profile {from}"), new.map(|u| u.id)))
        }
        Change::Created { profile } => {
            if active.as_ref() == Some(profile) {
                return Err(Failure::new("profile_active", format!("{profile} is the active profile. Switch to another one first."))
                    .next(context.command("profile switch NAME --yes")));
            }
            let target = context.target_named(Some(profile))?;
            let new = if context.yes {
                let moved_to = profile_manager::delete_profile(profile)?;
                Some(write(Change::Deleted { profile: profile.clone(), moved_to }, &summary, Some(record.id.clone()), KEEP)?.id)
            } else {
                None
            };
            let lines = format!("  delete profile {profile} ({}). Its files move to Macheim's deleted-profiles folder.", count(target.profile.mods.len(), "mod"));
            Ok(done(vec![json!({"action": "delete_profile", "profile": profile, "mods": target.profile.mods.len()})], lines, new))
        }
        Change::Deleted { profile, moved_to } => {
            let place = profile_manager::get_profile_dir(profile);
            if place.symlink_metadata().is_ok() {
                return Err(Failure::new("name_taken", format!("There is a new profile named {profile} now.")));
            }
            if !moved_to.starts_with(thunderstore_client::get_app_data_dir()) || !moved_to.join("profile.json").is_file() {
                return Err(Failure::new("nothing_to_undo", format!("The files of {profile} are no longer in {}.", moved_to.display())));
            }
            let new = if context.yes {
                std::fs::rename(moved_to, &place)?;
                Some(write(Change::Created { profile: profile.clone() }, &summary, Some(record.id.clone()), KEEP)?.id)
            } else {
                None
            };
            Ok(done(vec![json!({"action": "restore_profile", "profile": profile})], format!("  bring back profile {profile}"), new))
        }
    }
}

fn changed_files(now: &Path, before: &Path) -> AppResult<Vec<String>> {
    fn collect(dir: &Path, prefix: &str, files: &mut std::collections::BTreeMap<String, PathBuf>) -> AppResult<()> {
        if !dir.exists() {
            return Ok(());
        }
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            if entry.file_type()?.is_dir() {
                collect(&entry.path(), &format!("{name}/"), files)?;
            } else {
                files.insert(name, entry.path());
            }
        }
        Ok(())
    }
    let (mut a, mut b) = Default::default();
    collect(now, "", &mut a)?;
    collect(before, "", &mut b)?;
    let mut changed = Vec::new();
    for (name, path) in &a {
        let same = match b.get(name) {
            Some(other) => std::fs::metadata(path)?.len() == std::fs::metadata(other)?.len() && std::fs::read(path)? == std::fs::read(other)?,
            None => false,
        };
        if !same {
            changed.push(name.clone());
        }
    }
    changed.extend(b.into_keys().filter(|name| !a.contains_key(name)));
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn record(id: &str, undoes: Option<&str>) -> Record {
        Record { id: id.into(), summary: String::new(), change: Change::Created { profile: "x".into() }, undoes: undoes.map(str::to_owned) }
    }
    #[test]
    fn repeating_undo_goes_further_back() {
        let mut records = vec![record("3", None), record("2", None), record("1", None)];
        assert_eq!(newest(&records).unwrap().id, "3");
        records.insert(0, record("4", Some("3")));
        assert_eq!(newest(&records).unwrap().id, "2");
        records.insert(0, record("5", Some("2")));
        records.insert(0, record("6", None));
        assert_eq!(newest(&records).unwrap().id, "6");
    }
}
