//! Listing, installing, updating, turning on and off, and removing mods.
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{json, Value};

use super::catalog::{find, find_version, source_name, split_version, LOADER};
use super::context::{find_installed, Context, Target};
use super::output::{count, one_line, size, Failure, Reply};
use super::undo;
use crate::commands::updates::{apply_plan, available_updates, plan_versions};
use crate::models::profile::CatalogSource;
use crate::models::thunderstore::ParsedDependency;
use crate::models::{InstalledMod, ThunderstorePackage};
use crate::error::AppError;
use crate::services::catalog_selection::{abandoned, mend, select_catalog, with_source};
use crate::services::dependency_resolver::ResolvedDependency;
use crate::services::local_mod::{self, LocalMod};
use crate::services::{mod_installer, profile_manager};

pub fn list(context: &Context) -> Result<Reply, Failure> {
    let target = context.target()?;
    let bepinex = target.bepinex();
    let mut mods: Vec<_> = target.profile.mods.iter().filter(|m| m.full_name != LOADER).collect();
    mods.sort_by_key(|m| m.full_name.to_lowercase());
    let off = mods.iter().filter(|m| !m.enabled).count();
    let mut text = format!("Profile {}{}: {}, {off} turned off\n", target.profile.name, if target.live { " (active)" } else { "" }, count(mods.len(), "mod"));
    let mut missing = Vec::new();
    let mut items = Vec::new();
    for m in &mods {
        let gone = !mod_installer::has_files(m, &bepinex);
        if gone {
            missing.push(m.full_name.as_str());
        }
        let manual = m.version == "0.0.0";
        let notes: Vec<_> = [(!m.enabled, "off"), (m.keep_version, "version kept"), (manual, "added by hand"), (gone, "FILES MISSING")]
            .into_iter().filter_map(|(on, note)| on.then_some(note)).collect();
        text += &format!("\n{} {}{}", m.full_name, if manual { "?" } else { &m.version }, if notes.is_empty() { String::new() } else { format!("  [{}]", notes.join(", ")) });
        items.push(json!({
            "mod": m.full_name, "version": (!manual).then_some(&m.version), "enabled": m.enabled, "version_kept": m.keep_version,
            "source": m.source.map(source_name), "description": one_line(&m.description, 200), "files_missing": gone,
        }));
    }
    let mut reply = Reply::new(json!({"profile": target.profile.name, "active": target.live, "mods": items}), text).third_party();
    if !missing.is_empty() {
        reply = reply
            .warn([format!("The files of {} are gone. Installing again brings them back.", count(missing.len(), "mod"))])
            .next(context.command_here(&format!("install {}", missing.join(" "))));
    }
    Ok(reply)
}

struct Wanted {
    full_name: String,
    version: String,
    source: CatalogSource,
}

pub async fn install(context: &Context, names: &[String], source: Option<CatalogSource>) -> Result<Reply, Failure> {
    let (files, names): (Vec<_>, Vec<_>) = names.iter().partition(|name| local_mod::is_mod_file(Path::new(name)));
    let files = files.iter().map(|path| local_mod::read(Path::new(path))).collect::<Result<Vec<_>, _>>()?;
    let catalogs = context.catalogs().await?;
    let _lock = context.lock()?;
    let target = context.target()?;
    let mut wanted: Vec<Wanted> = Vec::new();
    for name in names {
        let (name, version) = split_version(name);
        let p = find(&catalogs, name, source, &target.profile.mods)?;
        let version = match version {
            Some(version) => find_version(p, version)?.version_number.clone(),
            None => p.versions[0].version_number.clone(),
        };
        if wanted.iter().any(|w| w.full_name == p.full_name) {
            return Err(Failure::new("usage", format!("{} is in the list twice.", p.full_name)));
        }
        wanted.push(Wanted { full_name: p.full_name.clone(), version, source: p.source });
    }
    let pinned: Vec<_> = wanted.iter().map(|w| format!("{}@{}", w.full_name, w.version))
        .chain(files.iter().map(|f| super::context::quote(&f.file.to_string_lossy()))).collect();
    let source = source.map(|s| format!(" --source {}", source_name(s))).unwrap_or_default();
    let again = context.command_here(&format!("install {}{source} --yes", pinned.join(" ")));
    change(context, target, &catalogs, wanted, files, again, vec![]).await
}

