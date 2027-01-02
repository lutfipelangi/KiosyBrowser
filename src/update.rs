//! Updates: read the latest release on GitHub, download its installer, and match the SHA-256 digest. The repository
//! address comes from `repository` in Cargo.toml.
use crate::google::{http, sha256};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct News {
    pub version: String,
    url: String,
    sha: String,
}

pub enum Msg {
    News(News),
    Ready(PathBuf),
    Failed(String),
}

const SETUP: &str = "KiosyBrowser-Setup.exe";

/// (release API address, trusted prefix of download addresses)
pub fn source() -> Option<(String, String)> {
    if let Some(t) = option_env!("Kiosy Browser_UJI_UPDATE") {
        return Some((format!("{t}latest"), t.into())); // only for test builds
    }
    let repo = env!("CARGO_PKG_REPOSITORY").trim_end_matches('/');
    let path = repo.strip_prefix("https://github.com/")?;
    Some((format!("https://api.github.com/repos/{path}/releases/latest"), format!("{repo}/releases/download/")))
}

fn numbers(v: &str) -> Option<[u32; 3]> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let mut n = [0; 3];
    for (i, p) in v.split('.').enumerate() {
        *n.get_mut(i)? = p.parse().ok()?;
    }
    Some(n)
}

/// True when `new` is newer than `now`. An unreadable version does not count as newer.
fn newer(new: &str, now: &str) -> bool {
    matches!((numbers(new), numbers(now)), (Some(a), Some(b)) if a > b)
}

fn is_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Below the trusted prefix, and not a path that climbs out of it again.
fn is_trusted(url: &str, trusted: &str) -> bool {
    let clean = !url.contains("..") && !url.contains(|c: char| c.is_whitespace() || c == '\\' || c == '%');
    clean && url.to_ascii_lowercase().starts_with(&trusted.to_ascii_lowercase())
}

/// The latest release, when it is newer than this version and its installer has a digest.
pub fn check(api: &str, trusted: &str) -> Option<News> {
    let raw = http("GET", api, "Accept: application/vnd.github+json", &[]).ok()?;
    let v: serde_json::Value = serde_json::from_slice(&raw).ok()?;
    let tag = v.get("tag_name")?.as_str()?;
    if !newer(tag, env!("CARGO_PKG_VERSION")) {
        return None;
    }
    let a = v.get("assets")?.as_array()?.iter().find(|a| a.get("name").and_then(|n| n.as_str()) == Some(SETUP))?;
    let url = a.get("browser_download_url")?.as_str()?;
    let sha = a.get("digest")?.as_str()?.strip_prefix("sha256:")?;
    (is_sha256(sha) && is_trusted(url, trusted)).then(|| News { version: tag.trim_start_matches(['v', 'V']).into(), url: url.into(), sha: sha.to_ascii_lowercase() })
}

/// Download the installer into `dir`. A file whose digest does not match is never written.
pub fn fetch(n: &News, dir: &Path) -> Result<PathBuf, String> {
    let raw = http("GET", &n.url, "", &[])?;
    let got: String = sha256(&raw).iter().map(|b| format!("{b:02x}")).collect();
    if got != n.sha {
        return Err("SHA-256".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    // Written under another name first: a disk that fills up halfway must not leave an installer that looks whole.
    let (file, part) = (dir.join(SETUP), dir.join(format!("{SETUP}.part")));
    std::fs::write(&part, raw).and_then(|_| std::fs::rename(&part, &file)).map_err(|e| {
        let _ = std::fs::remove_file(&part);
        e.to_string()
    })?;
    Ok(file)
}

#[cfg(test)]
#[path = "update_test.rs"]
mod tests;
