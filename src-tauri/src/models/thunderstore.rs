use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThunderstorePackage {
    #[serde(default)]
    pub source: super::profile::CatalogSource,
    pub name: String,
    pub full_name: String,
    pub owner: String,
    pub package_url: String,
    pub date_updated: String,
    pub is_deprecated: bool,
    pub rating_score: i64,
    pub versions: Vec<PackageVersion>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub is_pinned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageVersion {
    pub name: String,
    pub full_name: String,
    pub version_number: String,
    pub dependencies: Vec<String>,
    pub download_url: String,
    pub downloads: u64,
    pub description: String,
    pub icon: String,
    pub date_created: String,
    #[serde(default)]
    pub file_size: u64,
    #[serde(default)]
    pub is_active: bool,
    #[serde(default)]
    pub uuid4: Option<String>,
}

/// Lightweight package info for search results / listing
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageListing {
    pub source: super::profile::CatalogSource,
    pub name: String,
    pub full_name: String,
    pub owner: String,
    pub description: String,
    pub version_number: String,
    pub rating_score: i64,
    pub downloads: u64,
    pub is_deprecated: bool,
    pub icon: String,
    pub categories: Vec<String>,
    pub date_updated: String,
}

impl From<&ThunderstorePackage> for PackageListing {
    fn from(pkg: &ThunderstorePackage) -> Self {
        let latest = pkg.versions.first();
        Self {
            source: pkg.source,
            name: pkg.name.clone(),
            full_name: pkg.full_name.clone(),
            owner: pkg.owner.clone(),
            description: latest.map(|v| v.description.clone()).unwrap_or_default(),
            version_number: latest.map(|v| v.version_number.clone()).unwrap_or_default(),
            rating_score: pkg.rating_score,
            downloads: latest.map(|v| v.downloads).unwrap_or(0),
            is_deprecated: pkg.is_deprecated,
            icon: latest.map(|v| v.icon.clone()).unwrap_or_default(),
            categories: pkg.categories.clone(),
            date_updated: pkg.date_updated.clone(),
        }
    }
}

/// Parsed dependency string: "Author-ModName-1.2.3"
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedDependency {
    pub author: String,
    pub name: String,
    pub full_name: String,
    pub version: String,
}

impl ParsedDependency {
    /// Parse a dependency string like "Author-ModName-1.2.3". Authors can have hyphens in their
    /// name, and versions on Hexium can end in "-beta.1".
    pub fn parse(dep: &str) -> Option<Self> {
        let (full_name, version) = split_version(dep)?;
        let (author, name) = full_name.split_once('-')?;
        Some(Self { author: author.into(), name: name.into(), full_name: full_name.into(), version: version.into() })
    }
}

/// "Author-ModName-1.2.3" → "Author-ModName" and "1.2.3".
pub fn split_version(text: &str) -> Option<(&str, &str)> {
    text.match_indices('-').skip(1).map(|(i, _)| (&text[..i], &text[i + 1..]))
        .find(|(_, version)| semver::Version::parse(version).is_ok())
        // A version that isn't valid is refused later, with its text in the message.
        .or_else(|| text.rsplit_once('-').filter(|(name, version)| name.contains('-') && version.starts_with(|c: char| c.is_ascii_digit())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_kind_of_dependency() {
        let parsed = |text| ParsedDependency::parse(text).map(|d| (d.full_name, d.version));
        for (text, name, version) in [
            ("Team-My_Mod-1.2.3", "Team-My_Mod", "1.2.3"),
            ("sinai-dev-UnityExplorer-4.8.2", "sinai-dev-UnityExplorer", "4.8.2"),
            ("Vlad-00003-WishboneHighlight-1.0.0", "Vlad-00003-WishboneHighlight", "1.0.0"),
            ("DrakeMods-DrakeModsLibs-1.0.0-beta.1", "DrakeMods-DrakeModsLibs", "1.0.0-beta.1"),
            ("Team-Mod-1.0", "Team-Mod", "1.0"),
        ] {
            assert_eq!(parsed(text), Some((name.into(), version.into())), "{text}");
        }
        for text in ["", "Mod-1.2.3", "Team-Mod", "Team-Some-Mod"] {
            assert_eq!(parsed(text), None, "{text}");
        }
    }
}
