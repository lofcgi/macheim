//! Finding mods on Thunderstore and Hexium.
use std::collections::HashMap;

use serde_json::{json, Value};

use super::context::{plain, quote, Context};
use super::output::{count, one_line, size, Failure, Reply};
use super::{InfoArgs, SearchArgs, Sort};
use crate::models::profile::CatalogSource;
use crate::models::thunderstore::ParsedDependency;
use crate::models::{InstalledMod, ThunderstorePackage};
use crate::services::thunderstore_client;

const README_LIMIT: usize = 20_000;

pub fn source_name(source: CatalogSource) -> &'static str {
    match source {
        CatalogSource::Thunderstore => "thunderstore",
        CatalogSource::Hexium => "hexium",
    }
}

/// `https://thunderstore.io/c/valheim/p/Author/Name/` and `Author/Name` name the mod too.
pub fn without_address(wanted: &str) -> String {
    let wanted = wanted.trim();
    if !wanted.contains('/') {
        return wanted.into();
    }
    let path = wanted.split("://").last().unwrap_or(wanted);
    let parts: Vec<_> = path.split(['?', '#']).next().unwrap_or(path).split('/').filter(|p| !p.is_empty()).collect();
    let start = parts.iter().position(|p| *p == "p" || *p == "package").map_or(0, |i| i + 1);
    match parts[start.min(parts.len())..] {
        [author, name, ..] => format!("{author}-{name}"),
        _ => wanted.into(),
    }
}

/// `Name@1.2.3` or a dependency string such as `Author-Name-1.2.3`.
pub fn split_version(wanted: &str) -> (&str, Option<&str>) {
    if let Some((name, version)) = wanted.rsplit_once('@') {
        return (name, Some(version));
    }
    match wanted.rsplit_once('-') {
        Some((name, version)) if name.contains('-') && semver::Version::parse(version).is_ok() => (name, Some(version)),
        _ => (wanted, None),
    }
}

fn downloads(package: &ThunderstorePackage) -> u64 {
    package.versions.iter().map(|v| v.downloads).sum()
}

fn latest(package: &ThunderstorePackage) -> &str {
    package.versions.first().map_or("", |v| v.version_number.as_str())
}

/// The package someone means. A short name must belong to one mod only: guessing could install
/// a stranger's copy.
pub fn find<'a>(
    packages: &'a [ThunderstorePackage],
    wanted: &str,
    source: Option<CatalogSource>,
    installed: &[InstalledMod],
) -> Result<&'a ThunderstorePackage, Failure> {
    let name = without_address(wanted);
    let key = plain(&name);
    let offered = || packages.iter().filter(|p| !p.versions.is_empty());
    let mut matches: Vec<_> = offered().filter(|p| p.full_name.eq_ignore_ascii_case(&name)).collect();
    if matches.is_empty() && !key.is_empty() {
        matches = offered().filter(|p| plain(&p.name) == key || plain(&p.full_name) == key).collect();
        if matches.iter().any(|p| !p.is_deprecated) {
            matches.retain(|p| !p.is_deprecated);
        }
    }
    let mut names: Vec<_> = matches.iter().map(|p| p.full_name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    if names.len() > 1 {
        matches.sort_by_key(|p| std::cmp::Reverse(downloads(p)));
        let choices: Vec<_> = matches.iter().map(|p| json!({
            "mod": p.full_name, "source": source_name(p.source), "downloads": downloads(p), "updated": p.date_updated,
        })).collect();
        let list: Vec<_> = matches.iter().take(8).map(|p| format!("{} ({} downloads)", p.full_name, downloads(p))).collect();
        return Err(Failure::new("ambiguous", format!("Several mods are named \"{wanted}\". Use the full name: {}", list.join(", ")))
            .details(json!({"matches": choices})));
    }
    let Some(first) = matches.first() else {
        return Err(Failure::new("no_such_mod", format!("Neither Thunderstore nor Hexium has a mod named \"{wanted}\"."))
            .next(format!("macheim-cli search {}", quote(&name))));
    };
    // An installed mod stays with the catalog it came from.
    let pinned = installed.iter().find(|m| m.full_name == first.full_name).and_then(|m| m.source);
    if let Some(source) = source {
        if pinned.is_some_and(|pinned| pinned != source) {
            return Err(Failure::new("other_source", format!("{} is installed from {}. Macheim doesn't change the catalog of an installed mod.", first.full_name, source_name(pinned.unwrap_or(source))))
                .next(format!("Leave out --source, or remove {} first.", first.full_name)));
        }
        return matches.iter().find(|p| p.source == source).copied().ok_or_else(|| {
            Failure::new("no_such_mod", format!("{} is not on {}.", first.full_name, source_name(source)))
                .next("Leave out --source.")
        });
    }
    let preferred = pinned.unwrap_or(CatalogSource::Thunderstore);
    Ok(matches.iter().find(|p| p.source == preferred).unwrap_or(first))
}

