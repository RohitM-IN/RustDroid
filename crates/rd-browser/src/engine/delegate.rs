//! What Servo asks of, and tells, the application.

use crate::address::LOCAL_PAGES;
use servo::{
    EmbedderControl, EmbedderControlId, EventLoopWaker, LoadStatus, NavigationRequest, WebView,
    WebViewDelegate,
};
use std::cell::{Cell, RefCell};

#[derive(Clone)]
pub struct Waker;

impl EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(self.clone())
    }

    // The application looks every few milliseconds while on screen.
    fn wake(&self) {}
}

/// What the engine has told of a tab.
#[derive(Default)]
pub struct Events {
    /// There is a new picture to take.
    pub frame: Cell<bool>,
    pub loading: Cell<bool>,
    /// The field of the page that is being typed in.
    pub field: RefCell<Option<EmbedderControlId>>,
}

impl WebViewDelegate for Events {
    fn notify_new_frame_ready(&self, _: WebView) {
        self.frame.set(true);
    }

    fn notify_load_status_changed(&self, webview: WebView, status: LoadStatus) {
        self.loading.set(status != LoadStatus::Complete);
        if status == LoadStatus::Complete {
            let title = webview.page_title().unwrap_or_default();
            println!("[BROWSER] loaded {title}");
        }
    }

    fn request_navigation(&self, webview: WebView, request: NavigationRequest) {
        // A page from the web may not lead to the device's files.
        let local = webview.url().is_none_or(|url| url.scheme() == "file");
        match request.url.scheme() {
            "file" if local && request.url.as_str().starts_with(LOCAL_PAGES) => request.allow(),
            "http" | "https" | "about" | "data" => request.allow(),
            _ => request.deny(),
        }
    }

    fn show_embedder_control(&self, _: WebView, control: EmbedderControl) {
        if let EmbedderControl::InputMethod(field) = control {
            *self.field.borrow_mut() = Some(field.id());
        }
    }

    fn hide_embedder_control(&self, _: WebView, id: EmbedderControlId) {
        let mut field = self.field.borrow_mut();
        if *field == Some(id) {
            *field = None;
        }
    }
}
