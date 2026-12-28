//! Linux (WebKitGTK) code.
#![cfg(target_os = "linux")]

use tao::{platform::unix::WindowExtUnix, window::Window};
use wry::{WebView, WebViewBuilder, WebViewBuilderExtUnix};

/// Puts the webview inside the GTK box (needed for Wayland).
pub fn attach(builder: WebViewBuilder, window: &Window) -> Result<WebView, Box<dyn std::error::Error>> {
    let vbox = window.default_vbox().ok_or("GTK box not found")?;
    Ok(builder.build_gtk(vbox)?)
}
