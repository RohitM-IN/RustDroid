//! The Ribbon home screen: the time inside an orbit, applications and a dock, and the drawer
//! with all of them. Everything that can be is drawn once, so that a moving frame is copies.

use crate::layout;
use crate::motion::Motion;
use rd_interfaces::apps::App;
use rd_ui::icons::AppIcon;
use rd_ui::theme::Theme;
use rd_ui::{Canvas, Fonts, Rect, SCREEN, Sprite, centred, keyboard};

const ORBIT: (u32, u32) = (360, 330);
const RADIUS: f32 = 236.0;
/// Room around the orbit's centre in its picture.
const HALF: u32 = 256;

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
    let mut found: Vec<_> = (0..apps.len())
        .filter(|&i| apps[i].name.to_lowercase().contains(query))
        .collect();
    found.sort_by_key(|&i| apps[i].name.to_lowercase());
    found
}

fn short(name: &str) -> String {
    name.chars().take(11).collect()
}

fn icon(canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, app: &App, area: Rect) {
    canvas.shadow(area, 36.0, 16, 60);
    let symbol = AppIcon::of(&app.id, &app.icon);
    canvas.app_icon(fonts, theme, symbol, &app.name, area);
}

/// An icon with its name, in a tile.
fn tile(canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, app: &App, at: (u32, u32)) {
    let middle = at.0 + layout::TILE.0 / 2;
    let area = Rect::new(
        middle - layout::ICON / 2,
        at.1 + 8,
        layout::ICON,
        layout::ICON,
    );
    icon(canvas, fonts, theme, app, area);
    let name = short(&app.name);
    centred(
        canvas,
        &fonts.regular,
        &name,
        middle,
        at.1 + 132,
        24.0,
        theme.text,
    );
}

fn wallpaper(theme: &Theme) -> Canvas {
    let mut canvas = Canvas::new(SCREEN.0, SCREEN.1);
    canvas.gradient(theme.top, theme.bottom);
    canvas.glow((660, 160), 520, theme.cool, theme.glow_alpha);
    canvas.glow((20, 900), 480, theme.warm, theme.glow_alpha);
    canvas.shadow(layout::DOCK_PANEL, 56.0, 24, 40);
    canvas.round(layout::DOCK_PANEL, 56.0, theme.card, theme.card_alpha);
    canvas
}

/// The two comets on the orbit. `turned` is how far they are from where they rest.
fn comets(canvas: &mut Canvas, centre: (u32, u32), theme: &Theme, turned: f32) {
    canvas.ring(centre, RADIUS, 1.0, theme.muted, 40);
    canvas.comet(centre, RADIUS, 3.5, 0.81 - turned, 0.4, theme.accent);
    canvas.comet(centre, RADIUS, 3.5, 0.19 - turned, 0.25, theme.cool);
}