struct Found<'a> {
    package: &'a ThunderstorePackage,
    others: Vec<&'a ThunderstorePackage>,
    score: usize,
}

pub async fn search(context: &Context, args: SearchArgs) -> Result<Reply, Failure> {
    let packages = context.catalogs().await?;
    let installed = context.target().map(|t| t.profile.mods).unwrap_or_default();
    let query = args.words.join(" ");
    let source = args.source.map(CatalogSource::from);
    let (found, partial) = matching(&packages, &query, source, args.category.as_deref(), args.deprecated);
    let mut found = found;
    found.sort_by(|a, b| {
        let by_downloads = downloads(b.package).cmp(&downloads(a.package));
        match args.sort {
            Sort::Relevance => b.score.cmp(&a.score).then(by_downloads),
            Sort::Downloads => by_downloads,
            Sort::Rating => b.package.rating_score.cmp(&a.package.rating_score).then(by_downloads),
            Sort::Updated => b.package.date_updated.cmp(&a.package.date_updated),
        }
    });
    let total = found.len();
    found.truncate(args.limit);
    let mut text = format!("{} for \"{query}\"\n", count(total, "mod"));
    let mut list = Vec::new();
    for Found { package: p, others, .. } in &found {
        let mine = installed.iter().find(|m| m.full_name == p.full_name);
        let description = p.versions.first().map(|v| one_line(&v.description, 250)).unwrap_or_default();
        let mut sources = json!({source_name(p.source): latest(p)});
        for other in others {
            sources[source_name(other.source)] = latest(other).into();
        }
        text += &format!(
            "\n{} {}{}{}\n  {}\n  {} downloads, rating {}, updated {}\n",
            p.full_name,
            latest(p),
            if p.source == CatalogSource::Hexium { "  [Hexium]" } else { "" },
            mine.map(|m| format!("  [installed {}]", m.version)).unwrap_or_default(),
            description,
            downloads(p),
            p.rating_score,
            day(&p.date_updated),
        );
        list.push(json!({
            "mod": p.full_name, "version": latest(p), "description": description, "sources": sources,
            "downloads": downloads(p), "rating": p.rating_score, "updated": day(&p.date_updated),
            "categories": p.categories, "deprecated": p.is_deprecated, "url": p.package_url,
            "installed": mine.map(|m| &m.version),
        }));
    }
    let mut reply = Reply::new(json!({"query": query, "total": total, "mods": list}), text).third_party();
    if partial {
        reply = reply.warn(["No mod matches every word. These match most of them.".into()]);
    }
    if total == 0 {
        return Ok(reply.next("Try fewer or other words. Most descriptions are in English."));
    }
    if total > args.limit {
        reply = reply.next(format!("{total} mods match. Add words, or --limit {}.", (args.limit * 3).min(total)));
    }
    Ok(reply.next(context.command_here("info AUTHOR-NAME --readme")))
}

fn matching<'a>(
    packages: &'a [ThunderstorePackage],
    query: &str,
    source: Option<CatalogSource>,
    category: Option<&str>,
    deprecated: bool,
) -> (Vec<Found<'a>>, bool) {
    let query = query.to_lowercase();
    let terms: Vec<_> = query.split_whitespace().collect();
    let whole = plain(&query);
    let mut by_name: HashMap<&str, Found> = HashMap::new();
    let mut hits: Vec<(usize, &str)> = Vec::new();
    for p in packages {
        if p.versions.is_empty()
            || (p.is_deprecated && !deprecated)
            || source.is_some_and(|source| source != p.source)
            || category.is_some_and(|c| !p.categories.iter().any(|known| plain(known) == plain(c)))
        {
            continue;
        }
        if let Some(found) = by_name.get_mut(p.full_name.as_str()) {
            found.others.push(p);
            continue;
        }
        let name = p.full_name.to_lowercase();
        let squeezed = plain(&p.name);
        let rest = format!("{} {}", p.versions[0].description, p.categories.join(" ")).to_lowercase();
        let in_name = |t: &str| name.contains(t) || squeezed.contains(t);
        let matched = terms.iter().filter(|t| in_name(t) || rest.contains(**t)).count();
        if matched == 0 {
            continue;
        }
        let score = if squeezed.contains(&whole) || terms.iter().all(|t| in_name(t)) { 2 } else { 1 };
        hits.push((matched, &p.full_name));
        by_name.insert(&p.full_name, Found { package: p, others: vec![], score });
    }
    let best = hits.iter().map(|(matched, _)| *matched).max().unwrap_or(0);
    let found = hits.into_iter().filter(|(matched, _)| *matched == best).filter_map(|(_, name)| by_name.remove(name)).collect();
    (found, best < terms.len() && best > 0)
}

