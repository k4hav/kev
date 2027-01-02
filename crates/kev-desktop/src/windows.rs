//! What only Windows (WebView2) needs: the blocker looks at every request, and the
//! privacy switches that have to be set on the engine itself.

use crate::{Message, Page};
use adblock::{Engine, request::Request};
use kev_core::{lists, store::Settings};
use std::{cell::RefCell, path::Path, rc::Rc};
use tao::event_loop::EventLoopProxy;
use webview2_com::{
    Microsoft::Web::WebView2::Win32::*, NavigationStartingEventHandler,
    PermissionRequestedEventHandler, WebResourceRequestedEventHandler, take_pwstr,
};
use windows::core::{Interface, PWSTR, w};
use wry::{WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

pub struct Rules {
    engine: Box<Engine>,
    css: String,
}

/// Downloads old lists and builds the blocker. Slow: call away from the window's thread.
pub fn build(dir: &Path, wanted: u8, force: bool) -> Option<Rules> {
    lists::download(dir, force, wanted);
    let set = lists::filter_set(dir, wanted, false);
    Some(Rules {
        engine: Box::new(Engine::from_filter_set(set, true)),
        css: lists::cookie_banner_css(dir, wanted),
    })
}

#[derive(Default)]
struct Blocker {
    engine: Option<Box<Engine>>,
    css: String,
}

#[derive(Default)]
pub struct Shield(Rc<RefCell<Blocker>>);

impl Shield {
    pub fn install(&mut self, rules: Rules, proxy: &EventLoopProxy<Message>) {
        let mut blocker = self.0.borrow_mut();
        blocker.engine = Some(rules.engine);
        blocker.css = rules.css;
        let _ = proxy.send_event(Message::Status("Blocking rules active".into()));
    }

    /// Adds the request, permission and script checks to a new tab.
    pub fn attach(&self, view: &WebView, page: &Rc<Page>) {
        if let Err(error) = self.listen(view, page) {
            eprintln!("kev: cannot protect this tab: {error}");
        }
    }

    fn listen(&self, view: &WebView, page: &Rc<Page>) -> windows::core::Result<()> {
        let (webview, environment) = (view.webview(), view.environment());
        let mut token = 0i64;
        // SAFETY: plain WebView2 calls on the thread that owns the view.
        unsafe {
            webview
                .AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
            let (blocker, shown) = (self.0.clone(), page.clone());
            webview.add_WebResourceRequested(
                &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    if !shown.blocking.get() {
                        return Ok(());
                    }
                    let mut uri = PWSTR::null();
                    args.Request()?.Uri(&mut uri)?;
                    let url = take_pwstr(uri);
                    let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
                    args.ResourceContext(&mut context)?;
                    let top = shown.url.borrow().clone();
                    if refused(&blocker.borrow(), &url, &top, context) {
                        let answer = environment.CreateWebResourceResponse(
                            None,
                            403,
                            w!("Blocked"),
                            w!(""),
                        )?;
                        args.SetResponse(&answer)?;
                    }
                    Ok(())
                })),
                &mut token,
            )?;

            let shown = page.clone();
            webview.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |sender, args| {
                    let (Some(sender), Some(args)) = (sender, args) else {
                        return Ok(());
                    };
                    let mut uri = PWSTR::null();
                    args.Uri(&mut uri)?;
                    let url = take_pwstr(uri);
                    // Our own pages always need their scripts
                    let ours = url.starts_with("http://kev.") || url.starts_with("kev:");
                    sender
                        .Settings()?
                        .SetIsScriptEnabled(ours || !shown.block_javascript.get())?;
                    Ok(())
                })),
                &mut token,
            )?;

            let shown = page.clone();
            webview.add_PermissionRequested(
                &PermissionRequestedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
                    args.PermissionKind(&mut kind)?;
                    let denied = match kind {
                        COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION => shown.deny_location,
                        COREWEBVIEW2_PERMISSION_KIND_CAMERA
                        | COREWEBVIEW2_PERMISSION_KIND_MICROPHONE => shown.deny_camera,
                        COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS => shown.deny_notifications,
                        _ => false,
                    };
                    if denied {
                        args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                    }
                    Ok(())
                })),
                &mut token,
            )?;

            let settings: ICoreWebView2Settings4 = webview.Settings()?.cast()?;
            settings.SetIsPasswordAutosaveEnabled(page.remember_logins)?;
        }
        Ok(())
    }

    /// Nothing to do: the request handler reads the tab's state each time.
    pub fn apply(&self, _view: &WebView, _page: &Page) {}

    /// Hides what is left of blocked ads and cookie banners.
    pub fn loaded(&self, view: &WebView, page: &Page) {
        if !page.blocking.get() {
            return;
        }
        let blocker = self.0.borrow();
        let mut css = blocker.css.clone();
        if let Some(engine) = &blocker.engine {
            let url = page.url.borrow();
            for selector in engine.url_cosmetic_resources(&url).hide_selectors {
                // One rule each, so that a bad selector only loses itself
                if !selector.contains(['{', '}', '<']) {
                    css.push_str(&format!("{selector}{{display:none!important}}"));
                }
            }
        }
        if !css.is_empty() {
            let css = serde_json::Value::String(css);
            let _ = view.evaluate_script(&format!(
                "(()=>{{const s=new CSSStyleSheet();s.replaceSync({css});\
                 document.adoptedStyleSheets=[...document.adoptedStyleSheets,s]}})()"
            ));
        }
    }
}

fn refused(
    blocker: &Blocker,
    url: &str,
    top: &str,
    context: COREWEBVIEW2_WEB_RESOURCE_CONTEXT,
) -> bool {
    let Some(engine) = &blocker.engine else {
        return false;
    };
    let kind = match context {
        // The page itself is judged before it loads; other documents are frames
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT if url == top => return false,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "subdocument",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST
        | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "xmlhttprequest",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET => "websocket",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING => "ping",
        _ => "other",
    };
    Request::new(url, top, kind).is_ok_and(|request| engine.check_network_request(&request).matched)
}

/// Settings the engine reads once, when it starts. Every webview must get the same.
pub fn configure<'a>(builder: WebViewBuilder<'a>, settings: &Settings) -> WebViewBuilder<'a> {
    // The first line is what wry passes on its own
    let mut args = String::from("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection");
    if !settings.block_autoplay {
        args.push_str(" --autoplay-policy=no-user-gesture-required");
    }
    if settings.third_party_cookies {
        args.push_str(" --test-third-party-cookie-phaseout");
    }
    if !settings.webrtc {
        args.push_str(" --force-webrtc-ip-handling-policy=disable_non_proxied_udp");
    }
    if !settings.hardware_acceleration {
        args.push_str(" --disable-gpu");
    }
    let proxy = settings.network_proxy();
    // An address with a space could smuggle in other switches
    if !proxy.is_empty() && !proxy.contains([' ', '"']) {
        args.push_str(&format!(" --proxy-server={proxy}"));
    }
    builder.with_additional_browser_args(args)
}

pub type Script = Box<dyn Fn(bool)>;

/// Done in the NavigationStarting handler instead.
pub fn javascript_switch(_view: &WebView) -> Option<Script> {
    None
}

pub fn proxy_supported() -> bool {
    true
}
