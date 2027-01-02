//! The ad blocker package: filter lists turned into an extension that the web engine runs by itself, made by
//! `tools/filters.py`. Requests are matched inside the engine. Only the files below are read here, when a page opens.
use crate::store::{host_of, on_site};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

const PACK: &[u8] = include_bytes!("../assets/blocker.zip");
/// Follows from the `key` in the package's manifest.
pub const ID: &str = "kmdkaccepiamihbeachklbeneiiehebj";

static HOME: OnceLock<PathBuf> = OnceLock::new();
/// Where ads are blocked: 0 = everywhere, 1 = everywhere except on the listed sites, 2 = only on the listed sites.
static SCOPE: RwLock<(u8, Vec<String>)> = RwLock::new((0, Vec::new()));

pub fn set_scope(mode: u8, sites: &[String]) {
    if let Ok(mut s) = SCOPE.write() {
        *s = (mode, sites.to_vec());
    }
}

/// Whether the ads on this page may be blocked, going by the user's choice of sites.
pub fn on_page(page: &str) -> bool {
    SCOPE.read().map_or(true, |s| s.0 == 0 || on_site(&s.1, page) == (s.0 == 2))
}

/// The same choice for a script that runs on every page and in every frame.
pub fn guard(js: &str) -> String {
    let Ok(s) = SCOPE.read() else { return js.into() };
    if s.0 == 0 {
        return js.into();
    }
    format!(
        "(()=>{{let h=location.hostname;try{{const a=location.ancestorOrigins;if(a&&a.length)h=new URL(a[a.length-1]).hostname}}catch(e){{}}\
         if({}.some(d=>h===d||h.endsWith('.'+d))!=={})return;{js}}})()",
        serde_json::json!(s.1),
        s.0 == 2
    )
}

/// The rule and the manifest for a choice of sites. The engine applies them by itself, so nothing runs per request.
fn fitted(raw: &str, mode: u8, sites: &[String]) -> Option<(String, String)> {
    // The engine refuses the whole package when one name is written in other letters.
    let sites: Vec<&String> = sites.iter().filter(|s| s.is_ascii()).collect();
    if mode == 0 || mode == 1 && sites.is_empty() {
        return None;
    }
    let mut when = serde_json::json!({ "resourceTypes": ["main_frame"] });
    if !sites.is_empty() {
        when[if mode == 1 { "requestDomains" } else { "excludedRequestDomains" }] = serde_json::json!(sites);
    }
    let rule = serde_json::json!([{ "id": 1, "priority": 1_000_000_000, "action": { "type": "allowAllRequests" }, "condition": when }]);
    let mut v: serde_json::Value = serde_json::from_str(raw).ok()?;
    v["declarative_net_request"]["rule_resources"].as_array_mut()?.push(serde_json::json!({ "id": "own", "enabled": true, "path": "own.json" }));
    let host = |s: &&String| if s.parse::<std::net::Ipv4Addr>().is_ok() { format!("*://{s}/*") } else { format!("*://*.{s}/*") };
    let hosts: Vec<String> = sites.iter().map(host).collect();
    if hosts.is_empty() {
        v.as_object_mut()?.remove("content_scripts");
    } else {
        for c in v["content_scripts"].as_array_mut()? {
            if mode == 2 {
                c["matches"] = serde_json::json!(hosts);
            } else if let Some(l) = c["exclude_matches"].as_array_mut() {
                l.extend(hosts.iter().map(|h| h.clone().into()));
            } else {
                c["exclude_matches"] = serde_json::json!(hosts);
            }
        }
    }
    Some((rule.to_string(), v.to_string()))
}

/// Write the choice of sites into the unpacked package. `true`: it changed.
fn fit(home: &Path) -> Option<bool> {
    let (now, first) = (home.join("manifest.json"), home.join("asal.json"));
    if !first.exists() {
        std::fs::copy(&now, &first).ok()?;
    }
    let raw = std::fs::read_to_string(&first).ok()?;
    let (rule, want) = {
        let s = SCOPE.read().ok()?;
        fitted(&raw, s.0, &s.1).unwrap_or((String::new(), raw.clone()))
    };
    // The manifest does not tell which sites are in the rule, so both are compared.
    let own = home.join("own.json");
    if std::fs::read_to_string(&now).ok()? == want && std::fs::read_to_string(&own).unwrap_or_default() == rule {
        return Some(false);
    }
    std::fs::write(&own, rule).ok()?;
    std::fs::write(&now, want).ok()?;
    Some(true)
}

