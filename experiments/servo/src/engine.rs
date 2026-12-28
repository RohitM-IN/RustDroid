//! Servo behind the browser's screen: the tabs, and the picture of the one in front.

use dpi::PhysicalSize;
use rd_sdk::Canvas;
use servo::{
    DeviceIntRect, DevicePoint, DeviceVector2D, EmbedderControl, EmbedderControlId, EventLoopWaker,
    InputEvent, Key, KeyState, KeyboardEvent, LoadStatus, MouseButton, MouseButtonAction,
    MouseButtonEvent, MouseMoveEvent, NamedKey, NavigationRequest, Preferences, RenderingContext,
    Scroll, Servo, ServoBuilder, SoftwareRenderingContext, UserAgentPlatform, WebView,
    WebViewBuilder, WebViewDelegate, WebViewPoint, WebViewVector,
};
use std::cell::{Cell, RefCell};
use std::error::Error;
use std::rc::Rc;
use url::Url;

pub const PAGE: (u32, u32) = (720, 1120);
/// Device pixels to a CSS pixel, so that pages lay out for a phone 360 wide.
const SCALE: f32 = 2.0;
/// The pages that come with the browser.
const PAGES: &str = "file:///data/browser/pages/";

#[derive(Clone)]
struct Waker;

impl EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(self.clone())
    }

    // The application looks every few milliseconds while on screen.
    fn wake(&self) {}
}

/// What the engine has told of a tab.
#[derive(Default)]
struct News {
    frame: Cell<bool>,
    loading: Cell<bool>,
    /// The field of the page that is being typed in.
    field: RefCell<Option<EmbedderControlId>>,
}

impl WebViewDelegate for News {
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
            "file" if local && request.url.as_str().starts_with(PAGES) => request.allow(),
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

fn page(name: &str) -> Url {
    Url::parse(&format!("{PAGES}{name}.html")).expect("a fixed address")
}

/// Where what was typed leads: a page that comes with the browser, a site, or a search.
pub fn address(typed: &str) -> Url {
    let typed = typed.trim();
    if typed.is_empty() || typed.eq_ignore_ascii_case("home") {
        return page("home");
    }
    if typed.eq_ignore_ascii_case("demo") {
        return page("demo");
    }
    let whole = if typed.starts_with("http://") || typed.starts_with("https://") {
        Url::parse(typed).ok()
    } else if typed.contains('.') && !typed.contains(' ') {
        Url::parse(&format!("https://{typed}")).ok()
    } else {
        None
    };
    whole.unwrap_or_else(|| {
        Url::parse_with_params("https://duckduckgo.com/", [("q", typed)]).expect("a fixed address")
    })
}

struct Tab {
    webview: WebView,
    news: Rc<News>,
    /// What it looked like when it was last in front, made small.
    small: Option<Rc<Canvas>>,
}

pub struct Engine {
    servo: Servo,
    context: Rc<SoftwareRenderingContext>,
    tabs: Vec<Tab>,
    front: usize,
    picture: Rc<Canvas>,
    /// Counts the pictures, so that the screen knows when to draw again.
    frames: u64,
}

/// What the screen shows of the engine.
#[derive(Clone, PartialEq, Default)]
pub struct View {
    pub title: String,
    /// The whole address.
    pub url: String,
    /// The page wants to be typed into.
    pub field: bool,
    pub loading: bool,
    pub back: bool,
    pub forward: bool,
    pub tabs: usize,
    pub front: usize,
    pub frames: u64,
}

impl Engine {
    pub fn new() -> Result<Rc<RefCell<Self>>, Box<dyn Error>> {
        rustls::crypto::aws_lc_rs::default_provider()
            .install_default()
            .map_err(|_| "no crypto provider")?;
        let size = PhysicalSize::new(PAGE.0, PAGE.1);
        let context = Rc::new(
            SoftwareRenderingContext::new(size)
                .map_err(|e| format!("no rendering context: {e:?}"))?,
        );
        context
            .make_current()
            .map_err(|e| format!("cannot use the context: {e:?}"))?;
        // Sites are to treat this as the phone it is.
        let preferences = Preferences {
            user_agent: UserAgentPlatform::Android.to_user_agent_string(),
            viewport_meta_enabled: true,
            ..Preferences::default()
        };
        let mut engine = Self {
            servo: ServoBuilder::default()
                .preferences(preferences)
                .event_loop_waker(Box::new(Waker))
                .build(),
            context,
            tabs: Vec::new(),
            front: 0,
            picture: Rc::new(Canvas::new(PAGE.0, PAGE.1)),
            frames: 0,
        };
        engine.open();
        Ok(Rc::new(RefCell::new(engine)))
    }

    fn tab(&self) -> &Tab {
        &self.tabs[self.front]
    }