pub async fn update(context: &Context, names: &[String], moved: bool) -> Result<Reply, Failure> {
    let catalogs = context.catalogs().await?;
    let _lock = context.lock()?;
    let target = context.target()?;
    let mut chosen = Vec::new();
    for name in names {
        let m = find_installed(&target.profile.mods, name)?;
        if m.keep_version {
            return Err(Failure::new("version_kept", format!("{} is kept at {}.", m.full_name, m.version))
                .next(context.command_here(&format!("keep {} --off --yes", m.full_name))));
        }
        chosen.push(m.full_name.clone());
    }
    let meant = |name: &String| chosen.is_empty() || chosen.contains(name);
    let (mut moves, mut unsupported) = abandoned(&target.profile.mods, &catalogs);
    moves.retain(|m| meant(&m.full_name));
    unsupported.retain(meant);
    let mut mods = target.profile.mods.clone();
    if moved {
        for m in &moves {
            mods = with_source(&mods, &[&m.full_name], m.source);
        }
    }
    let mods = &mods;
    let packages = select_catalog(&catalogs, mods, None);
    let mut updates = available_updates(mods, &packages);
    updates.retain(|u| meant(&u.full_name));
    let kept: Vec<_> = mods.iter().filter(|m| m.keep_version && names.is_empty()).cloned()
        .map(|m| InstalledMod { keep_version: false, ..m }).collect();
    let mut warnings: Vec<String> = available_updates(&kept, &packages).iter()
        .map(|u| format!("{} stays at {} because its version is kept. {} is out.", u.full_name, u.current_version, u.latest_version)).collect();
    if names.is_empty() {
        // One mod that needs a newer version of a kept library must not hold back all others.
        updates.retain(|u| {
            let mut alone = vec![(u.full_name.clone(), u.latest_version.clone())];
            match raise_outdated(context, &mut alone, &packages, mods, &[]) {
                Ok(_) => true,
                Err(why) => {
                    warnings.push(format!("{} stays at {}. {}", u.full_name, u.current_version, why.message.replace(" Nothing was changed.", "")));
                    false
                }
            }
        });
    }
    let mut wanted: Vec<_> = updates.iter().map(|u| Wanted {
        full_name: u.full_name.clone(),
        version: u.latest_version.clone(),
        source: mods.iter().find(|m| m.full_name == u.full_name).and_then(|m| m.source).unwrap_or_default(),
    }).collect();
    if !unsupported.is_empty() {
        warnings.push(format!("Their authors no longer support these, and they can stop the game from starting after a Valheim update: {}.", unsupported.join(", ")));
    }
    if moved {
        // The same version in the other catalog still brings the next updates.
        let same = moves.iter().filter(|m| m.current_version == m.latest_version);
        wanted.extend(same.map(|m| Wanted { full_name: m.full_name.clone(), version: m.latest_version.clone(), source: m.source }));
        return change(context, target, &catalogs, wanted, vec![], context.same_with_yes(), warnings).await;
    }
    let Some(first) = moves.first() else {
        return change(context, target, &catalogs, wanted, vec![], context.same_with_yes(), warnings).await;
    };
    let list: Vec<_> = moves.iter().map(|m| format!("{} {}", m.full_name, m.latest_version)).collect();
    warnings.push(format!("{} no longer updated here. The authors go on at {}: {}.", if moves.len() == 1 { "1 mod is".into() } else { format!("{} mods are", moves.len()) },
        source_name(first.source), list.join(", ")));
    let get = context.command_here(&format!("update {} --moved", names.join(" ")).replace("  ", " "));
    let where_to = format!("{get}  (gets these from {} from now on; settings stay)", source_name(first.source));
    Ok(change(context, target, &catalogs, wanted, vec![], context.same_with_yes(), warnings).await?.next(where_to))
}

