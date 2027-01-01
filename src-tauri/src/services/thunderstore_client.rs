use std::io::Read;
use std::path::PathBuf;

use chrono::{DateTime, Utc};
use tracing::{debug, info};

use crate::error::{AppError, AppResult};
use crate::models::thunderstore::{PackageListing, ThunderstorePackage};
use super::download_settings::DownloadCdn;
use reqwest::redirect::Policy;

const THUNDERSTORE_INDEX_URL: &str =
    "https://thunderstore.io/c/valheim/api/v1/package-listing-index/";
const CACHE_MAX_AGE_MINUTES: i64 = 30;

/// Get the application data directory for cache and config storage.
pub fn get_app_data_dir() -> PathBuf {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp"));
    home.join("Library/Application Support/com.macheim")
}

/// Get the cache directory for Thunderstore data.
fn get_cache_dir() -> PathBuf {
    get_app_data_dir().join("cache/thunderstore")
}

/// Get the path to the cached packages file.
fn get_cache_file() -> PathBuf {
    get_cache_dir().join("packages.json")
}

/// Check if the cache is still valid (less than 30 minutes old).
fn is_cache_valid() -> bool {
    let cache_file = get_cache_file();
    if !cache_file.exists() {
        return false;
    }

    match std::fs::metadata(&cache_file) {
        Ok(meta) => {
            if let Ok(modified) = meta.modified() {
                let modified_dt: DateTime<Utc> = modified.into();
                let age = Utc::now() - modified_dt;
                age.num_minutes() < CACHE_MAX_AGE_MINUTES
            } else {
                false
            }
        }
        Err(_) => false,
    }
}

/// Load packages from the disk cache.
fn load_cache() -> AppResult<Vec<ThunderstorePackage>> {
    let packages = read_catalog(&get_cache_file())?;
    debug!("Loaded {} packages from cache", packages.len());
    Ok(packages)
}

/// A saved catalog has almost 200 MB. Copied into memory first, that much would stay with the app
/// for good, because macOS keeps large freed blocks for it.
fn read_catalog(path: &std::path::Path) -> AppResult<Vec<ThunderstorePackage>> {
    let file = std::fs::File::open(path)?;
    // SAFETY: saved catalogs are only ever replaced by a new file, never changed in place.
    let bytes = unsafe { memmap2::Mmap::map(&file)? };
    Ok(serde_json::from_slice(&bytes)?)
}

fn write_catalog(path: &std::path::Path, packages: &[ThunderstorePackage]) -> AppResult<()> {
    super::compatibility::atomic_write_with(path, |file| Ok(serde_json::to_writer(file, packages)?))
}

/// Save packages to the disk cache.
fn save_cache(packages: &[ThunderstorePackage]) -> AppResult<()> {
    write_catalog(&get_cache_file(), packages)?;
    debug!("Saved {} packages to cache", packages.len());
    Ok(())
}

/// Fetch all Valheim packages from Thunderstore API.
/// Uses disk cache if available and fresh (< 30 minutes).
pub async fn fetch_packages(force_refresh: bool) -> AppResult<Vec<ThunderstorePackage>> {
    // Check cache first
    if !force_refresh && is_cache_valid() {
        info!("Using cached Thunderstore data");
        match load_cache() {
            Ok(packages) => return Ok(packages),
            Err(e) => {
                debug!("Cache load failed, fetching fresh: {}", e);
            }
        }
    }

    info!("Fetching packages from Thunderstore API...");
    let packages = tokio::time::timeout(
        std::time::Duration::from_secs(180),
        fetch_index(THUNDERSTORE_INDEX_URL),
    ).await.map_err(|_| AppError::Network("Catalog refresh timed out. Check your connection and retry; installed mods were not changed.".into()))??;

    info!("Fetched {} packages from Thunderstore", packages.len());

    // Save to cache
    if let Err(e) = save_cache(&packages) {
        debug!("Failed to save cache: {}", e);
    }

    Ok(packages)
}

