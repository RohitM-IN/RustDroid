//! How controls are shaped and painted, apart from their colours, which are the [`Theme`]'s.
//!
//! - [`Design`] holds the figures: corner shapes and text sizes.
//! - [`Skin`] paints each control. Every method has a default, so a new look overrides only what
//!   it changes.
//! - [`Look`] names the looks there are.
//!
//! **A new look** is a type that implements [`Skin`], and one line each in [`Look`] and
//! [`Look::skin`]. No application changes.

use crate::theme::Theme;
use crate::{Canvas, Font, Fonts, Rect};

/// What a piece of text is for. The look decides how large that is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextStyle {
    /// Figures that fill the screen, as a clock's.
    Display,
    /// A large figure, as a calculator's sum.
    Figure,
    /// The name of a screen.
    Title,
    /// What a figure comes to.
    Result,
    /// The top of a panel.
    Heading,
    Subtitle,
    Body,
    /// On a control, or a row that is chosen.
    Action,
    Detail,
    Caption,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Design {
    /// Of a card's corners, and of a raised panel's.
    pub card_radius: f32,
    pub panel_radius: f32,
    pub key_radius: f32,
    /// How dark everything around what dims the screen becomes, out of 255.
    pub dim: u8,
    pub display: f32,
    pub figure: f32,
    pub title: f32,
    pub result: f32,
    pub heading: f32,
    pub subtitle: f32,
    pub body: f32,
    pub action: f32,
    pub detail: f32,
    pub caption: f32,
}

impl Design {
    pub const STANDARD: Self = Self {
        card_radius: 36.0,
        panel_radius: 48.0,
        key_radius: 48.0,
        dim: 140,
        display: 140.0,
        figure: 72.0,
        title: 48.0,
        result: 44.0,
        heading: 38.0,
        subtitle: 36.0,
        body: 32.0,
        action: 30.0,
        detail: 28.0,
        caption: 26.0,
    };

    pub fn size(&self, style: TextStyle) -> f32 {
        match style {
            TextStyle::Display => self.display,
            TextStyle::Figure => self.figure,
            TextStyle::Title => self.title,
            TextStyle::Result => self.result,
            TextStyle::Heading => self.heading,
            TextStyle::Subtitle => self.subtitle,
            TextStyle::Body => self.body,
            TextStyle::Action => self.action,
            TextStyle::Detail => self.detail,
            TextStyle::Caption => self.caption,
        }
    }
}

/// How much a control is meant to stand out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Usual,
    /// Beside the main choice, as "Cancel" is.
    Quiet,
    /// It cannot be undone.
    Danger,
}

/// What a control is painted on and with.
pub struct Brush<'a> {
    pub canvas: &'a mut Canvas,
    pub fonts: &'a Fonts,
    pub theme: Theme,
}

/// `text` shortened with an ellipsis to fit `width`.
fn cut(font: &Font, text: &str, size: f32, width: u32) -> String {
    if font.width(text, size) <= width {
        return text.into();
    }
    let mut cut = text.to_owned();
    while cut.pop().is_some() && font.width(&format!("{cut}…"), size) > width {}
    format!("{cut}…")
}

/// The sizes below are for a screen of two pixels to a unit; this is them on this device.
fn sized(pixels: f32) -> f32 {
    pixels * rd_interfaces::device::profile().scale / 2.0
}

fn across(pixels: u32) -> u32 {
    sized(pixels as f32).round() as u32
}