/// Show or make one change of versions, with the dependencies it needs.
async fn change(
    context: &Context,
    target: Target,
    catalogs: &[ThunderstorePackage],
    mut wanted: Vec<Wanted>,
    files: Vec<LocalMod>,
    again: String,
    mut warnings: Vec<String>,
) -> Result<Reply, Failure> {
    let bepinex = target.bepinex();
    if target.live && !context.game()?.loader.installed {
        return Err(Failure::new("setup_needed", "BepInEx is not installed, so mods would not load.").next(context.command("setup --yes")));
    }
    wanted.retain(|w| !target.profile.mods.iter().any(|m| m.full_name == w.full_name && m.version == w.version && m.source == Some(w.source) && mod_installer::has_files(m, &bepinex)));
    if wanted.is_empty() && files.is_empty() {
        return Ok(Reply::new(json!({"applied": false, "profile": target.profile.name, "changes": []}), "Nothing to change: the profile already has these versions.").warn(warnings));
    }
    // Take a mod only from its chosen catalog, and let its dependencies come from either.
    let catalogs: Vec<_> = catalogs.iter().filter(|p| !wanted.iter().any(|w| w.full_name == p.full_name && w.source != p.source)).cloned().collect();
    let preferred = wanted.first().map_or(CatalogSource::Thunderstore, |w| w.source);
    let mut profile = target.profile.clone();
    for w in &wanted {
        profile.mods = with_source(&profile.mods, &[&w.full_name], w.source);
    }
    for file in &files {
        profile.mods.retain(|m| m.full_name != file.full_name);
        profile.mods.push(file.as_installed());
    }
    let mut targets: Vec<_> = wanted.iter().map(|w| (w.full_name.clone(), w.version.clone())).collect();
    let packages = select_catalog(&catalogs, &profile.mods, Some(preferred));
    let (offered, _) = mend(&packages, &profile.mods, &targets);
    let raised = raise_outdated(context, &mut targets, &offered, &profile.mods, &files)?;
    let planned_change = plan_versions(&profile, &catalogs, &targets, &files, Some(preferred)).map_err(|error| explain(context, error, &profile.mods))?;
    let (packages, plan, gaps) = (planned_change.packages, planned_change.steps, planned_change.gaps);
    profile = target.profile.clone();
    warnings.extend(gaps.replaced.iter().map(|r| format!("{0} {1} is no longer offered. This uses {0} {2}, the next newer version.", r.full_name, r.wanted, r.version)));
    if !gaps.missing.is_empty() {
        let list = gaps.missing.join(", ");
        if !context.without_missing {
            return Err(Failure::from(AppError::MissingDependencies(gaps.missing))
                .next(format!("{}  (goes on without them; what needs them can fail or stop the game from starting)", again.replace(" --yes", " --without-missing")))
                .next("Or try another version (`info MOD --versions`) or another mod."));
        }
        warnings.push(format!("Left out, because Thunderstore and Hexium don't offer it for Valheim any more: {list}. What needs it can fail."));
    }

    let mut changes: Vec<Value> = files.iter().map(|f| json!({
        "action": "install_file", "mod": f.full_name, "file": f.file, "version_in_file": f.version, "programs": f.dlls,
    })).collect();
    if !files.is_empty() {
        for f in &files {
            if target.profile.mods.iter().any(|m| m.full_name == f.full_name && m.source.is_some()) {
                warnings.push(format!("This replaces {} from the catalog. It will get no more updates.", f.full_name));
            } else if catalogs.iter().any(|p| p.full_name == f.full_name) {
                warnings.push(format!("The catalog has {0} too. `install {0}` gets it with updates.", f.full_name));
            }
        }
        warnings.push("Nobody checked files from outside the catalogs. A mod can do anything that you can do on this Mac, so only install files from people you trust.".into());
    }
    let mut bytes = 0;
    for step in &plan {
        let package = packages.iter().find(|p| p.full_name == step.full_name && p.source == step.source);
        let version = package.and_then(|p| p.versions.iter().find(|v| v.version_number == step.version));
        bytes += version.map_or(0, |v| v.file_size);
        if package.is_some_and(|p| p.is_deprecated) {
            warnings.push(format!("The author marked {} as deprecated.", step.full_name));
        }
        changes.push(planned(step, &wanted, &raised, &plan, &packages, &target.profile.mods));
    }
    warnings.extend(context.check_stopped(&target)?);
    let mut undo_id = None;
    if context.yes {
        let summary = format!("{} in profile {}", summary(&changes), profile.name);
        let undo = undo::before_files(&target, &profile_manager::SYNC_DIRS, &summary)?;
        let (total, done) = (plan.len(), AtomicUsize::new(0));
        let names: Vec<_> = plan.iter().map(|s| s.full_name.clone()).collect();
        let download = |url: String| {
            let n = done.fetch_add(1, Ordering::Relaxed);
            eprintln!("[{}/{total}] {}", n + 1, names.get(n).map_or("", String::as_str));
            (context.download)(url)
        };
        match apply_plan(&profile, &target.root, &packages, plan, &files, download, || target.ready()).await {
            Ok(_) => undo_id = Some(undo.id),
            Err(error) => {
                undo.discard();
                return Err(error.into());
            }
        }
    }
    let data = json!({"applied": context.yes, "profile": target.profile.name, "active_profile": target.live, "download_bytes": bytes, "changes": changes, "undo": undo_id});
    let head = if context.yes { "Changed" } else { "This would change" };
    let text = format!("{head} profile {}{}: {}, {} {}\n{}", target.profile.name, if target.live { " (active)" } else { "" }, count(changes.len(), "mod"), size(bytes), if context.yes { "downloaded" } else { "to download" }, describe(&changes));
    let reply = Reply::new(data, text).warn(warnings);
    Ok(finish(context, reply, &target, again, undo_id))
}