pub async fn fetch_catalog(
    source: crate::models::profile::CatalogSource,
    force: bool,
) -> AppResult<Vec<ThunderstorePackage>> {
    let mut packages = fetch_catalog_data(source, force).await?;
    // Stamp from the requested endpoint, never trust a remote source field or old cache.
    for p in &mut packages { p.source = source; }
    Ok(packages)
}

pub async fn fetch_all_catalogs(force: bool) -> AppResult<Vec<ThunderstorePackage>> {
    use crate::models::profile::CatalogSource;
    let (a, b) = tokio::try_join!(
        fetch_catalog(CatalogSource::Thunderstore, force),
        fetch_catalog(CatalogSource::Hexium, force)
    )?;
    Ok(a.into_iter().chain(b).collect())
}

/// Both saved catalogs whatever their age, and whether they are recent enough to do without a
/// download. A catalog that was never saved is no reason to show half of the mods.
pub fn saved_catalogs() -> Option<(Vec<ThunderstorePackage>, bool)> {
    use crate::models::profile::CatalogSource;
    let hexium = get_app_data_dir().join("cache/hexium/packages.json");
    let recent = |path: &std::path::Path| {
        let age = path.metadata().and_then(|m| m.modified()).ok().and_then(|time| time.elapsed().ok());
        age.is_some_and(|age| age.as_secs() < CACHE_MAX_AGE_MINUTES as u64 * 60)
    };
    let mut all = load_cache().ok()?;
    all.iter_mut().for_each(|p| p.source = CatalogSource::Thunderstore);
    let mut other = read_catalog(&hexium).ok()?;
    other.iter_mut().for_each(|p| p.source = CatalogSource::Hexium);
    all.append(&mut other);
    Some((all, recent(&get_cache_file()) && recent(&hexium)))
}

async fn fetch_catalog_data(
    source: crate::models::profile::CatalogSource,
    force: bool,
) -> AppResult<Vec<ThunderstorePackage>> {
    if source == crate::models::profile::CatalogSource::Thunderstore {
        return fetch_packages(force).await;
    }
    let cache = get_app_data_dir().join("cache/hexium/packages.json");
    if !force
        && cache
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|time| {
                time.elapsed()
                    .is_ok_and(|age| age < std::time::Duration::from_secs(1800))
            })
    {
        return read_catalog(&cache);
    }
    let packages = tokio::time::timeout(
        std::time::Duration::from_secs(180),
        fetch_index("https://valheim.hexium.gg/api/v1/package-listing-index/"),
    )
    .await
    .map_err(|_| AppError::Network("Hexium catalog timed out. Please retry.".into()))??;
    if let Err(e) = write_catalog(&cache, &packages) {
        tracing::warn!("Could not save Hexium catalog cache: {e}");
    }
    Ok(packages)
}

