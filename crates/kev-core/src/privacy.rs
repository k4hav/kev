//! The full-page Privacy Centre: every protection, what it gives and what it costs.

use crate::{
    pages::{icon, needs_restart, shell},
    store::{Settings, Store},
};
use std::sync::atomic::{AtomicBool, Ordering};

pub struct Switch {
    /// The name in settings.txt.
    pub key: &'static str,
    pub title: &'static str,
    pub good: &'static str,
    pub bad: &'static str,
    /// Value for normal browsing.
    pub default: bool,
    /// Value for maximum protection.
    pub strict: bool,
    /// True when "off" is the private choice.
    pub inverted: bool,
}

const fn switch(
    key: &'static str,
    title: &'static str,
    good: &'static str,
    bad: &'static str,
    default: bool,
    strict: bool,
) -> Switch {
    Switch {
        key,
        title,
        good,
        bad,
        default,
        strict,
        inverted: false,
    }
}

/// A switch that shares something when it is on.
const fn sharing(mut switch: Switch) -> Switch {
    switch.inverted = true;
    switch
}

pub const GROUPS: [(&str, &str, &str, &[Switch]); 5] = [
    (
        "Blocking",
        "shield",
        "Things that never get the chance to load.",
        &[
            switch(
                "adblock",
                "Block ads and trackers",
                "Faster pages and far fewer companies watching you.",
                "A few sites sulk and ask you to turn it off.",
                true,
                true,
            ),
            switch(
                "cookie_popups",
                "Hide cookie pop-ups",
                "No more \"We value your privacy\" from people who clearly don't.",
                "Rarely a page stays frozen behind a hidden banner.",
                true,
                true,
            ),
            switch(
                "safe_browsing",
                "Safe browsing",
                "Warns you before known phishing and malware sites.",
                "A list cannot know about a trap made five minutes ago.",
                true,
                true,
            ),
            switch(
                "block_popups",
                "Block pop-up windows",
                "Pages cannot open windows on their own.",
                "Some bank and login windows need you to turn this off.",
                true,
                true,
            ),
            switch(
                "block_3p_scripts",
                "Block third-party scripts",
                "Stops most tracking code before it runs.",
                "Breaks many sites: videos, comments, payments. You were warned.",
                false,
                true,
            ),
            switch(
                "block_3p_frames",
                "Block third-party frames",
                "No hidden pages from other companies inside the page.",
                "Embedded videos, maps and payment boxes disappear.",
                false,
                true,
            ),
            switch(
                "block_javascript",
                "Block all JavaScript",
                "The strongest protection there is. Trackers simply cannot run.",
                "Most of the modern web becomes a blank page. YouTube included.",
                false,
                false,
            ),
        ],
    ),
    (
        "Connection",
        "lock",
        "What travels between you and the site.",
        &[
            switch(
                "https_only",
                "HTTPS only",
                "Nobody on your Wi-Fi can read or change the pages.",
                "Very old HTTP-only sites will not open.",
                true,
                true,
            ),
            switch(
                "third_party_cookies",
                "Block third-party cookies",
                "Companies cannot follow you from site to site with cookies.",
                "Some \"sign in with\" buttons may need another try.",
                true,
                true,
            ),
            switch(
                "clean_links",
                "Clean tracking links",
                "Removes click trackers and skips redirect pages.",
                "A rare link that relies on them may not work.",
                true,
                true,
            ),
            switch(
                "block_pings",
                "Block link pings",
                "Stops the background reports that say which links you clicked.",
                "A rare site may not save something it sends while you leave. Advertisers will grieve.",
                true,
                true,
            ),
            sharing(switch(
                "webrtc",
                "Allow video calls (WebRTC)",
                "Meet, Discord and other calls work in the browser.",
                "Can reveal your real IP address, even behind a proxy.",
                false,
                false,
            )),
        ],
    ),
    (
        "Fingerprinting",
        "globe",
        "Making your computer look like everyone else's.",
        &[
            switch(
                "fingerprint_protection",
                "Fingerprint protection",
                "Adds noise to canvas, audio and graphics card details.",
                "Some drawing or bot-check pages may misbehave.",
                true,
                true,
            ),
            switch(
                "standard_locale",
                "Standard time and language",
                "Sites see UTC and English instead of India time.",
                "YouTube can stop after a minute, and clocks look wrong. Restart needed.",
                false,
                true,
            ),
            switch(
                "block_webgl",
                "Block WebGL (3D graphics)",
                "Hides a very detailed fingerprint of your graphics card.",
                "3D maps, browser games and some editors stop working.",
                false,
                true,
            ),
            switch(
                "block_webaudio",
                "Block Web Audio",
                "Removes the audio fingerprinting trick.",
                "Some web players and games go silent.",
                false,
                true,
            ),
        ],
    ),
    (
        "Site permissions",
        "settings",
        "What a page may ask you for.",
        &[
            switch(
                "block_location",
                "Always block location",
                "No site learns where you are, and no pop-up asks.",
                "Maps cannot find you. You still know where you are, hopefully.",
                false,
                true,
            ),
            switch(
                "block_camera",
                "Always block camera and microphone",
                "No page can ever see or hear you.",
                "Video calls and voice search will not work.",
                false,
                true,
            ),
            switch(
                "block_notifications",
                "Always block notifications",
                "No \"Click Allow to continue\" spam, ever.",
                "No web alerts for chat or mail either.",
                false,
                true,
            ),
            switch(
                "block_autoplay",
                "Block autoplay",
                "Videos wait until you press play.",
                "One extra click on video sites.",
                false,
                true,
            ),
        ],
    ),
    (
        "Your data",
        "trash",
        "What Kev remembers after you leave.",
        &[
            sharing(switch(
                "save_history",
                "Keep browsing history",
                "Find pages again and get them in search.",
                "Anyone using your computer can read it. Yes, that too.",
                true,
                false,
            )),
            sharing(switch(
                "remember_logins",
                "Remember site passwords",
                "Fewer passwords to type on login pop-ups.",
                "Saved credentials stay on this computer.",
                true,
                false,
            )),
            sharing(switch(
                "restore_tabs",
                "Reopen tabs on start",
                "Carry on where you stopped.",
                "Your 47 open tabs come back to haunt you.",
                false,
                false,
            )),
            switch(
                "clear_downloads_on_close",
                "Forget the downloads list",
                "The list is empty on the next start. Files stay.",
                "You will have to find that PDF yourself.",
                false,
                true,
            ),
            switch(
                "block_storage",
                "Block site storage",
                "Sites cannot keep identifiers in local storage.",
                "Many sites forget settings or refuse to work.",
                false,
                false,
            ),
            switch(
                "forget_on_close",
                "Forget everything on close",
                "History, cookies and logins vanish when Kev closes.",
                "You sign in again every single time. Restart needed.",
                false,
                true,
            ),
        ],
    ),
];

