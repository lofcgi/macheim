//! Listing, creating, switching, deleting, exporting and importing profiles.
use std::path::Path;

use clap::ValueEnum;
use serde_json::json;

use super::context::{find_profile, quote, Context};
use super::output::{count, size, Failure, Reply};
use super::undo;
use crate::services::{compatibility, launcher, profile_manager, profile_share, thunderstore_client};

#[derive(Clone, Copy, PartialEq, ValueEnum)]
pub enum SettingsChoice {
    Safe,
    All,
    None,
}

pub fn list(context: &Context) -> Result<Reply, Failure> {
    let active = context.active();
    let mut text = String::from("Profiles\n");
    let mut list = Vec::new();
    for p in profile_manager::list_profiles()? {
        let is_active = active.as_ref() == Some(&p.name);
        text += &format!("\n{}{}  {}", p.name, if is_active { "  (active)" } else { "" }, count(p.mods.len(), "mod"));
        list.push(json!({"profile": p.name, "active": is_active, "mods": p.mods.len(), "description": p.description}));
    }
    Ok(Reply::new(json!({"active": active, "profiles": list}), text))
}

fn changed(context: &Context, change: serde_json::Value, line: String, undo: Option<undo::Undo>) -> Reply {
    let head = if context.yes { "Done" } else { "This would" };
    let id = undo.map(|u| u.id);
    let reply = Reply::new(json!({"applied": context.yes, "changes": [change], "undo": id}), format!("{head}: {line}"));
    match id {
        Some(id) => reply.next(format!("{}  (takes this back)", context.command(&format!("undo {id} --yes")))),
        None if context.yes => reply,
        None => reply.next(context.same_with_yes()),
    }
}

pub fn create(context: &Context, name: &str, copy_from: Option<&str>) -> Result<Reply, Failure> {
    let _lock = context.lock()?;
    profile_manager::validate_name(name)?;
    if profile_manager::get_profile_dir(name).symlink_metadata().is_ok() {
        return Err(Failure::new("name_taken", format!("A profile named \"{name}\" exists already.")).next("Choose another name."));
    }
    let source = copy_from.map(|source| context.target_named(Some(source))).transpose()?;
    let mods = source.as_ref().map_or(0, |t| t.profile.mods.len());
    if context.yes {
        match &source {
            Some(target) => {
                if target.live {
                    // The newest files of the active profile are in the game folder.
                    launcher::ensure_game_stopped()?;
                    profile_manager::save_game_state_to_profile(&target.profile.name, &target.root)?;
                }
                profile_manager::clone_profile(&target.profile.name, name)?;
            }
            None => {
                profile_manager::create_profile(name, "")?;
            }
        }
    }
    let undo = context.yes.then(|| undo::created(name)).transpose()?;
    let what = source.as_ref().map_or("empty".into(), |t| format!("a copy of {} with {}", t.profile.name, count(mods, "mod")));
    let reply = changed(context, json!({"action": "create_profile", "profile": name, "copy_of": source.map(|t| t.profile.name), "mods": mods}), format!("create profile {name} ({what})"), undo);
    Ok(if context.yes {
        reply.next(format!("{}  (adds mods to it without touching the game)", context.command(&format!("install MOD --profile {}", quote(name)))))
    } else {
        reply
    })
}

pub fn switch(context: &Context, name: &str) -> Result<Reply, Failure> {
    let _lock = context.lock()?;
    let game = context.game()?;
    let next = context.target_named(Some(name))?;
    let Some(current) = context.active() else {
        return Err(Failure::new("setup_needed", "Valheim has no mod loader or no active profile yet.").next(context.command("setup --yes")));
    };
    if next.live {
        return Ok(Reply::new(json!({"applied": false, "changes": []}), format!("{} is the active profile already.", next.profile.name)));
    }
    let current = context.target_named(Some(&current))?;
    let warnings = context.check_stopped(&current)?;
    let (from, to) = (current.profile.name.clone(), next.profile.name.clone());
    let undo = if context.yes {
        profile_manager::change_active_profile(&from, &to, &game.root)?;
        Some(undo::switched(&from, &to)?)
    } else {
        None
    };
    let line = format!("switch from {from} ({}) to {to} ({}). {from} keeps its mods and settings.", count(current.profile.mods.len(), "mod"), count(next.profile.mods.len(), "mod"));
    let reply = changed(context, json!({"action": "switch_profile", "from": from, "to": to, "mods": next.profile.mods.len()}), line, undo).warn(warnings);
    Ok(if context.yes { reply.next(context.command("play")) } else { reply })
}

pub fn delete(context: &Context, name: &str) -> Result<Reply, Failure> {
    let _lock = context.lock()?;
    let name = find_profile(name)?;
    if context.active().as_ref() == Some(&name) {
        return Err(Failure::new("profile_active", format!("{name} is the active profile. Switch to another one first.")).next(context.command("profile list")));
    }
    if name == "Default" {
        return Err(Failure::new("default_profile", "The Default profile can't be deleted."));
    }
    let mods = profile_manager::load_profile(&name)?.mods.len();
    let undo = if context.yes { Some(undo::deleted(&name, profile_manager::delete_profile(&name)?)?) } else { None };
    let line = format!("delete profile {name} ({}). Its files move to Macheim's deleted-profiles folder.", count(mods, "mod"));
    Ok(changed(context, json!({"action": "delete_profile", "profile": name, "mods": mods}), line, undo))
}