fn http_client(redirect: Policy) -> AppResult<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(concat!("Macheim/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(std::time::Duration::from_secs(15))
        .timeout(std::time::Duration::from_secs(60))
        .redirect(redirect)
        .build()
        .map_err(|e| AppError::Network(e.to_string()))
}

// Listing indexes/chunks are gzip files, even without Content-Encoding: gzip.
fn decode_json<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> AppResult<T> {
    let mut decoded = Vec::new();
    if bytes.starts_with(&[0x1f, 0x8b]) {
        flate2::read::GzDecoder::new(bytes)
            .take(128 * 1024 * 1024 + 1)
            .read_to_end(&mut decoded)
            .map_err(|e| {
                AppError::Network(format!("Incomplete compressed catalog: {e}. Please retry."))
            })?;
    } else {
        decoded.extend_from_slice(bytes);
    }
    if decoded.len() > 128 * 1024 * 1024 {
        return Err(AppError::Network(
            "Catalog chunk exceeds safety limit".into(),
        ));
    }
    serde_json::from_slice(&decoded).map_err(|e| {
        AppError::Network(format!(
            "Invalid catalog data: {e}. Please retry; installed mods were not changed."
        ))
    })
}

/// Get a file and follow redirects here, so that the Thunderstore server chosen in Settings also
/// applies to them. The client must not follow redirects by itself.
async fn get(client: &reqwest::Client, url: &str, cdn: DownloadCdn) -> AppResult<reqwest::Response> {
    let mut url = reqwest::Url::parse(url).map_err(|e| AppError::Network(e.to_string()))?;
    for _ in 0..10 {
        url = super::download_settings::rewrite(&url, cdn)?;
        if url.scheme() != "https" {
            return Err(AppError::Network("Refusing a download without HTTPS.".into()));
        }
        let host = url.host_str().unwrap_or("the server").to_owned();
        let response = client.get(url.clone()).send().await
            .map_err(|e| blocked(&host, &format!("did not answer: {}", reason(&e))))?;
        if response.status().is_success() {
            return Ok(response);
        }
        if !response.status().is_redirection() {
            return Err(blocked(&host, &format!("answered {}", response.status())));
        }
        let location = response.headers().get(reqwest::header::LOCATION).and_then(|l| l.to_str().ok())
            .ok_or_else(|| AppError::Network(format!("{host} sent a redirect without an address.")))?;
        url = url.join(location).map_err(|e| AppError::Network(e.to_string()))?;
    }
    Err(AppError::Network("Too many redirects.".into()))
}

/// The innermost cause, such as "connection refused", instead of "error sending request".
fn reason(error: &reqwest::Error) -> String {
    let mut cause: &dyn std::error::Error = error;
    while let Some(next) = cause.source() {
        cause = next;
    }
    if error.is_timeout() { "it took too long".into() } else { cause.to_string() }
}

/// Security programs and network filters often block one of Thunderstore's servers. Another one is
/// never used without the user's choice.
fn blocked(host: &str, what: &str) -> AppError {
    let help = if host.ends_with(".thunderstore.io") {
        "If only this server is blocked, for example by a security program, choose another Thunderstore server in Settings and try again."
    } else {
        "Check the connection and try again."
    };
    AppError::Network(format!("{host} {what}. {help} Do not turn off your security software."))
}

/// Filters and Wi-Fi login pages answer with a web page of their own.
fn replaced(host: &str) -> AppError {
    blocked(host, "sent something else than the file. A security program, a network filter or a Wi-Fi login page may have replaced it")
}

async fn get_json<T: serde::de::DeserializeOwned>(
    client: &reqwest::Client,
    url: &str,
    cdn: DownloadCdn,
) -> AppResult<T> {
    let response = get(client, url, cdn).await?;
    let host = response.url().host_str().unwrap_or("The server").to_owned();
    let bytes = response.bytes().await.map_err(|e| {
        AppError::Network(format!("Catalog download interrupted: {}. Please retry.", reason(&e)))
    })?;
    if bytes.trim_ascii_start().starts_with(b"<") {
        return Err(replaced(&host));
    }
    decode_json(&bytes)
}

async fn fetch_index(index: &str) -> AppResult<Vec<ThunderstorePackage>> {
    use futures_util::{stream, StreamExt, TryStreamExt};
    let client = http_client(Policy::none())?;
    let cdn = super::download_settings::load()?;
    let urls: Vec<String> = get_json(&client, index, cdn).await?;
    if urls.is_empty() || urls.len() > 256 {
        return Err(AppError::Network("Invalid catalog index size".into()));
    }
    for url in &urls {
        let parsed = reqwest::Url::parse(url).map_err(|e| AppError::Network(e.to_string()))?;
        let host = parsed.host_str().unwrap_or_default();
        if parsed.scheme() != "https"
            || !(host == "thunderstore.io"
                || host.ends_with(".thunderstore.io")
                || host == "valheim.hexium.gg")
        {
            return Err(AppError::Network("Untrusted catalog chunk URL".into()));
        }
    }
    let chunks: Vec<Vec<ThunderstorePackage>> = stream::iter(urls)
        .map(|url| {
            let client = &client;
            async move { get_json(client, &url, cdn).await }
        })
        .buffered(4)
        .try_collect()
        .await?;
    let packages: Vec<_> = chunks.into_iter().flatten().collect();
    if packages.is_empty() {
        return Err(AppError::Network(
            "Package server returned an empty catalog. Please retry.".into(),
        ));
    }
    Ok(packages)
}

/// Bootstrap the loader without downloading the full mod catalog.
pub async fn fetch_bepinex_package() -> AppResult<ThunderstorePackage> {
    #[derive(serde::Deserialize)]
    struct Response {
        name: String,
        full_name: String,
        owner: String,
        package_url: String,
        date_updated: String,
        is_deprecated: bool,
        rating_score: i64,
        latest: crate::models::thunderstore::PackageVersion,
    }
    let p: Response = get_json(
        &http_client(Policy::none())?,
        "https://thunderstore.io/api/experimental/package/denikson/BepInExPack_Valheim/",
        super::download_settings::load()?,
    )
    .await?;
    Ok(ThunderstorePackage {
        source: crate::models::profile::CatalogSource::Thunderstore,
        name: p.name,
        full_name: p.full_name,
        owner: p.owner,
        package_url: p.package_url,
        date_updated: p.date_updated,
        is_deprecated: p.is_deprecated,
        rating_score: p.rating_score,
        versions: vec![p.latest],
        categories: vec![],
        is_pinned: false,
    })
}

/// Search cached packages by query string.
/// Matches against name, description, and owner (case-insensitive contains).
pub fn search_packages(packages: &[ThunderstorePackage], query: &str) -> Vec<PackageListing> {
    let query_lower = query.to_lowercase();
    let terms: Vec<&str> = query_lower.split_whitespace().collect();

    packages
        .iter()
        .filter(|pkg| {
            if terms.is_empty() {
                return true;
            }
            let name_lower = pkg.name.to_lowercase();
            let owner_lower = pkg.owner.to_lowercase();
            let full_name_lower = pkg.full_name.to_lowercase();
            let desc_lower = pkg
                .versions
                .first()
                .map(|v| v.description.to_lowercase())
                .unwrap_or_default();

            terms.iter().all(|term| {
                name_lower.contains(term)
                    || owner_lower.contains(term)
                    || full_name_lower.contains(term)
                    || desc_lower.contains(term)
            })
        })
        .map(PackageListing::from)
        .collect()
}

/// Find a specific package by full name (e.g., "denikson-BepInExPack_Valheim").
pub fn find_package<'a>(
    packages: &'a [ThunderstorePackage],
    full_name: &str,
) -> Option<&'a ThunderstorePackage> {
    packages.iter().find(|p| p.full_name == full_name)
}