pub fn switches() -> impl Iterator<Item = &'static Switch> {
    GROUPS.iter().flat_map(|group| group.3)
}

/// Switches the engine on this system gives us no way to honour.
fn unavailable(key: &str) -> bool {
    match key {
        "standard_locale" => !cfg!(target_os = "linux"),
        // Safari's engine never saves passwords for an app like Kev
        "remember_logins" => cfg!(target_os = "macos"),
        _ => false,
    }
}

fn toggle(switch: &Switch, settings: &Settings, locked: bool) -> String {
    if unavailable(switch.key) {
        return format!(
            "<div class=opt><div class=say><b>{}</b><p class=good>{}</p>\
             <p class=bad>Not available on this system.</p></div></div>",
            switch.title, switch.good,
        );
    }
    let on = settings.flag(switch.key);
    let bit = |value: bool| u8::from(value);
    format!(
        "<div class=opt><div class=say><b>{}</b><p class=good>{}</p><p class=bad>{}</p></div>\
         <button class=\"switch{}\" data-k={} data-on={} data-def={} data-max={} data-inv={}{}\
         ></button></div>",
        switch.title,
        switch.good,
        switch.bad,
        if on { " on" } else { "" },
        switch.key,
        bit(on),
        bit(switch.default),
        bit(switch.strict),
        bit(switch.inverted),
        if locked {
            " disabled title=\"Locked by Tor mode\""
        } else {
            ""
        },
    )
}

const LOCKED_BY_TOR: [&str; 5] = [
    "https_only",
    "webrtc",
    "restore_tabs",
    "fingerprint_protection",
    "standard_locale",
];

