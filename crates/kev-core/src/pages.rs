//! Icons and the built-in pages: new tab, history, downloads and settings.

use crate::{
    safety::decode,
    store::{ACCENTS, DownloadState, SEARCH_ENGINES, Settings, Store, host_of},
};
use std::hash::{BuildHasher, RandomState};
use std::sync::{
    OnceLock,
    atomic::{AtomicI32, Ordering},
};

/// Rounded line icons on a 24x24 grid.
pub fn icon(name: &str, color: &str) -> String {
    let path = match name {
        "back" => "M19 12H5M11 6l-6 6 6 6",
        "forward" => "M5 12h14M13 6l6 6-6 6",
        "reload" => "M19.5 12a7.5 7.5 0 1 1-2.2-5.3L19.5 9M19.5 4v5h-5",
        "close" => "M7 7l10 10M17 7L7 17",
        "home" => "M4 11l8-7 8 7M6 9.5V20h4v-5h4v5h4V9.5",
        "add" => "M12 5v14M5 12h14",
        "minus" => "M5 12h14",
        "up" => "M6 15l6-6 6 6",
        "down" => "M6 9l6 6 6-6",
        "menu" => "M12 5.5h.01M12 12h.01M12 18.5h.01",
        "search" => "M11 4.5a6.5 6.5 0 1 0 0 13a6.5 6.5 0 0 0 0-13zM20 20l-4.3-4.3",
        "lock" => "M7 11V8a5 5 0 0 1 10 0v3M5.5 11h13v9h-13z",
        "globe" => {
            "M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18"
        }
        "shield" => "M12 3l7 3v5c0 4.600-3 8.400-7 10-4-1.600-7-5.400-7-10V6zM9 12l2 2 4-4",
        "shield-off" => "M12 3l7 3v5c0 4.600-3 8.400-7 10-4-1.600-7-5.400-7-10V6zM4 4l16 16",
        "star" | "star-filled" => {
            "M12 3.800l2.500 5.200 5.700.8-4.100 4 1 5.700-5.100-2.700-5.100 2.700 1-5.700-4.100-4 5.700-.8z"
        }
        "download" => "M12 4v11M7 10.5l5 5 5-5M5 20h14",
        "folder" => "M3.5 6.5h6l2 2.5h9v10h-17z",
        "file" => "M6 3h8l4 4v14H6zM14 3v4h4",
        "palette" => {
            "M12 3a9 9 0 1 0 0 18c1.5 0 2-1 1.5-2s0-2.5 1.5-2.5h3c2 0 3-1.5 3-3.5 0-5.5-4-10-9-10zM7.5 11h.01M10.5 7.5h.01M15 8h.01"
        }
        "image" => "M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4M15.5 9h.01",
        "bolt" => "M13 3L5 13.5h6L10 21l8-10.5h-6z",
        "cookie" => {
            "M12 3a9 9 0 1 0 9 9c-2.5.5-4.5-1-4.5-3.5C14 9 12 6 12 3zM8 10h.01M9 15h.01M14.500 15h.01"
        }
        "link" => {
            "M10 14a4 4 0 0 0 6 .5l3-3a4 4 0 0 0-5.7-5.7l-1.5 1.5M14 10a4 4 0 0 0-6-.5l-3 3a4 4 0 0 0 5.7 5.7l1.5-1.5"
        }
        "trash" => "M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13",
        "tabs" => "M4 8h12v12H4zM8 8V4h12v12h-4",
        "terminal" => "M4 5h16v14H4zM7.5 9.5l3 2.5-3 2.5M12.5 15h4",
        "save" => "M5 4h11l3 3v13H5zM8 4v5h7M8 20v-6h8v6",
        "computer" => "M4 5h16v11H4zM2.500 19.500h19",
        "offline" => "M6 3h12v18l-6-4-6 4zM9 9h6",
        "history" => "M4 12a8 8 0 1 0 2.300-5.600L4 9M4 4v5h5M12 8v4.500l3 2",
        "settings" => {
            "M4 7h9M19 7h1M4 17h1M11 17h9M16 4.500a2.500 2.500 0 1 0 0 5a2.500 2.500 0 0 0 0-5zM8 14.500a2.500 2.500 0 1 0 0 5a2.500 2.500 0 0 0 0-5z"
        }
        _ => "",
    };
    let fill = if name == "star-filled" { color } else { "none" };
    let width = if name == "menu" { "3" } else { "1.9" };
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" width=\"24\" height=\"24\">\
         <path d=\"{path}\" fill=\"{fill}\" stroke=\"{color}\" stroke-width=\"{width}\" \
         stroke-linecap=\"round\" stroke-linejoin=\"round\"/></svg>"
    )
}

/// A secret that only our own settings page knows, new on every start.
pub fn token() -> String {
    let one = RandomState::new().hash_one(1);
    let two = RandomState::new().hash_one(2);
    format!("{one:x}{two:x}")
}