/// The choice of sites changed while Kiosy runs. `true`: the engine has to load the package again.
pub fn refit() -> bool {
    HOME.get().and_then(|h| fit(h)) == Some(true)
}

/// Unpack the package next to the other data. `true`: its content is new, so the engine has to load it again.
pub fn prepare(dir: &Path) -> Option<bool> {
    let (home, new) = (dir.join("pemblokir"), dir.join("pemblokir.baru"));
    let stamp = format!("{:08x}", PACK.iter().fold(0x811c_9dc5u32, |h, b| (h ^ *b as u32).wrapping_mul(0x0100_0193)));
    let fresh = std::fs::read_to_string(home.join("cap")).ok().as_deref() != Some(&stamp);
    if fresh {
        let _ = std::fs::remove_dir_all(&new);
        std::fs::create_dir_all(&new).ok()?;
        let zip = new.join("paket.zip");
        std::fs::write(&zip, PACK).ok()?;
        let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("System32\\tar.exe");
        let run = std::process::Command::new(tar).arg("-xf").arg(&zip).arg("-C").arg(&new).creation_flags(0x0800_0000).status().ok()?;
        std::fs::remove_file(&zip).ok()?;
        if !run.success() {
            return None;
        }
        std::fs::write(new.join("cap"), &stamp).ok()?;
        if home.exists() {
            std::fs::remove_dir_all(&home).ok()?;
        }
        std::fs::rename(&new, &home).ok()?;
    }
    let changed = fit(&home) == Some(true);
    let _ = HOME.set(home);
    Some(fresh || changed)
}

pub fn home() -> Option<&'static PathBuf> {
    HOME.get()
}

fn text(name: &str) -> String {
    HOME.get().and_then(|h| std::fs::read_to_string(h.join(name)).ok()).unwrap_or_default()
}

/// The host itself and the domains above it: `a.b.com`, `b.com`.
fn parents(host: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(host), |h| h.split_once('.').map(|x| x.1)).filter(|h| h.contains('.'))
}

/// The last two labels. Close enough to tell one site from another here.
pub fn base(host: &str) -> &str {
    host.rmatch_indices('.').nth(1).map_or(host, |(i, _)| &host[i + 1..])
}

/// The line whose first field is `key`, in a text sorted by that field.
fn line<'a>(list: &'a str, key: &str) -> Option<&'a str> {
    let b = list.as_bytes();
    let (mut lo, mut hi) = (0, b.len());
    while lo < hi {
        let mid = (lo + hi) / 2;
        let from = b[lo..mid].iter().rposition(|c| *c == b'\n').map_or(lo, |i| lo + i + 1);
        let to = b[mid..hi].iter().position(|c| *c == b'\n').map_or(hi, |i| mid + i);
        let l = &list[from..to];
        match l.split('\t').next().unwrap_or("").cmp(key) {
            std::cmp::Ordering::Equal => return Some(l),
            std::cmp::Ordering::Less => lo = to + 1,
            std::cmp::Ordering::Greater => hi = from,
        }
    }
    None
}

fn listed(list: &str, host: &str) -> bool {
    parents(host).any(|h| line(list, h).is_some())
}

/// For private windows, where the engine runs no extensions: a request from `page` to an ad host of another site.
pub fn is_ad_request(url: &str, page: &str) -> bool {
    static HOSTS: OnceLock<String> = OnceLock::new();
    let (to, from) = (host_of(url).to_ascii_lowercase(), host_of(page));
    base(&to) != base(from) && listed(HOSTS.get_or_init(|| text("hosts.txt")), &to)
}

/// `url`, opened from `page`, is an ad. `asked`: it follows a click, so only pop-up hosts count.
pub fn is_ad_page(url: &str, page: &str, asked: bool) -> bool {
    let (to, from) = (host_of(url).to_ascii_lowercase(), host_of(page));
    !to.is_empty() && !from.is_empty() && base(&to) != base(from) && listed(&text(if asked { "popups.txt" } else { "hosts.txt" }), &to)
}

