//! Sizes of text and corners, and how much a control stands out.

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

    /// As [`Design::STANDARD`], with text a quarter larger, for those who need it.
    pub const LARGE: Self = Self {
        display: 140.0,
        figure: 80.0,
        title: 56.0,
        result: 52.0,
        heading: 46.0,
        subtitle: 44.0,
        body: 40.0,
        action: 36.0,
        detail: 34.0,
        caption: 32.0,
        ..Self::STANDARD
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tone {
    Usual,
    /// Beside the main choice, as "Cancel" is.
    Quiet,
    /// It cannot be undone.
    Danger,
}
