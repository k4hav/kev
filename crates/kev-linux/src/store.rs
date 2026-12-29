//! Small text files for bookmarks, history and ad blocker settings.

use gtk::glib;
use std::{fs, path::PathBuf};

const HISTORY_LIMIT: usize = 2000;

#[derive(Clone)]
pub struct Page {
    pub url: String,
    pub title: String,
}

pub fn config_dir() -> PathBuf {
    glib::user_config_dir().join("kev")
}

pub fn data_dir() -> PathBuf {
    glib::user_data_dir().join("kev")
}

fn read_pages(path: PathBuf) -> Vec<Page> {
    let text = fs::read_to_string(path).unwrap_or_default();
    text.lines()
        .filter_map(|line| line.split_once('\t'))
        .map(|(url, title)| Page {
            url: url.into(),
            title: title.into(),
        })
        .collect()
}

fn write(path: PathBuf, text: String) {
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Err(error) = fs::write(&path, text) {
        eprintln!("kev: cannot save {}: {error}", path.display());
    }
}

fn write_pages(path: PathBuf, pages: &[Page]) {
    let clean = |text: &str| text.replace(['\t', '\n', '\r'], " ");
    let text = pages
        .iter()
        .map(|p| format!("{}\t{}\n", clean(&p.url), clean(&p.title)))
        .collect();
    write(path, text);
}

pub fn bookmarks() -> Vec<Page> {
    read_pages(config_dir().join("bookmarks.tsv"))
}

pub fn is_bookmarked(url: &str) -> bool {
    bookmarks().iter().any(|p| p.url == url)
}

pub fn toggle_bookmark(url: &str, title: &str) {
    let mut pages = bookmarks();
    if pages.iter().any(|p| p.url == url) {
        pages.retain(|p| p.url != url);
    } else {
        pages.push(Page {
            url: url.into(),
            title: title.into(),
        });
    }
    write_pages(config_dir().join("bookmarks.tsv"), &pages);
}

/// Newest first.
pub fn history() -> Vec<Page> {
    read_pages(data_dir().join("history.tsv"))
}

pub fn add_history(url: &str, title: &str) {
    if !url.starts_with("http") {
        return;
    }
    let mut pages = history();
    pages.retain(|p| p.url != url);
    pages.insert(
        0,
        Page {
            url: url.into(),
            title: title.into(),
        },
    );
    pages.truncate(HISTORY_LIMIT);
    write_pages(data_dir().join("history.tsv"), &pages);
}

pub fn clear_history() {
    write_pages(data_dir().join("history.tsv"), &[]);
}

/// The ad blocker is on unless the user turned it off.
pub fn blocker_on() -> bool {
    !config_dir().join("adblock-off").exists()
}

pub fn set_blocker_on(on: bool) {
    let path = config_dir().join("adblock-off");
    if on {
        let _ = fs::remove_file(path);
    } else {
        write(path, String::new());
    }
}

/// Sites where the user allowed ads.
pub fn site_allowed(host: &str) -> bool {
    let text = fs::read_to_string(config_dir().join("allowed.txt")).unwrap_or_default();
    text.lines().any(|line| line == host)
}

pub fn set_site_allowed(host: &str, allowed: bool) {
    let path = config_dir().join("allowed.txt");
    let text = fs::read_to_string(&path).unwrap_or_default();
    let mut hosts: Vec<&str> = text.lines().filter(|line| *line != host).collect();
    if allowed {
        hosts.push(host);
    }
    write(path, hosts.iter().map(|h| format!("{h}\n")).collect());
}

/// "https://www.example.com/page" -> "www.example.com". Empty for other addresses.
pub fn host_of(url: &str) -> &str {
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return "";
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    authority.rsplit('@').next().unwrap_or_default()
}
