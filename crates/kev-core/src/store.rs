//! Settings, bookmarks, history and open tabs, kept in small text files.

use std::{fs, path::PathBuf};

const HISTORY_LIMIT: usize = 2000;

/// (id, name, address that the query is added to)
pub const SEARCH_ENGINES: [(&str, &str, &str); 5] = [
    ("duckduckgo", "DuckDuckGo", "https://duckduckgo.com/?q="),
    ("google", "Google", "https://www.google.com/search?q="),
    ("brave", "Brave", "https://search.brave.com/search?q="),
    ("bing", "Bing", "https://www.bing.com/search?q="),
    (
        "startpage",
        "Startpage",
        "https://www.startpage.com/sp/search?query=",
    ),
];

/// Material 3 accent colors.
#[derive(Clone, Copy)]
pub struct Accent {
    pub id: &'static str,
    pub primary: &'static str,
    pub on_primary: &'static str,
    pub container: &'static str,
}

const fn accent(
    id: &'static str,
    primary: &'static str,
    on_primary: &'static str,
    container: &'static str,
) -> Accent {
    Accent {
        id,
        primary,
        on_primary,
        container,
    }
}

pub const ACCENTS: [Accent; 5] = [
    accent("purple", "#d0bcff", "#381e72", "#4f378b"),
    accent("blue", "#a8c7fa", "#062e6f", "#0842a0"),
    accent("green", "#9cd67d", "#0f3900", "#215106"),
    accent("orange", "#ffb77c", "#4d2700", "#6d3900"),
    accent("pink", "#ffb0c8", "#5e1133", "#7b2949"),
];

#[derive(Clone)]
pub struct Settings {
    pub search: String,
    pub accent: String,
    pub bookmarks_bar: bool,
    pub restore_tabs: bool,
    pub adblock: bool,
    pub memory_saver: bool,
    pub safe_browsing: bool,
    pub https_only: bool,
    /// True means they are blocked.
    pub third_party_cookies: bool,
    pub clean_links: bool,
    /// What is behind the new tab page: "shapes", "plain" or "picture".
    pub background: String,
    /// What the computer search looks at, besides files.
    pub search_commands: bool,
    /// Include other browsers' history in the computer search.
    pub search_browsers: bool,
    pub cookie_popups: bool,
    /// Keep history, cookies and site data in memory only.
    pub forget_on_close: bool,
    pub search_images: bool,
    pub hardware_acceleration: bool,
    /// Draws video the simple way, for drivers where it stops playing.
    pub video_compat: bool,
    pub fingerprint_protection: bool,
    /// Video calls. Off by default, because it can reveal your real address.
    pub webrtc: bool,
    /// For example "socks5://127.0.0.1:9050". Empty means the system's setting.
    pub proxy: String,
    /// Everything through Tor, nothing kept on disk. Applies from the next start.
    pub tor: bool,
    /// Tells sites the time zone is UTC and the language is English. Off by
    /// default: YouTube can stop playing after about a minute with it on.
    pub standard_locale: bool,
    pub block_javascript: bool,
    pub block_webgl: bool,
    pub block_webaudio: bool,
    pub block_autoplay: bool,
    pub block_popups: bool,
    pub block_location: bool,
    pub block_camera: bool,
    pub block_notifications: bool,
    pub block_pings: bool,
    pub block_storage: bool,
    pub block_3p_scripts: bool,
    pub block_3p_frames: bool,
    pub save_history: bool,
    pub remember_logins: bool,
    pub clear_downloads_on_close: bool,
    pub onboarded: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            search: "duckduckgo".into(),
            accent: "purple".into(),
            bookmarks_bar: true,
            restore_tabs: false,
            adblock: true,
            memory_saver: true,
            safe_browsing: true,
            https_only: true,
            third_party_cookies: true,
            clean_links: true,
            background: "shapes".into(),
            search_commands: true,
            search_browsers: true,
            cookie_popups: true,
            forget_on_close: false,
            search_images: true,
            hardware_acceleration: true,
            video_compat: false,
            fingerprint_protection: true,
            webrtc: false,
            proxy: String::new(),
            tor: false,
            standard_locale: false,
            block_javascript: false,
            block_webgl: false,
            block_webaudio: false,
            block_autoplay: false,
            block_popups: true,
            block_location: false,
            block_camera: false,
            block_notifications: false,
            block_pings: true,
            block_storage: false,
            block_3p_scripts: false,
            block_3p_frames: false,
            save_history: true,
            remember_logins: true,
            clear_downloads_on_close: false,
            onboarded: false,
        }
    }
}

