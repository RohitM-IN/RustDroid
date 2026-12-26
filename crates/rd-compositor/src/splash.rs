//! The boot logo, shown from the moment the screen is ours until the home screen has drawn, and
//! the way from one to the other. Nothing starting up waits for it, but it stays long enough to
//! be seen. It shows how far starting has got, and stays until everything has started.

use rd_hal::{Frame, Layer};
use rd_interfaces::window::Placement;
use rd_ui::theme::DARK;
use rd_ui::{Canvas, Fonts, Ink, Rect, centred};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The time between pictures of the logo. Kept low, to leave the processor to what is starting.
pub const FRAME: Duration = Duration::from_millis(33);
/// The shortest time the logo is shown, however soon the home screen is ready.
const MINIMUM: Duration = Duration::from_millis(1500);
/// How long the logo takes to leave, before the home screen starts to open.
const FADE: f32 = 0.2;
/// How long the home screen takes to open. It is live underneath the whole time.
const REVEAL: f32 = 0.65;
/// The least time the progress bar takes from empty to full, so that it can be followed.
const FILL: f32 = 1.0;
/// When the logo is held for `MINIMUM` with everything loaded, it says so for this long at the
/// end of it, and something else until then.
const READY: Duration = Duration::from_millis(500);
const BAR: Rect = Rect::new(80, 540, 320, 8);

const SIZE: (u32, u32) = (480, 610);
/// The middle of the monogram within the logo's picture.
const CENTRE: (u32, u32) = (240, 200);
const ORBIT: f32 = 150.0;
const WHITE: u32 = 0xFF_FFFF;

/// How far the bar has got. It moves smoothly, and never past what has really been done.
#[derive(Default)]
struct Progress {
    shown: f32,
}