pub(crate) fn page(url: &str, store: &Store, token: &str) -> String {
    // Only the first page after a save: a restored tab must not ask again
    let saved_now = url.contains("saved") && SAVED.swap(false, Ordering::Relaxed);
    let settings = store.settings();
    let link = |key: &str, value: &str| format!("kev://set?token={token}&key={key}&value={value}");
    let colour = settings.colors().primary;

    // The sidebar, the panels and the overview's rows all follow the same list
    let item = |id: &str, mark: &str, name: &str| {
        format!(
            "<button class=item data-to={id}>{}<span>{name}</span><i></i></button>",
            icon(mark, "currentColor")
        )
    };
    let mut nav = item("overview", "home", "Overview") + &item("anonymity", "link", "Anonymity");
    let mut panels = String::new();
    let mut summary = String::new();
    for (name, mark, note, list) in GROUPS {
        let id = name.split(' ').next().unwrap_or(name).to_lowercase();
        let rows: String = list
            .iter()
            .map(|s| toggle(s, &settings, settings.tor && LOCKED_BY_TOR.contains(&s.key)))
            .collect();
        nav.push_str(&item(&id, mark, name));
        panels.push_str(&format!(
            "<section class=panel id={id}><h2>{name}</h2><p class=intro>{note}</p>\
             <div class=card>{rows}</div></section>"
        ));
        summary.push_str(&format!(
            "<button class=\"row sum\" data-to={id}><span class=lead>{}</span>\
             <span class=text>{name}<small></small></span><span class=cells></span></button>",
            icon(mark, colour),
        ));
    }

    let proxy = if settings.proxy.is_empty() {
        format!(
            "<a class=chip href=\"{}\">Set proxy</a>",
            link("proxy", "choose")
        )
    } else {
        format!(
            "<a class=chip href=\"{}\">Change proxy</a><a class=chip href=\"{}\">Turn proxy off</a>",
            link("proxy", "choose"),
            link("proxy", "off")
        )
    };
    let tor = if settings.tor {
        format!(
            "<a class=\"chip on\" href=\"{}\">Leave Tor mode</a>",
            link("tor", "off")
        )
    } else {
        format!(
            "<a class=\"chip on\" href=\"{}\">Turn on Tor</a>",
            link("tor", "on")
        )
    };

    // Systems without native dialogs ask these questions on the page
    let question = url.split_once('?').map_or("", |(_, q)| q);
    let ask = |title: &str, text: &str, button: String| {
        format!(
            "<div class=veil><div class=modal><h2>{title}</h2><p>{text}</p>{button}\
             <a class=\"big ghost\" href=\"kev://privacy\">Cancel</a></div></div>"
        )
    };
    let overlay = if question == "confirm-identity" {
        ask(
            "New identity?",
            "Your tabs close, cookies and site data are erased, and Kev restarts.",
            format!(
                "<a class=big href=\"{}\">Yes, wipe me</a>",
                link("identity", "sure")
            ),
        )
    } else if question == "ask-proxy" {
        ask(
            "Proxy address",
            "For example socks5://127.0.0.1:9050",
            format!(
                "<form id=proxy data-go=\"{}\"><input id=address value=\"{}\" autofocus \
                 autocomplete=off spellcheck=false><button class=big>Save</button></form>",
                link("proxy_set", ""),
                settings.proxy.replace(['"', '<', '>'], ""),
            ),
        )
    } else if question == "no-proxy" {
        ask(
            "Nothing was sent",
            "Tor or a proxy is on, but this system cannot use it (macOS 14 or newer is \
             needed). Kev will not go online without it.",
            format!(
                "<a class=big href=\"{}\">Leave Tor mode</a><a class=\"big ghost\" href=\"{}\">\
                 Turn the proxy off</a>",
                link("tor", "off"),
                link("proxy", "off")
            ),
        )
    } else if !settings.onboarded {
        format!(
            "<div class=veil><div class=modal><div class=orb>{}</div>\
             <h2>Before you browse</h2>\
             <p>Do you want to set up your privacy, or do you trust a developer you have \
             probably never met?</p>\
             <a class=\"big pulse\" href=\"{}\">Default: trust the developer</a>\
             <small>Solid protection, and websites still work.</small>\
             <a class=\"big ghost\" href=\"{}\">Let me configure it myself</a>\
             <small>Every switch, with the good news and the bad news.</small></div></div>",
            icon("shield", colour),
            link("onboard", "default"),
            link("onboard", "custom"),
        )
    } else if needs_restart(&settings) || saved_now {
        format!(
            "<div class=veil id=restart><div class=\"modal shake\"><div class=orb>{}</div>\
             <h2>Restart Kev. Yes, now.</h2>\
             <p>{} Your normal tabs come back.</p>\
             <a class=\"big pulse\" href=\"{}\">Restart now</a>\
             <button class=later id=later>Later, I enjoy old settings</button></div></div>",
            icon("reload", colour),
            if needs_restart(&settings) {
                "Some of your new settings are doing absolutely nothing until Kev restarts."
            } else {
                "Saved. Restart so that every tab starts clean with your new settings."
            },
            link("restart", "now"),
        )
    } else {
        String::new()
    };

    let route = if settings.tor {
        "Tor is on"
    } else if !settings.proxy.is_empty() {
        "Going through your proxy"
    } else {
        "Direct connection"
    };

    let saved = if saved_now {
        "<div class=toast>Saved. Your future self says thanks.</div>"
    } else {
        ""
    };

    let body = format!(
        "<style>{STYLE}</style><main class=\"wide pc\"><h1>Privacy Centre</h1><nav>{nav}</nav><div>\
         <section class=panel id=overview>\
         <div class=\"card score\"><div class=figure><b id=score></b><span>of your switches \
         protect you</span></div><p id=verdict></p>\
         <div class=presets><button class=chip data-preset=def>Use sensible defaults</button>\
         <button class=chip data-preset=max>Lock everything down</button></div></div>\
         <div class=card><button class=\"row sum\" data-to=anonymity><span class=lead>{}</span>\
         <span class=text>Anonymity<small>{route}</small></span></button>{summary}</div>\
         <p class=foot><a href=kev://settings>All other settings</a></p></section>\
         <section class=panel id=anonymity><h2>Anonymity</h2>\
         <p class=intro>Tor hides your address. A proxy moves it. These apply at once.</p>\
         <div class=\"card net\"><div class=acts>{tor}<a class=chip href=\"{}\">New identity</a>\
         {proxy}</div><p class=good>Sites cannot see where you really are.</p>\
         <p class=bad>Tor is slow, many sites throw captchas, and Kev is not the Tor Browser.</p>\
         </div></section>{panels}</div></main>\
         <div class=bar id=bar><span id=count></span><button class=chip id=discard>Discard</button>\
         <button class=\"chip on\" id=save data-go=\"{}\">Save changes</button></div>\
         {saved}{overlay}<script>{SCRIPT}</script>",
        icon("link", colour),
        link("identity", "new"),
        link("privacy_save", ""),
    );
    shell("Privacy Centre", &settings, &body)
}

