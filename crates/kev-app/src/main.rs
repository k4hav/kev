// Hide the extra console window on Windows release builds
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::WindowBuilder,
};
use wry::WebViewBuilder;

// Pick the platform crate at compile time
#[cfg(target_os = "linux")]
use kev_linux as platform;
#[cfg(target_os = "macos")]
use kev_macos as platform;
#[cfg(target_os = "windows")]
use kev_windows as platform;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let input = std::env::args().nth(1);
    let url = kev_core::normalize_url(input.as_deref());

    let event_loop = EventLoop::new();
    let window = WindowBuilder::new()
        .with_title("kev")
        .build(&event_loop)?;

    let _webview = platform::attach(WebViewBuilder::new().with_url(&url), &window)?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            *control_flow = ControlFlow::Exit;
        }
    });
}