fn finish(context: &Context, reply: Reply, target: &Target, again: String, undo_id: Option<String>) -> Reply {
    if !context.yes {
        return reply.next(again);
    }
    let reply = match undo_id {
        Some(id) => reply.next(format!("{}  (takes this back)", context.command(&format!("undo {id} --yes")))),
        None => reply,
    };
    if target.live {
        reply.next(format!("{}  (starts the game), then {}", context.command("play"), context.command("logs")))
    } else {
        reply.next(format!("{}  (uses this profile in the game)", context.command(&format!("profile switch {} --yes", super::context::quote(&target.profile.name)))))
    }
}

/// Installed libraries that are too old for the new mods are updated to the version they need.
/// The app asks for this in a second step. Here it is part of the shown change.
fn raise_outdated(
    context: &Context,
    targets: &mut Vec<(String, String)>,
    packages: &[ThunderstorePackage],
    installed: &[InstalledMod],
    files: &[LocalMod],
) -> Result<Vec<String>, Failure> {
    let version = |v: &str| semver::Version::parse(v).ok();
    let mut raised = Vec::new();
    'again: for _ in 0..200 {
        let mut seen = std::collections::HashSet::new();
        let mut queue: Vec<ParsedDependency> = Vec::new();
        let needs = |id: &str, wanted: &str| -> Vec<ParsedDependency> {
            packages.iter().filter(|p| p.full_name == id).flat_map(|p| &p.versions).filter(|v| v.version_number == wanted)
                .flat_map(|v| &v.dependencies).filter_map(|d| ParsedDependency::parse(d)).collect()
        };
        for (id, wanted) in targets.iter() {
            queue.extend(needs(id, wanted));
        }
        queue.extend(files.iter().flat_map(|f| &f.dependencies).filter_map(|d| ParsedDependency::parse(d)));
        while let Some(dependency) = queue.pop() {
            if !seen.insert((dependency.full_name.clone(), dependency.version.clone())) || dependency.full_name == LOADER {
                continue;
            }
            let have = installed.iter().find(|m| m.full_name == dependency.full_name);
            let chosen = targets.iter().position(|(id, _)| *id == dependency.full_name);
            let Some(m) = have else {
                queue.extend(needs(&dependency.full_name, &dependency.version));
                continue;
            };
            let current = chosen.map_or(m.version.as_str(), |i| targets[i].1.as_str());
            let (Some(current), Some(needed)) = (version(current), version(&dependency.version)) else { continue };
            if m.source.is_none() || current >= needed || !m.enabled {
                continue;
            }
            if m.keep_version {
                return Err(Failure::new("version_kept", format!("{} must be at least {} for this, but its version is kept at {}. Nothing was changed.", m.full_name, dependency.version, m.version))
                    .next(context.command_here(&format!("keep {} --off --yes", m.full_name))));
            }
            match chosen {
                // The user asked for this older version: let the planner report the conflict.
                Some(_) if !raised.contains(&m.full_name) => continue,
                Some(i) => targets[i].1 = dependency.version,
                None => {
                    raised.push(m.full_name.clone());
                    targets.push((m.full_name.clone(), dependency.version));
                }
            }
            continue 'again;
        }
        break;
    }
    Ok(raised)
}

