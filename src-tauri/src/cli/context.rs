//! Where the game and the profiles are, and what a command may work on.
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::output::Failure;
use super::{Cli, Download};
use crate::models::{InstalledMod, Profile, ThunderstorePackage};
use crate::services::operation_lock::{self, OperationLock};
use crate::services::{bepinex_installer, game_detector, launcher, profile_manager, thunderstore_client};

pub struct Game {
    pub app: PathBuf,
    /// The folder that holds `BepInEx`
    pub root: PathBuf,
    pub loader: bepinex_installer::BepInExStatus,
}

pub struct Context {
    pub game: Result<Game, String>,
    pub yes: bool,
    pub profile: Option<String>,
    pub download: Download,
    refresh: bool,
    wait: u64,
    args: Vec<String>,
}

/// A profile and the folder that holds its files right now.
pub struct Target {
    pub profile: Profile,
    pub root: PathBuf,
    /// The active profile: its files are in the game folder.
    pub live: bool,
}

impl Target {
    pub fn bepinex(&self) -> PathBuf {
        self.root.join("BepInEx")
    }

    /// The game reads these files, so it must not run while they change.
    pub fn ready(&self) -> crate::error::AppResult<()> {
        if self.live { launcher::ensure_game_stopped() } else { Ok(()) }
    }
}

impl Context {
    pub(super) fn new(cli: &Cli, args: Vec<String>, download: Download) -> Self {
        let game = game_detector::detect_valheim()
            .map(|app| {
                let root = game_detector::get_valheim_root(&app);
                let loader = bepinex_installer::check_bepinex_status(&root);
                Game { app, root, loader }
            })
            .map_err(|error| error.to_string());
        Self { game, yes: cli.yes, profile: cli.profile.clone(), download, refresh: cli.refresh, wait: cli.wait, args }
    }

    pub fn game(&self) -> Result<&Game, Failure> {
        self.game.as_ref().map_err(|message| {
            Failure::new("game_not_found", message.clone())
                .next("Install Valheim, or open the Macheim app and choose the Valheim folder there.")
        })
    }

    /// Read again every time: the app may switch profiles while a command waits.
    pub fn active(&self) -> Option<String> {
        profile_manager::read_active_profile(&self.game.as_ref().ok()?.root)
    }

    pub fn target(&self) -> Result<Target, Failure> {
        self.target_named(self.profile.as_deref())
    }

    pub fn target_named(&self, name: Option<&str>) -> Result<Target, Failure> {
        let active = self.active();
        let name = match name {
            Some(name) => find_profile(name)?,
            None => match &active {
                Some(name) => name.clone(),
                None => return Err(self.no_active_profile()),
            },
        };
        let live = active.as_ref() == Some(&name);
        let mut profile = profile_manager::load_profile(&name)?;
        let root = match &self.game {
            Ok(game) if live => game.root.clone(),
            _ => profile_manager::get_profile_dir(&name),
        };
        // Mods copied in by hand count too, as in the app.
        if root.join("BepInEx").exists() {
            profile_manager::register_manual_mods(&mut profile, &root.join("BepInEx"))?;
        }
        Ok(Target { profile, root, live })
    }

    fn no_active_profile(&self) -> Failure {
        match self.game() {
            Err(failure) => failure.next("Or name a profile: --profile NAME (see `macheim-cli profile list`)."),
            Ok(_) => Failure::new("setup_needed", "Valheim has no mod loader or no active profile yet.")
                .next(self.command("setup --yes")),
        }
    }

