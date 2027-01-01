//! Opening, choosing and closing tabs.

use super::delegate::Events;
use super::{Engine, SCALE, THUMBNAIL};
use crate::address;
use rd_sdk::Canvas;
use servo::{WebView, WebViewBuilder};
use std::rc::Rc;

pub struct Tab {
    pub webview: WebView,
    pub events: Rc<Events>,
    /// What it looked like when it was last looked at, made small.
    thumbnail: Option<Rc<Canvas>>,
}

impl Engine {
    pub(super) fn tab(&self) -> &Tab {
        &self.tabs[self.front]
    }

    /// Makes the small picture of the tab in front again.
    pub fn snapshot(&mut self) {
        let small = Rc::new(self.picture.shrunk(THUMBNAIL.0, THUMBNAIL.1));
        if let Some(tab) = self.tabs.get_mut(self.front) {
            tab.thumbnail = Some(small);
        }
    }

    /// Puts the tab in front away.
    fn leave(&mut self) {
        self.snapshot();
        if let Some(tab) = self.tabs.get(self.front) {
            tab.webview.hide();
        }
    }

    /// A new tab, on the start page, in front.
    pub fn open(&mut self) {
        self.leave();
        let events = Rc::new(Events::default());
        events.loading.set(true);
        let webview = WebViewBuilder::new(&self.servo, self.context.clone())
            .url(address::home())
            .hidpi_scale_factor(euclid::Scale::new(SCALE))
            .delegate(events.clone())
            .build();
        webview.show();
        webview.set_focused(true);
        self.tabs.push(Tab {
            webview,
            events,
            thumbnail: None,
        });
        self.front = self.tabs.len() - 1;
        println!("[BROWSER] tabs: {}", self.tabs.len());
    }

    /// Brings a tab to the front.
    pub fn choose(&mut self, at: usize) {
        if at >= self.tabs.len() {
            return;
        }
        if at != self.front {
            self.leave();
        }
        self.front = at;
        let tab = self.tab();
        tab.webview.show();
        tab.webview.set_focused(true);
        tab.events.frame.set(true);
    }

    /// Closes a tab. Closing the last one opens another.
    pub fn close(&mut self, at: usize) {
        if at >= self.tabs.len() {
            return;
        }
        self.tabs.remove(at);
        println!("[BROWSER] tabs: {}", self.tabs.len());
        if self.tabs.is_empty() {
            self.front = 0;
            self.open();
        } else {
            if at < self.front {
                self.front -= 1;
            }
            self.choose(self.front.min(self.tabs.len() - 1));
        }
    }

    /// Closes every tab, which leaves one new one.
    pub fn close_all(&mut self) {
        self.tabs.clear();
        self.front = 0;
        self.open();
    }

    /// The title of a tab, and its small picture. The start page has none: the browser draws it,
    /// not Servo.
    pub fn thumbnail(&self, at: usize) -> Option<(String, Option<Rc<Canvas>>)> {
        let tab = self.tabs.get(at)?;
        let title = tab.webview.page_title().unwrap_or_default();
        let home = tab
            .webview
            .url()
            .is_none_or(|url| address::is_home(url.as_str()));
        let picture = tab.thumbnail.clone().filter(|_| !home);
        Some((title, picture))
    }
}
