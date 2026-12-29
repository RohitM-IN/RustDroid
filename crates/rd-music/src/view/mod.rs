//! How Music looks, and where on the screen each thing is.

use crate::player::Music;
use rd_sdk::{Canvas, HEIGHT, Rect, Screen, Theme, WIDTH};

mod layout;
mod list;
mod playing;

pub use layout::*;
use list::*;
pub use playing::*;

/// Minutes and seconds.
fn span(ms: u64) -> String {
    format!("{}:{:02}", ms / 60_000, ms / 1000 % 60)
}

fn centred(canvas: &mut Canvas, font: &rd_sdk::Font, text: &str, y: u32, size: f32, rgb: u32) {
    let x = WIDTH.saturating_sub(font.width(text, size)) / 2;
    canvas.text(font, text, x, y, size, rgb);
}

fn slider(canvas: &mut Canvas, theme: Theme, area: Rect, done: u32, colour: u32, knob: u32) {
    let filled = area.width * done.min(1000) / 1000;
    canvas.round(area, 6.0, theme.text, 40);
    if filled > 0 {
        let part = Rect::new(area.x, area.y, filled.max(area.height), area.height);
        canvas.round(part, 6.0, colour, 255);
    }
    canvas.circle(area.x + filled, area.y + area.height / 2, knob, colour);
}

/// The list, with the full screen over as much of it as is up.
pub fn draw(music: &Music, screen: &mut Screen) {
    let raised = music.raised();
    let mut kept = music.slide.0.borrow_mut();
    if raised <= 0.0 || raised >= 1.0 {
        *kept = None;
        if raised >= 1.0 {
            player(music, screen);
        } else {
            list(music, screen);
        }
        return;
    }
    // Drawn once as the slide begins: while it lasts there is only time to move them.
    let (under, over) = kept.get_or_insert_with(|| {
        let theme = screen.theme;
        let fonts = screen.fonts;
        let mut under = screen.canvas.clone();
        let mut over = screen.canvas.clone();
        list(
            music,
            &mut Screen {
                canvas: &mut under,
                fonts,
                theme,
            },
        );
        player(
            music,
            &mut Screen {
                canvas: &mut over,
                fonts,
                theme,
            },
        );
        (under, over)
    });
    screen.canvas.clone_from(under);
    let top = ((1.0 - raised) * HEIGHT as f32) as i32;
    screen.canvas.blit(over, 0, top, 0, HEIGHT);
}
