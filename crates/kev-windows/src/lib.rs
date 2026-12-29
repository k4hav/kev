//! Windows (WebView2) code.
#![cfg(target_os = "windows")]

use std::path::PathBuf;

/// Opens the browser window. Data is kept in %APPDATA%\kev.
pub fn run(input: Option<String>) -> Result<(), Box<dyn std::error::Error>> {
    let base = std::env::var_os("APPDATA").ok_or("APPDATA is not set")?;
    let folder = PathBuf::from(base).join("kev");
    kev_desktop::run(input, folder)
}
