//! The home screen: the header of the chosen style, applications and a dock, and the drawer
//! with all of them. Everything that can be is drawn once, so that a moving frame is copies.

use crate::layout;
use crate::motion::Motion;
use crate::styles;
use rd_interfaces::apps::App;
use rd_interfaces::device::{sized, sizedf};
use rd_ui::icons::AppIcon;
use rd_ui::theme::Theme;
use rd_ui::{Canvas, Fonts, Rect, Sprite, centred, keyboard, screen_size};

/// What the screen says, apart from where the finger has put things.
#[derive(Debug, Clone, PartialEq)]
pub struct Home {
    pub theme: Theme,
    pub time: String,
    pub date: String,
    pub online: Option<bool>,
    pub free_mib: Option<u64>,
    pub apps: Vec<App>,
}

/// The drawer's search.
#[derive(Default, Clone, PartialEq)]
pub struct Search {
    pub typing: bool,
    pub query: String,
}

/// The applications the drawer shows, by their place in `apps`: in alphabetical order, and
/// only those the query is part of.
pub fn listed(apps: &[App], query: &str) -> Vec<usize> {
    let query = query.to_lowercase();
    let mut found: Vec<_> = (0..apps.len())
        .filter(|&i| apps[i].name.to_lowercase().contains(&query))
        .collect();
    found.sort_by_key(|&i| apps[i].name.to_lowercase());
    found
}

fn short(name: &str) -> String {
    name.chars().take(11).collect()
}

fn icon(canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, app: &App, area: Rect) {
    canvas.shadow(area, sizedf(36.0), sized(16), 60);
    let symbol = AppIcon::of(&app.id, &app.icon);
    canvas.app_icon(fonts, theme, symbol, &app.name, area);
}

