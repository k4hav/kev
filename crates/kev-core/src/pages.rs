//! Icons and the built-in pages: kev://home, kev://history and kev://settings.

use crate::{
    safety::decode,
    store::{ACCENTS, SEARCH_ENGINES, Settings, Store, host_of},
};
use std::hash::{BuildHasher, RandomState};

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

fn shell(title: &str, settings: &Settings, body: &str) -> String {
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
body{margin:0;min-height:100vh;background:#0d0e13;color:#ececf1;
  font:15px system-ui,sans-serif}
a{color:inherit;text-decoration:none}
main{max-width:720px;margin:0 auto;padding:48px 20px}
h1{font-size:40px;font-weight:800;letter-spacing:-1px;margin:0 0 24px}
h2{font-size:15px;font-weight:700;color:var(--p);margin:30px 0 10px 12px}
.card{display:flex;flex-direction:column;gap:3px;border-radius:28px;overflow:hidden}
.row{display:flex;align-items:center;justify-content:space-between;gap:16px;
  padding:18px 22px;background:#181922;border-radius:6px;flex-wrap:wrap;transition:border-radius .25s}
a.row:hover{background:#22232e;border-radius:20px}
.row small{display:block;color:#cac4d0;margin-top:3px}
.chips{display:flex;gap:6px;flex-wrap:wrap}
.chip{padding:10px 18px;border-radius:999px;background:#ffffff12;font-weight:600;
  transition:border-radius .25s cubic-bezier(.34,1.56,.64,1),background .2s}
.chip:hover{background:#ffffff22}
.chip:active{border-radius:10px}
.chip.on{background:var(--p);color:var(--op);border-radius:14px}
.dot{width:36px;height:36px;border-radius:50%;padding:0;border:3px solid transparent}
.dot.on{border-color:#fff;border-radius:12px}
.switch{width:52px;height:32px;border-radius:999px;background:#49454f;position:relative;flex:none;
  transition:background .2s}
.switch::after{content:'';position:absolute;top:6px;left:6px;width:20px;height:20px;
  border-radius:50%;background:#cac4d0;transition:.3s cubic-bezier(.34,1.56,.64,1)}
.switch.on{background:var(--p)}
.switch.on::after{left:22px;top:4px;width:24px;height:24px;background:var(--op)}
.home{display:flex;flex-direction:column;align-items:center;justify-content:center;
  min-height:100vh;gap:14px;padding:20px;
  background:radial-gradient(60% 55% at 50% 0,color-mix(in srgb,var(--c) 55%,transparent),transparent),
    radial-gradient(40% 40% at 0 100%,color-mix(in srgb,var(--c) 25%,transparent),transparent)}
.orb{width:80px;height:80px;border-radius:30px 30px 30px 10px;display:grid;place-items:center;
  font:800 40px system-ui;color:var(--op);background:var(--p);margin-bottom:8px}
.greet{color:var(--p);font-size:15px;font-weight:600}
.home h1{font-size:40px;font-weight:800;letter-spacing:-1px;margin:0 0 14px;text-align:center}
form{display:flex;align-items:center;gap:12px;width:min(620px,100%);height:64px;padding:0 8px 0 24px;
  background:#1c1d27;border:2px solid transparent;border-radius:999px;transition:border-color .2s}
form:focus-within{border-color:var(--p)}
form input{flex:1;min-width:0;background:none;border:0;outline:0;color:inherit;font:inherit;font-size:17px}
form button{border:0;border-radius:999px;width:56px;height:48px;display:grid;place-items:center;
  background:var(--p);cursor:pointer;flex:none;transition:border-radius .25s cubic-bezier(.34,1.56,.64,1)}
form button:hover{border-radius:16px}
.tiles{display:flex;gap:8px;flex-wrap:wrap;justify-content:center;max-width:640px;margin-top:22px}
.tile{width:100px;padding:12px 6px;display:flex;flex-direction:column;align-items:center;gap:10px;
  font-size:13px;font-weight:600}
.tile b{width:60px;height:60px;border-radius:30px;background:var(--c);display:grid;place-items:center;
  font-size:22px;color:#fff;transition:border-radius .3s cubic-bezier(.34,1.56,.64,1),transform .3s}
.tile:hover b{border-radius:18px;transform:scale(1.08)}
.tile span{max-width:88px;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}
.corner{position:fixed;right:18px;bottom:18px;padding:16px;border-radius:20px;background:var(--c);
  display:flex}
";

/// The page for a kev:// address. `note` describes the ad blocker on this platform.
pub fn render(url: &str, store: &Store, token: &str, note: &str) -> String {
    let settings = store.settings();
    if let Some((_, query)) = url.split_once("kev://blocked") {
        return blocked(&settings, query, token);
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
    match url.trim_end_matches('/') {
        "kev://history" => history(store, &settings),
        "kev://settings" => settings_page(&settings, token, note),
        _ => home(store, &settings),
    }
}

/// Search over files, screenshots, commands and history on this computer.
fn computer(store: &Store, settings: &Settings, token: &str, query: &str) -> String {
    let mut results = String::new();
    for (heading, hits) in crate::search::search(store, query) {
        if hits.is_empty() {
            continue;
        }
        results.push_str(&format!("<h2>{heading}</h2><div class=card>"));
        for hit in hits {
            let text = format!(
                "<div>{}<small>{}</small></div>",
                escape(&hit.title),
                escape(&hit.detail)
            );
            results.push_str(&match hit.target {
                Some(target) => format!(
                    "<a class=row href=\"kev://set?token={token}&key=search_open&value={}\">{text}</a>",
                    crate::safety::encode(&target)
                ),
                None => format!("<div class=row>{text}</div>"),
            });
        }
        results.push_str("</div>");
    }
    if results.is_empty() && !query.is_empty() {
        results = "<h2>No results</h2>".into();
    }
    let body = format!(
        "<main><h1>Search this computer</h1><form action=\"kev://search\">\
         <input name=q placeholder=\"Files, screenshots, commands, history\" value=\"{}\" autofocus autocomplete=off></form>\
         {results}</main>",
        escape(query)
    );
    shell("Computer search", settings, &body)
}

/// Saved pages, with a search box for offline and online search.
fn offline(store: &Store, settings: &Settings, token: &str, query: &str) -> String {
    let rows: String = store
        .search_saved(query)
        .iter()
        .map(|page| {
            format!(
                "<div class=row><div>{}<small>{}</small></div><div class=chips>\
                 <a class=chip href=\"kev://set?token={token}&key=offline_open&value={id}\">Open</a>\
                 <a class=chip href=\"kev://set?token={token}&key=offline_delete&value={id}\">Delete</a></div></div>",
                escape(&page.title),
                escape(&page.url),
                id = escape(&page.id),
            )
        })
        .collect();
    let rows = if rows.is_empty() {
        "<div class=row><div>Nothing here yet<small>Press Ctrl+S on a page to save it</small></div></div>".into()
    } else {
        rows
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
        "<main><h1>Offline pages</h1><form action=\"kev://offline\">\
         <input name=q placeholder=\"Search saved pages\" value=\"{}\" autocomplete=off></form>\
         <h2>Saved</h2><div class=card>{rows}</div>{online}</main>",
        escape(query)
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
    let mut links: Vec<(String, String)> = store
        .bookmarks()
        .into_iter()
        .take(8)
        .map(|p| (p.url, p.title))
        .collect();
    if links.is_empty() {
        links = [
            ("https://youtube.com", "YouTube"),
            ("https://github.com", "GitHub"),
            ("https://wikipedia.org", "Wikipedia"),
            ("https://reddit.com", "Reddit"),
        ]
        .map(|(url, name)| (url.to_string(), name.to_string()))
        .into();
    }
    let tiles: String = links
        .iter()
        .map(|(url, name)| {
            let letter: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
            format!(
                "<a class=tile href=\"{}\"><b>{}</b><span>{}</span></a>",
                escape(url),
                escape(&letter),
                escape(name)
            )
        })
        .collect();
    // Each engine takes the query in a "q" parameter
    let action = settings.search_url().trim_end_matches("?q=");
    let search = icon("search", "#cac4d0");
    let gear = icon("settings", "#cac4d0");
    let go = icon("forward", settings.colors().on_primary);
    let body = format!(
        "<div class=home><div class=orb>k</div><div class=greet id=g></div><h1>What are you looking for?</h1>\
         <form action=\"{action}\">{search}<input name=q placeholder=\"Search the web\" required autocomplete=off>\
         <button title=Search>{go}</button></form><div class=tiles>{tiles}</div></div>\
         <a class=corner href=\"kev://settings\" title=Settings>{gear}</a>\
         <script>const h=new Date().getHours();\
         g.textContent=h<12?'Good morning':h<17?'Good afternoon':'Good evening'</script>"
    );
    shell("New tab", settings, &body)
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
            format!("<a class=row href=\"{url}\"><div>{title}<small>{url}</small></div></a>")
        })
        .collect();
    if rows.is_empty() {
        rows = "<div class=row>No history yet.</div>".into();
    }
    let body = format!("<main><h1>History</h1><div class=card>{rows}</div></main>");
    shell("History", settings, &body)
}

fn settings_page(settings: &Settings, token: &str, note: &str) -> String {
    let link = |key: &str, value: &str| format!("kev://set?token={token}&key={key}&value={value}");
    let row = |title: &str, hint: &str, control: String| {
        format!("<div class=row><div>{title}<small>{hint}</small></div>{control}</div>")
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
    let clear = |value: &str| format!("<a class=chip href=\"{}\">Clear</a>", link("clear", value));
    let cookie_row = if cfg!(target_os = "linux") {
        row(
            "Block third-party cookies",
            "Some sign-in pages may need this off",
            switch("third_party_cookies", settings.third_party_cookies),
        )
    } else {
        String::new()
    };
    let saver = if cfg!(target_os = "linux") {
        format!(
            "<h2>Performance</h2><div class=card>{}</div>",
            row(
                "Memory saver",
                "Frees the memory of tabs you have not used for 10 minutes",
                switch("memory_saver", settings.memory_saver)
            )
        )
    } else {
        String::new()
    };
    let body = format!(
        "<main><h1>Settings</h1>\
         <h2>Search</h2><div class=card>{}</div>\
         <h2>Appearance</h2><div class=card>{}{}</div>\
         <h2>On startup</h2><div class=card>{}</div>\
         {saver}<h2>Security</h2><div class=card>{}{}{}{}</div>\
         <h2>Privacy</h2><div class=card>{}{}{}</div></main>",
        row(
            "Search engine",
            "Used by the address bar",
            format!("<div class=chips>{engines}</div>")
        ),
        row(
            "Accent color",
            "Toolbar and built-in pages",
            format!("<div class=chips>{colors}</div>")
        ),
        row(
            "Bookmarks bar",
            "Show it under the address bar",
            switch("bookmarks_bar", settings.bookmarks_bar)
        ),
        row(
            "Restore tabs",
            "Open the tabs from last time",
            switch("restore_tabs", settings.restore_tabs)
        ),
        row(
            "Safe browsing",
            "Warns about phishing, malware and lookalike addresses",
            switch("safe_browsing", settings.safe_browsing)
        ),
        row(
            "HTTPS only",
            "Warns before opening a page without encryption",
            switch("https_only", settings.https_only)
        ),
        cookie_row,
        row(
            "Clean links",
            "Removes tracking parts such as utm and fbclid",
            switch("clean_links", settings.clean_links)
        ),
        row("Ad blocker", note, switch("adblock", settings.adblock)),
        row(
            "Browsing history",
            "Removes the list of visited pages",
            clear("history")
        ),
        row(
            "Cookies and site data",
            "Signs you out of websites",
            clear("data")
        ),
    );
    shell("Settings", settings, &body)
}
