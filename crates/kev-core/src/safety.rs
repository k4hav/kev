//! Protection against dangerous sites: phishing and malware lists, warnings for
//! suspicious or unencrypted addresses, and removal of tracking parameters.

use crate::store::{Settings, Store, host_of};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

/// (file name, address, what a listed site is)
const LISTS: [(&str, &str, Threat); 2] = [
    (
        "phishing.txt",
        "https://malware-filter.gitlab.io/malware-filter/phishing-filter-domains.txt",
        Threat::Phishing,
    ),
    (
        "malware.txt",
        "https://malware-filter.gitlab.io/malware-filter/urlhaus-filter-domains.txt",
        Threat::Malware,
    ),
];
/// Phishing sites are short-lived, so the lists are refreshed often.
const MAX_AGE: Duration = Duration::from_secs(12 * 60 * 60);

const TRACKERS: [&str; 7] = [
    "fbclid", "gclid", "dclid", "msclkid", "mc_eid", "igshid", "yclid",
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Threat {
    Phishing,
    Malware,
    Lookalike,
    Insecure,
}

impl Threat {
    pub fn id(self) -> &'static str {
        match self {
            Threat::Phishing => "phishing",
            Threat::Malware => "malware",
            Threat::Lookalike => "lookalike",
            Threat::Insecure => "insecure",
        }
    }
}

pub enum Verdict {
    Allow,
    /// Load this cleaner address instead.
    Redirect(String),
    /// Load this warning page instead.
    Block(String),
}

#[derive(Clone, Default)]
pub struct Guard {
    sites: Arc<Mutex<HashMap<String, Threat>>>,
    /// Sites the user chose to visit anyway, until Kev is closed.
    allowed: Arc<Mutex<HashSet<String>>>,
}

impl Guard {
    /// Loads the saved lists and downloads old ones, without blocking the window.
    pub fn start(store: &Store) -> Self {
        let guard = Guard::default();
        let (sites, dir) = (guard.sites.clone(), store.data_dir().join("safety"));
        std::thread::spawn(move || {
            load(&dir, &sites);
            if download(&dir) {
                load(&dir, &sites);
            }
        });
        guard
    }

    pub fn allow(&self, host: &str) {
        if let Ok(mut allowed) = self.allowed.lock() {
            allowed.insert(host.to_lowercase());
        }
    }

    /// Looks at an address before (or as soon as) it is opened.
    pub fn check(&self, url: &str, settings: &Settings) -> Verdict {
        let host = host_of(url).to_lowercase();
        if host.is_empty() {
            return Verdict::Allow;
        }
        let name = host
            .split(':')
            .next()
            .unwrap_or_default()
            .trim_end_matches('.');
        if !self.allowed.lock().is_ok_and(|a| a.contains(&host))
            && let Some(threat) = self.threat(url, name, settings)
        {
            let page = format!("kev://blocked?why={}&url={}", threat.id(), encode(url));
            return Verdict::Block(page);
        }
        if settings.clean_links
            && let Some(clean) = clean_url(url)
        {
            return Verdict::Redirect(clean);
        }
        Verdict::Allow
    }

    fn threat(&self, url: &str, name: &str, settings: &Settings) -> Option<Threat> {
        if settings.safe_browsing {
            if let Ok(sites) = self.sites.lock() {
                // The site itself, then every parent domain: a.b.com, b.com
                let mut part = name;
                while part.contains('.') {
                    if let Some(threat) = sites.get(part) {
                        return Some(*threat);
                    }
                    part = part.split_once('.').map_or("", |(_, rest)| rest);
                }
            }
            // Letters from other alphabets can imitate a well-known name, and
            // "https://google.com@evil.com" really opens evil.com
            let authority = url.split("://").nth(1).unwrap_or_default();
            let authority = authority.split(['/', '?', '#']).next().unwrap_or_default();
            if authority.contains('@') || name.split('.').any(|l| l.starts_with("xn--")) {
                return Some(Threat::Lookalike);
            }
        }
        let local = name == "localhost"
            // Onion services are encrypted by Tor itself
            || name.ends_with(".onion")
            || name
                .parse::<std::net::Ipv4Addr>()
                .is_ok_and(|ip| ip.is_private() || ip.is_loopback());
        (settings.https_only && url.starts_with("http://") && !local).then_some(Threat::Insecure)
    }
}

/// Link wrappers that note your click before sending you on: (start, parameter).
const BOUNCES: [(&str, &str); 8] = [
    ("https://www.google.com/url?", "q"),
    ("https://www.google.com/url?", "url"),
    ("https://l.facebook.com/l.php?", "u"),
    ("https://lm.facebook.com/l.php?", "u"),
    ("https://l.instagram.com/?", "u"),
    ("https://out.reddit.com/", "url"),
    ("https://www.youtube.com/redirect?", "q"),
    ("https://duckduckgo.com/l/?", "uddg"),
];

/// The page a link wrapper points to.
fn bounce_target(url: &str) -> Option<String> {
    BOUNCES
        .iter()
        .filter(|(start, _)| url.starts_with(start))
        .find_map(|(_, name)| {
            let query = url.split_once('?')?.1.split('#').next()?;
            let target = query
                .split('&')
                .filter_map(|pair| pair.split_once('='))
                .find_map(|(key, value)| (key == *name).then(|| decode(value)))?;
            (target.starts_with("https://") || target.starts_with("http://")).then_some(target)
        })
}

