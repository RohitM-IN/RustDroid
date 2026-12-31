//! The page of choices and the preview of one. Every choice is drawn in the look it offers, by
//! the code that draws the real thing.

use crate::choices::{presets, with_pack};
use rd_sdk::design::{Drawing, Height, Page, Paint, Tone};
use rd_sdk::{Canvas, Rect, sized, sizedf};
use rd_ui::icons::{AppIcon, Glyph, Pack};
use rd_ui::theme::{HomeStyle, Theme};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

const SAMPLES: [Glyph; 3] = [Glyph::Phone, Glyph::Messages, Glyph::Camera];

/// What can be chosen on the screen.
#[derive(Clone, Copy)]
pub enum Message {
    /// Looks at what a choice would give.
    Preview(Theme),
    Cancel,
    Apply,
}

/// A rounded panel, ringed with the accent if chosen.
fn panel(paint: &mut Paint<'_>, now: Theme, fill: u32, chosen: bool) {
    let (ring, width) = if chosen {
        (now.accent, sized(4))
    } else {
        (now.muted, sized(1))
    };
    let area = paint.area;
    let alpha = if chosen { 255 } else { 90 };
    paint.canvas.round(area, sizedf(32.0), ring, alpha);
    let inner = Rect::new(
        width,
        width,
        area.width - 2 * width,
        area.height - 2 * width,
    );
    paint
        .canvas
        .round(inner, sizedf(32.0) - width as f32, fill, 255);
}

/// Three icons of a look side by side, in the middle.
fn samples(paint: &mut Paint<'_>, look: &Theme, top: u32) {
    let (side, step) = (sized(56), sized(76));
    let left = (paint.area.width / 2).saturating_sub(step + side / 2);
    for (column, glyph) in (0..).zip(SAMPLES) {
        let icon = AppIcon::of("", glyph.name());
        let area = Rect::new(left + column * step, top, side, side);
        paint.canvas.app_icon(paint.fonts, look, icon, "", area);
    }
}

fn name(paint: &mut Paint<'_>, text: &str, size: f32, colour: u32) {
    let font = &paint.fonts.semibold;
    let x = paint
        .area
        .width
        .saturating_sub(font.width(text, sizedf(size)))
        / 2;
    let y = paint.area.height.saturating_sub(sized(44));
    paint.canvas.text(font, text, x, y, sizedf(size), colour);
}

/// A small sketch of where a home style puts things.
fn sketch(canvas: &mut Canvas, look: &Theme, style: HomeStyle, (x, y): (u32, u32)) {
    match style {
        HomeStyle::Ribbon => {
            canvas.ring((x, y), sizedf(40.0), sizedf(1.0), look.muted, 90);
            canvas.comet((x, y), sizedf(40.0), sizedf(3.0), 0.81, 0.5, look.accent);
        }
        HomeStyle::Horizon => {
            canvas.circle(x, y, sized(36), look.muted);
            canvas.circle(x, y, sized(34), look.top);
            canvas.comet((x, y), sizedf(46.0), sizedf(3.0), 0.86, 0.45, look.accent);
        }
        HomeStyle::Monogram => {
            canvas.comet((x, y), sizedf(40.0), sizedf(3.0), 0.9, 0.6, look.accent);
            canvas.circle(x, y, sized(14), look.text);
        }
        HomeStyle::Split => {
            canvas.round(
                Rect::new(x - sized(76), y - sized(24), sized(70), sized(20)),
                sizedf(6.0),
                look.text,
                255,
            );
            canvas.comet(
                (x + sized(40), y - sized(6)),
                sizedf(32.0),
                sizedf(3.0),
                0.1,
                0.6,
                look.accent,
            );
            for left in [x - sized(76), x + sized(6)] {
                canvas.round(
                    Rect::new(left, y + sized(18), sized(70), sized(28)),
                    sizedf(8.0),
                    look.muted,
                    110,
                );
            }
        }
        HomeStyle::Dial => {
            for tick in 0u8..12 {
                let (sin, cos) = (f32::from(tick) / 12.0 * std::f32::consts::TAU).sin_cos();
                let at = |from: u32, by: f32| (from as f32 + by * sizedf(42.0)) as u32;
                canvas.circle(at(x, sin), at(y, -cos), sized(2), look.muted);
            }
            canvas.comet((x, y), sizedf(32.0), sizedf(3.0), 0.2, 0.5, look.accent);
        }
    }
}