/// To `file`, or without one to Thunderstore for a code.
pub async fn export(context: &Context, file: Option<&Path>, settings: SettingsChoice) -> Result<Reply, Failure> {
    let lock = context.lock()?;
    let target = context.target()?;
    let file = file.map(|f| if f.extension().is_some() { f.to_path_buf() } else { f.with_extension("r2z") });
    if let Some(file) = file.as_ref().filter(|f| f.symlink_metadata().is_ok()) {
        return Err(Failure::new("file_exists", format!("{} exists already. Nothing was written.", file.display())).next("Choose another file name."));
    }
    let preview = profile_share::preview_export(&target.profile, &target.bepinex())?;
    let (included, held_back): (Vec<_>, Vec<_>) = preview.files.iter().partition(|f| match settings {
        SettingsChoice::All => true,
        SettingsChoice::Safe => f.warning.is_none(),
        SettingsChoice::None => false,
    });
    let selected: Vec<_> = included.iter().map(|f| f.path.clone()).collect();
    let mut code = None;
    match &file {
        Some(file) if context.yes => profile_share::export(&target.profile, &target.bepinex(), &selected, file)?,
        None if context.yes => {
            let body = profile_share::code_body(&target.profile, &target.bepinex(), &selected)?;
            drop(lock);
            code = Some(thunderstore_client::create_profile_code(body).await?);
        }
        _ => {}
    }
    let mut warnings: Vec<_> = held_back.iter().filter(|f| f.warning.is_some() && settings == SettingsChoice::Safe)
        .map(|f| format!("Left out {}: {}", f.path, f.warning.as_deref().unwrap_or_default())).collect();
    warnings.extend(included.iter().filter_map(|f| f.warning.as_ref().map(|w| format!("Includes {}: {w}", f.path))));
    if !preview.manual.is_empty() {
        warnings.push(format!("Added by hand, so only their names are shared: {}", preview.manual.join(", ")));
    }
    if file.is_none() && !context.yes {
        warnings.push("This uploads the list and these settings to thunderstore.io. Anyone with the code can read them, and they can't be deleted from here.".into());
    }
    let what = format!("{} and {} ({})", count(preview.mods, "mod"), count(included.len(), "settings file"), size(included.iter().map(|f| f.size).sum()));
    let name = &target.profile.name;
    let text = match (&file, &code) {
        (Some(file), _) => format!("{} profile {name} as {}: {what}", if context.yes { "Saved" } else { "This would save" }, file.display()),
        (None, Some(code)) => format!("Profile code of {name}: {code}\nIt holds {what}."),
        (None, None) => format!("This would make a code for profile {name}: {what}"),
    };
    let reply = Reply::new(
        json!({
            "applied": context.yes, "profile": name, "file": file, "code": code, "mods": preview.mods, "added_by_hand": preview.manual,
            "settings_files": selected, "left_out": preview.left_out,
        }),
        text,
    ).warn(warnings);
    Ok(match (context.yes, &file) {
        (false, _) => reply.next(context.same_with_yes()),
        (true, Some(_)) => reply.next("Look through the settings before sending the file: it can hold server names and other personal details."),
        (true, None) => reply.next("Macheim, r2modman, Thunderstore Mod Manager and Gale can import the code."),
    })
}

pub async fn import(context: &Context, source: &str, name: Option<&str>, with_settings: bool) -> Result<Reply, Failure> {
    let shared = if profile_share::is_code(source.trim()) {
        profile_share::read_code_body(&thunderstore_client::fetch_profile_code(source.trim()).await?)?
    } else {
        profile_share::read_file(Path::new(source))?
    };
    let catalogs = context.catalogs().await?;
    let _lock = context.lock()?;
    let folder = profile_manager::get_profiles_dir();
    compatibility::reject_symlink_ancestors(&folder)?;
    let preview = profile_share::preview_import(&shared, 0, &catalogs, &folder);
    let name = name.map_or(preview.name.clone(), str::to_owned);
    profile_manager::validate_name(&name)?;
    if folder.join(&name).symlink_metadata().is_ok() {
        return Err(Failure::new("name_taken", format!("A profile named \"{name}\" exists already.")).next("Add --name with another name."));
    }
    let mut warnings: Vec<_> = preview.unavailable.iter().map(|u| {
        let needed = if u.needed_by.is_empty() { String::new() } else { format!(" (needed by {})", u.needed_by.join(", ")) };
        format!("Not included: {} {}: {}{needed}", u.full_name, u.version, u.reason)
    }).collect();
    if !preview.manual.is_empty() {
        warnings.push(format!("The sender added these by hand, so they are not in the file: {}", preview.manual.join(", ")));
    }
    let settings = if with_settings { preview.config_files.len() } else { 0 };
    let mut undo = None;
    if context.yes {
        let progress = |n: usize, total: usize, name: &str| eprintln!("[{n}/{total}] {name}");
        let result = profile_share::import(&shared, &name, with_settings, &catalogs, &folder, |url| (context.download)(url), progress).await?;
        warnings.extend(result.failed.iter().map(|f| format!("Failed: {} {}: {}", f.full_name, f.version, f.reason)));
        undo = Some(undo::created(&name)?);
    }
    let mods: Vec<_> = preview.mods.iter().map(|m| json!({"mod": m.full_name, "version": m.version, "enabled": m.enabled})).collect();
    let line = format!("create profile {name} with {} and {}. The active profile stays as it is.", count(mods.len(), "mod"), count(settings, "settings file"));
    let change = json!({"action": "create_profile", "profile": name, "mods": mods, "settings_files": if with_settings { preview.config_files } else { vec![] }});
    let reply = changed(context, change, line, undo).warn(warnings).third_party();
    Ok(if context.yes { reply.next(format!("{}  (uses it in the game)", context.command(&format!("profile switch {} --yes", quote(&name))))) } else { reply })
}
