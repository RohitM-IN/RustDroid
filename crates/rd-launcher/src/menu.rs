//! The menu an application gets when a finger holds it, and the order of the dock.

use crate::layout::DOCK;
use rd_interfaces::apps::App;
use rd_interfaces::device::{sized, sizedf};
use rd_ui::theme::Theme;
use rd_ui::{Canvas, Fonts, Rect, centred, screen_size};

fn menu_width() -> u32 {
    sized(480)
}
fn row_height() -> u32 {
    sized(104)
}
fn header_height() -> u32 {
    sized(96)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Info,
    ToDock,
    FromDock,
    Uninstall,
}

/// A tap that was not on the menu.
#[derive(Debug)]
pub struct Outside;

/// What is offered for one application.
pub struct Menu {
    pub id: String,
    name: String,
    items: Vec<Item>,
}

/// The applications with those put in the dock first, in the order they were put.
pub fn arranged(mut apps: Vec<App>, dock: &str) -> Vec<App> {
    let wanted: Vec<&str> = dock.split(',').collect();
    // Those not named keep their order, after the named.
    apps.sort_by_key(|app| {
        let at = wanted.iter().position(|&id| id == app.id);
        at.unwrap_or(wanted.len())
    });
    apps
}

/// The dock once `id` has been added to it, or taken out of it, from the order as it is.
pub fn moved(apps: &[App], id: &str) -> String {
    let mut ids: Vec<&str> = apps.iter().map(|a| a.id.as_str()).collect();
    let docked = ids.iter().take(DOCK).any(|&other| other == id);
    ids.retain(|&other| other != id);
    if docked {
        // The next one along takes the free place, and this one goes after it.
        ids.truncate(DOCK);
    } else {
        ids.truncate(DOCK - 1);
        ids.push(id);
    }
    ids.join(",")
}

impl Menu {
    pub fn new(apps: &[App], at: usize) -> Self {
        let app = &apps[at];
        let mut items = Vec::new();
        // Settings and Themes are part of the system, with no page about them.
        let installed = rd_interfaces::apps::system_uid(&app.id).is_none();
        if installed {
            items.push(Item::Info);
        }
        if at >= DOCK {
            items.push(Item::ToDock);
        } else if apps.len() > DOCK {
            items.push(Item::FromDock);
        }
        if app.removable {
            items.push(Item::Uninstall);
        }
        Self {
            id: app.id.clone(),
            name: app.name.clone(),
            items,
        }
    }

    fn area(&self) -> Rect {
        let height = header_height() + self.items.len() as u32 * row_height() + sized(16);
        let (x, y) = (
            (screen_size().0 - menu_width()) / 2,
            (screen_size().1 - height) / 2,
        );
        Rect::new(x, y, menu_width(), height)
    }

    fn row(&self, at: usize) -> Rect {
        let area = self.area();
        let y = area.y + header_height() + at as u32 * row_height();
        Rect::new(area.x, y, menu_width(), row_height())
    }

    /// What a tap chose; `Err` if it was outside the menu.
    pub fn choose(&self, x: i32, y: i32) -> Result<Option<Item>, Outside> {
        if !self.area().contains(x, y) {
            return Err(Outside);
        }
        let at = (0..self.items.len()).find(|&at| self.row(at).contains(x, y));
        Ok(at.map(|at| self.items[at]))
    }

    pub fn draw(&self, canvas: &mut Canvas, fonts: &Fonts, theme: Theme) {
        let area = self.area();
        canvas.shadow(area, sizedf(40.0), sized(40), 140);
        canvas.round(area, sizedf(40.0), theme.top, 255);
        canvas.round(area, sizedf(40.0), theme.card, theme.card_alpha);
        let centre = screen_size().0 / 2;
        let y = area.y + sized(34);
        centred(
            canvas,
            &fonts.semibold,
            &self.name,
            centre,
            y,
            sizedf(32.0),
            theme.accent,
        );
        for (at, item) in self.items.iter().enumerate() {
            let label = match item {
                Item::Info => "App info",
                Item::ToDock => "Add to dock",
                Item::FromDock => "Remove from dock",
                Item::Uninstall => "Uninstall",
            };
            let y = self.row(at).y + sized(36);
            centred(
                canvas,
                &fonts.regular,
                label,
                centre,
                y,
                sizedf(30.0),
                theme.text,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apps(ids: &[&str]) -> Vec<App> {
        ids.iter()
            .map(|&id| App {
                id: id.into(),
                name: id.into(),
                icon: String::new(),
                removable: false,
            })
            .collect()
    }

    fn ids(apps: &[App]) -> String {
        let ids: Vec<_> = apps.iter().map(|a| a.id.as_str()).collect();
        ids.join(",")
    }

    #[test]
    fn applications_move_into_and_out_of_the_dock() {
        let all = apps(&["a", "b", "c", "d", "e", "f"]);
        assert_eq!(moved(&all, "f"), "a,b,c,f");
        assert_eq!(moved(&all, "b"), "a,c,d,e");
        assert_eq!(
            ids(&arranged(all.clone(), &moved(&all, "f"))),
            "a,b,c,f,d,e"
        );
        assert_eq!(
            ids(&arranged(all.clone(), &moved(&all, "b"))),
            "a,c,d,e,b,f"
        );
        // Nothing chosen, or something since uninstalled, changes nothing else.
        assert_eq!(ids(&arranged(all.clone(), "")), ids(&all));
        assert_eq!(ids(&arranged(all.clone(), "gone,c")), "c,a,b,d,e,f");
    }
}
