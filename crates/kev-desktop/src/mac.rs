//! What only macOS (WKWebView) needs: the block lists become WebKit content rules,
//! the same format Kev uses on Linux.

use crate::{Message, Page};
use block2::RcBlock;
use kev_core::{lists, store::Settings};
use objc2::{
    MainThreadMarker,
    rc::{Retained, Weak},
};
use objc2_foundation::{NSError, NSString};
use objc2_web_kit::{WKContentRuleList, WKContentRuleListStore};
use std::{cell::RefCell, path::Path, process::Command, rc::Rc};
use tao::event_loop::EventLoopProxy;
use wry::{WebView, WebViewBuilder, WebViewExtMacOS};

pub struct Rules {
    parts: Vec<String>,
    count: usize,
}

/// Downloads old lists and writes the rules. Slow: call away from the window's thread.
pub fn build(dir: &Path, wanted: u8, force: bool) -> Option<Rules> {
    lists::download(dir, force, wanted);
    let (parts, count) = lists::content_rules(dir, wanted)?;
    Some(Rules { parts, count })
}

#[derive(Default)]
pub struct Shield {
    rules: Rc<RefCell<Vec<Retained<WKContentRuleList>>>>,
}

impl Shield {
    /// Compiles the parts one after another, then switches to the new set.
    pub fn install(&mut self, rules: Rules, proxy: &EventLoopProxy<Message>) {
        compile(rules, Vec::new(), self.rules.clone(), proxy.clone());
    }

    pub fn attach(&self, view: &WebView, page: &Rc<Page>) {
        self.apply(view, page);
    }

    /// Turns blocking on or off for one tab, for the requests that follow.
    pub fn apply(&self, view: &WebView, page: &Page) {
        let manager = view.manager();
        // SAFETY: plain WebKit calls on the main thread.
        unsafe {
            manager.removeAllContentRuleLists();
            if page.blocking.get() {
                for list in self.rules.borrow().iter() {
                    manager.addContentRuleList(list);
                }
            }
        }
    }

    pub fn loaded(&self, _view: &WebView, _page: &Page) {}
}

fn compile(
    mut rules: Rules,
    mut done: Vec<Retained<WKContentRuleList>>,
    into: Rc<RefCell<Vec<Retained<WKContentRuleList>>>>,
    proxy: EventLoopProxy<Message>,
) {
    if rules.parts.is_empty() {
        let status = format!("{} blocking rules active", rules.count);
        *into.borrow_mut() = done;
        let _ = proxy.send_event(Message::Status(status));
        return;
    }
    let Some(main) = MainThreadMarker::new() else {
        return;
    };
    // SAFETY: on the main thread, as WebKit requires.
    let Some(store) = (unsafe { WKContentRuleListStore::defaultStore(main) }) else {
        return;
    };
    let name = NSString::from_str(&format!("kev-{}", done.len()));
    let json = NSString::from_str(&rules.parts.remove(0));
    // WebKit calls the block once, but its type allows more
    let state = RefCell::new(Some((rules, done.split_off(0), into, proxy)));
    let finished = RcBlock::new(move |list: *mut WKContentRuleList, error: *mut NSError| {
        let Some((rules, mut done, into, proxy)) = state.borrow_mut().take() else {
            return;
        };
        // SAFETY: a list that is not null is a valid object, which we now keep.
        match unsafe { Retained::retain(list) } {
            Some(list) => {
                done.push(list);
                compile(rules, done, into, proxy);
            }
            None => {
                // SAFETY: WebKit passes a valid error when there is no list.
                if let Some(error) = unsafe { error.as_ref() } {
                    eprintln!("kev: ad blocker failed: {}", error.localizedDescription());
                }
                let _ = proxy.send_event(Message::Status("Could not compile the rules".into()));
            }
        }
    });
    // SAFETY: the strings and the block outlive the call; WebKit copies the block.
    unsafe {
        store.compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(
            Some(&name),
            Some(&json),
            Some(&finished),
        );
    }
}

/// Tor and proxies need macOS 14: before it, WebKit cannot be given one.
pub fn proxy_supported() -> bool {
    let version = Command::new("sw_vers").arg("-productVersion").output();
    version.is_ok_and(|out| {
        let text = String::from_utf8_lossy(&out.stdout);
        let major = text.split('.').next().unwrap_or_default();
        major.trim().parse::<u32>().is_ok_and(|major| major >= 14)
    })
}

pub fn configure<'a>(builder: WebViewBuilder<'a>, settings: &Settings) -> WebViewBuilder<'a> {
    let builder = builder.with_autoplay(!settings.block_autoplay);
    let address = settings.network_proxy();
    let Some((scheme, rest)) = address.split_once("://") else {
        return builder;
    };
    let Some((host, port)) = rest.rsplit_once(':') else {
        return builder;
    };
    let endpoint = wry::ProxyEndpoint {
        host: host.into(),
        port: port.trim_end_matches('/').into(),
    };
    builder.with_proxy_config(if scheme == "http" {
        wry::ProxyConfig::Http(endpoint)
    } else {
        wry::ProxyConfig::Socks5(endpoint)
    })
}

pub type Script = Box<dyn Fn(bool)>;

/// Turns page scripts on or off for what the tab loads next.
pub fn javascript_switch(view: &WebView) -> Option<Script> {
    // Weak, because the view itself keeps the function that calls this
    let webview = view.webview();
    let webview = Weak::from_retained(&webview);
    Some(Box::new(move |enabled| {
        let Some(webview) = webview.load() else {
            return;
        };
        // SAFETY: plain WebKit calls on the main thread. The preferences are shared
        // with the view.
        unsafe {
            let preferences = webview.configuration().preferences();
            #[allow(deprecated)]
            preferences.setJavaScriptEnabled(enabled);
        }
    }))
}
