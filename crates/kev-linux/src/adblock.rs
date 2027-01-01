//! Ad blocking: EasyList rules become WebKit content-blocking rules, plus a YouTube script.

use adblock::lists::{FilterSet, ParseOptions};
use gtk::{
    gio,
    glib::{
        self,
        translate::{ToGlibPtr, from_glib_full},
    },
};
use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    ffi::CString,
    os::unix::ffi::OsStringExt,
    path::Path,
    rc::Rc,
    sync::mpsc,
    time::{Duration, SystemTime},
};
use webkit2gtk::{
    UserContentInjectedFrames, UserContentManager, UserContentManagerExt, UserScript,
    UserScriptInjectionTime, ffi,
};

const LISTS: [(&str, &str); 2] = [
    ("easylist.txt", "https://easylist.to/easylist/easylist.txt"),
    (
        "easyprivacy.txt",
        "https://easylist.to/easylist/easyprivacy.txt",
    ),
];
/// Which optional rules to build.
const COOKIES: u8 = 1;
const EXTRA_RULES: [(u8, &str); 2] = [
    (2, "*$script,third-party"),
    (4, "*$subdocument,third-party"),
];

fn options(settings: &kev_core::store::Settings) -> u8 {
    u8::from(settings.cookie_popups) * COOKIES
        + u8::from(settings.block_3p_scripts) * 2
        + u8::from(settings.block_3p_frames) * 4
}

/// Used when cookie pop-ups are to be hidden.
const COOKIE_LIST: (&str, &str) = (
    "cookies.txt",
    "https://secure.fanboy.co.nz/fanboy-cookiemonster.txt",
);
/// Lists older than this are downloaded again.
const MAX_AGE: Duration = Duration::from_secs(4 * 24 * 60 * 60);

/// Always blocked, even before the lists are downloaded.
const BUILT_IN: &str = "||doubleclick.net^\n||googlesyndication.com^\n||googleadservices.com^\n\
||adservice.google.com^\n||google-analytics.com^\n||adnxs.com^\n||taboola.com^\n||outbrain.com^\n";

/// WebKit refuses a filter with more than 150,000 rules, so large lists are split.
const RULES_PER_FILTER: usize = 140_000;

const YOUTUBE_SCRIPT: &str = include_str!("youtube.js");

fn data_dir() -> std::path::PathBuf {
    glib::user_data_dir().join("kev")
}

type Filter = *mut ffi::WebKitUserContentFilter;

#[derive(Clone, Default)]
pub struct Blocker(Rc<State>);

#[derive(Default)]
struct State {
    filters: RefCell<Vec<Filter>>,
    status: RefCell<String>,
    busy: Cell<bool>,
    options: Cell<u8>,
}

impl Blocker {
    pub fn status(&self) -> String {
        self.0.status.borrow().clone()
    }

    /// Chooses the optional rules, and rebuilds if they differ from what the
    /// current rules were built with.
    pub fn set_options(&self, settings: &kev_core::store::Settings) {
        let wanted = options(settings);
        if self.0.options.replace(wanted) != wanted && !self.0.filters.borrow().is_empty() {
            self.update(false);
        }
    }

    /// Turns blocking on or off for one tab. It takes effect for the next requests.
    pub fn apply(&self, manager: &UserContentManager, on: bool) {
        manager.remove_all_filters();
        manager.remove_all_scripts();
        if !on {
            return;
        }
        for &filter in self.0.filters.borrow().iter() {
            // SAFETY: the filter stays alive as long as this Blocker holds it.
            unsafe {
                ffi::webkit_user_content_manager_add_filter(manager.to_glib_none().0, filter);
            }
        }
        manager.add_script(&UserScript::new(
            YOUTUBE_SCRIPT,
            UserContentInjectedFrames::AllFrames,
            UserScriptInjectionTime::Start,
            &["https://*.youtube.com/*"],
            &[],
        ));
    }

    /// Loads the rules saved by the last run (fast), then calls `ready` and checks for updates.
    pub fn start(&self, ready: impl FnOnce() + 'static) {
        let count = std::fs::read_to_string(count_file())
            .ok()
            .and_then(|text| text.trim().parse().ok())
            .unwrap_or(0);
        self.load_from(count, Vec::new(), Box::new(ready));
    }

