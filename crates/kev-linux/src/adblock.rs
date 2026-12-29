//! Ad blocking: EasyList rules become WebKit content-blocking rules, plus a YouTube script.

use crate::store;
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
    ffi::CString,
    os::unix::ffi::OsStringExt,
    path::Path,
    process::Command,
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
/// Lists older than this are downloaded again.
const MAX_AGE: Duration = Duration::from_secs(4 * 24 * 60 * 60);

/// Always blocked, even before the lists are downloaded.
const BUILT_IN: &str = "||doubleclick.net^\n||googlesyndication.com^\n||googleadservices.com^\n\
||adservice.google.com^\n||google-analytics.com^\n||adnxs.com^\n||taboola.com^\n||outbrain.com^\n";

const YOUTUBE_SCRIPT: &str = include_str!("youtube.js");

#[derive(Clone, Default)]
pub struct Blocker(Rc<State>);

#[derive(Default)]
struct State {
    filter: Cell<Option<*mut ffi::WebKitUserContentFilter>>,
    status: RefCell<String>,
    busy: Cell<bool>,
}

impl Blocker {
    pub fn status(&self) -> String {
        self.0.status.borrow().clone()
    }

    /// Turns blocking on or off for one tab. It takes effect for the next requests.
    pub fn apply(&self, manager: &UserContentManager, on: bool) {
        manager.remove_all_filters();
        manager.remove_all_scripts();
        if !on {
            return;
        }
        if let Some(filter) = self.0.filter.get() {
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
        let blocker = self.clone();
        let Some(store) = Store::open() else {
            ready();
            return;
        };
        store.load(move |filter| {
            let missing = filter.is_none();
            if let Some(filter) = filter {
                blocker.set_filter(filter);
            }
            ready();
            // A missing filter is rebuilt even if the lists are recent
            let _ = missing;
            blocker.update(false);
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
        let have_rules = self.0.filter.get().is_some();
        std::thread::spawn(move || {
            let changed = download_lists(force);
            let rules = (changed || force || !have_rules).then(rules_json);
            send.send(rules)
        });

        let blocker = self.clone();
        glib::timeout_add_local(Duration::from_millis(100), move || {
            match receive.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return glib::ControlFlow::Continue,
                Ok(Some(Some((json, count)))) => blocker.compile(json, count),
                Ok(None) => blocker.finish("Filter lists are up to date"),
                _ => blocker.finish("Could not build the rules"),
            }
            glib::ControlFlow::Break
        });
    }

    fn compile(&self, json: String, count: usize) {
        let Some(store) = Store::open() else {
            return self.finish("Could not open the filter store");
        };
        let blocker = self.clone();
        store.save(json, move |result| match result {
            Ok(filter) => {
                blocker.set_filter(filter);
                blocker.finish(&format!("{count} blocking rules active"));
                eprintln!("kev: ad blocker ready ({count} rules)");
            }
            Err(error) => {
                eprintln!("kev: ad blocker failed: {error}");
                blocker.finish("Could not compile the rules");
            }
        });
    }

    fn set_filter(&self, filter: *mut ffi::WebKitUserContentFilter) {
        if let Some(old) = self.0.filter.replace(Some(filter)) {
            // SAFETY: we own one reference to the old filter and drop it once.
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

/// Uses the system `curl`. Returns true if any list was replaced.
fn download_lists(force: bool) -> bool {
    let dir = store::data_dir().join("lists");
    if std::fs::create_dir_all(&dir).is_err() {
        return false;
    }
    let mut changed = false;
    for (name, url) in LISTS {
        let path = dir.join(name);
        if !force && is_recent(&path) {
            continue;
        }
        let part = path.with_extension("part");
        let ok = Command::new("curl")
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

/// Converts all lists to WebKit's JSON format. Also returns the number of rules.
fn rules_json() -> Option<(String, usize)> {
    let mut set = FilterSet::new(true);
    set.add_filter_list(BUILT_IN, ParseOptions::default());
    let dir = store::data_dir();
    let downloaded = LISTS.iter().map(|(name, _)| dir.join("lists").join(name));
    // filters.txt holds the user's own rules
    for path in downloaded.chain([dir.join("filters.txt")]) {
        if let Ok(text) = std::fs::read_to_string(path) {
            set.add_filter_list(&text, ParseOptions::default());
        }
    }
    let (rules, _) = set.into_content_blocking().ok()?;
    Some((serde_json::to_string(&rules).ok()?, rules.len()))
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

    fn load(self, done: impl FnOnce(Option<*mut ffi::WebKitUserContentFilter>) + 'static) {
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
                c"kev".as_ptr(),
                std::ptr::null_mut(),
                Some(finished),
                Box::into_raw(Box::new(callback)).cast(),
            );
        }
    }

    fn save(self, json: String, done: impl FnOnce(FilterResult) + 'static) {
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
                c"kev".as_ptr(),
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
