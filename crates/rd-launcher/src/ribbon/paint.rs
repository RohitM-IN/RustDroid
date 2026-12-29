//! Drawing the pictures that are kept: icons, the wallpaper, the headers and the drawer.

use super::{Art, Home, listed, styles};
use crate::layout;
use rd_interfaces::apps::App;
use rd_interfaces::device::{sized, sizedf};
use rd_ui::icons::AppIcon;
use rd_ui::theme::Theme;
use rd_ui::{Canvas, Fonts, Rect, Sprite, centred, screen_size};

pub(super) fn short(name: &str) -> String {
    name.chars().take(11).collect()
}

pub(super) fn icon(canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, app: &App, area: Rect) {
    canvas.shadow(area, sizedf(36.0), sized(16), 60);
    let symbol = AppIcon::of(&app.id, &app.icon);
    canvas.app_icon(fonts, theme, symbol, &app.name, area);
}

/// An icon with its name, in a tile.
pub(super) fn tile(canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, app: &App, at: (u32, u32)) {
    let middle = at.0 + layout::tile_size().0 / 2;
    let area = Rect::new(
        middle - layout::icon() / 2,
        at.1 + sized(8),
        layout::icon(),
        layout::icon(),
    );
    icon(canvas, fonts, theme, app, area);
    let name = short(&app.name);
    centred(
        canvas,
        &fonts.regular,
        &name,
        middle,
        at.1 + sized(132),
        sizedf(24.0),
        theme.text,
    );
}

pub(super) fn wallpaper(theme: &Theme) -> Canvas {
    let mut canvas = Canvas::new(screen_size().0, screen_size().1);
    canvas.gradient(theme.top, theme.bottom);
    canvas.glow(
        (rd_ui::across(660) as i32, sized(160) as i32),
        sized(520),
        theme.cool,
        theme.glow_alpha,
    );
    canvas.glow(
        (rd_ui::across(20) as i32, sized(900) as i32),
        sized(480),
        theme.warm,
        theme.glow_alpha,
    );
    canvas.shadow(layout::dock_panel(), sizedf(56.0), sized(24), 40);
    canvas.round(
        layout::dock_panel(),
        sizedf(56.0),
        theme.card,
        theme.card_alpha,
    );
    canvas
}

/// The first page above its applications: at rest, comets and all.
pub(super) fn header(fonts: &Fonts, home: &Home) -> Sprite {
    Sprite::render(screen_size().0, styles::height(), |canvas| {
        styles::header(canvas, fonts, home);
        styles::comets(canvas, home, 0.0);
    })
}

/// The same without the comets, to draw them under way.
pub(super) fn bare_header(fonts: &Fonts, home: &Home) -> Sprite {
    Sprite::render(screen_size().0, styles::height(), |canvas| {
        styles::header(canvas, fonts, home);
    })
}

impl Art {
    /// The drawer's panel, with its field, and the grid that scrolls in it.
    pub(super) fn draw_drawer(&mut self, fonts: &Fonts) {
        let theme = self.home.theme;
        let height = screen_size().1 - layout::drawer_top();
        let mut panel = Canvas::new(screen_size().0, height);
        panel.fill(Rect::new(0, 0, screen_size().0, height), theme.top);
        panel.round(
            Rect::new(rd_ui::across(320), sized(24), sized(80), sized(8)),
            sizedf(4.0),
            theme.muted,
            160,
        );
        let field = layout::field();
        panel.round(field, sizedf(44.0), theme.card, theme.card_alpha);
        let query = self.searched.query.as_str();
        let (text, colour) = if query.is_empty() {
            ("Search apps", theme.muted)
        } else {
            (query, theme.text)
        };
        panel.text(
            &fonts.regular,
            text,
            field.x + sized(40),
            field.y + sized(26),
            sizedf(30.0),
            colour,
        );
        self.drawer = panel;

        let found = listed(&self.home.apps, query);
        let rows = found.len().div_ceil(layout::COLUMNS).max(1) as u32;
        // At least as tall as the window it shows through.
        let tall = (rows * layout::row_height()).max(layout::grid_height(0));
        let mut grid = Canvas::new(screen_size().0, tall);
        grid.fill(Rect::new(0, 0, screen_size().0, tall), theme.top);
        for (at, &app) in found.iter().enumerate() {
            let area = layout::tile(at, 0);
            tile(
                &mut grid,
                fonts,
                &theme,
                &self.home.apps[app],
                (area.x, area.y),
            );
        }
        self.grid = grid;
    }
}
