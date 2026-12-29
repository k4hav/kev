//! The window layout and everything that happens to tabs.

use crate::{adblock::Blocker, pages, store, widgets::*};
use gtk::{glib, pango, prelude::*};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use webkit2gtk::{
    FindControllerExt, FindOptions, LoadEvent, NavigationPolicyDecision,
    NavigationPolicyDecisionExt, PolicyDecisionExt, PolicyDecisionType, ResponsePolicyDecision,
    ResponsePolicyDecisionExt, URIRequestExt, UserContentManager, WebViewExt,
};

const CLOSED_LIMIT: usize = 20;

struct Tab {
    page: gtk::Box,
    view: webkit2gtk::WebView,
    header: gtk::EventBox,
    body: gtk::Box,
}

/// The widgets shared by all tabs.
#[derive(Clone)]
pub struct Ui {
    pub window: gtk::Window,
    strip: gtk::Box,
    tab_bar: gtk::Box,
    stack: gtk::Stack,
    pub toolbar: gtk::Box,
    pub back: gtk::Button,
    pub forward: gtk::Button,
    pub reload: gtk::Button,
    pub home: gtk::Button,
    pub address: gtk::Entry,
    pub star: gtk::Button,
    pub shield: gtk::Button,
    pub menu: gtk::Button,
    pub bookmarks: gtk::Box,
    pub find_bar: gtk::Box,
    pub find_entry: gtk::Entry,
    pub blocker: Blocker,
    list: Rc<RefCell<Vec<Tab>>>,
    active: Rc<Cell<usize>>,
    closed: Rc<RefCell<Vec<String>>>,
}

impl Ui {
    /// Builds the rows: tabs, address bar, bookmarks, pages, find bar.
    pub fn new(root: &gtk::Box, window: gtk::Window) -> Self {
        let strip = row(0, "kev-tabs");
        let tab_bar = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
        scroll.set_policy(gtk::PolicyType::External, gtk::PolicyType::Never);
        scroll.set_propagate_natural_width(true);
        scroll.add(&tab_bar);
        // The + button comes right after the last tab
        let add = icon_button("list-add-symbolic", "New tab (Ctrl+T)");
        strip.pack_start(&scroll, false, true, 0);
        strip.pack_start(&add, false, false, 0);

        let toolbar = row(4, "kev-toolbar");
        let back = icon_button("go-previous-symbolic", "Back (Alt+Left)");
        let forward = icon_button("go-next-symbolic", "Forward (Alt+Right)");
        let reload = icon_button("view-refresh-symbolic", "Reload (Ctrl+R)");
        let home = icon_button("go-home-symbolic", "Home (Alt+Home)");
        let address = gtk::Entry::new();
        address.set_placeholder_text(Some("Search or enter address"));
        let star = icon_button("non-starred-symbolic", "Bookmark this page (Ctrl+D)");
        let shield = icon_button("security-high-symbolic", "Ad blocker");
        let menu = icon_button("open-menu-symbolic", "Menu");
        for button in [&back, &forward, &reload, &home] {
            toolbar.pack_start(button, false, false, 0);
        }
        toolbar.pack_start(&address, true, true, 6);
        for button in [&star, &shield, &menu] {
            toolbar.pack_start(button, false, false, 0);
        }

        let bookmarks = row(2, "kev-bookmarks");
        let stack = gtk::Stack::new();

        let find_bar = row(4, "kev-find");
        let find_entry = gtk::Entry::new();
        find_entry.set_placeholder_text(Some("Find in page"));
        find_entry.set_width_chars(32);
        let previous = icon_button("go-up-symbolic", "Previous match");
        let next = icon_button("go-down-symbolic", "Next match (Enter)");
        let done = icon_button("window-close-symbolic", "Close (Esc)");
        find_bar.pack_end(&done, false, false, 0);
        find_bar.pack_end(&next, false, false, 0);
        find_bar.pack_end(&previous, false, false, 0);
        find_bar.pack_end(&find_entry, false, false, 0);

        root.pack_start(&strip, false, false, 0);
        root.pack_start(&toolbar, false, false, 0);
        root.pack_start(&bookmarks, false, false, 0);
        root.pack_start(&stack, true, true, 0);
        root.pack_start(&find_bar, false, false, 0);
        strip.show_all();
        toolbar.show_all();
        stack.show();

        let ui = Ui {
            window,
            strip,
            tab_bar,
            stack,
            toolbar,
            back,
            forward,
            reload,
            home,
            address,
            star,
            shield,
            menu,
            bookmarks,
            find_bar,
            find_entry,
            blocker: Blocker::default(),
            list: Rc::default(),
            active: Rc::default(),
            closed: Rc::default(),
        };

        let u = ui.clone();
        add.connect_clicked(move |_| u.new_tab());
        let u = ui.clone();
        ui.find_entry.connect_changed(move |_| u.search());
        let u = ui.clone();
        ui.find_entry.connect_activate(move |_| u.find_next(true));
        let u = ui.clone();
        next.connect_clicked(move |_| u.find_next(true));
        let u = ui.clone();
        previous.connect_clicked(move |_| u.find_next(false));
        let u = ui.clone();
        done.connect_clicked(move |_| u.hide_find());
        ui
    }

