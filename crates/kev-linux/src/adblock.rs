//! Ad blocking: filter lists are converted to WebKit content-blocking rules.

use adblock::lists::{FilterSet, ParseOptions};
use gtk::glib::{self, translate::{from_glib_full, ToGlibPtr}};
use std::{ffi::CString, os::unix::ffi::OsStringExt, sync::mpsc, time::Duration};
use webkit2gtk::{ffi, UserContentManager};

/// Used together with the user's list, so common ad hosts are always blocked.
const BUILT_IN: &str = "||doubleclick.net^\n||googlesyndication.com^\n||googleadservices.com^\n\
||adservice.google.com^\n||google-analytics.com^\n||adnxs.com^\n||taboola.com^\n||outbrain.com^\n\
youtube.com##ytd-ad-slot-renderer\nyoutube.com##ytd-promoted-sparkles-web-renderer\n";

fn rules_json() -> Option<String> {
    let list = glib::user_data_dir().join("kev/filters.txt");
    let mut set = FilterSet::new(true);
    set.add_filter_list(BUILT_IN, ParseOptions::default());
    if let Ok(text) = std::fs::read_to_string(list) {
        set.add_filter_list(&text, ParseOptions::default());
    }
    let (rules, _) = set.into_content_blocking().ok()?;
    serde_json::to_string(&rules).ok()
}

/// Builds the rules in the background, then turns them on for every tab.
pub fn enable(manager: UserContentManager) {
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || send.send(rules_json()));

    glib::timeout_add_local(Duration::from_millis(100), move || {
        match receive.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return glib::ControlFlow::Continue,
            Ok(Some(json)) => compile(manager.clone(), json),
            _ => eprintln!("kev: could not build ad block rules"),
        }
        glib::ControlFlow::Break
    });
}

// The webkit2gtk crate has no safe wrapper for content filters, so this calls the C API.
fn compile(manager: UserContentManager, json: String) {
    let dir = glib::user_cache_dir().join("kev/filters");
    let Ok(dir) = CString::new(dir.into_os_string().into_vec()) else { return };
    let bytes = glib::Bytes::from_owned(json.into_bytes());
    let data = Box::into_raw(Box::new(manager));

    // SAFETY: all pointers are valid for the call. `data` is freed once, in `saved`.
    unsafe {
        let store = ffi::webkit_user_content_filter_store_new(dir.as_ptr());
        ffi::webkit_user_content_filter_store_save(
            store,
            c"kev".as_ptr(),
            bytes.to_glib_none().0,
            std::ptr::null_mut(),
            Some(saved),
            data.cast(),
        );
    }
}

unsafe extern "C" fn saved(
    store: *mut glib::gobject_ffi::GObject,
    result: *mut gtk::gio::ffi::GAsyncResult,
    data: glib::ffi::gpointer,
) {
    // SAFETY: `data` is the Box made in `compile`, and `store` is the filter store.
    unsafe {
        let manager = Box::from_raw(data.cast::<UserContentManager>());
        let mut error = std::ptr::null_mut();
        let filter = ffi::webkit_user_content_filter_store_save_finish(store.cast(), result, &mut error);
        if filter.is_null() {
            let error: glib::Error = from_glib_full(error);
            eprintln!("kev: ad blocker failed: {error}");
        } else {
            ffi::webkit_user_content_manager_add_filter(manager.to_glib_none().0, filter);
            ffi::webkit_user_content_filter_unref(filter);
            eprintln!("kev: ad blocker ready");
        }
        glib::gobject_ffi::g_object_unref(store);
    }
}
