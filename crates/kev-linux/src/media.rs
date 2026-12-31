//! Hardware acceleration, video playback and the permissions pages may ask for.

use gtk::{glib, prelude::*};
use kev_core::{store::Settings, store::host_of};
use std::sync::OnceLock;
use webkit2gtk::{
    GeolocationPermissionRequest, HardwareAccelerationPolicy, NotificationPermissionRequest,
    PermissionRequest, PermissionRequestExt, SettingsExt, UserMediaPermissionRequest, WebView,
    WebViewExt,
};

/// Fixed at start: changing it while pages are open can freeze the window.
static ACCELERATE: OnceLock<bool> = OnceLock::new();

/// Video compatibility mode. WebKit and GStreamer read these when they start, so this
/// has to run before anything else does. A variable you set yourself is kept.
pub fn prepare(settings: &Settings) {
    let _ = ACCELERATE.set(settings.hardware_acceleration);
    if !settings.video_compat {
        return;
    }
    for (name, value) in [
        ("WEBKIT_GST_DISABLE_GL_SINK", "1"),
        ("WEBKIT_GST_DMABUF_SINK_DISABLED", "1"),
        (
            "GST_PLUGIN_FEATURE_RANK",
            "nvh264dec:0,nvh265dec:0,nvvp8dec:0,nvvp9dec:0,nvav1dec:0",
        ),
    ] {
        if std::env::var_os(name).is_none() {
            // SAFETY: called at the start of `run`, while this is the only thread.
            unsafe { std::env::set_var(name, value) };
        }
    }
}

/// Settings every tab needs.
pub fn configure(view: &WebView, settings: &Settings) {
    if let Some(web) = WebViewExt::settings(view) {
        web.set_enable_mediasource(true);
        web.set_enable_media_capabilities(true);
        web.set_enable_encrypted_media(true);
        web.set_enable_media_stream(true);
        // WebRTC can show sites your real address, so it is off unless asked for
        web.set_enable_webrtc(settings.webrtc);
        web.set_enable_webgl(true);
        web.set_enable_smooth_scrolling(true);
        web.set_enable_developer_extras(true);
        web.set_hardware_acceleration_policy(if *ACCELERATE.get().unwrap_or(&true) {
            HardwareAccelerationPolicy::Always
        } else {
            HardwareAccelerationPolicy::Never
        });
    }
}

/// Asks before a site gets the camera, microphone, location or notifications.
/// Anything else is left to WebKit, which refuses it.
pub fn ask(window: &gtk::Window, view: &WebView, request: &PermissionRequest) -> bool {
    let wanted = if request.is::<UserMediaPermissionRequest>() {
        "use your camera, microphone or screen"
    } else if request.is::<GeolocationPermissionRequest>() {
        "know your location"
    } else if request.is::<NotificationPermissionRequest>() {
        "show notifications"
    } else {
        return false;
    };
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
