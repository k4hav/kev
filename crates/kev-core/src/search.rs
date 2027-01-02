//! Search over things already on this computer. Nothing is sent anywhere.

use crate::store::Store;
use std::{
    collections::HashSet,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant, SystemTime},
};

const PER_GROUP: usize = 15;
const FILE_TIME_LIMIT: Duration = Duration::from_secs(8);
/// Reading text from images is slow, so only a few new ones are read per search.
const NEW_OCR_PER_SEARCH: usize = 20;
const TEXT_KINDS: [&str; 16] = [
    "txt", "md", "rs", "py", "c", "cpp", "h", "js", "ts", "html", "css", "toml", "json", "sh",
    "lua", "conf",
];
/// Lines of terminal history that look like they hold a secret are never shown.
const SECRETS: [&str; 6] = ["password", "passwd", "token", "secret", "api_key", "apikey"];

pub struct Hit {
    pub title: String,
    pub detail: String,
    /// A file path or web address. None when there is nothing to open.
    pub target: Option<String>,
}

fn matches(text: &str, words: &[String]) -> bool {
    let text = text.to_lowercase();
    words.iter().all(|word| text.contains(word))
}

fn web_hit(url: &str, title: &str) -> Hit {
    Hit {
        title: if title.is_empty() { url } else { title }.into(),
        detail: url.into(),
        target: Some(url.into()),
    }
}

fn file_hit(path: &Path, detail: String) -> Hit {
    Hit {
        title: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        detail,
        target: path.to_str().map(String::from),
    }
}

/// Results in groups: (heading, hits). Slow, so call it away from the UI thread.
pub fn search(store: &Store, query: &str) -> Vec<(&'static str, Vec<Hit>)> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    // Windows names the home folder differently
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    let Some(home) = home.map(PathBuf::from) else {
        return Vec::new();
    };
    if words.is_empty() {
        return Vec::new();
    }
    let settings = store.settings();
    let (files, shots) = files(store, &home, &words, settings.search_images);
    vec![
        ("Files", files),
        ("Screenshots and images", shots),
        (
            "Terminal commands",
            if settings.search_commands {
                commands(&home, &words)
            } else {
                Vec::new()
            },
        ),
        (
            "Browser history",
            browsing(store, &home, &words, settings.search_browsers),
        ),
    ]
}

fn commands(home: &Path, words: &[String]) -> Vec<Hit> {
    let mut seen = HashSet::new();
    let mut hits = Vec::new();
    for file in [
        ".bash_history",
        ".zsh_history",
        ".local/share/fish/fish_history",
        // PowerShell
        "AppData/Roaming/Microsoft/Windows/PowerShell/PSReadLine/ConsoleHost_history.txt",
    ] {
        let bytes = fs::read(home.join(file)).unwrap_or_default();
        for line in String::from_utf8_lossy(&bytes).lines().rev() {
            let command = if let Some(fish) = line.strip_prefix("- cmd: ") {
                fish
            } else if file.ends_with("fish_history") {
                continue;
            } else {
                // zsh may add ": time:0;" in front
                match line.strip_prefix(": ") {
                    Some(rest) => rest.split_once(';').map_or(line, |(_, c)| c),
                    None => line,
                }
            };
            let lower = command.to_lowercase();
            if hits.len() < PER_GROUP
                && matches(command, words)
                && !SECRETS.iter().any(|s| lower.contains(s))
                && seen.insert(command.to_string())
            {
                hits.push(Hit {
                    title: command.into(),
                    detail: file.into(),
                    target: None,
                });
            }
        }
    }
    hits
}

/// Chromium-based browsers, relative to a config folder.
const CHROMIUM: [(&str, &str); 7] = [
    ("Brave", "BraveSoftware/Brave-Browser"),
    ("Chrome", "google-chrome"),
    ("Chromium", "chromium"),
    ("Edge", "microsoft-edge"),
    ("Vivaldi", "vivaldi"),
    ("Opera", "opera"),
    ("Thorium", "thorium"),
];

/// Firefox-based browsers, relative to the home folder.
const FIREFOX: [(&str, &str); 9] = [
    ("Firefox", ".mozilla/firefox"),
    ("Firefox", ".config/mozilla/firefox"),
    ("Firefox", "snap/firefox/common/.mozilla/firefox"),
    ("LibreWolf", ".librewolf"),
    ("Zen", ".zen"),
    ("Floorp", ".floorp"),
    ("Waterfox", ".waterfox"),
    ("Firefox", "AppData/Roaming/Mozilla/Firefox/Profiles"),
    ("Firefox", "Library/Application Support/Firefox/Profiles"),
];