impl Settings {
    pub fn search_url(&self) -> &'static str {
        let found = SEARCH_ENGINES.iter().find(|(id, ..)| *id == self.search);
        found.unwrap_or(&SEARCH_ENGINES[0]).2
    }

    fn flag_mut(&mut self, key: &str) -> Option<&mut bool> {
        Some(match key {
            "bookmarks_bar" => &mut self.bookmarks_bar,
            "restore_tabs" => &mut self.restore_tabs,
            "adblock" => &mut self.adblock,
            "memory_saver" => &mut self.memory_saver,
            "safe_browsing" => &mut self.safe_browsing,
            "https_only" => &mut self.https_only,
            "third_party_cookies" => &mut self.third_party_cookies,
            "clean_links" => &mut self.clean_links,
            "search_commands" => &mut self.search_commands,
            // The old name is still read
            "search_brave" | "search_browsers" => &mut self.search_browsers,
            "cookie_popups" => &mut self.cookie_popups,
            "forget_on_close" => &mut self.forget_on_close,
            "search_images" => &mut self.search_images,
            "hardware_acceleration" => &mut self.hardware_acceleration,
            "video_compat" => &mut self.video_compat,
            "fingerprint_protection" => &mut self.fingerprint_protection,
            "webrtc" => &mut self.webrtc,
            "tor" => &mut self.tor,
            "standard_locale" => &mut self.standard_locale,
            "block_javascript" => &mut self.block_javascript,
            "block_webgl" => &mut self.block_webgl,
            "block_webaudio" => &mut self.block_webaudio,
            "block_autoplay" => &mut self.block_autoplay,
            "block_popups" => &mut self.block_popups,
            "block_location" => &mut self.block_location,
            "block_camera" => &mut self.block_camera,
            "block_notifications" => &mut self.block_notifications,
            "block_pings" => &mut self.block_pings,
            "block_storage" => &mut self.block_storage,
            "block_3p_scripts" => &mut self.block_3p_scripts,
            "block_3p_frames" => &mut self.block_3p_frames,
            "save_history" => &mut self.save_history,
            "remember_logins" => &mut self.remember_logins,
            "clear_downloads_on_close" => &mut self.clear_downloads_on_close,
            "onboarded" => &mut self.onboarded,
            _ => return None,
        })
    }

    /// An on/off setting by its name in settings.txt.
    pub fn flag(&self, key: &str) -> bool {
        self.clone().flag_mut(key).is_some_and(|flag| *flag)
    }

    pub fn colors(&self) -> Accent {
        let found = ACCENTS.iter().find(|a| a.id == self.accent);
        *found.unwrap_or(&ACCENTS[0])
    }
}

#[derive(Clone)]
pub struct Page {
    pub url: String,
    pub title: String,
}

#[derive(Clone, PartialEq, Debug)]
pub enum DownloadState {
    Loading,
    Done,
    Failed,
}

#[derive(Clone)]
pub struct Download {
    pub id: u64,
    pub state: DownloadState,
    pub path: PathBuf,
    pub url: String,
}

impl Download {
    pub fn name(&self) -> String {
        let name = self
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned());
        name.unwrap_or_else(|| self.url.clone())
    }
}

/// Where the Tor service listens by default.
pub const TOR_PROXY: &str = "socks5://127.0.0.1:9050";

impl Settings {
    /// The proxy all traffic has to use. Empty means the system's setting.
    pub fn network_proxy(&self) -> &str {
        if self.tor { TOR_PROXY } else { &self.proxy }
    }
}

/// The folders differ per OS, so each platform passes its own.
#[derive(Clone)]
pub struct Store {
    config: PathBuf,
    data: PathBuf,
}

impl Store {
    pub fn new(config: PathBuf, data: PathBuf) -> Self {
        Store { config, data }
    }

    pub fn data_dir(&self) -> &PathBuf {
        &self.data
    }

    fn read(path: PathBuf) -> String {
        fs::read_to_string(path).unwrap_or_default()
    }

    fn write(path: PathBuf, text: String) {
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if let Err(error) = fs::write(&path, text) {
            eprintln!("kev: cannot save {}: {error}", path.display());
        }
    }