fn day(date: &str) -> &str {
    date.get(..10).unwrap_or(date)
}

pub async fn info(context: &Context, args: InfoArgs) -> Result<Reply, Failure> {
    let packages = context.catalogs().await?;
    let target = context.target().ok();
    let installed = target.as_ref().map(|t| t.profile.mods.as_slice()).unwrap_or_default();
    let (wanted, version) = split_version(&args.r#mod);
    let p = find(&packages, wanted, args.source.map(Into::into), installed)?;
    let v = match version {
        None => &p.versions[0],
        Some(version) => find_version(p, version)?,
    };
    let mine = installed.iter().find(|m| m.full_name == p.full_name);
    let mut text = format!(
        "{} {}  ({})\n{}\n{}\n{} downloads, rating {}, updated {}, {}\nCategories: {}\n",
        p.full_name, v.version_number, source_name(p.source), one_line(&v.description, 400), p.package_url,
        downloads(p), p.rating_score, day(&p.date_updated), size(v.file_size), p.categories.join(", "),
    );
    if let Some(m) = mine {
        text += &format!("Installed: {}{}{}\n", m.version, if m.enabled { "" } else { ", turned off" }, if m.keep_version { ", version kept" } else { "" });
    }
    let mut dependencies = Vec::new();
    if !v.dependencies.is_empty() {
        text += "Needs:\n";
    }
    for d in v.dependencies.iter().filter_map(|d| ParsedDependency::parse(d)) {
        let have = installed.iter().find(|m| m.full_name == d.full_name).map(|m| m.version.clone());
        let have = if d.full_name == LOADER { Some("part of setup".into()) } else { have };
        text += &format!("  {} {}{}\n", d.full_name, d.version, have.as_ref().map(|v| format!("  [installed: {v}]")).unwrap_or_default());
        dependencies.push(json!({"mod": d.full_name, "at_least": d.version, "installed": have}));
    }
    let shown = if args.versions { p.versions.len() } else { 5 };
    let versions: Vec<_> = p.versions.iter().take(shown).map(|v| json!({"version": v.version_number, "date": day(&v.date_created)})).collect();
    text += &format!("Versions ({}): {}\n", p.versions.len(), p.versions.iter().take(shown)
        .map(|v| format!("{} ({})", v.version_number, day(&v.date_created))).collect::<Vec<_>>().join(", "));
    let mut data = json!({
        "mod": p.full_name, "version": v.version_number, "source": source_name(p.source), "description": v.description,
        "url": p.package_url, "downloads": downloads(p), "rating": p.rating_score, "updated": day(&p.date_updated),
        "download_bytes": v.file_size, "categories": p.categories, "deprecated": p.is_deprecated,
        "installed": mine, "dependencies": dependencies, "version_count": p.versions.len(), "versions": versions,
    });
    for (wanted, page) in [(args.readme, "readme"), (args.changelog, "changelog")] {
        if !wanted {
            continue;
        }
        let markdown = thunderstore_client::fetch_package_text(p, &v.version_number, page).await?;
        let (shown, cut) = shorten(markdown.as_deref().unwrap_or_default());
        text += &match &markdown {
            None => format!("\nThis mod has no {page} in the catalog.\n"),
            Some(_) => format!("\n----- {page}, written by the mod's author -----\n{shown}\n----- end of {page} -----\n"),
        };
        data[page] = if markdown.is_some() { shown.into() } else { Value::Null };
        data[format!("{page}_cut")] = cut.into();
    }
    let mut reply = Reply::new(data, text).third_party();
    if p.is_deprecated {
        reply = reply.warn(["The author marked this mod as deprecated. Look for a replacement.".into()]);
    }
    if mine.is_some_and(|m| m.version == v.version_number) {
        return Ok(reply);
    }
    Ok(reply.next(context.command_here(&format!("install {}@{}", p.full_name, v.version_number))))
}

pub const LOADER: &str = "denikson-BepInExPack_Valheim";

pub fn find_version<'a>(p: &'a ThunderstorePackage, version: &str) -> Result<&'a crate::models::thunderstore::PackageVersion, Failure> {
    p.versions.iter().find(|v| v.version_number == version).ok_or_else(|| {
        let known: Vec<_> = p.versions.iter().take(10).map(|v| v.version_number.as_str()).collect();
        Failure::new("no_such_version", format!("{} has no version {version} on {}. Newest: {}", p.full_name, source_name(p.source), known.join(", ")))
            .next(format!("macheim-cli info {} --versions", p.full_name))
    })
}