/// Download a mod's ZIP file and return the bytes. No timeout on download body.
pub async fn download_mod(download_url: &str) -> AppResult<Vec<u8>> {
    download_mod_with_progress(download_url, None).await
}

/// For long lists, where one dropped connection should not end the whole import.
pub async fn download_mod_with_retry(download_url: &str) -> AppResult<Vec<u8>> {
    let mut wait = std::time::Duration::from_secs(1);
    for _ in 0..2 {
        match download_mod(download_url).await {
            Err(AppError::Network(error)) => debug!("Retrying a download: {error}"),
            result => return result,
        }
        tokio::time::sleep(wait).await;
        wait *= 3;
    }
    download_mod(download_url).await
}

/// The readme or changelog page of one version, if its author wrote one.
pub async fn fetch_package_text(package: &ThunderstorePackage, version: &str, page: &str) -> AppResult<Option<String>> {
    #[derive(serde::Deserialize)]
    struct Page {
        markdown: Option<String>,
    }
    let host = match package.source {
        crate::models::profile::CatalogSource::Thunderstore => "thunderstore.io",
        crate::models::profile::CatalogSource::Hexium => "valheim.hexium.gg",
    };
    let mut url = reqwest::Url::parse(&format!("https://{host}/api/experimental/package/"))
        .map_err(|e| AppError::Network(e.to_string()))?;
    if let Ok(mut path) = url.path_segments_mut() {
        path.pop_if_empty().extend([&package.owner, &package.name, version, page, ""]);
    }
    let response = http_client(Policy::default())?.get(url).send().await
        .map_err(|e| AppError::Network(format!("Could not load the {page}: {e}")))?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let response = response.error_for_status()
        .map_err(|e| AppError::Network(format!("Could not load the {page}: {e}")))?;
    let bytes = response.bytes().await
        .map_err(|e| AppError::Network(format!("Could not load the {page}: {e}")))?;
    Ok(decode_json::<Page>(&bytes)?.markdown.filter(|text| !text.trim().is_empty()))
}