    /// Loads saved filters one after another until there are `count` of them.
    fn load_from(&self, count: usize, mut loaded: Vec<Filter>, ready: Box<dyn FnOnce()>) {
        let next = (loaded.len() < count).then(Store::open).flatten();
        let Some(store) = next else {
            if !loaded.is_empty() {
                self.set_filters(loaded);
            }
            ready();
            self.update(false);
            return;
        };
        let blocker = self.clone();
        store.load(filter_id(loaded.len()), move |filter| {
            let count = match filter {
                Some(filter) => {
                    loaded.push(filter);
                    count
                }
                // A part is missing: forget the rest, so that everything is rebuilt
                None => {
                    loaded.clear();
                    0
                }
            };
            blocker.load_from(count, loaded, ready);
        });
    }

    /// Downloads old lists in the background and rebuilds the rules if needed.
    /// `force` downloads and rebuilds even when everything is recent.
    pub fn update(&self, force: bool) {
        if self.0.busy.replace(true) {
            return;
        }
        self.set_status("Updating filter lists...");
        let (send, receive) = mpsc::channel();
        let have_rules = !self.0.filters.borrow().is_empty();
        let wanted = self.0.options.get();
        std::thread::spawn(move || {
            let changed = download_lists(force, wanted & COOKIES != 0);
            let built = std::fs::read_to_string(variant_file()).unwrap_or_default();
            let stale = built != wanted.to_string();
            let rules = (changed || force || stale || !have_rules).then(|| rules_json(wanted));
            send.send(rules)
        });

        let blocker = self.clone();
        glib::timeout_add_local(Duration::from_millis(100), move || {
            match receive.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return glib::ControlFlow::Continue,
                Ok(Some(Some((parts, count)))) => blocker.compile(parts, count, wanted, Vec::new()),
                Ok(None) => blocker.finish("Filter lists are up to date"),
                _ => blocker.finish("Could not build the rules"),
            }
            glib::ControlFlow::Break
        });
    }

    /// Compiles the parts one after another, then switches to the new set.
    fn compile(&self, mut parts: Vec<String>, count: usize, wanted: u8, mut saved: Vec<Filter>) {
        if parts.is_empty() {
            let _ = std::fs::write(count_file(), saved.len().to_string());
            self.set_filters(saved);
            release_memory();
            let _ = std::fs::write(variant_file(), wanted.to_string());
            self.finish(&format!("{count} blocking rules active"));
            eprintln!("kev: ad blocker ready ({count} rules)");
            // The setting may have changed while the rules were being built
            if self.0.options.get() != wanted {
                self.update(false);
            }
            return;
        }
        let Some(store) = Store::open() else {
            return self.finish("Could not open the filter store");
        };
        let blocker = self.clone();
        let json = parts.remove(0);
        store.save(filter_id(saved.len()), json, move |result| match result {
            Ok(filter) => {
                saved.push(filter);
                blocker.compile(parts, count, wanted, saved);
            }
            Err(error) => {
                eprintln!("kev: ad blocker failed: {error}");
                blocker.finish("Could not compile the rules");
            }
        });
    }

    fn set_filters(&self, filters: Vec<Filter>) {
        for old in self.0.filters.replace(filters) {
            // SAFETY: we own one reference to each old filter and drop it once.
            unsafe { ffi::webkit_user_content_filter_unref(old) };
        }
        self.set_status("Blocking rules active");
    }

    fn finish(&self, status: &str) {
        self.0.busy.set(false);
        self.set_status(status);
    }

    fn set_status(&self, status: &str) {
        *self.0.status.borrow_mut() = status.to_string();
    }
}

/// Building the rules needs a lot of memory for a moment. glibc keeps freed
/// memory for later, so ask it to hand it back to the system.
fn release_memory() {
    #[cfg(target_env = "gnu")]
    {
        unsafe extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        // SAFETY: malloc_trim only returns unused heap pages to the system.
        unsafe { malloc_trim(0) };
    }
}