// Both give: seconds since 1970, address, title
const CHROMIUM_QUERY: &str = "select last_visit_time / 1000000 - 11644473600, url, \
     replace(replace(title, char(9), ' '), char(10), ' ') from urls \
     order by last_visit_time desc limit 20000";
const FIREFOX_QUERY: &str = "select last_visit_date / 1000000, url, \
     replace(replace(coalesce(title, ''), char(9), ' '), char(10), ' ') from moz_places \
     where last_visit_date is not null order by last_visit_date desc limit 20000";

struct Visit {
    time: i64,
    url: String,
    title: String,
    browser: &'static str,
}

fn folders(path: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(path).into_iter().flatten().flatten();
    entries.map(|e| e.path()).filter(|p| p.is_dir()).collect()
}

/// Where Chromium-based browsers keep their profiles on Windows and macOS,
/// relative to the home folder.
const CHROMIUM_ELSEWHERE: [(&str, &str); 12] = [
    (
        "Brave",
        "AppData/Local/BraveSoftware/Brave-Browser/User Data",
    ),
    ("Chrome", "AppData/Local/Google/Chrome/User Data"),
    ("Chromium", "AppData/Local/Chromium/User Data"),
    ("Edge", "AppData/Local/Microsoft/Edge/User Data"),
    ("Vivaldi", "AppData/Local/Vivaldi/User Data"),
    ("Opera", "AppData/Roaming/Opera Software/Opera Stable"),
    (
        "Brave",
        "Library/Application Support/BraveSoftware/Brave-Browser",
    ),
    ("Chrome", "Library/Application Support/Google/Chrome"),
    ("Chromium", "Library/Application Support/Chromium"),
    ("Edge", "Library/Application Support/Microsoft Edge"),
    ("Vivaldi", "Library/Application Support/Vivaldi"),
    (
        "Opera",
        "Library/Application Support/com.operasoftware.Opera",
    ),
];

/// Every history database of every profile: (browser, file, query).
fn history_files(home: &Path) -> Vec<(&'static str, PathBuf, &'static str)> {
    // Normal installs, then Flatpak ones, which have a home of their own
    let apps = folders(&home.join(".var/app"));
    let mut configs = vec![home.join(".config"), home.join("snap/chromium/common")];
    configs.extend(apps.iter().map(|app| app.join("config")));
    let mut found = Vec::new();
    let linux = configs.iter().flat_map(|config| {
        CHROMIUM
            .iter()
            .map(move |(browser, place)| (*browser, config.join(place)))
    });
    let elsewhere = CHROMIUM_ELSEWHERE
        .iter()
        .map(|(browser, place)| (*browser, home.join(place)));
    for (browser, root) in linux.chain(elsewhere) {
        for profile in folders(&root).into_iter().chain([root.clone()]) {
            let file = profile.join("History");
            if file.is_file() {
                found.push((browser, file, CHROMIUM_QUERY));
            }
        }
    }
    for base in std::iter::once(home.to_path_buf()).chain(apps) {
        for (browser, place) in FIREFOX {
            for profile in folders(&base.join(place)) {
                let file = profile.join("places.sqlite");
                if file.is_file() {
                    found.push((browser, file, FIREFOX_QUERY));
                }
            }
        }
    }
    found
}

/// Reads a database with the sqlite3 tool, from a copy: a running browser locks its own.
fn read_history(copy: &Path, browser: &'static str, file: &Path, query: &str) -> Vec<Visit> {
    // Recent visits may still be in the "-wal" file next to the database
    let beside = |path: &Path| {
        let mut name = path.as_os_str().to_owned();
        name.push("-wal");
        PathBuf::from(name)
    };
    if fs::copy(file, copy).is_err() {
        return Vec::new();
    }
    let _ = fs::copy(beside(file), beside(copy));
    let output = Command::new("sqlite3")
        .args(["-separator", "\t"])
        .arg(copy)
        .arg(query)
        .output();
    for used in [copy.to_path_buf(), beside(copy)] {
        let _ = fs::remove_file(used);
    }
    let Ok(output) = output else {
        return Vec::new();
    };
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let mut fields = line.splitn(3, '\t');
            Some(Visit {
                time: fields.next()?.parse().ok()?,
                url: fields.next()?.into(),
                title: fields.next()?.into(),
                browser,
            })
        })
        .collect()
}

