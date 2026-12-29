// Hide the extra console window on Windows release builds
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Pick the platform crate at compile time
#[cfg(target_os = "linux")]
use kev_linux as platform;
#[cfg(target_os = "macos")]
use kev_macos as platform;
#[cfg(target_os = "windows")]
use kev_windows as platform;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    platform::run(std::env::args().nth(1))
}
