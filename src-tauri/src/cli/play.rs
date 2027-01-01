//! The game itself: its state, the mod loader, and starting it.
use serde_json::json;

use super::catalog::LOADER;
use super::context::{Context};
use super::output::{count, Failure, Reply};
use crate::services::{bepinex_installer, compatibility, game_detector, launcher, profile_manager, thunderstore_client};

pub fn status(context: &Context) -> Result<Reply, Failure> {
    let running = launcher::is_game_running()?;
    let mut data = json!({
        "version": env!("CARGO_PKG_VERSION"), "game_running": running, "game": null, "loader": null, "active_profile": null,
        "macheim_folder": thunderstore_client::get_app_data_dir(),
    });
    let mut text = format!("macheim-cli {}\n", env!("CARGO_PKG_VERSION"));
    let game = match &context.game {
        Ok(game) => game,
        Err(message) => {
            return Ok(Reply::new(data, format!("{text}Valheim: not found\n")).warn([message.clone()])
                .next("Install Valheim, or open the Macheim app and choose the Valheim folder there."));
        }
    };
    let store = if game_detector::is_app_store_build(&game.app) { "app_store" } else { "steam" };
    data["game"] = json!({"app": game.app, "mod_folder": game.root, "store": store});
    data["loader"] = json!({"installed": game.loader.installed, "version": game.loader.version, "runs_without_rosetta": game.loader.native_ready});
    text += &format!("Valheim: {}{}\n", game.app.display(), if running { "  (running)" } else { "" });
    text += &match (&game.loader.installed, &game.loader.version) {
        (true, version) => format!("BepInEx: {}\n", version.as_deref().unwrap_or("installed")),
        _ => "BepInEx: not installed\n".into(),
    };
    let Ok(target) = context.target() else {
        return Ok(Reply::new(data, text).next(context.command("setup --yes")));
    };
    let mods: Vec<_> = target.profile.mods.iter().filter(|m| m.full_name != LOADER).collect();
    let on = mods.iter().filter(|m| m.enabled).count();
    let missing = mods.iter().filter(|m| !crate::services::mod_installer::has_files(m, &target.bepinex())).count();
    data["active_profile"] = json!(context.active());
    data["mods"] = json!({"profile": target.profile.name, "total": mods.len(), "enabled": on, "files_missing": missing});
    text += &format!("Profile: {}{}, {}, {on} on\n", target.profile.name, if target.live { " (active)" } else { "" }, count(mods.len(), "mod"));
    let mut reply = Reply::new(data, text);
    if !game.loader.installed {
        reply = reply.next(context.command("setup --yes"));
    }
    if missing > 0 {
        reply = reply.warn([format!("The files of {} are gone.", count(missing, "mod"))]).next(context.command_here("list"));
    }
    Ok(reply)
}

pub fn play(context: &Context, rosetta: bool, vanilla: bool) -> Result<Reply, Failure> {
    let game = context.game()?;
    if launcher::is_game_running()? {
        return Err(Failure::new("game_running", "Valheim is running already."));
    }
    if vanilla {
        launcher::launch_vanilla(Some(&game.app))?;
        return Ok(Reply::new(json!({"started": true, "mods": false}), "Valheim is starting without mods."));
    }
    let target = context.target()?;
    if !target.live {
        return Err(Failure::new("not_active", format!("{} is not the active profile, so its mods are not in the game folder.", target.profile.name))
            .next(context.command(&format!("profile switch {} --yes", super::context::quote(&target.profile.name)))));
    }
    if !game.loader.installed {
        return Err(Failure::new("setup_needed", "BepInEx is not installed, so mods would not load.").next(context.command("setup --yes")));
    }
    let _lock = context.lock()?;
    compatibility::remove_retired_patch(&game.root);
    let native = launcher::launch_modded(&game.app, &game.root, rosetta.then_some(false))?;
    let how = match (launcher::is_apple_silicon(), native) {
        (true, true) => ", without Rosetta",
        (true, false) => ", through Rosetta",
        _ => "",
    };
    let intel_only = if native { launcher::intel_only_mods(&game.root) } else { vec![] };
    Ok(Reply::new(
        json!({"started": true, "mods": true, "profile": target.profile.name, "without_rosetta": native}),
        format!("Valheim is starting with profile {}{how}. A Terminal window opens too: closing it quits the game.", target.profile.name),
    ).warn((!intel_only.is_empty()).then(|| format!(
        "Intel-only code, which doesn't work without Rosetta, is in: {}. To use it, quit the game and start it with `{}`.",
        intel_only.join(", "), context.command("play --rosetta"),
    ))).next(format!("When the main menu is there: {}", context.command("logs"))))
}

pub async fn setup(context: &Context, update: bool) -> Result<Reply, Failure> {
    let game = context.game()?;
    let active = context.active();
    if game.loader.installed && active.is_some() && !update {
        return Ok(Reply::new(json!({"applied": false, "changes": []}), format!("Nothing to do: BepInEx {} is installed.", game.loader.version.as_deref().unwrap_or_default()))
            .next(format!("{}  (installs the newest BepInEx)", context.command("setup --update"))));
    }
    let install = !game.loader.installed || update;
    let package = if install { Some(thunderstore_client::fetch_bepinex_package().await?) } else { None };
    let version = package.as_ref().and_then(|p| p.versions.first()).map(|v| v.version_number.clone());
    let _lock = context.lock()?;
    let mut profile = active.clone();
    if context.yes {
        launcher::ensure_game_stopped()?;
        let root = game_detector::prepare_valheim_root(&game.app)?;
        let first = profile_manager::is_first_setup(&root);
        profile_manager::ensure_default_profile()?;
        if let Some(package) = package {
            bepinex_installer::install_bepinex(&root, &[package]).await
                .map_err(|e| game_detector::explain_app_store_access(&game.app, e))?;
        }
        // As in the app: a fresh start belongs to the empty Default profile, and existing mods
        // are kept in a profile of their own.
        if active.is_none() {
            let empty = profile_manager::load_profile("Default")?.mods.is_empty();
            profile = Some(if first && empty {
                profile_manager::set_active_profile("Default", &root)?;
                "Default".into()
            } else {
                profile_manager::initialize_game_profile(&root)?
            });
        }
    }
    let mut changes = Vec::new();
    let mut lines = Vec::new();
    if install {
        changes.push(json!({"action": "install_loader", "mod": LOADER, "version": version, "folder": game.root}));
        lines.push(format!("  install BepInEx {} in {}", version.unwrap_or_default(), game.root.display()));
    }
    if active.is_none() {
        changes.push(json!({"action": "set_active_profile", "profile": profile}));
        lines.push(match &profile {
            Some(name) => format!("  the active profile is {name}"),
            None => "  record the active profile. Mods that are there already stay.".into(),
        });
    }
    let head = if context.yes { "Changed" } else { "This would change" };
    let reply = Reply::new(json!({"applied": context.yes, "changes": changes, "active_profile": profile}), format!("{head} the game folder\n{}", lines.join("\n")));
    Ok(if context.yes { reply.next(context.command("search WORDS")) } else { reply.next(context.same_with_yes()) })
}