fn shorten(text: &str) -> (String, bool) {
    match text.char_indices().nth(README_LIMIT) {
        Some((end, _)) => (text[..end].into(), true),
        None => (text.into(), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn package(full_name: &str, source: &str, description: &str, downloads: u64) -> ThunderstorePackage {
        let (owner, name) = full_name.split_once('-').unwrap();
        serde_json::from_value(json!({"source": source, "name": name, "full_name": full_name, "owner": owner, "package_url": "", "date_updated": "", "is_deprecated": false, "rating_score": 0,
            "versions": [{"name": name, "full_name": "", "version_number": "1.0.0", "dependencies": [], "download_url": "", "downloads": downloads, "description": description, "icon": "", "date_created": ""}]})).unwrap()
    }
    #[test]
    fn never_guesses_between_two_authors() {
        let packages = [package("A-Tweaks", "thunderstore", "", 5), package("B-Tweaks", "thunderstore", "", 900), package("C-Other", "hexium", "", 1), package("C-Other", "thunderstore", "", 1)];
        let error = find(&packages, "tweaks", None, &[]).err().unwrap();
        assert_eq!(error.code, "ambiguous");
        assert_eq!(error.details.unwrap()["matches"][0]["mod"], "B-Tweaks");
        assert_eq!(find(&packages, "a-tweaks", None, &[]).unwrap().full_name, "A-Tweaks");
        assert_eq!(find(&packages, "other", None, &[]).unwrap().source, CatalogSource::Thunderstore);
        assert_eq!(find(&packages, "Other", Some(CatalogSource::Hexium), &[]).unwrap().source, CatalogSource::Hexium);
        assert_eq!(find(&packages, "A-Tweaks", Some(CatalogSource::Hexium), &[]).err().unwrap().code, "no_such_mod");
        assert_eq!(find(&packages, "", None, &[]).err().unwrap().code, "no_such_mod");
    }
    #[test]
    fn versions_and_addresses_are_understood() {
        assert_eq!(split_version("Team-My_Mod@1.2.3"), ("Team-My_Mod", Some("1.2.3")));
        assert_eq!(split_version("Team-My_Mod-1.2.3"), ("Team-My_Mod", Some("1.2.3")));
        assert_eq!(split_version("Team-Mod"), ("Team-Mod", None));
        assert_eq!(without_address("https://thunderstore.io/c/valheim/p/Team/Mod/"), "Team-Mod");
        assert_eq!(without_address("https://valheim.hexium.gg/package/Team/Mod/?x=1"), "Team-Mod");
        assert_eq!(without_address("Team/Mod"), "Team-Mod");
    }
    #[test]
    fn search_prefers_names_and_falls_back_to_most_words() {
        let packages = [package("A-Storage", "thunderstore", "craft from containers nearby", 10), package("B-CraftFromContainers", "thunderstore", "x", 1), package("B-CraftFromContainers", "hexium", "x", 1)];
        let (mut found, partial) = matching(&packages, "craft from containers", None, None, false);
        found.sort_by_key(|f| std::cmp::Reverse(f.score));
        assert!(!partial);
        assert_eq!(found[0].package.full_name, "B-CraftFromContainers");
        assert_eq!(found[0].others.len(), 1);
        assert_eq!(found.len(), 2);
        let (found, partial) = matching(&packages, "craft dragons", None, None, false);
        assert!(partial && found.len() == 2);
        assert!(matching(&packages, "dragons", None, None, false).0.is_empty());
    }
}