pub trait Skin: Sync {
    fn design(&self) -> &'static Design {
        &Design::STANDARD
    }

    /// What holds a group of things.
    fn card(&self, brush: &mut Brush, area: Rect) {
        let theme = brush.theme;
        let radius = sized(self.design().card_radius);
        brush
            .canvas
            .round(area, radius, theme.card, theme.card_alpha);
    }

    /// Laid over a control while a finger is on it.
    fn pressed(&self, brush: &mut Brush, area: Rect) {
        let (text, radius) = (brush.theme.text, sized(self.design().card_radius));
        brush.canvas.round(area, radius, text, 28);
    }

    /// The one chosen of several.
    fn radio(&self, brush: &mut Brush, area: Rect, on: bool) {
        let theme = brush.theme;
        let (x, y) = (area.x + area.width / 2, area.y + area.height / 2);
        let radius = area.width / 2;
        let ring = if on { theme.accent } else { theme.muted };
        brush.canvas.circle(x, y, radius, ring);
        brush
            .canvas
            .circle(x, y, radius.saturating_sub(4), theme.bottom);
        if on {
            brush.canvas.circle(x, y, radius / 2, theme.accent);
        }
    }

    /// What comes up over a screen.
    fn panel(&self, brush: &mut Brush, area: Rect) {
        let (theme, radius) = (brush.theme, sized(self.design().panel_radius));
        brush.canvas.shadow(area, radius, across(48), 110);
        brush.canvas.round(area, radius, theme.bottom, 255);
        brush
            .canvas
            .round(area, radius, theme.card, theme.card_alpha);
    }

    /// Darkens everything but `area`.
    fn dim(&self, brush: &mut Brush, area: Rect) {
        let design = self.design();
        brush
            .canvas
            .veil(area, sized(design.panel_radius), design.dim);
    }

    fn button(&self, brush: &mut Brush, area: Rect, label: &str, tone: Tone) {
        let theme = brush.theme;
        let (fill, alpha, ink) = match tone {
            Tone::Usual => (theme.accent, 255, theme.on_accent),
            Tone::Quiet => (theme.muted, 45, theme.text),
            Tone::Danger => (theme.danger, 255, theme.on_danger),
        };
        let radius = area.height as f32 / 2.0;
        brush.canvas.round(area, radius, fill, alpha);
        let font = &brush.fonts.semibold;
        let size = sized(self.design().action);
        let label = cut(font, label, size, area.width.saturating_sub(across(16)));
        let x = area.x + area.width.saturating_sub(font.width(&label, size)) / 2;
        let y = area.y + area.height.saturating_sub((size * 1.2) as u32) / 2;
        brush.canvas.text(font, &label, x, y, size, ink);
    }

    /// A large button of a number pad.
    fn key(&self, brush: &mut Brush, area: Rect, label: &str, accent: bool) {
        let theme = brush.theme;
        let (fill, alpha, ink) = if accent {
            (theme.accent, 255, theme.on_accent)
        } else {
            (theme.card, theme.card_alpha, theme.text)
        };
        brush
            .canvas
            .round(area, sized(self.design().key_radius), fill, alpha);
        let font = &brush.fonts.semibold;
        let size = sized(self.design().title);
        let x = area.x + area.width.saturating_sub(font.width(label, size)) / 2;
        let y = area.y + area.height.saturating_sub((size * 1.25) as u32) / 2;
        brush.canvas.text(font, label, x, y, size, ink);
    }

    /// Where typing goes on.
    fn cursor(&self, brush: &mut Brush, x: u32, y: u32) {
        let accent = brush.theme.accent;
        brush
            .canvas
            .fill(Rect::new(x, y, across(3), across(40)), accent);
    }

    /// A box holding one line of text, showing `hint` while empty.
    fn field(&self, brush: &mut Brush, area: Rect, text: &str, hint: &str, typing: bool) {
        self.card(brush, area);
        let theme = brush.theme;
        let font = &brush.fonts.regular;
        let size = sized(self.design().body);
        let x = area.x + across(32);
        let y = area.y + area.height.saturating_sub((size * 1.2) as u32) / 2;
        // The end of a long line, where the typing is.
        let mut shown = text;
        while font.width(shown, size) > area.width.saturating_sub(across(64)) {
            let mut rest = shown.chars();
            rest.next();
            shown = rest.as_str();
        }
        let (words, ink) = if text.is_empty() {
            (hint, theme.muted)
        } else {
            (shown, theme.text)
        };
        brush.canvas.text(font, words, x, y, size, ink);
        if typing {
            self.cursor(brush, x + font.width(shown, size) + 2, y);
        }
    }

    /// Something on or off.
    fn switch(&self, brush: &mut Brush, area: Rect, on: bool) {
        let theme = brush.theme;
        let (fill, alpha) = if on {
            (theme.accent, 255)
        } else {
            (theme.muted, 90)
        };
        let radius = area.height as f32 / 2.0;
        brush.canvas.round(area, radius, fill, alpha);
        let knob = area.height / 2;
        let x = if on {
            area.x + area.width - knob
        } else {
            area.x + knob
        };
        let ink = if on { theme.on_accent } else { theme.text };
        let inner = knob.saturating_sub(4);
        brush.canvas.circle(x, area.y + knob, inner, ink);
    }

    /// Something chosen or not, among others that may be.
    fn checkbox(&self, brush: &mut Brush, area: Rect, on: bool) {
        let theme = brush.theme;
        if on {
            brush.canvas.round(area, sized(8.0), theme.accent, 255);
            let inner = Rect::new(
                area.x + area.width / 4,
                area.y + area.height / 4,
                area.width / 2,
                area.height / 2,
            );
            brush.canvas.round(inner, sized(4.0), theme.on_accent, 255);
        } else {
            brush.canvas.round(area, sized(8.0), theme.muted, 90);
        }
    }

    /// A track filled `done` out of 1000 in `colour`, with a knob of radius `knob`, if any.
    fn bar(&self, brush: &mut Brush, area: Rect, done: u32, colour: u32, knob: u32) {
        let text = brush.theme.text;
        let filled = area.width * done.min(1000) / 1000;
        let radius = area.height as f32 / 2.0;
        brush.canvas.round(area, radius, text, 40);
        if filled > 0 {
            let part = Rect::new(area.x, area.y, filled.max(area.height), area.height);
            brush.canvas.round(part, radius, colour, 255);
        }
        if knob > 0 {
            let middle = area.y + area.height / 2;
            brush.canvas.circle(area.x + filled, middle, knob, colour);
        }
    }
}

struct Standard;

impl Skin for Standard {}

/// The looks there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Look {
    #[default]
    Standard,
}

impl Look {
    pub fn skin(self) -> &'static dyn Skin {
        match self {
            Self::Standard => &Standard,
        }
    }
}
