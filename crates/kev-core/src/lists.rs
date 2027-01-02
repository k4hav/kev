//! The filter lists every platform's blocker is built from.

use crate::store::Settings;
use adblock::lists::{FilterSet, ParseOptions};
use std::{
    path::Path,
    time::{Duration, SystemTime},
};

const LISTS: [(&str, &str); 2] = [
    ("easylist.txt", "https://easylist.to/easylist/easylist.txt"),
    (
        "easyprivacy.txt",
        "https://easylist.to/easylist/easyprivacy.txt",
    ),
];
/// Used when cookie pop-ups are to be hidden.
const COOKIE_LIST: (&str, &str) = (
    "cookies.txt",
    "https://secure.fanboy.co.nz/fanboy-cookiemonster.txt",
);
/// Which optional rules to build.
const COOKIES: u8 = 1;
const EXTRA_RULES: [(u8, &str); 2] = [
    (2, "*$script,third-party"),
    (4, "*$subdocument,third-party"),
];
/// Lists older than this are downloaded again.
const MAX_AGE: Duration = Duration::from_secs(4 * 24 * 60 * 60);

/// Always blocked, even before the lists are downloaded.
const BUILT_IN: &str = "||doubleclick.net^\n||googlesyndication.com^\n||googleadservices.com^\n\
||adservice.google.com^\n||google-analytics.com^\n||adnxs.com^\n||taboola.com^\n||outbrain.com^\n";

/// WebKit refuses a filter with more than 150,000 rules, so large lists are split.
#[cfg(not(windows))]
const RULES_PER_FILTER: usize = 140_000;

/// The optional rules these settings ask for.
pub fn options(settings: &Settings) -> u8 {
    u8::from(settings.cookie_popups) * COOKIES
        + u8::from(settings.block_3p_scripts) * 2
        + u8::from(settings.block_3p_frames) * 4
}

/// Downloads old or missing lists with the system `curl` into `dir/lists`.
/// Returns true if any list was replaced.
pub fn download(dir: &Path, force: bool, wanted: u8) -> bool {
    let dir = dir.join("lists");
    if std::fs::create_dir_all(&dir).is_err() {
        return false;
    }
    let mut changed = false;
    let cookies = (wanted & COOKIES != 0).then_some(COOKIE_LIST);
    for (name, url) in LISTS.into_iter().chain(cookies) {
        let path = dir.join(name);
        if !force && is_recent(&path) {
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

fn is_recent(path: &Path) -> bool {
    let modified = std::fs::metadata(path).and_then(|data| data.modified());
    modified.is_ok_and(|time| {
        SystemTime::now()
            .duration_since(time)
            .is_ok_and(|age| age < MAX_AGE)
    })
}

/// Every rule that applies: the downloaded lists, the user's filters.txt and the extras.
pub fn filter_set(dir: &Path, wanted: u8, debug: bool) -> FilterSet {
    let mut set = FilterSet::new(debug);
    set.add_filter_list(BUILT_IN, ParseOptions::default());
    let cookies = (wanted & COOKIES != 0).then_some(COOKIE_LIST);
    let lists = LISTS.into_iter().chain(cookies);
    let downloaded = lists.map(|(name, _)| dir.join("lists").join(name));
    for path in downloaded.chain([dir.join("filters.txt")]) {
        if let Ok(text) = std::fs::read_to_string(path) {
            set.add_filter_list(&text, ParseOptions::default());
        }
    }
    for (bit, rule) in EXTRA_RULES {
        if wanted & bit != 0 {
            set.add_filter_list(rule, ParseOptions::default());
        }
    }
    set
}

/// A style sheet that hides the cookie banners named for every site.
pub fn cookie_banner_css(dir: &Path, wanted: u8) -> String {
    if wanted & COOKIES == 0 {
        return String::new();
    }
    let text = std::fs::read_to_string(dir.join("lists").join(COOKIE_LIST.0)).unwrap_or_default();
    let selectors: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("##"))
        // Rules that need a script, and anything that could end the style sheet
        .filter(|rule| !rule.starts_with('+') && !rule.contains([':', '{', '}', '<']))
        .collect();
    // In groups, so that one selector an engine dislikes only loses its own group
    selectors
        .chunks(20)
        .map(|group| format!("{}{{display:none!important}}", group.join(",")))
        .collect()
}

/// All rules in the WebKit content-blocking format (Linux and macOS), split into
/// parts. Also returns the rule count.
#[cfg(not(target_os = "windows"))]
pub fn content_rules(dir: &Path, wanted: u8) -> Option<(Vec<String>, usize)> {
    let (rules, _) = filter_set(dir, wanted, true).into_content_blocking().ok()?;

    // An exception rule only works inside its own filter, so every part gets all of them
    let mut seen = std::collections::HashSet::new();
    let (mut blocks, mut exceptions) = (Vec::new(), Vec::new());
    for rule in rules {
        let rule = serde_json::to_value(rule).ok()?;
        let exception = rule["action"]["type"] == "ignore-previous-rules";
        let json = rule.to_string();
        if seen.insert(json.clone()) {
            if exception {
                exceptions.push(json);
            } else {
                blocks.push(json);
            }
        }
    }
    let room = RULES_PER_FILTER
        .checked_sub(exceptions.len())
        .filter(|room| *room > 0)?;
    let parts = blocks
        .chunks(room)
        .map(|chunk| {
            let all: Vec<&str> = chunk
                .iter()
                .chain(&exceptions)
                .map(String::as_str)
                .collect();
            format!("[{}]", all.join(","))
        })
        .collect();
    Some((parts, blocks.len() + exceptions.len()))
}
