//! Going from page to page in the tab in front.

use super::Engine;
use url::Url;

impl Engine {
    pub fn load(&mut self, url: Url) {
        println!("[BROWSER] loading {url}");
        self.tab().events.loading.set(true);
        self.tab().webview.load(url);
    }

    pub fn reload(&mut self) {
        self.tab().events.loading.set(true);
        self.tab().webview.reload();
    }

    pub fn back(&mut self) {
        if self.tab().webview.can_go_back() {
            self.tab().webview.go_back(1);
        }
    }

    pub fn forward(&mut self) {
        if self.tab().webview.can_go_forward() {
            self.tab().webview.go_forward(1);
        }
    }
}
