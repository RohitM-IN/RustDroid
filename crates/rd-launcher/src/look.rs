//! The wallpaper and the panels on it.

use rd_ui::Canvas;
use rd_ui::Rect;
use rd_ui::theme::Theme;

/// The background shared by the system screens.
pub fn wallpaper(canvas: &mut Canvas, theme: &Theme) {
    canvas.gradient(theme.top, theme.bottom);
    canvas.glow((660, 160), 520, theme.cool, theme.glow_alpha);
    canvas.glow((20, 760), 480, theme.warm, theme.glow_alpha);
}

/// The wallpaper, drawn once for each theme and copied from then on.
#[derive(Default)]
pub struct Backdrop(Option<(Theme, Canvas)>);

impl Backdrop {
    pub fn paint(&mut self, canvas: &mut Canvas, theme: &Theme) {
        match &self.0 {
            Some((drawn, picture)) if drawn == theme => canvas.clone_from(picture),
            _ => {
                wallpaper(canvas, theme);
                self.0 = Some((*theme, canvas.clone()));
            }
        }
    }
}

/// A panel that lets the wallpaper show through.
pub fn card(canvas: &mut Canvas, theme: &Theme, area: Rect) {
    canvas.shadow(area, 36.0, 24, 40);
    canvas.round(area, 36.0, theme.card, theme.card_alpha);
}