/// Upload a shared profile to Thunderstore, which answers with a code. Anyone who has the code
/// can read everything in it.
pub async fn create_profile_code(body: String) -> AppResult<String> {
    upload_profile("https://thunderstore.io", body).await
}

async fn upload_profile(server: &str, body: String) -> AppResult<String> {
    #[derive(serde::Deserialize)]
    struct Created {
        key: String,
    }
    let response = http_client(Policy::default())?
        .post(format!("{server}/api/experimental/legacyprofile/create/"))
        .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
        .body(body)
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Could not upload the profile: {e}")))?;
    match response.status() {
        reqwest::StatusCode::PAYLOAD_TOO_LARGE => return Err(AppError::Profile("Thunderstore doesn't take a profile this large. Leave out some settings, or save a file instead.".into())),
        reqwest::StatusCode::TOO_MANY_REQUESTS => return Err(AppError::Network("Thunderstore got too many codes in a short time. Wait a few minutes and try again.".into())),
        _ => {}
    }
    let response = response.error_for_status()
        .map_err(|e| AppError::Network(format!("Thunderstore did not make a code: {e}")))?;
    let created: Created = response.json().await
        .map_err(|e| AppError::Network(format!("Thunderstore did not make a code: {e}")))?;
    if !super::profile_share::is_code(&created.key) {
        return Err(AppError::Network("Thunderstore answered with something that is not a code.".into()));
    }
    Ok(created.key)
}

/// Look up a profile code made by r2modman, Thunderstore Mod Manager or Gale.
pub async fn fetch_profile_code(code: &str) -> AppResult<String> {
    use futures_util::StreamExt;
    const MAX_BODY: usize = 40 * 1024 * 1024;
    if !super::profile_share::is_code(code) {
        return Err(AppError::Profile("A profile code looks like 01234567-89ab-cdef-0123-456789abcdef.".into()));
    }
    let client = http_client(Policy::default())?;
    for host in ["thunderstore.io", "hexium.gg"] {
        let url = format!("https://{host}/api/experimental/legacyprofile/get/{code}/");
        let response = client.get(url).send().await
            .map_err(|e| AppError::Network(format!("Could not look up the code: {e}")))?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            continue;
        }
        let response = response.error_for_status()
            .map_err(|e| AppError::Network(format!("Could not look up the code: {e}")))?;
        let mut body = Vec::new();
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            body.extend_from_slice(&chunk.map_err(|e| AppError::Network(format!("Download interrupted: {e}")))?);
            if body.len() > MAX_BODY {
                return Err(AppError::Network("The shared profile is too large.".into()));
            }
        }
        return String::from_utf8(body).map_err(|_| AppError::Profile("The code does not lead to a mod profile.".into()));
    }
    Err(AppError::Profile("No profile was found for this code. It may have expired, or it has a typo.".into()))
}