const STYLE: &str = "
.pc{padding-bottom:130px}
.pc nav button,.sum{font:inherit;color:inherit;border:0;background:none;text-align:left;cursor:pointer}
.item{display:flex;align-items:center;gap:12px;padding:10px 12px;border-radius:10px;font-weight:500;
  color:#c3c1cd;transition:background .15s,color .15s}
.pc .item{color:#c3c1cd}
.item svg{width:18px;height:18px;opacity:.75}
.item span{flex:1}
.item:hover{background:var(--soft)}
.pc .item.here{background:var(--c);color:#fff}
.item i{width:7px;height:7px;border-radius:50%}
.item.dirty i{background:var(--p)}
.panel{display:none}.panel.here{display:block;animation:rise .2s ease-out}
.pc h2{font-size:20px;letter-spacing:-.3px;text-transform:none;color:inherit;margin:0 0 4px}
.intro{color:var(--muted);margin:0 0 16px}
.score{padding:22px 22px 20px;margin-bottom:14px;gap:12px}
.figure{display:flex;align-items:baseline;gap:12px;flex-wrap:wrap}
.figure b{font-size:48px;line-height:1;letter-spacing:-2px;color:var(--p);
  font-variant-numeric:tabular-nums}
.figure span,.score p{color:var(--muted)}.score p{margin:0;min-height:20px}
.presets,.acts{display:flex;gap:8px;flex-wrap:wrap}
.sum{width:100%}.sum:hover{background:var(--soft)}
.row.sum+.row.sum{border-top:1px solid var(--line)}
.cells{display:flex;gap:4px}
.cells i{width:9px;height:18px;border-radius:3px;background:#ffffff17;transition:background .2s}
.cells i.safe{background:var(--p)}
.net{padding:18px}.acts{margin-bottom:12px}
.opt{display:flex;gap:20px;align-items:center;padding:15px 18px}
.opt+.opt{border-top:1px solid var(--line)}
.say{flex:1;min-width:0}.say b{font-weight:600}
.good,.bad{margin:4px 0 0;padding-left:16px;text-indent:-16px;font-size:12.5px;color:var(--muted)}
.good::before{content:'+';display:inline-block;width:16px;text-indent:0;color:#6fd69a;font-weight:700}
.bad::before{content:'\\2212';display:inline-block;width:16px;text-indent:0;color:#ff9d8a;
  font-weight:700}
button.switch{border:0;padding:0;cursor:pointer;transition:background .25s}
button.switch:disabled{opacity:.45;cursor:not-allowed}
button:focus-visible{outline:2px solid var(--p);outline-offset:-2px}
.opt.changed .say b::after{content:' \\2022';color:var(--p)}
.foot{margin:16px 4px;color:var(--muted);font-size:13px}.foot a{text-decoration:underline}
@media(max-width:760px){.pc nav{display:flex;flex-direction:row;overflow-x:auto;position:static;
  margin-bottom:16px}.item{white-space:nowrap}.cells{display:none}}
.bar{position:fixed;left:50%;bottom:22px;display:flex;gap:12px;align-items:center;
  padding:10px 10px 10px 22px;z-index:3;background:#1d1e25;border:1px solid var(--p);border-radius:999px;
  box-shadow:0 20px 50px #000c;white-space:nowrap;font-weight:600;
  transform:translate(-50%,160%);transition:transform .25s ease-out}
.bar.show{transform:translate(-50%,0)}
.toast{position:fixed;left:50%;top:18px;transform:translateX(-50%);padding:10px 20px;
  border-radius:999px;background:var(--p);color:var(--op);font-weight:600;z-index:3;
  animation:toast 3.5s ease forwards}
@keyframes toast{0%{opacity:0;top:0}10%,85%{opacity:1;top:18px}100%{opacity:0;top:0;visibility:hidden}}
.veil{position:fixed;inset:0;display:grid;place-items:center;padding:20px;z-index:10;
  background:#05060acc;backdrop-filter:blur(10px);animation:fade .3s both;overflow:auto}
@keyframes fade{from{opacity:0}}
.modal{display:flex;flex-direction:column;align-items:center;text-align:center;gap:8px;
  width:min(460px,100%);padding:32px 30px;background:var(--card);border:1px solid var(--p);
  border-radius:28px;box-shadow:0 30px 90px #000d;animation:pop .45s cubic-bezier(.2,.9,.3,1.4) both}
@keyframes pop{from{opacity:0;transform:scale(.8) translateY(30px)}}
.modal h2{all:unset;font-size:26px;font-weight:750}
.modal p{color:var(--muted);margin:0 0 12px}.modal small{color:var(--muted);margin-bottom:8px}
.orb{width:68px;height:68px;border-radius:50%;display:grid;place-items:center;background:var(--soft)}
.orb svg{width:32px;height:32px;stroke:var(--p)}
.big{width:100%;padding:15px;border-radius:999px;background:var(--p);color:var(--op);
  font-weight:700;font-size:15px}
.big.ghost{background:var(--soft);color:inherit;border:1px solid var(--line)}
.pulse{animation:glow 1.4s ease-in-out infinite}
@keyframes glow{50%{box-shadow:0 0 0 9px #ffffff12;transform:scale(1.025)}}
.shake{animation:pop .45s both,shake .5s .5s 2}
@keyframes shake{25%{transform:translateX(-9px)}75%{transform:translateX(9px)}}
#proxy{display:flex;flex-direction:column;gap:10px;width:100%}
#proxy input{padding:13px 16px;border-radius:14px;border:1px solid var(--line);background:var(--soft);
  color:inherit;font:inherit}
#proxy button{border:0;cursor:pointer}
.later{background:none;border:0;color:var(--muted);font:inherit;font-size:11px;cursor:pointer;
  margin-top:6px;opacity:0;pointer-events:none;transition:opacity .4s}
.later.show{opacity:.7;pointer-events:auto}
";

/// Call right before showing `kev://privacy?saved`.
pub fn saved() {
    SAVED.store(true, Ordering::Relaxed);
}

static SAVED: AtomicBool = AtomicBool::new(false);

const SCRIPT: &str = "
const all = [...document.querySelectorAll('button.switch')];
const $ = id => document.getElementById(id);
const on = b => b.classList.contains('on') ? 1 : 0;
const changed = () => all.filter(b => on(b) != b.dataset.on);
const verdicts = [[0, 'Bold. Advertisers would like to send you flowers.'],
  [35, 'You lock the front door and leave the windows open.'],
  [55, 'Sensible. Normal websites still like you.'],
  [75, 'Suspicious of everyone. Good instincts.'],
  [92, 'Maximum paranoia. Some websites will cry, and so might you.']];
function refresh() {
  const safe = b => on(b) != b.dataset.inv;
  const score = Math.round(100 * all.filter(safe).length / all.length);
  $('score').textContent = score + '%';
  $('verdict').textContent = verdicts.filter(v => score >= v[0]).pop()[1];
  const count = changed().length;
  for (const b of all) b.parentElement.classList.toggle('changed', on(b) != b.dataset.on);
  for (const panel of document.querySelectorAll('.panel')) {
    const own = [...panel.querySelectorAll('button.switch')];
    if (!own.length) continue;
    const row = document.querySelector('.sum[data-to=' + panel.id + ']');
    row.querySelector('small').textContent = own.filter(safe).length + ' of ' + own.length
      + ' protecting you';
    row.querySelector('.cells').replaceChildren(...own.map(b => {
      const cell = document.createElement('i');
      cell.className = safe(b) ? 'safe' : '';
      return cell;
    }));
    document.querySelector('.item[data-to=' + panel.id + ']')
      .classList.toggle('dirty', own.some(b => on(b) != b.dataset.on));
  }
  $('count').textContent = count + (count == 1 ? ' change not saved' : ' changes not saved');
  $('bar').classList.toggle('show', count > 0);
}
// One panel at a time, and the same one again after a save or reload
function show(name) {
  if (!$(name)) name = 'overview';
  for (const panel of document.querySelectorAll('.panel'))
    panel.classList.toggle('here', panel.id == name);
  for (const item of document.querySelectorAll('.item'))
    item.classList.toggle('here', item.dataset.to == name);
  try { sessionStorage.setItem('panel', name); } catch {}
  scrollTo(0, 0);
}
for (const button of document.querySelectorAll('[data-to]'))
  button.onclick = () => show(button.dataset.to);
let last = 'overview';
try { last = sessionStorage.getItem('panel') || last; } catch {}
show(location.search == '?setup' ? 'overview' : last);
for (const b of all) b.onclick = () => { b.classList.toggle('on'); refresh(); };
for (const p of document.querySelectorAll('[data-preset]')) p.onclick = () => {
  for (const b of all) if (!b.disabled) b.classList.toggle('on', b.dataset[p.dataset.preset] == 1);
  refresh();
};
$('discard').onclick = () => {
  for (const b of all) b.classList.toggle('on', b.dataset.on == 1);
  refresh();
};
$('save').onclick = () => {
  location.href = $('save').dataset.go + changed().map(b => b.dataset.k + ':' + (on(b) ? 'on' : 'off'));
};
const proxy = $('proxy');
if (proxy) proxy.onsubmit = e => {
  e.preventDefault();
  location.href = proxy.dataset.go + encodeURIComponent($('address').value.trim());
};
const later = $('later');
if (later) {
  setTimeout(() => later.classList.add('show'), 4000);
  later.onclick = () => $('restart').remove();
}
refresh();
";

#[cfg(test)]
mod tests {
    use crate::store::Store;

    #[test]
    fn every_switch_is_saved_and_starts_at_its_default() {
        let dir = std::env::temp_dir().join(format!("kev-privacy-{}", std::process::id()));
        let store = Store::new(dir.join("c"), dir.join("d"));
        for switch in super::switches() {
            assert_eq!(
                store.settings().flag(switch.key),
                switch.default,
                "{}",
                switch.key
            );
            for value in [!switch.default, switch.default] {
                store.set(switch.key, if value { "on" } else { "off" });
                assert_eq!(store.settings().flag(switch.key), value, "{}", switch.key);
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