/// A choice `height` units tall that looks at `look`. It is drawn again when what is in force,
/// `now`, changes.
fn choice(
    height: u32,
    now: Theme,
    look: Theme,
    draw: impl Fn(Paint<'_>) + 'static,
) -> Drawing<Message> {
    let mut hasher = DefaultHasher::new();
    (now.value(), look.value()).hash(&mut hasher);
    Drawing::new(Height::Units(height), draw)
        .key(hasher.finish())
        .tap(move |_| Message::Preview(look))
}

fn preset(now: Theme, title: &'static str, look: Theme) -> Drawing<Message> {
    choice(76, now, look, move |mut paint| {
        panel(&mut paint, now, look.top, look == now);
        samples(&mut paint, &look, sized(20));
        name(&mut paint, title, 28.0, look.text);
    })
}

fn pack(now: Theme, pack: Pack) -> Drawing<Message> {
    let look = with_pack(now, pack);
    choice(70, now, look, move |mut paint| {
        panel(&mut paint, now, now.top, pack == now.pack);
        samples(&mut paint, &look, sized(16));
        name(&mut paint, pack.title(), 26.0, now.text);
    })
}

fn style(now: Theme, style: HomeStyle) -> Drawing<Message> {
    choice(84, now, now.with_style(style), move |mut paint| {
        panel(&mut paint, now, now.top, style == now.style);
        let middle = (paint.area.width / 2, sized(62));
        sketch(paint.canvas, &now, style, middle);
        name(&mut paint, style.title(), 24.0, now.text);
    })
}

/// `items` in rows of `columns`, each as wide as the others.
fn rows<T: Copy>(
    mut page: Page<Message>,
    items: &[T],
    columns: usize,
    make: impl Fn(T) -> Drawing<Message>,
) -> Page<Message> {
    for chunk in items.chunks(columns) {
        page = page.row(|mut row| {
            for &item in chunk {
                row = row.drawing(make(item));
            }
            for _ in chunk.len()..columns {
                row = row.space(Height::Units(1));
            }
            row
        });
    }
    page
}

pub fn choosing(now: Theme) -> Page<Message> {
    let page = Page::new("Themes").header("Ready-made");
    let page = rows(page, &presets(), 2, |(title, look)| {
        preset(now, title, look)
    });
    let page = page.header("Colours").segmented(
        usize::from(now.is_light()),
        [
            ("Dark", Message::Preview(now.with_light(false))),
            ("Light", Message::Preview(now.with_light(true))),
        ],
    );
    let page = rows(page.header("Icon pack"), Pack::ALL, 2, |p| pack(now, p));
    rows(page.header("Home style"), HomeStyle::ALL, 3, |s| {
        style(now, s)
    })
}

/// The home screen a look would give, `home` being that screen at full size.
pub fn preview(look: Theme, home: Rc<Canvas>) -> Page<Message> {
    let mut hasher = DefaultHasher::new();
    look.value().hash(&mut hasher);
    let picture = Drawing::new(Height::Fill, move |paint| {
        let room = paint.area;
        let (wide, high) = home.size();
        let height = room.height.saturating_sub(paint.units.px(16));
        let width = (height * wide / high.max(1)).min(room.width);
        let height = width * high / wide.max(1);
        let left = (room.width - width) / 2;
        let top = room.height.saturating_sub(height) / 2;
        let frame = Rect::new(left, top, width, height);
        paint.canvas.shadow(frame, sizedf(8.0), sized(24), 120);
        let small = home.shrunk(width, height);
        paint.canvas.blit(&small, left, top as i32, 0, room.height);
    })
    .key(hasher.finish());
    Page::new("Preview")
        .close(Message::Cancel)
        .drawing(picture)
        .button("Apply", Message::Apply, Tone::Usual)
}