/// Which changes a page may ask for. Each page only gets its own.
pub fn allowed_action(page: &str, key: &str, value: &str) -> bool {
    let offline = key.starts_with("offline_");
    if page.starts_with("kev://settings") {
        !offline && !matches!(key, "open" | "folder" | "allow" | "search_open")
    } else if page.starts_with("kev://privacy") {
        matches!(
            key,
            "privacy_save" | "onboard" | "tor" | "proxy" | "proxy_set" | "identity" | "restart"
        )
    } else if page.starts_with("kev://downloads") {
        matches!(key, "open" | "folder") || (key == "clear" && value == "downloads")
    } else if page.starts_with("kev://offline") {
        offline
    } else if page.starts_with("kev://search") {
        key == "search_open"
    } else {
        page.starts_with("kev://blocked") && key == "allow"
    }
}

/// Reads "kev://set?token=..&key=..&value=..". Returns (key, value).
pub fn parse_action(url: &str, token: &str) -> Option<(String, String)> {
    let query = url.split_once("set")?.1.split_once('?')?.1;
    let get = |name: &str| {
        query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_string())
    };
    (get("token")? == token).then_some((get("key")?, get("value")?))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub(crate) fn shell(title: &str, settings: &Settings, body: &str) -> String {
    let c = settings.colors();
    format!(
        "<!doctype html><meta charset=utf-8><meta name=viewport content=\"width=device-width\">\
         <title>{title}</title><style>\
         :root{{--p:{};--op:{};--c:{}}}{CSS}</style>{body}",
        c.primary, c.on_primary, c.container
    )
}