    /// Keeps a small picture of the tab in front, and puts it away.
    fn leave(&mut self) {
        let small = Rc::new(self.picture.shrunk(312, 486));
        if let Some(tab) = self.tabs.get_mut(self.front) {
            tab.small = Some(small);
            tab.webview.hide();
        }
    }

    /// A new tab, on the start page, in front.
    pub fn open(&mut self) {
        self.leave();
        let news = Rc::new(News::default());
        news.loading.set(true);
        let webview = WebViewBuilder::new(&self.servo, self.context.clone())
            .url(page("home"))
            .hidpi_scale_factor(euclid::Scale::new(SCALE))
            .delegate(news.clone())
            .build();
        webview.show();
        webview.set_focused(true);
        self.tabs.push(Tab {
            webview,
            news,
            small: None,
        });
        self.front = self.tabs.len() - 1;
        println!("[BROWSER] tabs: {}", self.tabs.len());
    }

    pub fn choose(&mut self, at: usize) {
        if at >= self.tabs.len() {
            return;
        }
        if at != self.front {
            self.leave();
        }
        self.front = at;
        self.tab().webview.show();
        self.tab().webview.set_focused(true);
        self.tab().news.frame.set(true);
    }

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

    pub fn small(&self, at: usize) -> Option<(Rc<Canvas>, String)> {
        let tab = self.tabs.get(at)?;
        let title = tab.webview.page_title().unwrap_or_default();
        let picture = if at == self.front {
            Some(Rc::new(self.picture.shrunk(312, 486)))
        } else {
            tab.small.clone()
        };
        Some((picture?, title))
    }

    pub fn picture(&self) -> Rc<Canvas> {
        self.picture.clone()
    }

    /// Lets Servo work, and takes its picture if it has a new one.
    pub fn spin(&mut self) -> View {
        self.servo.spin_event_loop();
        if self.tab().news.frame.take() {
            self.tab().webview.paint();
            let area =
                DeviceIntRect::from_size(servo::DeviceIntSize::new(PAGE.0 as i32, PAGE.1 as i32));
            if let Some(image) = self.context.read_to_image(area) {
                let mut picture = Canvas::new(PAGE.0, PAGE.1);
                picture.copy_rgba(0, 0, image.width(), image.as_raw());
                self.picture = Rc::new(picture);
                self.frames += 1;
            }
            self.context.present();
        }
        let tab = self.tab();
        let url = tab.webview.url().map(String::from);
        View {
            title: tab.webview.page_title().unwrap_or_default(),
            url: url.unwrap_or_default(),
            field: tab.news.field.borrow().is_some(),
            loading: tab.news.loading.get(),
            back: tab.webview.can_go_back(),
            forward: tab.webview.can_go_forward(),
            tabs: self.tabs.len(),
            front: self.front,
            frames: self.frames,
        }
    }

    pub fn load(&mut self, url: Url) {
        println!("[BROWSER] loading {url}");
        self.tab().news.loading.set(true);
        self.tab().webview.load(url);
    }

    pub fn reload(&mut self) {
        self.tab().news.loading.set(true);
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

    fn press(&self, key: Key) {
        for state in [KeyState::Down, KeyState::Up] {
            let event = KeyboardEvent::from_state_and_key(state, key.clone());
            self.tab()
                .webview
                .notify_input_event(InputEvent::Keyboard(event));
        }
    }

    /// Types into the field of the page.
    pub fn character(&mut self, c: char) {
        self.press(Key::Character(c.to_string()));
    }

    pub fn delete(&mut self) {
        self.press(Key::Named(NamedKey::Backspace));
    }

    pub fn enter(&mut self) {
        self.press(Key::Named(NamedKey::Enter));
    }

    /// Stops typing into the page.
    pub fn leave_field(&mut self) {
        self.tab().news.field.borrow_mut().take();
    }

    pub fn tap(&mut self, x: i32, y: i32) {
        let point = WebViewPoint::Device(DevicePoint::new(x as f32, y as f32));
        let webview = &self.tab().webview;
        webview.notify_input_event(InputEvent::MouseMove(MouseMoveEvent::new(point)));
        for action in [MouseButtonAction::Down, MouseButtonAction::Up] {
            webview.notify_input_event(InputEvent::MouseButton(MouseButtonEvent::new(
                action,
                MouseButton::Primary,
                point,
            )));
        }
    }

    /// A finger moved `dy` pixels down the page.
    pub fn scroll(&mut self, dy: i32) {
        let by = WebViewVector::Device(DeviceVector2D::new(0.0, -dy as f32));
        let at = DevicePoint::new(PAGE.0 as f32 / 2.0, PAGE.1 as f32 / 2.0);
        self.tab()
            .webview
            .notify_scroll_event(Scroll::Delta(by), WebViewPoint::Device(at));
    }
}
