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
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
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
            browsing(store, &home, &words, settings.search_brave),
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

/// kev's own history, then Brave's (read with the sqlite3 tool, from a copy).
fn browsing(store: &Store, home: &Path, words: &[String], brave_too: bool) -> Vec<Hit> {
    let mut pages: Vec<(String, String)> = store
        .history()
        .into_iter()
        .map(|p| (p.url, p.title))
        .collect();
    let brave = home.join(".config/BraveSoftware/Brave-Browser/Default/History");
    let copy = store.data_dir().join("brave-history.tmp");
    if brave_too && fs::copy(brave, &copy).is_ok() {
        let output = Command::new("sqlite3")
            .args(["-separator", "\t"])
            .arg(&copy)
            .arg("select url, title from urls order by last_visit_time desc limit 20000")
            .output();
        if let Ok(output) = output {
            let text = String::from_utf8_lossy(&output.stdout);
            pages.extend(
                text.lines()
                    .filter_map(|line| line.split_once('\t'))
                    .map(|(url, title)| (url.to_string(), title.to_string())),
            );
        }
        let _ = fs::remove_file(copy);
    }
    let mut seen = HashSet::new();
    pages
        .iter()
        .filter(|(url, title)| {
            matches(&format!("{title} {url}"), words) && seen.insert(url.clone())
        })
        .take(PER_GROUP)
        .map(|(url, title)| web_hit(url, title))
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
