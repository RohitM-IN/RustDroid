//! Loads a page without a screen or an emulator, to see quickly what Servo makes of it.
//!
//! Usage: probe URL [SECONDS [SCRIPT]]. Prints what the page writes to its console and what
//! SCRIPT evaluates to, and keeps a picture of the page in `probe.ppm`.

use dpi::PhysicalSize;
use servo::{
    ConsoleLogLevel, DeviceIntRect, DeviceIntSize, EventLoopWaker, Preferences, RenderingContext,
    ServoBuilder, SoftwareRenderingContext, UserAgentPlatform, WebView, WebViewBuilder,
    WebViewDelegate,
};
use std::cell::Cell;
use std::io::Write;
use std::rc::Rc;
use std::thread::sleep;
use std::time::{Duration, Instant};

const WIDTH: u32 = 720;
const HEIGHT: u32 = 1120;

const SCRIPT: &str = "JSON.stringify({
    title: document.title,
    mediaSource: typeof window.MediaSource,
    managedMediaSource: typeof window.ManagedMediaSource,
    mp4: document.createElement('video').canPlayType('video/mp4; codecs=\"avc1.42E01E\"'),
    webm: document.createElement('video').canPlayType('video/webm; codecs=\"vp9\"'),
    videos: [...document.querySelectorAll('video')].map(v => ({
        src: v.currentSrc, state: v.readyState, error: v.error && v.error.code })),
    text: document.body.innerText.slice(0, 600),
})";

#[derive(Clone)]
struct Waker;

impl EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(self.clone())
    }

    fn wake(&self) {}
}

struct Page;

impl WebViewDelegate for Page {
    fn notify_new_frame_ready(&self, webview: WebView) {
        webview.paint();
    }

    fn show_console_message(&self, _: WebView, level: ConsoleLogLevel, message: String) {
        println!("[console {level:?}] {message:.300}");
    }
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    let url = arguments
        .next()
        .expect("usage: probe URL [SECONDS [SCRIPT]]");
    let seconds = arguments.next().and_then(|s| s.parse().ok()).unwrap_or(30);
    let script = arguments.next().unwrap_or_else(|| SCRIPT.into());

    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("a crypto provider");
    let size = PhysicalSize::new(WIDTH, HEIGHT);
    let context = Rc::new(SoftwareRenderingContext::new(size).expect("a rendering context"));
    context.make_current().expect("a usable context");
    let servo = ServoBuilder::default()
        .preferences(Preferences {
            user_agent: UserAgentPlatform::Android.to_user_agent_string(),
            viewport_meta_enabled: true,
            ..Preferences::default()
        })
        .event_loop_waker(Box::new(Waker))
        .build();
    let webview = WebViewBuilder::new(&servo, context.clone())
        .url(url::Url::parse(&url).expect("an address"))
        .hidpi_scale_factor(euclid::Scale::new(2.0))
        .delegate(Rc::new(Page))
        .build();
    webview.show();

    let spin = |time: Duration| {
        let end = Instant::now() + time;
        while Instant::now() < end {
            servo.spin_event_loop();
            sleep(Duration::from_millis(10));
        }
    };
    spin(Duration::from_secs(seconds));

    let done = Rc::new(Cell::new(false));
    let told = done.clone();
    webview.evaluate_javascript(script, move |result| {
        println!("[result] {result:?}");
        told.set(true);
    });
    let end = Instant::now() + Duration::from_secs(20);
    while !done.get() && Instant::now() < end {
        spin(Duration::from_millis(100));
    }

    webview.paint();
    let area = DeviceIntRect::from_size(DeviceIntSize::new(WIDTH as i32, HEIGHT as i32));
    if let Some(image) = context.read_to_image(area) {
        let mut file = std::fs::File::create("probe.ppm").expect("a file for the picture");
        write!(file, "P6 {WIDTH} {HEIGHT} 255 ").expect("written");
        let rgb: Vec<u8> = image.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect();
        file.write_all(&rgb).expect("written");
    }
}