/// Turn the planner's message into something that can be done.
fn explain(context: &Context, error: AppError, mods: &[InstalledMod]) -> Failure {
    let message = error.to_string();
    let mut failure = Failure::from(error);
    if let Some(m) = mods.iter().find(|m| !m.enabled && message.contains(&format!("Enable dependency {} first", m.full_name))) {
        failure = Failure::new("dependency_off", format!("{} is needed but turned off. Nothing was changed.", m.full_name))
            .next(context.command_here(&format!("enable {} --yes", m.full_name)));
    } else if message.contains("is unavailable") || message.contains("missing from this profile's catalog") {
        failure = failure.next("The mod needs something that is not offered any more. Try another version (`info MOD --versions`) or another mod.");
    } else if message.contains("Dependency conflict") {
        failure = failure.next("Install the version it names in the same command, or leave out the older version you asked for.");
    }
    failure
}

fn planned(step: &ResolvedDependency, wanted: &[Wanted], raised: &[String], plan: &[ResolvedDependency], packages: &[ThunderstorePackage], installed: &[InstalledMod]) -> Value {
    let before = installed.iter().find(|m| m.full_name == step.full_name);
    let action = match before.map(|m| (semver::Version::parse(&m.version), semver::Version::parse(&step.version))) {
        None => "install",
        Some((Ok(old), Ok(new))) if old == new => "reinstall",
        Some((Ok(old), Ok(new))) if old > new => "downgrade",
        Some(_) => "update",
    };
    let mut change = json!({"action": action, "mod": step.full_name, "version": step.version, "source": source_name(step.source)});
    if let Some(m) = before {
        change["from"] = m.version.clone().into();
    }
    if raised.contains(&step.full_name) || !wanted.iter().any(|w| w.full_name == step.full_name) {
        let needed_by: Vec<_> = plan.iter().filter(|other| {
            packages.iter().filter(|p| p.full_name == other.full_name && p.source == other.source).flat_map(|p| &p.versions)
                .filter(|v| v.version_number == other.version).flat_map(|v| &v.dependencies)
                .filter_map(|d| ParsedDependency::parse(d)).any(|d| d.full_name == step.full_name)
        }).map(|other| other.full_name.clone()).collect();
        change["needed_by"] = needed_by.into();
    }
    change
}

fn summary(changes: &[Value]) -> String {
    let mut parts: Vec<String> = changes.iter().take(3).map(|c| format!("{} {}", c["action"].as_str().unwrap_or_default().replace('_', " "), c["mod"].as_str().unwrap_or_default())).collect();
    if changes.len() > 3 {
        parts.push(format!("{} more", changes.len() - 3));
    }
    parts.join(", ")
}

/// One line for each change.
pub fn describe(changes: &[Value]) -> String {
    let mut text = String::new();
    for c in changes {
        let field = |name: &str| c[name].as_str().unwrap_or_default();
        text += &match field("action") {
            "restore_settings" => format!("  settings {}\n", field("file")),
            "install_file" => format!("  install {} from {}\n", field("mod"), field("file")),
            action => {
                let mut line = format!("  {} {}", action.replace('_', " "), field("mod"));
                if !field("from").is_empty() && action != "reinstall" {
                    line += &format!(" {} →", field("from"));
                }
                line += &format!(" {}", field("version"));
                if field("source") == "hexium" {
                    line += " [Hexium]";
                }
                if let Some([first, rest @ ..]) = c["needed_by"].as_array().map(Vec::as_slice) {
                    let more = if rest.is_empty() { String::new() } else { format!(" and {} more", rest.len()) };
                    line += &format!("  (needed by {}{more})", first.as_str().unwrap_or_default());
                }
                line.trim_end().to_owned() + "\n"
            }
        };
    }
    text
}

