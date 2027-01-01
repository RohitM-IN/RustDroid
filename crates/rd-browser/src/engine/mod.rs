//! Servo behind the browser's screen: the tabs, and the picture of the one in front.

mod delegate;
mod input;
mod navigation;
mod tabs;

use delegate::Waker;
use dpi::PhysicalSize;
use rd_sdk::Canvas;
use servo::{
    DeviceIntRect, DeviceIntSize, Preferences, RenderingContext, Servo, ServoBuilder,
    SoftwareRenderingContext, UserAgentPlatform,
};
use std::error::Error;
use std::rc::Rc;
use tabs::Tab;

/// The size of a page on the screen.
pub const PAGE: (u32, u32) = (720, 1120);
/// The size of the picture of a tab in the list of tabs.
pub const THUMBNAIL: (u32, u32) = (312, 486);
/// Device pixels to a CSS pixel, so that pages lay out for a phone 360 wide.
const SCALE: f32 = 2.0;

pub struct Engine {
    servo: Servo,
    context: Rc<SoftwareRenderingContext>,
    /// Never empty.
    tabs: Vec<Tab>,
    front: usize,
    picture: Rc<Canvas>,
    /// Counts the pictures, so that the screen knows when to draw again.
    frames: u64,
}

/// What the screen shows of the engine, about the tab in front.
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
    /// Starts Servo, with one tab on the start page.
    pub fn new() -> Result<Self, Box<dyn Error>> {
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
        let mut preferences = Preferences {
            user_agent: UserAgentPlatform::Android.to_user_agent_string(),
            viewport_meta_enabled: true,
            ..Preferences::default()
        };
        // As it is when the browser starts; a change is taken up the next time.
        if let Some(proxy) = rd_sdk::Device.proxy() {
            let address = format!("http://{}:{}", proxy.host, proxy.port);
            preferences.network_http_proxy_uri = address.clone();
            preferences.network_https_proxy_uri = address;
            preferences.network_http_no_proxy = proxy.bypass.join(",");
        }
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
        Ok(engine)
    }

    /// The page in front, as it was last drawn.
    pub fn picture(&self) -> Rc<Canvas> {
        self.picture.clone()
    }

    /// Lets Servo work, takes its picture if it has a new one, and tells how things stand.
    pub fn spin(&mut self) -> View {
        self.servo.spin_event_loop();
        if self.tab().events.frame.take() {
            self.capture();
        }
        let tab = self.tab();
        View {
            title: tab.webview.page_title().unwrap_or_default(),
            url: tab.webview.url().map(String::from).unwrap_or_default(),
            field: tab.events.field.borrow().is_some(),
            loading: tab.events.loading.get(),
            back: tab.webview.can_go_back(),
            forward: tab.webview.can_go_forward(),
            tabs: self.tabs.len(),
            front: self.front,
            frames: self.frames,
        }
    }

    /// Copies what Servo has drawn into `picture`.
    fn capture(&mut self) {
        self.tab().webview.paint();
        let size = DeviceIntSize::new(PAGE.0 as i32, PAGE.1 as i32);
        if let Some(image) = self.context.read_to_image(DeviceIntRect::from_size(size)) {
            // The last picture's memory is used again, unless someone still holds it.
            if Rc::get_mut(&mut self.picture).is_none() {
                self.picture = Rc::new(Canvas::new(PAGE.0, PAGE.1));
            }
            if let Some(picture) = Rc::get_mut(&mut self.picture) {
                picture.copy_rgba(0, 0, image.width(), image.as_raw());
                self.frames += 1;
            }
        }
        self.context.present();
    }
}
