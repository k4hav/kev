//! Hardware acceleration, video playback and the permissions pages may ask for.

use gtk::{glib, prelude::*};
use kev_core::{store::Settings, store::host_of};
use std::{
    ffi::OsString,
    process::Command,
    sync::{Mutex, OnceLock},
};
use webkit2gtk::{
    GeolocationPermissionRequest, HardwareAccelerationPolicy, NotificationPermissionRequest,
    PermissionRequest, PermissionRequestExt, SettingsExt, UserMediaPermissionRequest, WebView,
    WebViewExt,
};

/// Fixed at start: changing it while pages are open can freeze the window.
static ACCELERATE: OnceLock<bool> = OnceLock::new();
static TOR: OnceLock<bool> = OnceLock::new();
/// Variables Kev set itself, with what was there before.
static CHANGED: Mutex<Vec<(&str, Option<OsString>)>> = Mutex::new(Vec::new());

/// Whether this run of Kev is in Tor mode.
pub fn tor() -> bool {
    *TOR.get().unwrap_or(&false)
}

/// Call only while there is one thread.
fn set_env(name: &'static str, value: &str) {
    if let Ok(mut changed) = CHANGED.lock() {
        changed.push((name, std::env::var_os(name)));
    }
    // SAFETY: see above.
    unsafe { std::env::set_var(name, value) };
}

/// Gives a restarted Kev the environment this one was started with.
pub fn restore_env(command: &mut Command) {
    for (name, old) in CHANGED.lock().iter().flat_map(|changed| changed.iter()) {
        match old {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
}

/// Everything that has to happen before anything else starts: the environment that
/// WebKit and GStreamer read, and the things that stay fixed while Kev runs.
pub fn prepare(settings: &Settings) {
    let _ = ACCELERATE.set(settings.hardware_acceleration);
    let _ = TOR.set(settings.tor);
    // Read before the time zone is changed
    if let Ok(now) = glib::DateTime::now_local() {
        let minutes = now.utc_offset().as_seconds() / 60;
        kev_core::pages::set_utc_offset(minutes as i32);
    }
    if settings.standard_locale {
        set_env("TZ", "UTC0");
    }
    // Video compatibility mode. A variable you set yourself is kept.
    if settings.video_compat {
        for (name, value) in [
            ("WEBKIT_GST_DISABLE_GL_SINK", "1"),
            ("WEBKIT_GST_DMABUF_SINK_DISABLED", "1"),
            (
                "GST_PLUGIN_FEATURE_RANK",
                "nvh264dec:0,nvh265dec:0,nvvp8dec:0,nvvp9dec:0,nvav1dec:0",
            ),
        ] {
            if std::env::var_os(name).is_none() {
                set_env(name, value);
            }
        }
    }
}

/// Settings every tab needs.
pub fn configure(view: &WebView, settings: &Settings) {
    if let Some(web) = WebViewExt::settings(view) {
        web.set_enable_mediasource(true);
        web.set_enable_media_capabilities(true);
        web.set_enable_encrypted_media(true);
        web.set_enable_media_stream(!settings.block_camera);
        web.set_media_playback_requires_user_gesture(settings.block_autoplay);
        web.set_javascript_can_open_windows_automatically(!settings.block_popups);
        web.set_enable_webaudio(!settings.block_webaudio);
        web.set_enable_html5_local_storage(!settings.block_storage);
        web.set_enable_html5_database(!settings.block_storage);
        // WebRTC can show sites your real address, so it is off unless asked for
        web.set_enable_webrtc(settings.webrtc);
        web.set_enable_webgl(!settings.block_webgl);
        web.set_enable_smooth_scrolling(true);
        web.set_enable_developer_extras(true);
        // Looking names up early would go around the proxy
        #[allow(deprecated)]
        web.set_enable_dns_prefetching(false);
        web.set_hardware_acceleration_policy(if *ACCELERATE.get().unwrap_or(&true) {
            HardwareAccelerationPolicy::Always
        } else {
            HardwareAccelerationPolicy::Never
        });
    }
}

/// Asks before a site gets the camera, microphone, location or notifications.
/// Anything else is left to WebKit, which refuses it.
pub fn ask(
    window: &gtk::Window,
    view: &WebView,
    request: &PermissionRequest,
    settings: &Settings,
) -> bool {
    let wanted = if request.is::<UserMediaPermissionRequest>() {
        "use your camera, microphone or screen"
    } else if request.is::<GeolocationPermissionRequest>() {
        "know your location"
    } else if request.is::<NotificationPermissionRequest>() {
        "show notifications"
    } else {
        return false;
    };
    let refused = (request.is::<UserMediaPermissionRequest>() && settings.block_camera)
        || (request.is::<GeolocationPermissionRequest>() && settings.block_location)
        || (request.is::<NotificationPermissionRequest>() && settings.block_notifications);
    if refused {
        request.deny();
        return true;
    }
    // These would tell a site who you are
    if tor() && !request.is::<NotificationPermissionRequest>() {
        request.deny();
        return true;
    }
    let uri = view.uri().unwrap_or_default();
    let dialog = gtk::MessageDialog::new(
        Some(window),
        gtk::DialogFlags::MODAL,
        gtk::MessageType::Question,
        gtk::ButtonsType::None,
        &format!("{} wants to {wanted}", host_of(&uri)),
    );
    dialog.add_button("Block", gtk::ResponseType::No);
    dialog.add_button("Allow", gtk::ResponseType::Yes);
    let request = request.clone();
    dialog.connect_response(move |dialog, answer| {
        if answer == gtk::ResponseType::Yes {
            request.allow();
        } else {
            request.deny();
        }
        // Not inside the signal that is still using the dialog
        let dialog = dialog.clone();
        glib::idle_add_local_once(move || unsafe { dialog.destroy() });
    });
    dialog.show_all();
    true
}
