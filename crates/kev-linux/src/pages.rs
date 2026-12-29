//! The built-in pages: kev://home and kev://history.

use crate::store;
use gtk::{gio, glib};
use webkit2gtk::{URISchemeRequestExt, WebContext, WebContextExt};

pub const NEW_TAB: &str = "kev://home";
pub const HISTORY: &str = "kev://history";
const NEW_TAB_HTML: &str = include_str!("home.html");

pub fn register(context: &WebContext) {
    context.register_uri_scheme("kev", |request| {
        let html = match request.uri().as_deref() {
            Some(HISTORY) => history_html(),
            _ => NEW_TAB_HTML.to_string(),
        };
        let length = html.len() as i64;
        let stream =
            gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(html.into_bytes()));
        request.finish(&stream, length, Some("text/html"));
    });
}

fn history_html() -> String {
    let escape = |text: &str| glib::markup_escape_text(text).to_string();
    let mut rows: String = store::history()
        .iter()
        .take(500)
        .map(|page| {
            let url = escape(&page.url);
            let title = if page.title.is_empty() {
                url.clone()
            } else {
                escape(&page.title)
            };
            format!("<a href=\"{url}\"><b>{title}</b><span>{url}</span></a>")
        })
        .collect();
    if rows.is_empty() {
        rows = "<p>No history yet.</p>".into();
    }
    format!(
        "<!doctype html><meta charset=utf-8><title>History</title><style>\
         body{{margin:0 auto;max-width:760px;padding:32px 20px;background:#141218;color:#e6e0e9;\
         font-family:system-ui,sans-serif}}\
         a{{display:block;padding:12px 18px;margin:6px 0;border-radius:16px;background:#211f26;\
         color:inherit;text-decoration:none;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}}\
         a:hover{{background:#2b2930}}b{{display:block;font-weight:500;overflow:hidden;text-overflow:ellipsis}}\
         span{{color:#cac4d0;font-size:13px}}</style><h1>History</h1>{rows}"
    )
}