/// The pictures kept for one theme and one list of applications.
pub struct Art {
    wallpaper: Canvas,
    ring: Sprite,
    clock: Sprite,
    status: Sprite,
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
                Sprite::render(layout::ICON + 32, layout::ICON + 32, |canvas| {
                    icon(
                        canvas,
                        fonts,
                        &theme,
                        app,
                        Rect::new(16, 8, layout::ICON, layout::ICON),
                    );
                })
            })
            .collect();
        let paged = home
            .apps
            .iter()
            .skip(layout::DOCK)
            .map(|app| {
                Sprite::render(layout::TILE.0, layout::TILE.1, |canvas| {
                    tile(canvas, fonts, &theme, app, (0, 0));
                })
            })
            .collect();
        let ring = Sprite::render(HALF * 2, HALF * 2, |canvas| {
            comets(canvas, (HALF, HALF), &theme, 0.0);
        });
        let mut art = Self {
            wallpaper: wallpaper(&theme),
            ring,
            clock: clock(fonts, &home),
            status: status(fonts, &home),
            hint: Sprite::render(SCREEN.0, 40, |canvas| {
                let text = "Swipe up for all apps";
                centred(
                    canvas,
                    &fonts.regular,
                    text,
                    SCREEN.0 / 2,
                    4,
                    24.0,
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
        self.clock = clock(fonts, &home);
        self.status = status(fonts, &home);
        self.home = home;
    }

    pub fn search(&mut self, fonts: &Fonts, search: &Search) {
        if self.searched != *search {
            self.searched = search.clone();
            self.draw_drawer(fonts);
        }
    }

    /// The drawer's panel, with its field and keyboard, and the grid that scrolls in it.
    fn draw_drawer(&mut self, fonts: &Fonts) {
        let theme = self.home.theme;
        let height = SCREEN.1 - layout::DRAWER_TOP;
        let mut panel = Canvas::new(SCREEN.0, height);
        panel.fill(Rect::new(0, 0, SCREEN.0, height), theme.top);
        panel.round(Rect::new(320, 24, 80, 8), 4.0, theme.muted, 160);
        let field = layout::FIELD;
        panel.round(field, 44.0, theme.card, theme.card_alpha);
        let query = self.searched.query.as_str();
        let (text, colour) = if query.is_empty() {
            ("Search apps", theme.muted)
        } else {
            (query, theme.text)
        };
        panel.text(
            &fonts.regular,
            text,
            field.x + 40,
            field.y + 26,
            30.0,
            colour,
        );
        if self.searched.typing {
            let top = height - rd_interfaces::window::BAR_HEIGHT - keyboard::HEIGHT;
            let card = (theme.card, theme.card_alpha);
            keyboard::draw(&mut panel, fonts, top, card, theme.text);
        }
        self.drawer = panel;

        let found = listed(&self.home.apps, query);
        let rows = found.len().div_ceil(layout::COLUMNS).max(1) as u32;
        // At least as tall as the window it shows through.
        let tall = (rows * layout::ROW).max(layout::grid_height(0));
        let mut grid = Canvas::new(SCREEN.0, tall);
        grid.fill(Rect::new(0, 0, SCREEN.0, tall), theme.top);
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
            self.compose_drawer(canvas, motion, layout::DRAWER_TOP);
            return;
        }
        let theme = &self.home.theme;
        canvas.clone_from(&self.wallpaper);
        if let Some(area) = pressed {
            canvas.round(area, 40.0, theme.muted, 60);
        }
        let count = self.home.apps.len();
        for page in 0..motion.pages {
            let across = (page as i32 - motion.page as i32) * SCREEN.0 as i32 + motion.slide as i32;
            if across.unsigned_abs() >= SCREEN.0 {
                continue;
            }
            if page == 0 {
                let corner = (
                    ORBIT.0 as i32 - HALF as i32 + across,
                    ORBIT.1 as i32 - HALF as i32,
                );
                if intro < 1.0 && across == 0 {
                    let left = (1.0 - intro).powi(3);
                    comets(canvas, ORBIT, theme, left * 0.6);
                } else {
                    canvas.stamp(&self.ring, corner.0, corner.1);
                }
                canvas.stamp(&self.clock, corner.0, corner.1);
                canvas.stamp(&self.status, across, 600);
                // Only while the page has nothing else to show.
                if count <= layout::DOCK {
                    canvas.stamp(&self.hint, across, 1090);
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
            canvas.stamp(sprite, area.x as i32 - 16, area.y as i32 - 8);
        }
        if motion.pages > 1 {
            let width = motion.pages as u32 * 28 + 20;
            let mut x = SCREEN.0.saturating_sub(width) / 2;
            for page in 0..motion.pages {
                let (length, colour, alpha) = if page == motion.page {
                    (32, theme.accent, 255)
                } else {
                    (12, theme.muted, 140)
                };
                canvas.round(Rect::new(x, layout::DOTS, length, 12), 6.0, colour, alpha);
                x += length + 16;
            }
        }
        if motion.drawer > 0.0 {
            let travel = (SCREEN.1 - layout::DRAWER_TOP) as f32;
            let top = SCREEN.1 - (motion.drawer * travel) as u32;
            self.compose_drawer(canvas, motion, top);
        }
    }

    fn compose_drawer(&self, canvas: &mut Canvas, motion: &Motion, top: u32) {
        if top == layout::DRAWER_TOP {
            // The strip above keeps the wallpaper.
            canvas.blit(&self.wallpaper, 0, 0, 0, top);
        }
        canvas.blit(&self.drawer, 0, top as i32, top, SCREEN.1);
        let keys = if self.searched.typing {
            keyboard::HEIGHT
        } else {
            0
        };
        let from = top + layout::GRID_TOP;
        let to = from + layout::grid_height(keys);
        canvas.blit(&self.grid, 0, from as i32 - motion.scroll as i32, from, to);
    }
}

/// The time and date, to go in the middle of the orbit.
fn clock(fonts: &Fonts, home: &Home) -> Sprite {
    let theme = home.theme;
    Sprite::render(HALF * 2, HALF * 2, |canvas| {
        centred(
            canvas,
            &fonts.semibold,
            &home.time,
            HALF,
            160,
            140.0,
            theme.text,
        );
        centred(
            canvas,
            &fonts.regular,
            &home.date,
            HALF,
            328,
            28.0,
            theme.muted,
        );
    })
}

/// The network and storage, in one pill.
fn status(fonts: &Fonts, home: &Home) -> Sprite {
    let theme = home.theme;
    let network = match home.online {
        Some(true) => "Online",
        Some(false) => "Offline",
        None => "Network unknown",
    };
    let free = home
        .free_mib
        .map_or("storage unknown".into(), |m| format!("{m} MB free"));
    let line = format!("{network}  ·  {free}");
    Sprite::render(SCREEN.0, 64, |canvas| {
        let width = fonts.regular.width(&line, 26.0) + 88;
        let left = (SCREEN.0 - width) / 2;
        canvas.round(
            Rect::new(left, 0, width, 64),
            32.0,
            theme.card,
            theme.card_alpha,
        );
        canvas.circle(left + 32, 32, 8, theme.accent);
        canvas.text(&fonts.regular, &line, left + 54, 16, 26.0, theme.text);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str) -> App {
        App {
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
        let mut canvas = Canvas::new(SCREEN.0, SCREEN.1);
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
