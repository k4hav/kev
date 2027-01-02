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

    let mut sections = String::new();
    for (index, (name, mark, note, list)) in GROUPS.iter().enumerate() {
        let rows: String = list
            .iter()
            .map(|s| toggle(s, &settings, settings.tor && LOCKED_BY_TOR.contains(&s.key)))
            .collect();
        sections.push_str(&format!(
            "<section style=\"animation-delay:{}ms\"><header><span class=lead>{}</span>\
             <div><h3>{name}</h3><small>{note}</small></div></header>{rows}</section>",
            120 + index * 80,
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

    let saved = if saved_now {
        "<div class=toast>Saved. Your future self says thanks.</div>"
    } else {
        ""
    };

    let body = format!(
        "<style>{STYLE}</style><div class=pc>\
         <div class=hero><div class=radar><i></i><i></i><i></i>{}</div>\
         <h1>Privacy Centre</h1><p id=verdict></p>\
         <div class=meter><span id=fill></span></div><small id=score></small>\
         <div class=presets><button class=chip data-preset=def>Default (sensible)</button>\
         <button class=chip data-preset=max>Maximum (paranoid)</button></div></div>\
         <section class=net><header><span class=lead>{}</span><div><h3>Anonymity</h3>\
         <small>Tor hides your address. A proxy moves it. These apply at once.</small></div>\
         </header><div class=acts>{tor}<a class=chip href=\"{}\">New identity</a>{proxy}</div>\
         <p class=good>Sites cannot see where you really are.</p>\
         <p class=bad>Tor is slow, many sites throw captchas, and Kev is not the Tor Browser.</p>\
         </section><div class=grid>{sections}</div>\
         <p class=foot><a class=chip href=kev://settings>All other settings</a></p></div>\
         <div class=bar id=bar><span id=count></span><button class=chip id=discard>Discard</button>\
         <button class=\"chip on\" id=save data-go=\"{}\">Save changes</button></div>\
         {saved}{overlay}<script>{SCRIPT}</script>",
        icon("shield", colour),
        icon("lock", colour),
        link("identity", "new"),
        link("privacy_save", ""),
    );
    shell("Privacy Centre", &settings, &body)
}

const STYLE: &str = "
.pc{max-width:1120px;margin:0 auto;padding:36px 24px 130px}
.hero{display:flex;flex-direction:column;align-items:center;text-align:center;margin-bottom:28px;
  animation:rise .5s ease-out both}
.hero h1{margin:14px 0 6px;font-size:40px}
.hero p{margin:0 0 14px;color:var(--muted);min-height:20px}
.radar{position:relative;width:96px;height:96px;display:grid;place-items:center}
.radar svg{width:40px;height:40px;stroke:var(--p)}
.radar i{position:absolute;inset:18px;border:1px solid var(--p);border-radius:50%;opacity:0;
  animation:ring 3s ease-out infinite}
.radar i:nth-child(2){animation-delay:1s}.radar i:nth-child(3){animation-delay:2s}
@keyframes ring{from{transform:scale(.7);opacity:.8}to{transform:scale(1.9);opacity:0}}
.meter{width:min(420px,100%);height:8px;border-radius:9px;background:var(--soft);overflow:hidden}
.meter span{display:block;height:100%;width:0;border-radius:9px;background:var(--p);
  transition:width .7s cubic-bezier(.2,.9,.3,1.3)}
.hero>small{color:var(--muted);margin-top:6px}
.presets,.acts{display:flex;gap:8px;flex-wrap:wrap;justify-content:center;margin-top:14px}
.grid{columns:2 440px;column-gap:18px}
section{break-inside:avoid;background:var(--card);border:1px solid var(--line);border-radius:20px;
  padding:6px 20px 8px;margin-bottom:18px;animation:rise .5s ease-out both;
  transition:border-color .25s}
section:hover{border-color:#ffffff2b}
section header{display:flex;gap:14px;align-items:center;padding:14px 0}
h3{margin:0;font-size:17px}
section small{color:var(--muted)}
.net{padding-bottom:14px}.net .acts{justify-content:flex-start;margin:0 0 10px}
.opt{display:flex;gap:16px;align-items:center;padding:13px 0;border-top:1px solid var(--line)}
.say{flex:1;min-width:0}.say b{font-weight:600}
.good,.bad{margin:3px 0 0;font-size:12.5px;color:var(--muted)}
.good::before{content:'+ ';color:#6fd69a;font-weight:700}
.bad::before{content:'\\2212  ';color:#ff9d8a;font-weight:700}
button.switch{border:0;padding:0;cursor:pointer;transition:background .25s,transform .15s}
button.switch:active{transform:scale(.88)}
button.switch:disabled{opacity:.45;cursor:not-allowed}
.switch::after{transition:left .3s cubic-bezier(.3,1.6,.5,1)}
.opt.changed .say b::after{content:' \\2022';color:var(--p)}
.foot{text-align:center}
.bar{position:fixed;left:50%;bottom:22px;display:flex;gap:12px;align-items:center;
  padding:10px 10px 10px 22px;background:#1d1e25;border:1px solid var(--p);border-radius:999px;
  box-shadow:0 20px 50px #000c;white-space:nowrap;font-weight:600;
  transform:translate(-50%,160%);transition:transform .4s cubic-bezier(.2,.9,.3,1.3);z-index:3}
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
  const safe = all.filter(b => on(b) != b.dataset.inv).length;
  const score = Math.round(100 * safe / all.length);
  $('fill').style.width = score + '%';
  $('score').textContent = score + '% locked down';
  $('verdict').textContent = verdicts.filter(v => score >= v[0]).pop()[1];
  const count = changed().length;
  for (const b of all) b.parentElement.classList.toggle('changed', on(b) != b.dataset.on);
  $('count').textContent = count + (count == 1 ? ' change not saved' : ' changes not saved');
  $('bar').classList.toggle('show', count > 0);
}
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