/// What turns the mod list `now` into `then`.
pub fn difference(now: &[InstalledMod], then: &[InstalledMod]) -> Vec<Value> {
    let mut changes = Vec::new();
    let change = |action: &str, m: &InstalledMod| json!({"action": action, "mod": m.full_name, "version": m.version});
    for old in then {
        let Some(m) = now.iter().find(|m| m.full_name == old.full_name) else {
            changes.push(change("restore", old));
            continue;
        };
        if m.version != old.version {
            let mut back = change("change_back", old);
            back["from"] = m.version.clone().into();
            changes.push(back);
        }
        if m.enabled != old.enabled {
            changes.push(change(if old.enabled { "enable" } else { "disable" }, m));
        }
        if m.keep_version != old.keep_version {
            changes.push(change(if old.keep_version { "keep_version" } else { "allow_updates" }, m));
        }
    }
    changes.extend(now.iter().filter(|m| !then.iter().any(|old| old.full_name == m.full_name)).map(|m| change("remove", m)));
    changes
}

/// Turned-on mods outside `leaving` that need `name`.
fn dependants(mods: &[InstalledMod], name: &str, leaving: &[InstalledMod]) -> Vec<String> {
    mods.iter()
        .filter(|m| m.enabled && !leaving.iter().any(|l| l.full_name == m.full_name))
        .filter(|m| m.dependencies.iter().filter_map(|d| ParsedDependency::parse(d)).any(|d| d.full_name == name))
        .map(|m| m.full_name.clone())
        .collect()
}

fn chosen(mods: &[InstalledMod], names: &[String]) -> Result<Vec<InstalledMod>, Failure> {
    let mut chosen: Vec<InstalledMod> = Vec::new();
    for name in names {
        let m = find_installed(mods, name)?;
        if m.full_name == LOADER {
            return Err(Failure::new("loader", "BepInEx loads all other mods. Use the app's settings to remove it."));
        }
        if !chosen.iter().any(|c| c.full_name == m.full_name) {
            chosen.push(m.clone());
        }
    }
    Ok(chosen)
}

fn check_dependants(context: &Context, mods: &[InstalledMod], leaving: &[InstalledMod], verb: &str, force: bool) -> Result<Vec<String>, Failure> {
    let mut lines = Vec::new();
    let mut all: Vec<String> = Vec::new();
    for m in leaving {
        let needed_by = dependants(mods, &m.full_name, leaving);
        if !needed_by.is_empty() {
            lines.push(format!("{} is needed by {}.", m.full_name, needed_by.join(", ")));
            all.extend(needed_by);
        }
    }
    if lines.is_empty() || force {
        return Ok(lines);
    }
    all.sort();
    all.dedup();
    let names = leaving.iter().map(|m| m.full_name.clone()).chain(all.iter().cloned()).collect::<Vec<_>>().join(" ");
    Err(Failure::new("needed_by_others", format!("{} Those mods would stop working. Nothing was changed.", lines.join(" ")))
        .details(json!({"needed_by": all}))
        .next(format!("{}  (all of them)", context.command_here(&format!("{verb} {names}"))))
        .next("Or add --force to do it anyway."))
}

/// Changes that only move or delete files of installed mods.
fn apply(
    context: &Context,
    target: Target,
    changes: Vec<Value>,
    dirs: &[&str],
    warnings: Vec<String>,
    make: impl FnOnce(&Target, &mut Vec<InstalledMod>) -> crate::error::AppResult<()>,
) -> Result<Reply, Failure> {
    let name = target.profile.name.clone();
    if changes.is_empty() {
        return Ok(Reply::new(json!({"applied": false, "profile": name, "changes": []}), "Nothing to change.").warn(warnings));
    }
    let mut undo_id = None;
    if context.yes {
        let undo = undo::before_files(&target, dirs, &format!("{} in profile {name}", summary(&changes)))?;
        let mut profile = target.profile.clone();
        let result = make(&target, &mut profile.mods).and_then(|()| {
            profile.touch();
            profile_manager::save_profile(&profile)
        });
        if let Err(error) = result {
            // Put back what the first steps moved.
            profile_manager::replace_dirs(&undo.files(), &target.bepinex(), dirs)?;
            undo.discard();
            return Err(error.into());
        }
        undo_id = Some(undo.id);
    }
    let head = if context.yes { "Changed" } else { "This would change" };
    let text = format!("{head} profile {name}{}\n{}", if target.live { " (active)" } else { "" }, describe(&changes));
    let reply = Reply::new(json!({"applied": context.yes, "profile": name, "active_profile": target.live, "changes": changes, "undo": undo_id}), text).warn(warnings);
    Ok(finish(context, reply, &target, context.same_with_yes(), undo_id))
}