/// Returns a more private address for `url`, if there is one: tracking
/// parameters removed, or a link wrapper skipped.
pub fn clean_url(url: &str) -> Option<String> {
    if let Some(target) = bounce_target(url) {
        return Some(strip_trackers(&target).unwrap_or(target));
    }
    strip_trackers(url)
}

fn strip_trackers(url: &str) -> Option<String> {
    let (rest, fragment) = match url.split_once('#') {
        Some((rest, fragment)) => (rest, Some(fragment)),
        None => (url, None),
    };
    let (base, query) = rest.split_once('?')?;
    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| {
            let key = pair.split('=').next().unwrap_or_default();
            !(key.starts_with("utm_") || TRACKERS.contains(&key))
        })
        .collect();
    if kept.len() == query.split('&').count() {
        return None;
    }
    let mut clean = base.to_string();
    if !kept.is_empty() {
        clean = format!("{clean}?{}", kept.join("&"));
    }
    if let Some(fragment) = fragment {
        clean = format!("{clean}#{fragment}");
    }
    Some(clean)
}

/// Percent-encoding, so that an address can be carried inside another address.
pub fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

pub fn decode(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.as_bytes();
    while let Some((&first, tail)) = rest.split_first() {
        let hex = tail.get(..2).and_then(|h| std::str::from_utf8(h).ok());
        match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(byte) if first == b'%' => {
                bytes.push(byte);
                rest = &tail[2..];
            }
            _ => {
                bytes.push(first);
                rest = tail;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn load(dir: &Path, sites: &Mutex<HashMap<String, Threat>>) {
    let mut found = HashMap::new();
    for (name, _, threat) in LISTS {
        let text = std::fs::read_to_string(dir.join(name)).unwrap_or_default();
        for line in text.lines().map(str::trim) {
            if !line.is_empty() && !line.starts_with(['#', '!']) {
                found.insert(line.to_lowercase(), threat);
            }
        }
    }
    if let Ok(mut sites) = sites.lock() {
        *sites = found;
    }
}

/// Uses the system `curl`. Returns true if any list was replaced.
fn download(dir: &PathBuf) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let mut changed = false;
    for (name, url, _) in LISTS {
        let path = dir.join(name);
        let recent = std::fs::metadata(&path)
            .and_then(|data| data.modified())
            .is_ok_and(|time| {
                SystemTime::now()
                    .duration_since(time)
                    .is_ok_and(|age| age < MAX_AGE)
            });
        if recent {
            continue;
        }
        let part = path.with_extension("part");
        let ok = crate::net::curl()
            .args([
                "--fail",
                "--silent",
                "--location",
                "--max-time",
                "60",
                "--output",
            ])
            .arg(&part)
            .arg(url)
            .status()
            .is_ok_and(|status| status.success());
        if ok && std::fs::rename(&part, &path).is_ok() {
            changed = true;
        } else {
            eprintln!("kev: could not download {url}");
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocked(guard: &Guard, url: &str, why: &str) -> bool {
        matches!(guard.check(url, &Settings::default()),
            Verdict::Block(page) if page.contains(&format!("why={why}&")))
    }

    #[test]
    fn listed_sites_and_their_subdomains_are_blocked() {
        let guard = Guard::default();
        guard
            .sites
            .lock()
            .unwrap()
            .insert("bad.example".into(), Threat::Phishing);
        assert!(blocked(&guard, "https://bad.example/login", "phishing"));
        assert!(blocked(&guard, "https://a.BAD.example:443/", "phishing"));
        assert!(!blocked(&guard, "https://notbad.example/", "phishing"));
        guard.allow("bad.example");
        assert!(!blocked(&guard, "https://bad.example/login", "phishing"));
    }

    #[test]
    fn suspicious_addresses_are_blocked() {
        let guard = Guard::default();
        assert!(blocked(
            &guard,
            "https://google.com@evil.example/",
            "lookalike"
        ));
        assert!(blocked(&guard, "https://xn--pple-43d.com/", "lookalike"));
        assert!(blocked(&guard, "http://example.com/", "insecure"));
        assert!(!blocked(&guard, "http://192.168.1.1/", "insecure"));
    }

    #[test]
    fn link_wrappers_are_skipped() {
        assert_eq!(
            clean_url(
                "https://l.facebook.com/l.php?u=https%3A%2F%2Fa.com%2Fx%3Futm_source%3Df&h=1"
            )
            .as_deref(),
            Some("https://a.com/x")
        );
        assert_eq!(
            clean_url("https://www.google.com/url?q=javascript%3A1"),
            None
        );
    }

    #[test]
    fn tracking_parameters_are_removed() {
        assert_eq!(
            clean_url("https://a.com/p?id=1&utm_source=x&fbclid=y#top").as_deref(),
            Some("https://a.com/p?id=1#top")
        );
        assert_eq!(clean_url("https://a.com/p?id=1"), None);
        assert_eq!(
            decode(&encode("https://a.com/?q=a b")),
            "https://a.com/?q=a b"
        );
    }
}