    /// The webview of the tab that is on screen.
    pub fn current(&self) -> Option<webkit2gtk::WebView> {
        self.list
            .borrow()
            .get(self.active.get())
            .map(|tab| tab.view.clone())
    }

    fn is_current(&self, view: &webkit2gtk::WebView) -> bool {
        self.current().as_ref() == Some(view)
    }

    /// Shows the current tab's address and state in the toolbar.
    pub fn sync(&self) {
        let Some(view) = self.current() else { return };
        let uri = view.uri().unwrap_or_default();
        self.address
            .set_text(if uri == pages::NEW_TAB { "" } else { &uri });
        self.sync_buttons();
    }

    pub fn sync_buttons(&self) {
        let Some(view) = self.current() else { return };
        let uri = view.uri().unwrap_or_default();
        self.back.set_sensitive(view.can_go_back());
        self.forward.set_sensitive(view.can_go_forward());

        let loading = view.is_loading();
        set_icon(
            &self.reload,
            if loading {
                "process-stop-symbolic"
            } else {
                "view-refresh-symbolic"
            },
        );
        let progress = if loading {
            view.estimated_load_progress()
        } else {
            0.0
        };
        self.address.set_progress_fraction(progress);

        let saved = store::is_bookmarked(&uri);
        set_icon(
            &self.star,
            if saved {
                "starred-symbolic"
            } else {
                "non-starred-symbolic"
            },
        );
        set_class(&self.star, "kev-active", saved);
        self.star.set_sensitive(uri.starts_with("http"));

        let host = store::host_of(&uri);
        let blocking = store::blocker_on() && !store::site_allowed(host);
        set_icon(
            &self.shield,
            if blocking {
                "security-high-symbolic"
            } else {
                "security-low-symbolic"
            },
        );
        set_class(&self.shield, "kev-active", blocking);

        let title = view.title().unwrap_or_default();
        self.window
            .set_title(if title.is_empty() { "kev" } else { &title });
    }

    /// Applies the ad blocker settings for the site this tab shows.
    pub fn refresh_blocking(&self, view: &webkit2gtk::WebView) {
        if let Some(manager) = view.user_content_manager() {
            let uri = view.uri().unwrap_or_default();
            let on = store::blocker_on() && !store::site_allowed(store::host_of(&uri));
            self.blocker.apply(&manager, on);
        }
    }

    pub fn refresh_all_blocking(&self) {
        let views: Vec<_> = self
            .list
            .borrow()
            .iter()
            .map(|tab| tab.view.clone())
            .collect();
        for view in views {
            self.refresh_blocking(&view);
        }
    }