impl Progress {
    /// Moves on by `seconds`. `steps` says what there is to load and whether each is there.
    /// Returns what to say is being loaded.
    fn advance(&mut self, seconds: f32, steps: &[(&'static str, bool)]) -> &'static str {
        let count = steps.len().max(1) as f32;
        let done = steps.iter().filter(|s| s.1).count() as f32 / count;
        self.shown = (self.shown + seconds / FILL).min(done);
        // Caught up, it names what is being waited for. Behind, what it is passing.
        let at = if self.shown >= done {
            steps.iter().find(|s| !s.1)
        } else {
            steps.get((self.shown * count) as usize)
        };
        at.map_or("Ready", |s| s.0)
    }

    fn full(&self) -> bool {
        self.shown >= 1.0
    }
}

/// What to say under the bar. `step` names what is loading; `after` is the time on screen.
fn caption(step: &'static str, loaded: bool, after: Duration) -> &'static str {
    let ready = MINIMUM - READY;
    match () {
        () if !loaded => step,
        () if after >= ready => "Ready",
        () if after < ready * 2 / 3 => "Polishing the pixels",
        () => "Almost there",
    }
}

pub struct Splash {
    screen: (u32, u32),
    /// The parts of the logo that do not move.
    still: Canvas,
    started: Instant,
    revealing: Option<Instant>,
    fonts: Option<Fonts>,
    progress: Progress,
    label: &'static str,
    advanced: Instant,
}

/// The monogram: an R of round strokes.
fn monogram(canvas: &mut Canvas) {
    let (x, y) = (CENTRE.0 as i32, CENTRE.1 as i32);
    let mut ink = Ink::new(SIZE.0, SIZE.1);
    let mut stroke = |points: &[(i32, i32)], colour| {
        ink.clear();
        for pair in points.windows(2) {
            let at = |(dx, dy): (i32, i32)| (x + dx, y + dy);
            canvas.line(&mut ink, at(pair[0]), at(pair[1]), 11, colour);
        }
    };
    stroke(&[(-36, -60), (-36, 60)], WHITE);
    let mut bowl = vec![(-36, -60)];
    bowl.extend((0u8..=12).map(|step| {
        let (sin, cos) = (std::f32::consts::PI * f32::from(step) / 12.0).sin_cos();
        (10 + (34.0 * sin) as i32, -26 - (34.0 * cos) as i32)
    }));
    bowl.push((-36, 8));
    stroke(&bowl, WHITE);
    stroke(&[(2, 8), (42, 60)], DARK.accent);
}

/// Fast at first, settling at the end.
fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

impl Splash {
    pub fn new(screen: (u32, u32)) -> Self {
        let mut still = Canvas::new(SIZE.0, SIZE.1);
        still.glow((CENTRE.0 as i32, CENTRE.1 as i32), 190, DARK.cool, 70);
        monogram(&mut still);
        // The logo does without its words rather than keep the screen from starting.
        let fonts = Fonts::load()
            .inspect_err(|e| println!("[COMPOSITOR] No font for the boot logo: {e}"))
            .ok();
        if let Some(fonts) = &fonts {
            centred(
                &mut still,
                &fonts.semibold,
                "RustDroid",
                CENTRE.0,
                420,
                54.0,
                DARK.text,
            );
        }
        Self {
            screen,
            still,
            started: Instant::now(),
            revealing: None,
            fonts,
            progress: Progress::default(),
            label: "",
            advanced: Instant::now(),
        }
    }

    /// Whether the logo is waiting for the home screen.
    pub fn waiting(&self) -> bool {
        self.revealing.is_none()
    }

    /// The logo as it is now: two comets circling the monogram.
    fn logo(&self, opacity: f32) -> Canvas {
        let mut canvas = self.still.clone();
        let turn = self.started.elapsed().as_secs_f32() * 0.8;
        for (head, radius, colour) in [
            (turn, ORBIT, DARK.warm),
            (turn + 0.5, ORBIT, DARK.cool),
            (-turn * 1.6, ORBIT - 22.0, 0x8A_7CFF),
        ] {
            canvas.comet(CENTRE, radius, 3.5, head, 0.38, colour);
        }
        self.draw_progress(&mut canvas);
        canvas.key_out((opacity * 255.0) as u8);
        canvas
    }

    /// The percentage, the bar and the name of what is being loaded.
    fn draw_progress(&self, canvas: &mut Canvas) {
        let done = self.progress.shown.clamp(0.0, 1.0);
        canvas.round(BAR, 4.0, WHITE, 36);
        let filled = (BAR.width as f32 * done) as u32;
        if filled > 0 {
            let part = Rect::new(BAR.x, BAR.y, filled.max(BAR.height), BAR.height);
            canvas.round(part, 4.0, DARK.accent, 255);
        }
        let Some(fonts) = &self.fonts else {
            return;
        };
        let percent = format!("{}%", (done * 100.0) as u32);
        centred(
            canvas,
            &fonts.semibold,
            &percent,
            CENTRE.0,
            494,
            28.0,
            DARK.text,
        );
        centred(
            canvas,
            &fonts.regular,
            self.label,
            CENTRE.0,
            564,
            22.0,
            DARK.muted,
        );
    }

    /// Puts the splash on a frame. Returns whether it is still needed: when not, the frame is
    /// left to show the windows alone.
    pub fn dress(&mut self, frame: &mut Frame, steps: &[(&'static str, bool)]) -> bool {
        let (width, height) = self.screen;
        let whole = Placement {
            x: 0,
            y: 0,
            width,
            height,
        };
        let seconds = self.advanced.elapsed().as_secs_f32();
        self.advanced = Instant::now();
        let step = self.progress.advance(seconds, steps);
        let loaded = steps.iter().all(|s| s.1);
        self.label = caption(step, loaded, self.started.elapsed());
        if self.revealing.is_none() && self.progress.full() && self.started.elapsed() >= MINIMUM {
            println!(
                "[COMPOSITOR] home revealed after {} ms",
                self.started.elapsed().as_millis()
            );
            self.revealing = Some(Instant::now());
        }
        let since = self
            .revealing
            .map_or(0.0, |since| since.elapsed().as_secs_f32());
        // First the logo leaves, then the circle opens with nothing over it.
        let left = (since / FADE).min(1.0);
        let t = (since - FADE).max(0.0) / REVEAL;
        if t >= 1.0 {
            frame.damage.push(whole);
            return false;
        }
        frame.pointer = None;

        if since < FADE {
            let rise = (left * left * 40.0) as u32;
            let at = Placement {
                x: width.saturating_sub(SIZE.0) / 2,
                y: (height / 2).saturating_sub(CENTRE.1 + 60 + rise),
                width: SIZE.0,
                height: SIZE.1,
            };
            frame.layers.clear();
            frame.layers.push(Layer {
                x: at.x,
                y: at.y,
                width: SIZE.0,
                height: SIZE.1,
                pixels: Arc::new(self.logo(1.0 - left).pixels().to_vec()),
                blend: true,
            });
            // Where it was the frame before, as it moves.
            frame.damage.push(if self.waiting() { at } else { whole });
        } else {
            // A circle opening from where the monogram was, onto the windows beneath.
            let centre = (width / 2, (height / 2).saturating_sub(60));
            let far = (width as f32 / 2.0).hypot(height as f32 - centre.1 as f32);
            let mut veil = Canvas::new(width, height);
            let radius = ease_out(t) * (far + 160.0) - 80.0;
            veil.iris(centre, radius, 80.0, frame.background, DARK.accent);
            frame.layers.push(Layer {
                x: 0,
                y: 0,
                width,
                height,
                pixels: Arc::new(veil.pixels().to_vec()),
                blend: true,
            });
            frame.damage.push(whole);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_is_said_only_at_the_end_of_the_wait() {
        let at =
            |millis, loaded| caption("Starting network", loaded, Duration::from_millis(millis));
        assert_eq!(at(300, false), "Starting network");
        assert_eq!(at(300, true), "Polishing the pixels");
        assert_eq!(at(900, true), "Almost there");
        assert_eq!(at(1000, true), "Ready");
    }

    #[test]
    fn progress_stops_at_what_is_missing() {
        let mut progress = Progress::default();
        let steps = [("one", true), ("two", false)];
        assert_eq!(progress.advance(0.1, &steps), "one");
        assert_eq!(progress.advance(60.0, &steps), "two");
        assert!(!progress.full());
        assert_eq!(
            progress.advance(60.0, &[("one", true), ("two", true)]),
            "Ready"
        );
        assert!(progress.full());
    }
}