/// How many of these hosts, asked for by `page`, are ad hosts.
pub fn count_ads(hosts: &[&str], page: &str) -> u64 {
    let (list, from) = (text("hosts.txt"), base(host_of(page)));
    hosts.iter().filter(|h| base(h) != from && listed(&list, h)).count() as u64
}

/// Script that hides the ads of one site, for its pages only.
pub fn hide_script(url: &str) -> Option<String> {
    let host = host_of(url).to_ascii_lowercase();
    if host.is_empty() {
        return None;
    }
    css_script(&text("sites.txt"), &host)
}

fn css_script(list: &str, host: &str) -> Option<String> {
    let mut css: Vec<String> = Vec::new();
    for h in parents(host) {
        let Some(l) = line(list, h) else { continue };
        let mut part = l.split('\t').skip(1).map(|p| p.split('§').filter(|s| !s.is_empty()));
        let (hide, show) = (part.next()?, part.next()?);
        css.extend(hide.map(|s| format!("{s}{{display:none!important}}")));
        css.extend(show.map(|s| format!("{s}{{display:revert!important}}")));
    }
    if css.is_empty() {
        return None;
    }
    let css = serde_json::to_string(&css).ok()?;
    Some(format!(
        "(()=>{{try{{const s=new CSSStyleSheet();for(const r of {css})try{{s.insertRule(r,s.cssRules.length)}}catch(e){{}}document.adoptedStyleSheets=[...document.adoptedStyleSheets,s]}}catch(e){{}}}})()"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_and_parents() {
        let list = "ads.com\nb.net\nz.org\n";
        assert!(listed(list, "ads.com") && listed(list, "x.y.ads.com") && listed(list, "z.org"));
        for n in 1..60 {
            let all: String = (0..n).map(|i| format!("h{i:03}.com\n")).collect();
            assert!((0..n).all(|i| listed(&all, &format!("h{i:03}.com"))) && !listed(&all, "a.com") && !listed(&all, "h0005.com") && !listed(&all, "z.com"));
        }
        assert!(!listed(list, "myads.com") && !listed(list, "com") && !listed(list, "net"));
        assert_eq!((base("a.b.c.com"), base("c.com"), base("localhost")), ("c.com", "c.com", "localhost"));
    }

    #[test]
    fn choice_of_sites() {
        let raw = r#"{"content_scripts":[{"matches":["http://*/*"],"exclude_matches":["*://*.x.com/*"]}],"declarative_net_request":{"rule_resources":[{"id":"ads"}]}}"#;
        let sites = ["a.com".to_string(), "10.0.0.1".into(), "bücher.de".into()];
        assert!(fitted(raw, 0, &sites).is_none() && fitted(raw, 1, &[]).is_none());
        let (rule, m) = fitted(raw, 1, &sites).unwrap();
        assert!(rule.contains(r#""requestDomains":["a.com","10.0.0.1"]"#) && !rule.contains("excluded"));
        assert!(m.contains(r#"["*://*.x.com/*","*://*.a.com/*","*://10.0.0.1/*"]"#) && m.contains("own.json") && m.contains("http://*/*"));
        let (rule, m) = fitted(raw, 2, &sites).unwrap();
        assert!(rule.contains("excludedRequestDomains") && m.contains(r#""matches":["*://*.a.com/*","*://10.0.0.1/*"]"#));
        let (rule, m) = fitted(raw, 2, &[]).unwrap();
        assert!(!rule.contains("Domains") && !m.contains("content_scripts"));
    }

    #[test]
    fn site_rules() {
        let list = "a.com\t.x§#y\t\nb.a.com\t\t.x\n";
        let s = css_script(list, "b.a.com").unwrap();
        assert!(s.contains(".x{display:revert!important}") && s.contains("#y{display:none!important}"));
        assert!(css_script(list, "c.com").is_none());
    }

    #[test]
    fn package_unpacks() {
        let dir = std::env::temp_dir().join(format!("kiosy-blocker-{}", std::process::id()));
        assert_eq!(prepare(&dir), Some(true));
        assert_eq!(prepare(&dir), Some(false));
        assert!(is_ad_page("https://x.doubleclick.net/a", "https://news.com/", false));
        assert!(!is_ad_page("https://news.com/", "https://www.news.com/", false));
        assert!(!is_ad_page("https://github.com/", "https://news.com/", false));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
