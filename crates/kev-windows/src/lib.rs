//! Windows (WebView2) code.
#![cfg(target_os = "windows")]

use tao::window::Window;
use wry::{WebView, WebViewBuilder};

/// Attaches the webview directly to the window.
pub fn attach(builder: WebViewBuilder, window: &Window) -> Result<WebView, Box<dyn std::error::Error>> {
    Ok(builder.build(window)?)
}