    /// Adds a tab for a webview that already sits inside `page`.
    pub fn add_tab(&self, page: &gtk::Box, view: &webkit2gtk::WebView, switch: bool) {
        let title = gtk::Label::new(Some("New tab"));
        title.set_ellipsize(pango::EllipsizeMode::End);
        title.set_width_chars(16);
        title.set_max_width_chars(16);
        title.set_xalign(0.0);
        let close = gtk::Button::from_icon_name(Some("window-close-symbolic"), gtk::IconSize::Menu);
        close.set_tooltip_text(Some("Close tab (Ctrl+W)"));
        close.set_focus_on_click(false);
        let body = row(6, "kev-tab");
        body.pack_start(&title, true, true, 0);
        body.pack_start(&close, false, false, 0);
        let header = gtk::EventBox::new();
        header.add(&body);
        header.show_all();

        let (ui, clicked) = (self.clone(), page.clone());
        header.connect_button_press_event(move |_, event| {
            match event.button() {
                1 => ui.select_page(&clicked),
                2 => ui.close_tab(&clicked), // middle click
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
        let (ui, closing) = (self.clone(), page.clone());
        close.connect_clicked(move |_| ui.close_tab(&closing));

        self.connect_view(view, title);

        page.show_all();
        self.stack.add(page);
        self.tab_bar.pack_start(&header, false, false, 0);
        let index = {
            let mut list = self.list.borrow_mut();
            list.push(Tab {
                page: page.clone(),
                view: view.clone(),
                header,
                body,
            });
            list.len() - 1
        };
        self.refresh_blocking(view);
        if switch {
            self.select(index);
        }
    }

    fn connect_view(&self, view: &webkit2gtk::WebView, title: gtk::Label) {
        let ui = self.clone();
        view.connect_title_notify(move |view| {
            let text = view.title().unwrap_or_default();
            title.set_text(if text.is_empty() { "New tab" } else { &text });
            title.set_tooltip_text(Some(&text));
            if ui.is_current(view) {
                ui.sync_buttons();
            }
        });
        let ui = self.clone();
        view.connect_uri_notify(move |view| {
            // Do not overwrite what the user is typing
            if ui.is_current(view) && !ui.address.has_focus() {
                ui.sync();
            }
        });
        let ui = self.clone();
        view.connect_load_changed(move |view, event| {
            match event {
                LoadEvent::Started | LoadEvent::Redirected => ui.refresh_blocking(view),
                LoadEvent::Finished => {
                    let title = view.title().unwrap_or_default();
                    store::add_history(&view.uri().unwrap_or_default(), &title);
                }
                _ => {}
            }
            if ui.is_current(view) {
                ui.sync_buttons();
            }
        });
        let ui = self.clone();
        view.connect_estimated_load_progress_notify(move |view| {
            if ui.is_current(view) && view.is_loading() {
                ui.address
                    .set_progress_fraction(view.estimated_load_progress());
            }
        });

        // Links that ask for a new window open in a new tab
        let ui = self.clone();
        view.connect_create(move |parent, _| {
            let child = webkit2gtk::WebView::builder().related_view(parent).build();
            let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
            page.pack_start(&child, true, true, 0);
            ui.add_tab(&page, &child, true);
            Some(child.upcast())
        });

        // Ctrl+click and middle click open a background tab; unknown file types are downloaded
        let ui = self.clone();
        view.connect_decide_policy(move |_, decision, kind| {
            if kind == PolicyDecisionType::NavigationAction {
                let Some(navigation) = decision.downcast_ref::<NavigationPolicyDecision>() else {
                    return false;
                };
                let Some(action) = navigation.navigation_action() else {
                    return false;
                };
                let ctrl = action.modifiers() & gtk::gdk::ModifierType::CONTROL_MASK.bits() != 0;
                let button = action.mouse_button();
                if (button == 2 || (button == 1 && ctrl))
                    && let Some(uri) = action.request().and_then(|request| request.uri())
                {
                    decision.ignore();
                    ui.open(&uri, false);
                    return true;
                }
            } else if kind == PolicyDecisionType::Response
                && let Some(response) = decision.downcast_ref::<ResponsePolicyDecision>()
                && response.is_main_frame_main_resource()
                && !response.is_mime_type_supported()
            {
                decision.download();
                return true;
            }
            false
        });

        // Hide everything except the page while a video is fullscreen
        let ui = self.clone();
        view.connect_enter_fullscreen(move |_| {
            ui.set_chrome_visible(false);
            false
        });
        let ui = self.clone();
        view.connect_leave_fullscreen(move |_| {
            ui.set_chrome_visible(true);
            false
        });
    }

    fn set_chrome_visible(&self, visible: bool) {
        self.strip.set_visible(visible);
        self.toolbar.set_visible(visible);
        self.bookmarks
            .set_visible(visible && !store::bookmarks().is_empty());
        self.find_bar.set_visible(false);
    }

    fn select(&self, index: usize) {
        {
            let list = self.list.borrow();
            if index >= list.len() {
                return;
            }
            self.active.set(index);
            for (number, tab) in list.iter().enumerate() {
                set_class(&tab.body, "kev-selected", number == index);
            }
            self.stack.set_visible_child(&list[index].page);
        }
        self.hide_find();
        self.sync();
        if let Some(view) = self.current() {
            view.grab_focus();
        }
    }

    fn index_of(&self, page: &gtk::Box) -> Option<usize> {
        self.list.borrow().iter().position(|tab| &tab.page == page)
    }

    fn select_page(&self, page: &gtk::Box) {
        if let Some(index) = self.index_of(page) {
            self.select(index);
        }
    }

    pub fn step_tab(&self, forward: bool) {
        let count = self.list.borrow().len();
        let step = if forward { 1 } else { count - 1 };
        self.select((self.active.get() + step) % count);
    }

    /// Opens `url` in a new tab that shares logins with the current one.
    pub fn open(&self, url: &str, switch: bool) {
        let Some(current) = self.current() else {
            return;
        };
        // Each tab has its own content manager, so blocking can differ per site
        let manager = UserContentManager::new();
        let mut builder = webkit2gtk::WebView::builder().user_content_manager(&manager);
        if let Some(context) = current.context() {
            builder = builder.web_context(&context);
        }
        let view = builder.build();
        if let Some(settings) = WebViewExt::settings(&current) {
            WebViewExt::set_settings(&view, &settings);
        }
        let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        page.pack_start(&view, true, true, 0);
        self.add_tab(&page, &view, switch);
        view.load_uri(url);
    }

    pub fn new_tab(&self) {
        self.open(pages::NEW_TAB, true);
        self.address.grab_focus();
    }

    pub fn reopen_tab(&self) {
        let url = self.closed.borrow_mut().pop();
        if let Some(url) = url {
            self.open(&url, true);
        }
    }

    pub fn close_current(&self) {
        let page = self
            .list
            .borrow()
            .get(self.active.get())
            .map(|tab| tab.page.clone());
        if let Some(page) = page {
            self.close_tab(&page);
        }
    }

    /// Closes a tab. Closing the last one closes the window.
    fn close_tab(&self, page: &gtk::Box) {
        let Some(index) = self.index_of(page) else {
            return;
        };
        if self.list.borrow().len() == 1 {
            self.window.close();
            return;
        }
        let tab = self.list.borrow_mut().remove(index);
        if let Some(uri) = tab.view.uri().filter(|uri| uri.starts_with("http")) {
            let mut closed = self.closed.borrow_mut();
            closed.push(uri.to_string());
            if closed.len() > CLOSED_LIMIT {
                closed.remove(0);
            }
        }
        self.tab_bar.remove(&tab.header);
        self.stack.remove(&tab.page);
        // SAFETY: the tab is gone and nothing uses this widget again.
        // Destroying it frees the page's web process.
        unsafe { tab.view.destroy() };

        let active = self.active.get();
        let count = self.list.borrow().len();
        self.select(if index < active {
            active - 1
        } else {
            active.min(count - 1)
        });
    }

    /// Loads an address in the current tab.
    pub fn load(&self, url: &str) {
        if let Some(view) = self.current() {
            view.load_uri(url);
            view.grab_focus();
        }
    }

    pub fn zoom(&self, change: f64) {
        if let Some(view) = self.current() {
            view.set_zoom_level((view.zoom_level() + change).clamp(0.3, 3.0));
        }
    }

    pub fn reset_zoom(&self) {
        if let Some(view) = self.current() {
            view.set_zoom_level(1.0);
        }
    }

    pub fn show_find(&self) {
        self.find_bar.show_all();
        self.find_entry.grab_focus();
        self.search();
    }

    pub fn hide_find(&self) {
        self.find_bar.hide();
        let controller = self.current().and_then(|view| view.find_controller());
        if let Some(controller) = controller {
            controller.search_finish();
        }
    }

    fn search(&self) {
        let Some(controller) = self.current().and_then(|view| view.find_controller()) else {
            return;
        };
        let text = self.find_entry.text();
        if text.is_empty() {
            controller.search_finish();
        } else {
            let options = FindOptions::CASE_INSENSITIVE | FindOptions::WRAP_AROUND;
            controller.search(&text, options.bits(), 1000);
        }
    }

    fn find_next(&self, forward: bool) {
        if let Some(controller) = self.current().and_then(|view| view.find_controller()) {
            if forward {
                controller.search_next();
            } else {
                controller.search_previous();
            }
        }
    }
}