/// Uses the system `curl`. Returns true if any list was replaced.
fn download_lists(force: bool, cookies: bool) -> bool {
    let dir = data_dir().join("lists");
    if std::fs::create_dir_all(&dir).is_err() {
        return false;
    }
    let mut changed = false;
    for (name, url) in LISTS.into_iter().chain(cookies.then_some(COOKIE_LIST)) {
        let path = dir.join(name);
        if !force && is_recent(&path) {
            continue;
        }
        let part = path.with_extension("part");
        let ok = kev_core::net::curl()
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

fn variant_file() -> std::path::PathBuf {
    data_dir().join("filter-variant")
}

fn count_file() -> std::path::PathBuf {
    data_dir().join("filter-count")
}

fn filter_id(number: usize) -> CString {
    CString::new(format!("kev-{number}")).expect("the name has no zero byte")
}

/// Converts all lists to WebKit's JSON format, split into parts. Also returns the rule count.
fn rules_json(wanted: u8) -> Option<(Vec<String>, usize)> {
    let mut set = FilterSet::new(true);
    set.add_filter_list(BUILT_IN, ParseOptions::default());
    let dir = data_dir();
    let lists = LISTS
        .into_iter()
        .chain((wanted & COOKIES != 0).then_some(COOKIE_LIST));
    let downloaded = lists.map(|(name, _)| dir.join("lists").join(name));
    // filters.txt holds the user's own rules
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
    let (rules, _) = set.into_content_blocking().ok()?;

    // An exception rule only works inside its own filter, so every part gets all of them
    let mut seen = HashSet::new();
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

// The webkit2gtk crate has no safe wrapper for content filters, so this calls the C API.
struct Store(*mut ffi::WebKitUserContentFilterStore);

type FilterResult = Result<*mut ffi::WebKitUserContentFilter, glib::Error>;
type Done = Box<dyn FnOnce(*mut ffi::WebKitUserContentFilterStore, *mut gio::ffi::GAsyncResult)>;

impl Store {
    fn open() -> Option<Self> {
        let dir = glib::user_cache_dir().join("kev/filters");
        let dir = CString::new(dir.into_os_string().into_vec()).ok()?;
        // SAFETY: `dir` is a valid C string.
        Some(Self(unsafe {
            ffi::webkit_user_content_filter_store_new(dir.as_ptr())
        }))
    }

    fn load(
        self,
        id: CString,
        done: impl FnOnce(Option<*mut ffi::WebKitUserContentFilter>) + 'static,
    ) {
        let callback: Done = Box::new(move |store, result| {
            let mut error = std::ptr::null_mut();
            // SAFETY: called from the async callback of `load` with its own result.
            let filter = unsafe {
                ffi::webkit_user_content_filter_store_load_finish(store, result, &mut error)
            };
            if filter.is_null() {
                // SAFETY: a null filter means `error` was set and is ours to free.
                let _: glib::Error = unsafe { from_glib_full(error) };
                done(None);
            } else {
                done(Some(filter));
            }
        });
        // SAFETY: the callback data is freed once, in `finished`.
        unsafe {
            ffi::webkit_user_content_filter_store_load(
                self.0,
                id.as_ptr(),
                std::ptr::null_mut(),
                Some(finished),
                Box::into_raw(Box::new(callback)).cast(),
            );
        }
    }

    fn save(self, id: CString, json: String, done: impl FnOnce(FilterResult) + 'static) {
        let bytes = glib::Bytes::from_owned(json.into_bytes());
        let callback: Done = Box::new(move |store, result| {
            let mut error = std::ptr::null_mut();
            // SAFETY: called from the async callback of `save` with its own result.
            let filter = unsafe {
                ffi::webkit_user_content_filter_store_save_finish(store, result, &mut error)
            };
            if filter.is_null() {
                // SAFETY: a null filter means `error` was set and is ours to free.
                done(Err(unsafe { from_glib_full(error) }));
            } else {
                done(Ok(filter));
            }
        });
        // SAFETY: WebKit keeps its own reference to `bytes`; the data is freed in `finished`.
        unsafe {
            ffi::webkit_user_content_filter_store_save(
                self.0,
                id.as_ptr(),
                bytes.to_glib_none().0,
                std::ptr::null_mut(),
                Some(finished),
                Box::into_raw(Box::new(callback)).cast(),
            );
        }
    }
}

unsafe extern "C" fn finished(
    store: *mut glib::gobject_ffi::GObject,
    result: *mut gio::ffi::GAsyncResult,
    data: glib::ffi::gpointer,
) {
    // SAFETY: `data` is the boxed callback, and `store` is the filter store we created.
    unsafe {
        let done = Box::from_raw(data.cast::<Done>());
        done(store.cast(), result);
        glib::gobject_ffi::g_object_unref(store);
    }
}