const CSS: &str = "
*{box-sizing:border-box}
:root{--bg:#0c0d10;--card:#141519;--line:#ffffff14;--soft:#ffffff0a;--muted:#918f9c}
html{scroll-behavior:smooth}
body{margin:0;min-height:100vh;background:var(--bg);color:#ececf1;font:14px/1.45 Inter,system-ui,sans-serif;
  -webkit-font-smoothing:antialiased}
a{color:inherit;text-decoration:none}
svg{flex:none}
@keyframes rise{from{opacity:0;transform:translateY(8px)}to{opacity:1;transform:none}}
h1{font-size:30px;font-weight:700;letter-spacing:-.8px;margin:0 0 24px}
h2{font-size:11px;font-weight:700;letter-spacing:.14em;text-transform:uppercase;color:var(--muted);
  margin:30px 0 10px 4px;scroll-margin-top:24px}
main{max-width:720px;margin:0 auto;padding:48px 20px 96px;animation:rise .3s ease-out}
.wide{max-width:940px;display:grid;grid-template-columns:196px 1fr;gap:32px;align-items:start}
.wide h1{grid-column:1/-1;margin:0}
.wide h2:first-child{margin-top:0}
nav{position:sticky;top:24px;display:flex;flex-direction:column;gap:2px}
nav a{display:flex;align-items:center;gap:12px;padding:9px 12px;border-radius:10px;font-weight:500;
  color:#c3c1cd;transition:background .15s,color .15s}
nav a svg{width:18px;height:18px;opacity:.75}
nav a:hover{background:var(--soft);color:#fff}
@media(max-width:760px){.wide{display:block}nav{display:none}.wide h1{margin-bottom:12px}}
.card{display:flex;flex-direction:column;border:1px solid var(--line);border-radius:16px;overflow:hidden;
  background:var(--card);box-shadow:0 1px 0 #ffffff08 inset,0 12px 32px #0004}
.row{display:flex;align-items:center;gap:14px;padding:14px 18px;flex-wrap:wrap;transition:background .15s}
.row+.row{border-top:1px solid var(--line)}
a.row:hover{background:var(--soft)}
.row .text{flex:1;min-width:180px;font-weight:550;overflow-wrap:anywhere}
.row small{display:block;color:var(--muted);font-weight:400;font-size:13px;margin-top:2px}
.lead{width:36px;height:36px;border-radius:10px;background:var(--soft);border:1px solid var(--line);
  display:grid;place-items:center;flex:none}
.lead svg{width:18px;height:18px;stroke:var(--p)}
.empty{display:flex;flex-direction:column;align-items:center;gap:14px;padding:56px 20px;
  background:var(--card);border:1px solid var(--line);border-radius:16px;color:var(--muted)}
.chips{display:flex;gap:6px;flex-wrap:wrap}
.chip{padding:7px 14px;border-radius:999px;background:var(--soft);border:1px solid var(--line);
  font-weight:550;cursor:pointer;color:inherit;font-family:inherit;font-size:13px;transition:background .15s}
.chip:hover{background:#ffffff18}
.chip.on{background:var(--p);border-color:var(--p);color:var(--op)}
.top{display:flex;align-items:center;justify-content:space-between;gap:12px;margin-bottom:24px}
.top h1{margin:0}
.dot{width:28px;height:28px;border-radius:50%;padding:0;border:3px solid var(--card)}
.dot.on{box-shadow:0 0 0 2px #fff}
.switch{width:42px;height:24px;border-radius:999px;background:#ffffff1f;position:relative;flex:none;
  transition:background .2s}
.switch::after{content:'';position:absolute;top:3px;left:3px;width:18px;height:18px;border-radius:50%;
  background:#fff;box-shadow:0 1px 4px #0006;transition:left .2s ease}
.switch.on{background:var(--p)}
.switch.on::after{left:21px;background:var(--op)}
.restart{position:fixed;left:50%;bottom:20px;transform:translateX(-50%);display:flex;align-items:center;
  gap:18px;padding:10px 10px 10px 20px;background:#1d1e25;border:1px solid var(--line);
  border-radius:999px;box-shadow:0 16px 40px #000a;white-space:nowrap;font-weight:550;z-index:2}
.home{position:relative;isolation:isolate;display:flex;flex-direction:column;align-items:center;
  justify-content:center;min-height:100vh;padding:20px 20px 12vh;overflow:hidden}
.home>*{position:relative;animation:rise .4s ease-out backwards}
.home.glow::before{content:'';position:absolute;inset:0;z-index:-1;pointer-events:none;
  background:radial-gradient(60% 55% at 50% -5%,var(--c),transparent 70%),
  radial-gradient(40% 35% at 85% 105%,var(--c),transparent 75%);opacity:.55}
.home.picture{background:linear-gradient(#0000004d,#00000080),var(--w) center/cover no-repeat fixed}
.mark{font-size:64px;font-weight:800;letter-spacing:-4px;line-height:1;padding-right:4px;
  background:linear-gradient(180deg,#fff 30%,var(--p));-webkit-background-clip:text;
  background-clip:text;color:transparent}
.greet{color:var(--muted);font-size:15px;margin:10px 0 28px}
.picture .greet{color:#fffc;text-shadow:0 1px 8px #000a}
.home .chips{gap:2px;padding:3px;border-radius:999px;background:#141519cc;border:1px solid var(--line);
  margin-bottom:14px}
.home .chip{background:none;border-color:transparent;color:var(--muted)}
.home .chip.on{background:#ffffff17;color:#fff}
form{display:flex;align-items:center;gap:12px;width:min(600px,100%);height:56px;padding:0 7px 0 20px;
  background:#17181ee6;border:1px solid var(--line);border-radius:999px;box-shadow:0 18px 50px #0007;
  transition:border-color .2s,box-shadow .2s}
form:focus-within{border-color:var(--p);box-shadow:0 0 0 4px #ffffff0d,0 18px 50px #0008}
form input{flex:1;min-width:0;background:none;border:0;outline:0;color:inherit;font:inherit;font-size:16px}
form button{border:0;border-radius:50%;width:42px;height:42px;display:grid;place-items:center;
  background:var(--p);cursor:pointer;flex:none}
.home>.corner{position:fixed;right:18px;bottom:18px;padding:11px;border-radius:12px;background:#141519cc;
  border:1px solid var(--line);display:flex}
.corner:hover{background:#1f2027}
.corner svg{width:20px;height:20px}
[hidden]{display:none!important}
main>form{width:100%;margin-bottom:8px}
.filters{margin-top:18px}
.hint{margin-top:16px}
.wait{display:flex;align-items:center;gap:12px;margin:18px 8px;color:var(--p);font-weight:600}
.wait i{width:18px;height:18px;border:2px solid var(--line);border-top-color:var(--p);border-radius:50%;
  animation:spin .8s linear infinite}
@keyframes spin{to{transform:rotate(360deg)}}
@media(prefers-reduced-motion:reduce){*{animation:none!important;transition:none!important}}
";

/// The settings that are read only once, as this run started.
static STARTED: OnceLock<Vec<String>> = OnceLock::new();

fn startup_only(settings: &Settings) -> Vec<String> {
    let mut values = vec![
        settings.hardware_acceleration.to_string(),
        settings.video_compat.to_string(),
        settings.standard_locale.to_string(),
        settings.forget_on_close.to_string(),
    ];
    // Windows and macOS read these only when the engine starts
    if !cfg!(target_os = "linux") {
        values.extend([
            settings.tor.to_string(),
            settings.proxy.clone(),
            settings.webrtc.to_string(),
            settings.third_party_cookies.to_string(),
            settings.block_autoplay.to_string(),
        ]);
    }
    values
}

/// Records the settings that only take effect when Kev starts.
pub fn remember_start(settings: &Settings) {
    let _ = STARTED.set(startup_only(settings));
}

/// Whether a saved setting is still waiting for a restart.
pub fn needs_restart(settings: &Settings) -> bool {
    STARTED
        .get()
        .is_some_and(|started| *started != startup_only(settings))
}

static UTC_OFFSET: AtomicI32 = AtomicI32::new(0);

/// The computer's own time zone, in minutes, for the greeting on the new tab page.
/// Web pages may be told a different one.
pub fn set_utc_offset(minutes: i32) {
    UTC_OFFSET.store(minutes, Ordering::Relaxed);
}

/// The page for a kev:// address. `note` describes the ad blocker on this platform.
pub fn render(url: &str, store: &Store, token: &str, note: &str) -> String {
    let settings = store.settings();
    if let Some((_, query)) = url.split_once("kev://blocked") {
        return blocked(&settings, query, token);
    }
    if url.starts_with("kev://privacy") {
        return crate::privacy::page(url, store, token);
    }
    if let Some(rest) = url.strip_prefix("kev://search") {
        let query = rest.split_once("q=").map_or("", |(_, q)| q);
        let query = decode(&query.replace('+', " "));
        return computer(store, &settings, token, &query);
    }
    if let Some(rest) = url.strip_prefix("kev://offline") {
        let query = rest.split_once("q=").map_or("", |(_, q)| q);
        let query = decode(&query.replace('+', " "));
        return offline(store, &settings, token, &query);
    }
    match page_name(url) {
        "kev://history" => history(store, &settings),
        "kev://settings" => settings_page(&settings, token, note),
        "kev://downloads" => downloads(store, &settings, token),
        _ => home(store, &settings),
    }
}

/// The address without the part that only scrolls the page, such as "#s3".
fn page_name(url: &str) -> &str {
    let url = url.split_once('#').map_or(url, |(page, _)| page);
    url.trim_end_matches('/')
}

/// Search over files, screenshots, commands and history on this computer.
fn computer(store: &Store, settings: &Settings, token: &str, query: &str) -> String {
    let groups = crate::search::search(store, query);
    let mut results = String::new();
    let mut filters = String::from("<button class=\"chip on\" data-f=all>All</button>");
    for (index, (heading, hits)) in groups.iter().enumerate() {
        if hits.is_empty() {
            continue;
        }
        let symbol = ["file", "image", "terminal", "history"][index.min(3)];
        filters += &format!(
            "<button class=chip data-f={index}>{heading} {}</button>",
            hits.len()
        );
        results += &format!("<section data-g={index}><h2>{heading}</h2><div class=card>");
        for hit in hits {
            let text = format!(
                "{}<div class=text>{}<small>{}</small></div>",
                lead(symbol),
                escape(&hit.title),
                escape(&hit.detail)
            );
            results += &match &hit.target {
                Some(target) => format!(
                    "<a class=row href=\"kev://set?token={token}&key=search_open&value={}\">{text}</a>",
                    crate::safety::encode(target)
                ),
                // Commands are never run from here, only copied
                None => format!(
                    "<div class=row>{text}<button class=chip data-copy=\"{}\">Copy</button></div>",
                    escape(&hit.title)
                ),
            };
        }
        results += "</div></section>";
    }
    let results = if results.is_empty() {
        let text = if query.is_empty() {
            "Type a word from a file name, its text, a command or a page."
        } else {
            "Nothing found. Try a shorter word."
        };
        empty("computer", text)
    } else {
        format!("<div class=\"chips filters\">{filters}</div>{results}")
    };
    // Say what is missing instead of silently finding less
    let mut hints = String::new();
    if settings.search_images && !installed("tesseract") {
        hints += &hint(
            "image",
            "To search text inside screenshots",
            install_command(
                "sudo pacman -S tesseract tesseract-data-eng",
                "winget install UB-Mannheim.TesseractOCR",
                "brew install tesseract",
            ),
        );
    }
    if settings.search_browsers && !installed("sqlite3") {
        hints += &hint(
            "history",
            "To include other browsers' history",
            install_command(
                "sudo pacman -S sqlite",
                "winget install SQLite.SQLite",
                "brew install sqlite",
            ),
        );
    }
    let body = format!(
        "<main><div class=top><h1>Search this computer</h1>\
         <a class=chip href=\"kev://settings\">Options</a></div>\
         <form action=\"kev://search\" onsubmit=\"wait.hidden=false\">{}\
         <input name=q placeholder=\"Files, screenshots, commands, history\" value=\"{}\" autofocus required autocomplete=off>\
         <button title=Search>{}</button></form>\
         <div class=wait id=wait hidden><i></i>Searching this computer...</div>\
         {hints}{results}</main>{SEARCH_SCRIPT}",
        icon("search", "#cac4d0"),
        escape(query),
        icon("forward", settings.colors().on_primary),
    );
    shell("Computer search", settings, &body)
}

/// Filtering by group, and copying a command.
const SEARCH_SCRIPT: &str = "<script>\
document.querySelectorAll('[data-f]').forEach(b=>b.onclick=()=>{\
document.querySelectorAll('[data-f]').forEach(o=>o.classList.toggle('on',o===b));\
document.querySelectorAll('[data-g]').forEach(s=>s.hidden=b.dataset.f!=='all'&&b.dataset.f!==s.dataset.g)});\
document.querySelectorAll('[data-copy]').forEach(b=>b.onclick=()=>{\
const t=document.createElement('textarea');t.value=b.dataset.copy;document.body.append(t);t.select();\
document.execCommand('copy');t.remove();b.textContent='Copied';b.classList.add('on')})</script>";

fn install_command<'a>(linux: &'a str, windows: &'a str, mac: &'a str) -> &'a str {
    if cfg!(windows) {
        windows
    } else if cfg!(target_os = "macos") {
        mac
    } else {
        linux
    }
}

fn installed(program: &str) -> bool {
    let paths = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&paths).any(|folder| {
        let file = folder.join(program);
        file.is_file() || file.with_extension("exe").is_file()
    })
}

fn hint(symbol: &str, title: &str, command: &str) -> String {
    format!(
        "<div class=\"card hint\"><div class=row>{}<div class=text>{title}<small>{command}</small></div>\
         <button class=chip data-copy=\"{command}\">Copy</button></div></div>",
        lead(symbol)
    )
}

/// Saved pages, with a search box for offline and online search.
fn offline(store: &Store, settings: &Settings, token: &str, query: &str) -> String {
    let link =
        |key: &str, id: &str| format!("kev://set?token={token}&key={key}&value={}", escape(id));
    let rows: String = store
        .search_saved(query)
        .iter()
        .map(|page| {
            format!(
                "<div class=row>{}<div class=text>{}<small>{}</small></div><div class=chips>\
                 <a class=\"chip on\" href=\"{}\">Open</a><a class=chip href=\"{}\">Delete</a></div></div>",
                lead("offline"),
                escape(&page.title),
                escape(&page.url),
                link("offline_open", &page.id),
                link("offline_delete", &page.id),
            )
        })
        .collect();
    let content = if !rows.is_empty() {
        format!("<h2>Saved</h2><div class=card>{rows}</div>")
    } else if query.is_empty() {
        empty(
            "offline",
            "Press Ctrl+S on a page to save it for offline reading.",
        )
    } else {
        empty("offline", "No saved page has these words.")
    };
    let online = if query.is_empty() {
        String::new()
    } else {
        format!(
            "<h2>Online</h2><div class=chips><a class=chip href=\"{}{}\">Search the web for this</a></div>",
            settings.search_url(),
            crate::safety::encode(query)
        )
    };
    let body = format!(
        "<main><h1>Offline pages</h1><form action=\"kev://offline\">{}\
         <input name=q placeholder=\"Search saved pages\" value=\"{}\" autocomplete=off>\
         <button title=Search>{}</button></form>{content}{online}</main>",
        icon("search", "#cac4d0"),
        escape(query),
        icon("forward", settings.colors().on_primary),
    );
    shell("Offline pages", settings, &body)
}

/// The warning shown instead of a dangerous page.
fn blocked(settings: &Settings, query: &str, token: &str) -> String {
    let get = |name: &str| {
        let pairs = query.trim_start_matches(['/', '?']).split('&');
        pairs
            .filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| *key == name)
            .map(|(_, value)| decode(value))
            .unwrap_or_default()
    };
    let url = get("url");
    let (title, text) = match get("why").as_str() {
        "phishing" => (
            "Phishing site blocked",
            "This site is on a list of pages that steal passwords and accounts.",
        ),
        "malware" => (
            "Malware site blocked",
            "This site is on a list of pages that spread harmful software.",
        ),
        "lookalike" => (
            "Check this address",
            "It may be made to look like a different, well-known site.",
        ),
        _ => (
            "Connection is not encrypted",
            "Others on the network can read or change what you send to this page.",
        ),
    };
    // Only web addresses may become links
    let web = url.starts_with("http://") || url.starts_with("https://");
    let host = host_of(&url);
    let mut actions = "<a class=\"chip on\" href=\"kev://home\">Go to home</a>".to_string();
    if let Some(rest) = url.strip_prefix("http://") {
        actions.push_str(&format!(
            "<a class=chip href=\"https://{}\">Try HTTPS</a>",
            escape(rest)
        ));
    }
    if web {
        actions.push_str(&format!(
            "<a class=chip href=\"kev://set?token={token}&key=allow&value={}\">Visit anyway</a>",
            crate::safety::encode(&url)
        ));
    }
    let body = format!(
        "<main><h1>{title}</h1><div class=card><div class=row><div>{}<small>{text}</small></div></div>\
         <div class=row><div class=chips>{actions}</div></div></div></main>",
        escape(host)
    );
    shell(title, settings, &body)
}

fn home(store: &Store, settings: &Settings) -> String {
    // Each engine takes the query in a "q" parameter
    let action = settings.search_url().trim_end_matches("?q=");
    let search = icon("search", "#cac4d0");
    let gear = icon("settings", "#ffffff");
    let go = icon("forward", settings.colors().on_primary);
    // Windows serves our pages over http, see kev-desktop
    let address = if cfg!(windows) {
        "http://kev.wallpaper/"
    } else {
        "kev://wallpaper"
    };
    let changed = std::fs::metadata(store.wallpaper()).and_then(|data| data.modified());
    let version = changed
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok());
    let (class, style) = match (settings.background.as_str(), version) {
        ("picture", Some(version)) => (
            "home picture",
            format!("--w:url({address}?v={})", version.as_millis()),
        ),
        ("plain", _) => ("home", String::new()),
        _ => ("home glow", String::new()),
    };
    let scope = format!(
        "<div class=chips><button class=\"chip on\" data-a=\"{action}\" data-p=\"Search the web\">Web</button>\
             <button class=chip data-a=\"kev://search\" data-p=\"Files, commands, history\">This computer</button></div>\
             <script>document.querySelectorAll('[data-a]').forEach(b=>b.onclick=()=>{{\
             document.querySelectorAll('[data-a]').forEach(o=>o.classList.toggle('on',o===b));\
             f.action=b.dataset.a;q.placeholder=b.dataset.p;q.focus()}})</script>"
    );
    let offset = UTC_OFFSET.load(Ordering::Relaxed);
    let body = format!(
        "<div class=\"{class}\" style=\"{style}\"><div class=mark>kev</div>\
         <div class=greet id=g></div>\
         {scope}<form id=f action=\"{action}\">{search}<input id=q name=q placeholder=\"Search the web\" required autocomplete=off>\
         <button title=Search>{go}</button></form>\
         <a class=corner href=\"kev://settings\" title=Settings>{gear}</a></div>\
         <script>const h=new Date(Date.now()+{offset}*60000).getUTCHours();\
         g.textContent=h<12?'Good morning':h<17?'Good afternoon':'Good evening'</script>"
    );
    shell("New tab", settings, &body)
}

fn lead(name: &str) -> String {
    format!("<span class=lead>{}</span>", icon(name, "#ffffff"))
}

fn empty(name: &str, text: &str) -> String {
    format!("<div class=empty>{}<span>{text}</span></div>", lead(name))
}

fn downloads(store: &Store, settings: &Settings, token: &str) -> String {
    let list = store.downloads();
    let link = |key: &str, value: &str| format!("kev://set?token={token}&key={key}&value={value}");
    let mut loading = false;
    let rows: String = list
        .iter()
        .map(|item| {
            let id = item.id.to_string();
            let (status, mut buttons) = match item.state {
                DownloadState::Loading => {
                    loading = true;
                    ("Downloading...".to_string(), String::new())
                }
                DownloadState::Failed => ("Failed or cancelled".to_string(), String::new()),
                DownloadState::Done => match std::fs::metadata(&item.path) {
                    Ok(data) => {
                        let mut buttons = String::new();
                        // Opening files is only offered where Kev can do it safely
                        if cfg!(target_os = "linux") {
                            buttons += &format!("<a class=\"chip on\" href=\"{}\">Open</a>", link("open", &id));
                        }
                        (size_text(data.len()), buttons)
                    }
                    Err(_) => ("Moved or deleted".to_string(), String::new()),
                },
            };
            if item.state == DownloadState::Done {
                buttons += &format!("<a class=chip href=\"{}\">Folder</a>", link("folder", &id));
            }
            format!(
                "<div class=row>{}<div class=text>{}<small>{status}</small></div><div class=chips>{buttons}</div></div>",
                lead("file"),
                escape(&item.name())
            )
        })
        .collect();
    let content = if rows.is_empty() {
        empty("download", "No downloads yet.")
    } else {
        format!("<div class=card>{rows}</div>")
    };
    // Look again while something is still loading
    let refresh = if loading {
        "<meta http-equiv=refresh content=2>"
    } else {
        ""
    };
    let body = format!(
        "{refresh}<main><div class=top><h1>Downloads</h1><a class=chip href=\"{}\">Clear list</a></div>{content}</main>",
        link("clear", "downloads")
    );
    shell("Downloads", settings, &body)
}

fn size_text(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{:.1} KB", bytes as f64 / 1024.0),
        1_048_576..1_073_741_824 => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
        _ => format!("{:.1} GB", bytes as f64 / 1_073_741_824.0),
    }
}

fn history(store: &Store, settings: &Settings) -> String {
    let mut rows: String = store
        .history()
        .iter()
        .take(500)
        .map(|page| {
            let url = escape(&page.url);
            let title = if page.title.is_empty() {
                url.clone()
            } else {
                escape(&page.title)
            };
            format!(
                "<a class=row href=\"{url}\">{}<div class=text>{title}<small>{url}</small></div></a>",
                lead("history")
            )
        })
        .collect();
    if rows.is_empty() {
        rows = empty("history", "No history yet.");
    }
    let body = format!("<main><h1>History</h1><div class=card>{rows}</div></main>");
    shell("History", settings, &body)
}

fn settings_page(settings: &Settings, token: &str, note: &str) -> String {
    let link = |key: &str, value: &str| format!("kev://set?token={token}&key={key}&value={value}");
    let row = |symbol: &str, title: &str, hint: &str, control: String| {
        format!(
            "<div class=row>{}<div class=text>{title}<small>{hint}</small></div>{control}</div>",
            lead(symbol)
        )
    };
    let switch = |key: &str, on: bool| {
        let (class, next) = if on {
            ("switch on", "off")
        } else {
            ("switch", "on")
        };
        format!("<a class=\"{class}\" href=\"{}\"></a>", link(key, next))
    };
    let engines: String = SEARCH_ENGINES
        .iter()
        .map(|(id, name, _)| {
            let on = if *id == settings.search { " on" } else { "" };
            format!(
                "<a class=\"chip{on}\" href=\"{}\">{name}</a>",
                link("search", id)
            )
        })
        .collect();
    let colors: String = ACCENTS
        .iter()
        .map(|a| {
            let on = if a.id == settings.accent { " on" } else { "" };
            format!(
                "<a class=\"chip dot{on}\" style=\"background:{}\" title={} href=\"{}\"></a>",
                a.primary,
                a.id,
                link("accent", a.id)
            )
        })
        .collect();
    let mut backgrounds: String = [("shapes", "Glow"), ("plain", "Plain")]
        .iter()
        .map(|(id, name)| {
            let on = if *id == settings.background {
                " on"
            } else {
                ""
            };
            format!(
                "<a class=\"chip{on}\" href=\"{}\">{name}</a>",
                link("background", id)
            )
        })
        .collect();
    let on = if settings.background == "picture" {
        " on"
    } else {
        ""
    };
    // Linux has a file dialog of its own. Elsewhere the page reads the file.
    let picker = if cfg!(target_os = "linux") {
        backgrounds += &format!(
            "<a class=\"chip{on}\" href=\"{}\">Choose picture</a>",
            link("wallpaper", "choose")
        );
        String::new()
    } else {
        backgrounds += &format!(
            "<button class=\"chip{on}\" onclick=\"file.click()\">Choose picture</button>\
             <input id=file type=file accept=\"image/*\" hidden>"
        );
        WALLPAPER_SCRIPT.replace("TOKEN", token)
    };
    let clear = |value: &str| format!("<a class=chip href=\"{}\">Clear</a>", link("clear", value));
    let cookie_row = {
        row(
            "cookie",
            "Block third-party cookies",
            "Some sign-in pages may need this off",
            switch("third_party_cookies", settings.third_party_cookies),
        )
    };
    let saver = if cfg!(target_os = "linux") {
        format!(
            "<h2 id=s3>Performance</h2><div class=card>{}</div>",
            row(
                "bolt",
                "Memory saver",
                "Frees the memory of tabs you have not used for 10 minutes",
                switch("memory_saver", settings.memory_saver)
            )
        )
    } else {
        String::new()
    };
    let linux = cfg!(target_os = "linux");
    let nav: String = [
        (0, "search", "Search", true),
        (1, "palette", "Appearance", true),
        (2, "tabs", "On startup", true),
        (6, "computer", "Computer search", true),
        (3, "bolt", "Performance", linux),
        (7, "image", "Video and graphics", !cfg!(target_os = "macos")),
        (4, "shield", "Security", true),
        (5, "cookie", "Privacy", true),
    ]
    .iter()
    .filter(|(.., shown)| *shown)
    .map(|(id, symbol, name, _)| format!("<a href=#s{id}>{}{name}</a>", icon(symbol, "#ffffff")))
    .collect();
    let computer_search = {
        format!(
            "<h2 id=s6>Computer search</h2><div class=card>{}{}{}</div>",
            row(
                "terminal",
                "Terminal commands",
                "Lines that look like they hold a password are never shown",
                switch("search_commands", settings.search_commands)
            ),
            row(
                "history",
                "Browser history",
                "Also search Brave, Chrome, Firefox, Edge and other browsers",
                switch("search_browsers", settings.search_browsers)
            ),
            row(
                "image",
                "Images and screenshots",
                "Including the text inside screenshots",
                switch("search_images", settings.search_images)
            ),
        )
    };
    let mut video = row(
        "bolt",
        "Hardware acceleration",
        "Lets the graphics card draw pages. Restart Kev to apply",
        switch("hardware_acceleration", settings.hardware_acceleration),
    );
    if linux {
        video += &row(
            "image",
            "Video compatibility mode",
            "Turn on if videos stop or stay black, then restart Kev",
            switch("video_compat", settings.video_compat),
        );
    }
    let video = if cfg!(target_os = "macos") {
        String::new()
    } else {
        format!("<h2 id=s7>Video and graphics</h2><div class=card>{video}</div>")
    };
    let privacy = {
        let mut proxy = format!(
            "<a class=chip href=\"{}\">Set address</a>",
            link("proxy", "choose")
        );
        if !settings.proxy.is_empty() {
            proxy += &format!("<a class=chip href=\"{}\">Off</a>", link("proxy", "off"));
        }
        let address = if settings.proxy.is_empty() {
            "Not set".to_string()
        } else {
            escape(&settings.proxy)
        };
        [
            row(
                "cookie",
                "Hide cookie pop-ups",
                "Removes most cookie consent banners",
                switch("cookie_popups", settings.cookie_popups),
            ),
            row(
                "trash",
                "Forget everything on close",
                "History, cookies and logins last only until you close Kev",
                switch("forget_on_close", settings.forget_on_close),
            ),
            row(
                "lock",
                "Tor mode",
                "All traffic through Tor, nothing kept. Needs the tor service; restarts Kev",
                switch("tor", settings.tor),
            ),
            row(
                "history",
                "New identity",
                "Clears cookies and site data, then restarts Kev",
                format!(
                    "<a class=chip href=\"{}\">New identity</a>",
                    link("identity", "new")
                ),
            ),
            row(
                "globe",
                "Standard time and language",
                "Sites see UTC and English. YouTube may stop after a minute. Needs a restart",
                switch("standard_locale", settings.standard_locale),
            ),
            row(
                "shield",
                "Fingerprint protection",
                "Makes this computer harder for sites to recognise",
                switch("fingerprint_protection", settings.fingerprint_protection),
            ),
            row(
                "globe",
                "Video calls (WebRTC)",
                "Calls need it, but it can reveal your real address",
                switch("webrtc", settings.webrtc),
            ),
            row(
                "link",
                "Proxy",
                &address,
                format!("<div class=chips>{proxy}</div>"),
            ),
        ]
        .concat()
    };
    let restart = if needs_restart(settings) {
        format!(
            "<div class=restart>Restart Kev to apply your changes\
             <a class=\"chip on\" href=\"{}\">Restart now</a></div>",
            link("restart", "now")
        )
    } else {
        String::new()
    };
    let body = format!(
        "<main class=wide><h1>Settings</h1><nav>{nav}</nav><div>\
         <h2 id=s0>Search</h2><div class=card>{}</div>\
         <h2 id=s1>Appearance</h2><div class=card>{}{}{}</div>\
         <h2 id=s2>On startup</h2><div class=card>{}</div>\
         {computer_search}{saver}{video}<h2 id=s4>Security</h2><div class=card>{}{}{}{}</div>\
         <h2 id=s5>Privacy</h2><div class=card>{privacy}{}{}{}</div></div></main>{restart}{picker}",
        row(
            "search",
            "Search engine",
            "Used by the address bar",
            format!("<div class=chips>{engines}</div>")
        ),
        row(
            "palette",
            "Accent color",
            "Toolbar and built-in pages",
            format!("<div class=chips>{colors}</div>")
        ),
        row(
            "image",
            "New tab background",
            "A soft glow, plain, or your own wallpaper",
            format!("<div class=chips>{backgrounds}</div>")
        ),
        row(
            "star",
            "Bookmarks bar",
            "Show it under the address bar",
            switch("bookmarks_bar", settings.bookmarks_bar)
        ),
        row(
            "tabs",
            "Restore tabs",
            "Open the tabs from last time",
            switch("restore_tabs", settings.restore_tabs)
        ),
        row(
            "shield",
            "Safe browsing",
            "Warns about phishing, malware and lookalike addresses",
            switch("safe_browsing", settings.safe_browsing)
        ),
        row(
            "lock",
            "HTTPS only",
            "Warns before opening a page without encryption",
            switch("https_only", settings.https_only)
        ),
        cookie_row,
        row(
            "link",
            "Clean links",
            "Removes tracking parts such as utm and fbclid",
            switch("clean_links", settings.clean_links)
        ),
        row(
            "shield-off",
            "Ad blocker",
            note,
            switch("adblock", settings.adblock)
        ),
        row(
            "history",
            "Browsing history",
            "Removes the list of visited pages",
            clear("history")
        ),
        row(
            "trash",
            "Cookies and site data",
            "Signs you out of websites",
            clear("data")
        ),
    );
    shell("Settings", settings, &body)
}

/// Scales the chosen picture down and hands it to the app.
const WALLPAPER_SCRIPT: &str = "<script>file.onchange=async()=>{\
const bitmap=await createImageBitmap(file.files[0]);\
const scale=Math.min(1,2560/bitmap.width);\
const canvas=Object.assign(document.createElement('canvas'),\
{width:bitmap.width*scale,height:bitmap.height*scale});\
canvas.getContext('2d').drawImage(bitmap,0,0,canvas.width,canvas.height);\
window.ipc.postMessage('TOKEN wallpaper:'+canvas.toDataURL('image/jpeg',0.88).split(',')[1])}</script>";

/// Reads standard base64, as made by `toDataURL`.
pub fn from_base64(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    let (mut bits, mut count) = (0u32, 0);
    for c in text.trim_end_matches('=').bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = (bits << 6) | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count) as u8);
        }
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_section_link_stays_on_the_same_page() {
        assert_eq!(super::page_name("kev://settings#s3"), "kev://settings");
        assert_eq!(super::page_name("kev://history/"), "kev://history");
    }

    #[test]
    fn a_startup_setting_asks_for_a_restart() {
        let mut settings = crate::store::Settings::default();
        super::remember_start(&settings);
        assert!(!super::needs_restart(&settings));
        settings.hardware_acceleration = !settings.hardware_acceleration;
        assert!(super::needs_restart(&settings));
    }

    #[test]
    fn base64_is_decoded() {
        assert_eq!(super::from_base64("a2V2IQ==").unwrap(), b"kev!");
        assert!(super::from_base64("not base64!").is_none());
    }
}