/// kev's own history, then that of the other browsers, newest first.
fn browsing(store: &Store, home: &Path, words: &[String], others_too: bool) -> Vec<Hit> {
    let mut visits: Vec<Visit> = store
        .history()
        .into_iter()
        .map(|p| Visit {
            time: 0,
            url: p.url,
            title: p.title,
            browser: "Kev",
        })
        .collect();
    let own = visits.len();
    if others_too {
        let copy = store.data_dir().join("other-history.tmp");
        for (browser, file, query) in history_files(home) {
            visits.extend(read_history(&copy, browser, &file, query));
        }
        visits[own..].sort_by_key(|visit| std::cmp::Reverse(visit.time));
    }
    let mut seen = HashSet::new();
    visits
        .iter()
        .filter(|visit| {
            let web = visit.url.starts_with("http");
            web && matches(&format!("{} {}", visit.title, visit.url), words)
                && seen.insert(visit.url.clone())
        })
        // Room for more than one browser
        .take(PER_GROUP * 2)
        .map(|visit| {
            let mut hit = web_hit(&visit.url, &visit.title);
            hit.detail = format!("{}  ·  {}", visit.browser, visit.url);
            hit
        })
        .collect()
}

/// Walks the home folder (hidden folders are skipped).
fn files(store: &Store, home: &Path, words: &[String], images_too: bool) -> (Vec<Hit>, Vec<Hit>) {
    let start = Instant::now();
    let (mut found, mut images) = (Vec::new(), Vec::new());
    let mut folders = vec![home.to_path_buf()];
    let mut next = 0;
    // Breadth first, so files near the top are found before the time runs out
    while next < folders.len() && start.elapsed() < FILE_TIME_LIMIT {
        let entries = fs::read_dir(&folders[next]);
        next += 1;
        for entry in entries.into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if name.starts_with('.') || name == "target" || name == "node_modules" {
                continue;
            }
            let path = entry.path();
            if kind.is_dir() {
                folders.push(path);
                continue;
            }
            if !kind.is_file() {
                continue;
            }
            let ext = path
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            if matches!(ext.as_str(), "png" | "jpg" | "jpeg") {
                images.push(path.clone());
            }
            if found.len() >= PER_GROUP {
                continue;
            }
            let shown = path.to_string_lossy().into_owned();
            if matches(&name, words) {
                found.push(file_hit(&path, shown));
            } else if TEXT_KINDS.contains(&ext.as_str())
                && entry.metadata().is_ok_and(|m| m.len() < 500_000)
                && let Ok(text) = fs::read_to_string(&path)
                && matches(&text, words)
            {
                let line = text.lines().find(|l| l.to_lowercase().contains(&words[0]));
                let line: String = line.unwrap_or_default().trim().chars().take(120).collect();
                found.push(file_hit(&path, format!("{line}  ({shown})")));
            }
        }
    }
    if !images_too {
        images.clear();
    }
    (found, screenshots(store, images, words))
}

/// Matches image names, and the text inside screenshots (needs tesseract).
fn screenshots(store: &Store, mut images: Vec<PathBuf>, words: &[String]) -> Vec<Hit> {
    let cache = store.data_dir().join("ocr");
    let _ = fs::create_dir_all(&cache);
    let changed = |p: &PathBuf| {
        fs::metadata(p)
            .and_then(|m| m.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH)
    };
    images.sort_by_cached_key(|p| std::cmp::Reverse(changed(p)));
    let mut budget = NEW_OCR_PER_SEARCH;
    let mut hits = Vec::new();
    for path in images {
        let shown = path.to_string_lossy().into_owned();
        let mut text = String::new();
        if shown.to_lowercase().contains("screenshot") {
            let mut key = DefaultHasher::new();
            (&path, changed(&path)).hash(&mut key);
            let saved = cache.join(format!("{:x}.txt", key.finish()));
            if let Ok(old) = fs::read_to_string(&saved) {
                text = old;
            } else if budget > 0 {
                budget -= 1;
                let output = Command::new("tesseract").arg(&path).arg("stdout").output();
                if let Ok(output) = output
                    && output.status.success()
                {
                    text = String::from_utf8_lossy(&output.stdout).into_owned();
                    let _ = fs::write(saved, &text);
                }
            }
        }
        if hits.len() < PER_GROUP && matches(&format!("{shown} {text}"), words) {
            hits.push(file_hit(&path, shown));
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    #[test]
    fn history_of_other_browsers_is_found() {
        let home = std::env::temp_dir().join(format!("kev-history-{}", std::process::id()));
        for file in [
            ".config/google-chrome/Profile 1/History",
            ".config/opera/History",
            ".var/app/com.brave.Browser/config/BraveSoftware/Brave-Browser/Default/History",
            ".mozilla/firefox/abc.default/places.sqlite",
        ] {
            let file = home.join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "").unwrap();
        }
        let mut found: Vec<&str> = super::history_files(&home).iter().map(|f| f.0).collect();
        found.sort_unstable();
        assert_eq!(found, ["Brave", "Chrome", "Firefox", "Opera"]);
        std::fs::remove_dir_all(home).unwrap();
    }
}