pub fn toggle(context: &Context, names: &[String], enable: bool, force: bool) -> Result<Reply, Failure> {
    let _lock = context.lock()?;
    let target = context.target()?;
    let mods = target.profile.mods.clone();
    let mut chosen = chosen(&mods, names)?;
    chosen.retain(|m| m.enabled != enable);
    let mut warnings = context.check_stopped(&target)?;
    if enable {
        for m in &chosen {
            for d in m.dependencies.iter().filter_map(|d| ParsedDependency::parse(d)).filter(|d| d.full_name != LOADER) {
                let usable = |list: &[InstalledMod]| list.iter().any(|m| m.full_name == d.full_name);
                let on: Vec<_> = mods.iter().filter(|m| m.enabled).cloned().collect();
                if !usable(&on) && !usable(&chosen) {
                    warnings.push(format!("{} needs {}, which is {}.", m.full_name, d.full_name, if usable(&mods) { "turned off" } else { "not installed" }));
                }
            }
        }
    } else {
        warnings.extend(check_dependants(context, &mods, &chosen, "disable", force)?);
    }
    let action = if enable { "enable" } else { "disable" };
    let changes = chosen.iter().map(|m| json!({"action": action, "mod": m.full_name, "version": m.version})).collect();
    apply(context, target, changes, &["plugins", "plugins_disabled", "patchers", "patchers_disabled"], warnings, |target, mods| {
        for c in &chosen {
            mod_installer::toggle_mod(&c.full_name, enable, &target.root)?;
            mods.iter_mut().filter(|m| m.full_name == c.full_name).for_each(|m| m.enabled = enable);
        }
        Ok(())
    })
}

pub fn remove(context: &Context, names: &[String], force: bool) -> Result<Reply, Failure> {
    let _lock = context.lock()?;
    let target = context.target()?;
    let mods = target.profile.mods.clone();
    let chosen = chosen(&mods, names)?;
    let mut warnings = context.check_stopped(&target)?;
    warnings.extend(check_dependants(context, &mods, &chosen, "remove", force)?);
    let unused: Vec<_> = chosen.iter().flat_map(|m| &m.dependencies).filter_map(|d| ParsedDependency::parse(d)).map(|d| d.full_name)
        .filter(|d| mods.iter().any(|m| m.full_name == *d) && !chosen.iter().any(|c| c.full_name == *d) && dependants(&mods, d, &chosen).is_empty())
        .collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    if !unused.is_empty() {
        warnings.push(format!("No other mod needs these any more: {}. They stay unless you remove them too.", unused.join(", ")));
    }
    let changes = chosen.iter().map(|m| json!({"action": "remove", "mod": m.full_name, "version": m.version})).collect();
    apply(context, target, changes, &["plugins", "plugins_disabled", "patchers", "patchers_disabled"], warnings, |target, mods| {
        for c in &chosen {
            mod_installer::uninstall_mod(&c.full_name, &target.root)?;
            mods.retain(|m| m.full_name != c.full_name);
        }
        Ok(())
    })
}

pub fn keep(context: &Context, names: &[String], keep: bool) -> Result<Reply, Failure> {
    let _lock = context.lock()?;
    let target = context.target()?;
    let mut chosen = chosen(&target.profile.mods, names)?;
    if let Some(m) = chosen.iter().find(|m| m.version == "0.0.0") {
        return Err(Failure::new("added_by_hand", format!("{} was added by hand, so it is never updated anyway.", m.full_name)));
    }
    chosen.retain(|m| m.keep_version != keep);
    let action = if keep { "keep_version" } else { "allow_updates" };
    let changes = chosen.iter().map(|m| json!({"action": action, "mod": m.full_name, "version": m.version})).collect();
    apply(context, target, changes, &[], vec![], |_, mods| {
        mods.iter_mut().filter(|m| chosen.iter().any(|c| c.full_name == m.full_name)).for_each(|m| m.keep_version = keep);
        Ok(())
    })
}