/// An icon with its name, in a tile.
fn tile(canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, app: &App, at: (u32, u32)) {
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

fn wallpaper(theme: &Theme) -> Canvas {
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
fn header(fonts: &Fonts, home: &Home) -> Sprite {
    Sprite::render(screen_size().0, styles::height(), |canvas| {
        styles::header(canvas, fonts, home);
        styles::comets(canvas, home, 0.0);
    })
}

/// The same without the comets, to draw them under way.
fn bare_header(fonts: &Fonts, home: &Home) -> Sprite {
    Sprite::render(screen_size().0, styles::height(), |canvas| {
        styles::header(canvas, fonts, home);
    })
}

/// The pictures kept for one theme and one list of applications.
pub struct Art {
    wallpaper: Canvas,
    header: Sprite,
    bare: Sprite,
    hint: Sprite,
    docked: Vec<Sprite>,
    paged: Vec<Sprite>,
    drawer: Canvas,
    grid: Canvas,
    /// What `drawer` and `grid` were drawn for.
    searched: Search,
    home: Home,
}

impl Art {
    pub fn new(fonts: &Fonts, home: Home) -> Self {
        let theme = home.theme;
        let docked = home
            .apps
            .iter()
            .take(layout::DOCK)
            .map(|app| {
                Sprite::render(
                    layout::icon() + sized(32),
                    layout::icon() + sized(32),
                    |canvas| {
                        icon(
                            canvas,
                            fonts,
                            &theme,
                            app,
                            Rect::new(sized(16), sized(8), layout::icon(), layout::icon()),
                        );
                    },
                )
            })
            .collect();
        let paged = home
            .apps
            .iter()
            .skip(layout::DOCK)
            .map(|app| {
                Sprite::render(layout::tile_size().0, layout::tile_size().1, |canvas| {
                    tile(canvas, fonts, &theme, app, (0, 0));
                })
            })
            .collect();
        let mut art = Self {
            wallpaper: wallpaper(&theme),
            header: header(fonts, &home),
            bare: bare_header(fonts, &home),
            hint: Sprite::render(screen_size().0, sized(40), |canvas| {
                let text = "Swipe up for all apps";
                centred(
                    canvas,
                    &fonts.regular,
                    text,
                    screen_size().0 / 2,
                    sized(4),
                    sizedf(24.0),
                    theme.muted,
                );
            }),
            docked,
            paged,
            drawer: Canvas::new(1, 1),
            grid: Canvas::new(1, 1),
            searched: Search::default(),
            home,
        };
        art.draw_drawer(fonts);
        art
    }

    pub fn home(&self) -> &Home {
        &self.home
    }

    /// Takes a newer state, drawing again only what it changes.
    pub fn update(&mut self, fonts: &Fonts, home: Home) {
        if self.home == home {
            return;
        }
        if self.home.theme != home.theme || self.home.apps != home.apps {
            let searched = std::mem::take(&mut self.searched);
            *self = Self::new(fonts, home);
            self.search(fonts, &searched);
            return;
        }
        self.header = header(fonts, &home);
        self.bare = bare_header(fonts, &home);
        self.home = home;
    }

    pub fn search(&mut self, fonts: &Fonts, search: &Search) {
        if self.searched != *search {
            self.searched = search.clone();
            self.draw_drawer(fonts);
        }
    }

    /// The drawer's panel, with its field, and the grid that scrolls in it.
    fn draw_drawer(&mut self, fonts: &Fonts) {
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

    /// Puts a frame together. `intro` runs from 0 to 1 as the orbit comes to rest, and
    /// `pressed` is where a finger is holding an application down.
    pub fn compose(&self, canvas: &mut Canvas, motion: &Motion, intro: f32, pressed: Option<Rect>) {
        if motion.open() {
            self.compose_drawer(canvas, motion, layout::drawer_top());
            return;
        }
        let theme = &self.home.theme;
        canvas.clone_from(&self.wallpaper);
        if let Some(area) = pressed {
            canvas.round(area, sizedf(40.0), theme.muted, 60);
        }
        let count = self.home.apps.len();
        for page in 0..motion.pages {
            let across =
                (page as i32 - motion.page as i32) * screen_size().0 as i32 + motion.slide as i32;
            if across.unsigned_abs() >= screen_size().0 {
                continue;
            }
            if page == 0 {
                if intro < 1.0 && across == 0 {
                    canvas.stamp(&self.bare, 0, 0);
                    let left = (1.0 - intro).powi(3);
                    styles::comets(canvas, &self.home, left * 0.6);
                } else {
                    canvas.stamp(&self.header, across, 0);
                }
                // Only while the page has nothing else to show.
                if count <= layout::DOCK {
                    canvas.stamp(&self.hint, across, sized(1090) as i32);
                }
            }
            let range = layout::on_page(page, count);
            let start = range.start;
            for app in range {
                let area = layout::tile(app - start, layout::page_top(page));
                canvas.stamp(
                    &self.paged[app - layout::DOCK],
                    area.x as i32 + across,
                    area.y as i32,
                );
            }
        }
        for (index, sprite) in self.docked.iter().enumerate() {
            let area = layout::dock(index);
            canvas.stamp(
                sprite,
                area.x as i32 - sized(16) as i32,
                area.y as i32 - sized(8) as i32,
            );
        }
        if motion.pages > 1 {
            let width = motion.pages as u32 * sized(28) + sized(20);
            let mut x = screen_size().0.saturating_sub(width) / 2;
            for page in 0..motion.pages {
                let (length, colour, alpha) = if page == motion.page {
                    (sized(32), theme.accent, 255)
                } else {
                    (sized(12), theme.muted, 140)
                };
                canvas.round(
                    Rect::new(x, layout::dots(), length, sized(12)),
                    sizedf(6.0),
                    colour,
                    alpha,
                );
                x += length + sized(16);
            }
        }
        if motion.drawer > 0.0 {
            let travel = (screen_size().1 - layout::drawer_top()) as f32;
            let top = screen_size().1 - (motion.drawer * travel) as u32;
            self.compose_drawer(canvas, motion, top);
        }
    }

    fn compose_drawer(&self, canvas: &mut Canvas, motion: &Motion, top: u32) {
        if top == layout::drawer_top() {
            // The strip above keeps the wallpaper.
            canvas.blit(&self.wallpaper, 0, 0, 0, top);
        }
        canvas.blit(&self.drawer, 0, top as i32, top, screen_size().1);
        let keys = if self.searched.typing {
            keyboard::height()
        } else {
            0
        };
        let from = top + layout::grid_top();
        let to = from + layout::grid_height(keys);
        canvas.blit(&self.grid, 0, from as i32 - motion.scroll as i32, from, to);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str) -> App {
        App {
            removable: false,
            id: name.into(),
            name: name.into(),
            icon: String::new(),
        }
    }

    #[test]
    fn the_drawer_lists_by_name_and_searches() {
        let apps = [app("Sketch"), app("apps"), app("Settings")];
        assert_eq!(listed(&apps, ""), [1, 2, 0]);
        assert_eq!(listed(&apps, "s"), [1, 2, 0]);
        assert_eq!(listed(&apps, "se"), [2]);
    }

    /// The budget of docs/THEMES-PLAN.md.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "timing: run with --release"]
    fn moving_frames_are_quick() {
        use rd_ui::{Font, theme::DARK};
        let font = |weight| {
            Font::load(&format!(
                "/usr/share/fonts/opentype/inter/Inter-{weight}.otf"
            ))
            .unwrap()
        };
        let fonts = Fonts {
            regular: font("Regular"),
            semibold: font("SemiBold"),
        };
        let apps = (0..32).map(|i| app(&format!("App {i}"))).collect();
        let home = Home {
            theme: DARK,
            time: "15:27".into(),
            date: "Saturday, 26 December".into(),
            online: Some(false),
            free_mib: Some(50),
            apps,
        };
        let art = Art::new(&fonts, home);
        let mut canvas = Canvas::new(screen_size().0, screen_size().1);
        let mut motion = Motion::new();
        motion.pages = layout::pages(32);
        for (name, slide, drawer) in [("page", -300.0, 0.0), ("drawer", 0.0, 0.5)] {
            (motion.slide, motion.drawer) = (slide, drawer);
            let start = std::time::Instant::now();
            for _ in 0..100 {
                art.compose(&mut canvas, &motion, 1.0, None);
                std::hint::black_box(canvas.pixels());
            }
            let each = start.elapsed() / 100;
            println!("{name} frame: {each:?}");
            assert!(each.as_millis() < 8, "{name}: {each:?}");
        }
    }
}
