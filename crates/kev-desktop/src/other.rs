//! Kev for Linux lives in kev-linux. This file only lets the shared window code be
//! built (and tried out) there; it blocks nothing itself.

use crate::{Message, Page};
use kev_core::store::Settings;
use std::{path::Path, rc::Rc};
use tao::event_loop::EventLoopProxy;
use wry::{WebView, WebViewBuilder};

pub struct Rules;

pub fn build(_dir: &Path, _wanted: u8, _force: bool) -> Option<Rules> {
    Some(Rules)
}

#[derive(Default)]
pub struct Shield;

impl Shield {
    pub fn install(&mut self, _rules: Rules, _proxy: &EventLoopProxy<Message>) {}
    pub fn attach(&self, _view: &WebView, _page: &Rc<Page>) {}
    pub fn apply(&self, _view: &WebView, _page: &Page) {}
    pub fn loaded(&self, _view: &WebView, _page: &Page) {}
}

pub fn configure<'a>(builder: WebViewBuilder<'a>, _settings: &Settings) -> WebViewBuilder<'a> {
    builder
}

pub type Script = Box<dyn Fn(bool)>;

pub fn javascript_switch(_view: &WebView) -> Option<Script> {
    None
}

pub fn proxy_supported() -> bool {
    false
}