    /// Only one Macheim process changes files at a time. Waits a little for the other one.
    pub fn lock(&self) -> Result<Option<OperationLock>, Failure> {
        if !self.yes {
            return Ok(None);
        }
        let give_up = Instant::now() + Duration::from_secs(self.wait);
        loop {
            if let Some(lock) = operation_lock::try_acquire()? {
                return Ok(Some(lock));
            }
            if Instant::now() >= give_up {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        Err(Failure::new("busy", "The Macheim app or another macheim-cli is changing mods right now. Nothing was changed.")
            .next("Wait until it has finished and run the same command again."))
    }

    /// Fails before any work when the change could not be made anyway.
    pub fn check_stopped(&self, target: &Target) -> Result<Vec<String>, Failure> {
        if !target.live || !launcher::is_game_running()? {
            return Ok(vec![]);
        }
        if self.yes {
            return Err(Failure::new("game_running", "Valheim is running. Nothing was changed.")
                .next("Quit Valheim and run the same command again."));
        }
        Ok(vec!["Valheim is running. Quit it before making this change.".into()])
    }

    pub async fn catalogs(&self) -> Result<Vec<ThunderstorePackage>, Failure> {
        Ok(thunderstore_client::fetch_all_catalogs(self.refresh).await?)
    }

    pub fn command(&self, arguments: &str) -> String {
        format!("macheim-cli {arguments}")
    }

    /// A suggested command, with the tool named the way it was started this time.
    pub fn runnable(&self, step: String) -> String {
        match (step.strip_prefix("macheim-cli "), self.args.first()) {
            (Some(arguments), Some(program)) => format!("{} {arguments}", quote(program)),
            _ => step,
        }
    }

    /// `command`, on the same profile as this one.
    pub fn command_here(&self, arguments: &str) -> String {
        let profile = self.profile.as_deref().map(|name| format!(" --profile {}", quote(name)));
        self.command(&format!("{arguments}{}", profile.unwrap_or_default()))
    }

    /// The command that makes the change just shown.
    pub fn same_with_yes(&self) -> String {
        let args: Vec<_> = self.args.iter().skip(1).filter(|a| *a != "--json").map(|a| quote(a)).collect();
        self.command(&format!("{} --yes", args.join(" ")))
    }
}

pub fn quote(argument: &str) -> String {
    let plain = |c: char| c.is_alphanumeric() || "-_./@:=+,~".contains(c);
    if !argument.is_empty() && argument.chars().all(plain) {
        return argument.into();
    }
    format!("'{}'", argument.replace('\'', r"'\''"))
}

pub fn find_profile(name: &str) -> Result<String, Failure> {
    let profiles = profile_manager::list_profiles()?;
    if let Some(profile) = profiles.iter().find(|p| p.name == name) {
        return Ok(profile.name.clone());
    }
    let mut similar = profiles.iter().filter(|p| p.name.eq_ignore_ascii_case(name));
    if let (Some(profile), None) = (similar.next(), similar.next()) {
        return Ok(profile.name.clone());
    }
    let names: Vec<_> = profiles.into_iter().map(|p| p.name).collect();
    Err(Failure::new("no_such_profile", format!("There is no profile named \"{name}\". Profiles: {}", names.join(", ")))
        .details(serde_json::json!({"profiles": names})))
}

/// Compare names the way people type them: `epic loot` is `Epic_Loot`.
pub fn plain(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// An installed mod by full name, or by a short name that only one mod has.
pub fn find_installed<'a>(mods: &'a [InstalledMod], wanted: &str) -> Result<&'a InstalledMod, Failure> {
    let name = super::catalog::without_address(wanted);
    if let Some(m) = mods.iter().find(|m| m.full_name.eq_ignore_ascii_case(&name)) {
        return Ok(m);
    }
    let key = plain(&name);
    let exact: Vec<_> = mods.iter().filter(|m| plain(&m.name) == key || plain(&m.full_name) == key).collect();
    match exact[..] {
        [m] => Ok(m),
        [] => {
            let similar: Vec<_> = mods.iter().filter(|m| !key.is_empty() && plain(&m.full_name).contains(&key)).map(|m| m.full_name.clone()).collect();
            let hint = if similar.is_empty() { String::new() } else { format!(" Did you mean: {}?", similar.join(", ")) };
            Err(Failure::new("not_installed", format!("\"{wanted}\" is not installed in this profile.{hint}"))
                .details(serde_json::json!({"similar": similar}))
                .next("macheim-cli list"))
        }
        _ => {
            let names: Vec<_> = exact.iter().map(|m| m.full_name.clone()).collect();
            Err(Failure::new("ambiguous", format!("Several installed mods are named \"{wanted}\". Use the full name: {}", names.join(", ")))
                .details(serde_json::json!({"matches": names})))
        }
    }
}

/// Files of a mod the profile lists but that are gone, for example after an antivirus scan.
pub fn files_missing(m: &InstalledMod, bepinex: &Path) -> bool {
    let folder = bepinex.join(if m.enabled { "plugins" } else { "plugins_disabled" }).join(&m.full_name);
    match std::fs::read_dir(&folder) {
        Ok(mut entries) => entries.next().is_none(),
        Err(_) => !folder.is_file(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn installed(full_name: &str) -> InstalledMod {
        let (author, name) = full_name.split_once('-').unwrap();
        serde_json::from_value(serde_json::json!({"full_name": full_name, "author": author, "name": name, "version": "1.0.0", "description": "", "enabled": true, "dependencies": [], "installed_at": ""})).unwrap()
    }
    #[test]
    fn a_short_name_must_be_unique() {
        let mods = [installed("RandyKnapp-EpicLoot"), installed("A-Tweaks"), installed("B-Tweaks")];
        for wanted in ["RandyKnapp-EpicLoot", "epic loot", "randyknapp-epicloot", "https://thunderstore.io/c/valheim/p/RandyKnapp/EpicLoot/"] {
            assert_eq!(find_installed(&mods, wanted).unwrap().full_name, "RandyKnapp-EpicLoot", "{wanted}");
        }
        assert_eq!(find_installed(&mods, "Tweaks").unwrap_err().code, "ambiguous");
        let missing = find_installed(&mods, "loot").unwrap_err();
        assert_eq!(missing.code, "not_installed");
        assert!(missing.message.contains("RandyKnapp-EpicLoot"));
    }
    #[test]
    fn suggested_commands_can_be_pasted() {
        assert_eq!(quote("A-B@1.2.3"), "A-B@1.2.3");
        assert_eq!(quote("My 'new' $(profile)"), r"'My '\''new'\'' $(profile)'");
    }
}