    pub fn settings(&self) -> Settings {
        let mut settings = Settings::default();
        for line in Self::read(self.config.join("settings.txt")).lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match key {
                "search" => settings.search = value.into(),
                "accent" => settings.accent = value.into(),
                "background" => settings.background = value.into(),
                "proxy" => settings.proxy = value.into(),
                _ => {
                    if let Some(flag) = settings.flag_mut(key) {
                        *flag = value == "on";
                    }
                }
            }
        }
        // Tor mode is only as safe as these
        if settings.tor {
            settings.https_only = true;
            settings.webrtc = false;
            settings.restore_tabs = false;
            settings.fingerprint_protection = true;
            settings.standard_locale = true;
        }
        settings
    }

    /// Changes one setting. `key` is the name used in settings.txt.
    pub fn set(&self, key: &str, value: &str) {
        let path = self.config.join("settings.txt");
        let mut text: String = Self::read(path.clone())
            .lines()
            .filter(|line| line.split_once('=').is_none_or(|(k, _)| k != key))
            .map(|line| format!("{line}\n"))
            .collect();
        text.push_str(&format!("{key}={value}\n"));
        Self::write(path, text);
    }

    fn read_pages(path: PathBuf) -> Vec<Page> {
        Self::read(path)
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .map(|(url, title)| Page {
                url: url.into(),
                title: title.into(),
            })
            .collect()
    }

    fn write_pages(path: PathBuf, pages: &[Page]) {
        let clean = |text: &str| text.replace(['\t', '\n', '\r'], " ");
        let text = pages
            .iter()
            .map(|p| format!("{}\t{}\n", clean(&p.url), clean(&p.title)))
            .collect();
        Self::write(path, text);
    }

    pub fn bookmarks(&self) -> Vec<Page> {
        Self::read_pages(self.config.join("bookmarks.tsv"))
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.bookmarks().iter().any(|p| p.url == url)
    }

    pub fn toggle_bookmark(&self, url: &str, title: &str) {
        if !url.starts_with("http") {
            return;
        }
        let mut pages = self.bookmarks();
        if pages.iter().any(|p| p.url == url) {
            pages.retain(|p| p.url != url);
        } else {
            pages.push(Page {
                url: url.into(),
                title: title.into(),
            });
        }
        Self::write_pages(self.config.join("bookmarks.tsv"), &pages);
    }

    pub fn remove_bookmark(&self, url: &str) {
        let mut pages = self.bookmarks();
        pages.retain(|p| p.url != url);
        Self::write_pages(self.config.join("bookmarks.tsv"), &pages);
    }

    pub fn rename_bookmark(&self, url: &str, title: &str) {
        let mut pages = self.bookmarks();
        for page in pages.iter_mut().filter(|p| p.url == url) {
            page.title = title.into();
        }
        Self::write_pages(self.config.join("bookmarks.tsv"), &pages);
    }

    /// Moves a bookmark one place left (-1) or right (1) on the bar.
    pub fn move_bookmark(&self, url: &str, step: isize) {
        let mut pages = self.bookmarks();
        let Some(from) = pages.iter().position(|p| p.url == url) else {
            return;
        };
        let Some(to) = from.checked_add_signed(step).filter(|to| *to < pages.len()) else {
            return;
        };
        pages.swap(from, to);
        Self::write_pages(self.config.join("bookmarks.tsv"), &pages);
    }

    /// Newest first.
    pub fn history(&self) -> Vec<Page> {
        Self::read_pages(self.data.join("history.tsv"))
    }

    pub fn add_history(&self, url: &str, title: &str) {
        if !url.starts_with("http") || !self.settings().save_history {
            return;
        }
        let mut pages = self.history();
        pages.retain(|p| p.url != url);
        pages.insert(
            0,
            Page {
                url: url.into(),
                title: title.into(),
            },
        );
        pages.truncate(HISTORY_LIMIT);
        Self::write_pages(self.data.join("history.tsv"), &pages);
    }

    /// Removes the visits to one site from the history.
    pub fn forget_history(&self, host: &str) {
        let mut pages = self.history();
        pages.retain(|p| host_of(&p.url) != host);
        Self::write_pages(self.data.join("history.tsv"), &pages);
    }

    pub fn clear_history(&self) {
        Self::write_pages(self.data.join("history.tsv"), &[]);
    }

    /// Newest first.
    pub fn downloads(&self) -> Vec<Download> {
        let text = Self::read(self.data.join("downloads.tsv"));
        let parse = |line: &str| {
            let mut parts = line.splitn(4, '\t');
            Some(Download {
                id: parts.next()?.parse().ok()?,
                state: match parts.next()? {
                    "done" => DownloadState::Done,
                    "failed" => DownloadState::Failed,
                    _ => DownloadState::Loading,
                },
                path: parts.next()?.into(),
                url: parts.next()?.into(),
            })
        };
        text.lines().filter_map(parse).collect()
    }

    fn write_downloads(&self, list: &[Download]) {
        let clean = |text: &str| text.replace(['\t', '\n', '\r'], " ");
        let text = list
            .iter()
            .map(|d| {
                let state = match d.state {
                    DownloadState::Loading => "loading",
                    DownloadState::Done => "done",
                    DownloadState::Failed => "failed",
                };
                let path = clean(&d.path.to_string_lossy());
                format!("{}\t{state}\t{path}\t{}\n", d.id, clean(&d.url))
            })
            .collect();
        Self::write(self.data.join("downloads.tsv"), text);
    }

    /// Records a new download and returns its number.
    pub fn add_download(&self, url: &str, path: &std::path::Path) -> u64 {
        let mut list = self.downloads();
        let id = list.iter().map(|d| d.id).max().unwrap_or(0) + 1;
        let download = Download {
            id,
            state: DownloadState::Loading,
            path: path.into(),
            // "data:" addresses hold the whole file, so they are not kept
            url: url.chars().take(500).collect(),
        };
        list.insert(0, download);
        list.truncate(200);
        self.write_downloads(&list);
        id
    }

    pub fn finish_download(&self, id: u64, ok: bool) {
        let mut list = self.downloads();
        if let Some(download) = list.iter_mut().find(|d| d.id == id) {
            download.state = if ok {
                DownloadState::Done
            } else {
                DownloadState::Failed
            };
        }
        self.write_downloads(&list);
    }

    /// Like `finish_download`, for engines that only report the address.
    pub fn finish_download_url(&self, url: &str, ok: bool) {
        let url: String = url.chars().take(500).collect();
        let list = self.downloads();
        let found = list
            .iter()
            .find(|d| d.url == url && d.state == DownloadState::Loading);
        if let Some(download) = found {
            self.finish_download(download.id, ok);
        }
    }

    pub fn downloading(&self) -> bool {
        self.downloads()
            .iter()
            .any(|d| d.state == DownloadState::Loading)
    }

    /// Marks what was still loading when Kev was closed.
    pub fn stop_downloads(&self) {
        let mut list = self.downloads();
        for download in &mut list {
            if download.state == DownloadState::Loading {
                download.state = DownloadState::Failed;
            }
        }
        self.write_downloads(&list);
    }

    /// Empties the list. The files stay where they are.
    pub fn clear_downloads(&self) {
        let mut list = self.downloads();
        list.retain(|d| d.state == DownloadState::Loading);
        self.write_downloads(&list);
    }

    /// The user's picture for the new tab page.
    pub fn wallpaper(&self) -> PathBuf {
        self.data.join("wallpaper")
    }

    /// The tabs that were open, for "restore tabs on startup".
    pub fn session(&self) -> Vec<String> {
        let text = Self::read(self.data.join("session.txt"));
        text.lines().map(String::from).collect()
    }

    pub fn save_session(&self, urls: &[String]) {
        let text = urls.iter().map(|u| format!("{u}\n")).collect();
        Self::write(self.data.join("session.txt"), text);
    }

    /// Sites where the user allowed ads.
    pub fn site_allowed(&self, host: &str) -> bool {
        let text = Self::read(self.config.join("allowed.txt"));
        text.lines().any(|line| line == host)
    }

    pub fn set_site_allowed(&self, host: &str, allowed: bool) {
        let path = self.config.join("allowed.txt");
        let text = Self::read(path.clone());
        let mut hosts: Vec<&str> = text.lines().filter(|line| *line != host).collect();
        if allowed {
            hosts.push(host);
        }
        Self::write(path, hosts.iter().map(|h| format!("{h}\n")).collect());
    }

    /// Is the ad blocker on for this page?
    pub fn blocking(&self, url: &str) -> bool {
        self.settings().adblock && !self.site_allowed(host_of(url))
    }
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
