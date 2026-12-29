//! macOS (WKWebView) code.
#![cfg(target_os = "macos")]

use std::path::PathBuf;

/// Opens the browser window. Data is kept in ~/Library/Application Support/kev.
pub fn run(input: Option<String>) -> Result<(), Box<dyn std::error::Error>> {
    let home = std::env::var_os("HOME").ok_or("HOME is not set")?;
    let folder = PathBuf::from(home).join("Library/Application Support/kev");
    kev_desktop::run(input, folder)
}
