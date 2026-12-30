//! Drawing the views, finding what a touch landed on, and measuring text for their maker.

use super::{Kind, ROOT, Tag, View, Views};
use crate::{Canvas, Fonts, Rect, Screen, sized, sizedf, wrap};

/// Where a view is on the screen.
struct Shown {
    x: u32,
    /// Above the screen where it has been scrolled there.
    y: i32,
    width: u32,
    height: u32,
    /// The rows of the screen it can be seen between.
    top: i32,
    bottom: i32,
}

impl Shown {
    fn contains(&self, x: i32, y: i32) -> bool {
        let across = self.x as i32..(self.x + self.width) as i32;
        let down = self.y.max(self.top)..(self.y + self.height as i32).min(self.bottom);
        across.contains(&x) && down.contains(&y)
    }
}

/// Breaks `text` into lines of `width` pixels, for a [`Kind::Text`], and gives the width and
/// height they take.
pub fn measure(
    fonts: &Fonts,
    text: &str,
    size: f32,
    strong: bool,
    width: u32,
) -> (String, u32, u32) {
    let font = if strong {
        &fonts.semibold
    } else {
        &fonts.regular
    };
    let lines = wrap(text, width, |line| font.width(line, size));
    let widest = lines.iter().map(|line| font.width(line, size)).max();
    let height = lines.len() as u32 * line_height(size);
    (lines.join("\n"), widest.unwrap_or(0), height)
}

fn line_height(size: f32) -> u32 {
    (size * 1.2) as u32
}

fn paint(screen: &mut Screen, kind: &Kind, at: Rect) {
    match kind {
        Kind::Box { colour, radius } => {
            if let Some(colour) = *colour {
                screen.canvas.round(at, *radius as f32, colour, 255);
            }
        }
        Kind::Text {
            text,
            size,
            colour,
            strong,
        } => {
            let font = if *strong {
                &screen.fonts.semibold
            } else {
                &screen.fonts.regular
            };
            for (line, said) in (0u32..).zip(text.lines()) {
                let y = at.y + line * line_height(*size);
                screen.canvas.text(font, said, at.x, y, *size, *colour);
            }
        }
        Kind::Image(picture) => picture.0.draw(screen.canvas, at),
        Kind::Input {
            value,
            hint,
            focused,
            multiline: false,
        } => screen.field(at, value, hint, *focused),
        Kind::Input {
            value,
            hint,
            focused,
            multiline: true,
        } => lines(screen, at, value, hint, *focused),
        Kind::Scroll => {}
    }
}

/// A box of many lines, showing the end of them, where the typing is.
fn lines(screen: &mut Screen, at: Rect, value: &str, hint: &str, focused: bool) {
    screen.card(at);
    let skin = screen.theme.look.skin();
    let size = sizedf(skin.design().body);
    let (font, step) = (&screen.fonts.regular, line_height(size).max(1));
    let (x, top) = (at.x + sized(16), at.y + sized(12));
    let width = at.width.saturating_sub(sized(32));
    let all = wrap(value, width, |line| font.width(line, size));
    let room = (at.height.saturating_sub(sized(24)) / step).max(1) as usize;
    let shown = &all[all.len().saturating_sub(room)..];
    if value.is_empty() {
        let colour = screen.theme.muted;
        screen.canvas.text(font, hint, x, top, size, colour);
    }
    for (row, line) in (0u32..).zip(shown) {
        let y = top + row * step;
        screen
            .canvas
            .text(font, line, x, y, size, screen.theme.text);
    }
    if focused {
        let last = shown.last().map_or("", String::as_str);
        let after = x + font.width(last, size) + 2;
        let y = top + (shown.len() as u32).saturating_sub(1) * step;
        skin.cursor(&mut screen.brush(), after, y);
    }
}

impl Views {
    /// Calls `seen` for each view shown within `area`, those underneath first.
    fn walk(&self, area: Rect, seen: &mut dyn FnMut(Tag, &View, &Shown)) {
        let whole = Shown {
            x: area.x,
            y: area.y as i32,
            width: area.width,
            height: area.height,
            top: area.y as i32,
            bottom: (area.y + area.height) as i32,
        };
        let mut left = vec![(ROOT, whole)];
        while let Some((tag, at)) = left.pop() {
            let Some(view) = self.views.get(&tag) else {
                continue;
            };
            seen(tag, view, &at);
            // A box that scrolls moves what it holds, and cuts it off.
            let (top, bottom) = if view.kind == Kind::Scroll {
                let end = at.y + at.height as i32;
                (at.top.max(at.y), at.bottom.min(end))
            } else {
                (at.top, at.bottom)
            };
            left.extend(view.children.iter().rev().filter_map(|&tag| {
                let frame = self.views.get(&tag)?.frame;
                let shown = Shown {
                    x: at.x + frame.x,
                    y: at.y + frame.y as i32 - view.offset as i32,
                    width: frame.width,
                    height: frame.height,
                    top,
                    bottom,
                };
                Some((tag, shown))
            }));
        }
    }

    /// The view on top at a point, of those within `area`.
    pub fn hit(&self, area: Rect, x: i32, y: i32) -> Option<Tag> {
        let mut found = None;
        self.walk(area, &mut |tag, _, at| {
            if at.contains(x, y) {
                found = Some(tag);
            }
        });
        found
    }

    /// Draws the views into `area`.
    pub fn draw(&self, screen: &mut Screen, area: Rect) {
        self.walk(area, &mut |_, view, at| {
            let end = at.y + at.height as i32;
            if end <= at.top || at.y >= at.bottom {
                return;
            }
            if at.y >= at.top && end <= at.bottom {
                let rect = Rect::new(at.x, at.y as u32, at.width, at.height);
                paint(screen, &view.kind, rect);
                return;
            }
            // Partly cut off: drawn on a copy of the rows behind it, of which those that can
            // be seen are copied back.
            let mut strip = Canvas::new(screen.canvas.size().0, at.height);
            strip.blit(screen.canvas, 0, -at.y, 0, at.height);
            let mut own = Screen {
                canvas: &mut strip,
                fonts: screen.fonts,
                theme: screen.theme,
            };
            paint(
                &mut own,
                &view.kind,
                Rect::new(at.x, 0, at.width, at.height),
            );
            screen
                .canvas
                .blit(&strip, 0, at.y, at.top as u32, at.bottom as u32);
        });
    }
}