/// Progress callback type: (downloaded_bytes, total_bytes_option)
pub type ProgressFn = Box<dyn Fn(u64, Option<u64>) + Send>;

/// Download a mod's ZIP with optional progress callback. No body timeout.
pub async fn download_mod_with_progress(
    download_url: &str,
    progress: Option<ProgressFn>,
) -> AppResult<Vec<u8>> {
    info!("Downloading mod from: {}", download_url);
    let cdn = super::download_settings::load()?;
    download_from_cdn(download_url, progress, cdn).await
}

async fn download_from_cdn(download_url: &str, progress: Option<ProgressFn>, cdn: DownloadCdn) -> AppResult<Vec<u8>> {

    let client = reqwest::Client::builder()
        .user_agent(concat!("Macheim/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(std::time::Duration::from_secs(30))
        .redirect(Policy::none())
        // No overall timeout - large mods can be 200MB+
        .build()
        .map_err(|e| AppError::Network(format!("Failed to create HTTP client: {}", e)))?;

    let response = tokio::time::timeout(std::time::Duration::from_secs(45), get(&client, download_url, cdn)).await
        .map_err(|_| AppError::Network("The download server did not answer within 45 seconds. If this keeps happening, choose another Thunderstore server in Settings.".into()))??;
    let host = response.url().host_str().unwrap_or("The server").to_owned();

    let total_size = response.content_length();

    // Stream the response body
    let mut bytes =
        Vec::with_capacity(total_size.unwrap_or(1024 * 1024).min(8 * 1024 * 1024) as usize);
    let mut stream = response.bytes_stream();

    use futures_util::StreamExt;
    while let Some(chunk) = tokio::time::timeout(std::time::Duration::from_secs(45), stream.next()).await
        .map_err(|_| AppError::Network("Download stalled for 45 seconds. Please retry; do not disable your security software.".into()))? {
        let chunk = chunk.map_err(|e| AppError::Network(format!("Download from {host} was interrupted: {}", reason(&e))))?;
        bytes.extend_from_slice(&chunk);
        if let Some(ref cb) = progress {
            cb(bytes.len() as u64, total_size);
        }
    }

    info!("Downloaded {} bytes", bytes.len());
    if !bytes.starts_with(b"PK") {
        return Err(replaced(&host));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_saved_catalog_survives_being_replaced_while_it_is_read() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("cache/packages.json");
        assert!(super::read_catalog(&path).is_err());
        super::write_catalog(&path, &[]).unwrap();
        assert!(super::read_catalog(&path).unwrap().is_empty());
        let file = std::fs::File::open(&path).unwrap();
        let mapped = unsafe { memmap2::Mmap::map(&file).unwrap() };
        super::super::compatibility::atomic_write(&path, b"").unwrap();
        assert_eq!(&mapped[..], b"[]");
        // An empty or cut off file is an error and not a crash, so the catalog is downloaded again.
        assert!(super::read_catalog(&path).is_err());
    }

    #[tokio::test]
    async fn uploads_a_profile_the_way_r2modman_does() {
        use std::io::{Read, Write};
        for (status, answer, expected) in [
            ("200 OK", r#"{"key":"01234567-89ab-cdef-0123-456789abcdef"}"#, Ok("01234567-89ab-cdef-0123-456789abcdef")),
            ("200 OK", r#"{"key":"<script>"}"#, Err("not a code")),
            ("413 Payload Too Large", "", Err("this large")),
            ("429 Too Many Requests", "", Err("too many")),
            ("500 Internal Server Error", "", Err("did not make a code")),
        ] {
            let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let address = format!("http://{}", server.local_addr().unwrap());
            let request = std::thread::spawn(move || {
                let (mut stream, _) = server.accept().unwrap();
                let mut request = Vec::new();
                let mut part = [0; 4096];
                while !request.ends_with(b"AAAA") {
                    let n = stream.read(&mut part).unwrap();
                    request.extend_from_slice(&part[..n]);
                }
                write!(stream, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len()).unwrap();
                String::from_utf8(request).unwrap().to_lowercase()
            });
            let result = upload_profile(&address, "#r2modman\nAAAA".into()).await;
            match expected {
                Ok(code) => assert_eq!(result.unwrap(), code),
                Err(part) => assert!(result.unwrap_err().to_string().contains(part), "{part}"),
            }
            let request = request.join().unwrap();
            assert!(request.starts_with("post /api/experimental/legacyprofile/create/ http/1.1"));
            assert!(request.contains("content-type: application/octet-stream"));
        }
    }

    use super::*;
    use std::io::Write;
    #[tokio::test]
    #[ignore = "live CDN download comparison; no package is installed or executed"]
    async fn live_explicit_cdn_downloads_match() {
        use super::super::download_settings::DownloadCdn;
        use sha2::{Digest, Sha256};
        let url="https://thunderstore.io/package/download/denikson/BepInExPack_Valheim/5.4.2351/";
        let primary=download_from_cdn(url,None,DownloadCdn::Automatic).await.unwrap();
        let alternate=download_from_cdn(url,None,DownloadCdn::Hetzner).await.unwrap();
        assert_eq!(Sha256::digest(&primary),Sha256::digest(&alternate));
        assert!(zip::ZipArchive::new(std::io::Cursor::new(alternate)).is_ok());
        println!("Default and explicit Hetzner downloads match ({} bytes)",primary.len());
    }
    #[test]
    fn decodes_plain_and_gzip_and_rejects_html_or_truncated_data() {
        let json = br#"["ok"]"#;
        assert_eq!(decode_json::<Vec<String>>(json).unwrap(), vec!["ok"]);
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gz.write_all(json).unwrap();
        let bytes = gz.finish().unwrap();
        assert_eq!(decode_json::<Vec<String>>(&bytes).unwrap(), vec!["ok"]);
        assert!(decode_json::<Vec<String>>(&bytes[..8]).is_err());
        assert!(decode_json::<Vec<String>>(b"<html>blocked</html>").is_err());
    }
    #[test]
    fn catalog_accepts_negative_rating_scores() {
        let data = br#"{"name":"Example","full_name":"Team-Example","owner":"Team","package_url":"https://thunderstore.io/","date_updated":"2026-09-24","is_deprecated":false,"rating_score":-1,"versions":[]}"#;
        assert!(decode_json::<ThunderstorePackage>(data).is_ok());
    }
    #[tokio::test]
    #[ignore = "live service check; run explicitly before release"]
    async fn live_catalog_and_loader_decode() {
        let packages = fetch_index(THUNDERSTORE_INDEX_URL).await.unwrap();
        assert!(packages.len() > 100);
        assert!(find_package(&packages, "denikson-BepInExPack_Valheim").is_some());
        let loader = fetch_bepinex_package().await.unwrap();
        assert_eq!(loader.full_name, "denikson-BepInExPack_Valheim");
        println!(
            "Decoded {} packages; loader {}",
            packages.len(),
            loader.versions[0].version_number
        );
        let hexium = fetch_index("https://valheim.hexium.gg/api/v1/package-listing-index/")
            .await
            .unwrap();
        assert!(hexium.len() > 100);
        assert!(find_package(&hexium, "ValheimModding-Jotunn").is_some());
        println!("Decoded {} Hexium packages", hexium.len());
        for package in [
            &loader,
            find_package(&hexium, "ValheimModding-Jotunn").unwrap(),
        ] {
            let bytes = download_mod(&package.versions[0].download_url)
                .await
                .unwrap();
            let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
            assert!(zip.by_name("manifest.json").is_ok());
            println!(
                "Downloaded and ZIP-validated {}: {} bytes (not installed)",
                package.full_name,
                bytes.len()
            );
        }
    }
}
