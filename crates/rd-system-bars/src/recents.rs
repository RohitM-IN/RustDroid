//! The overview of recent applications: a row of cards, each a picture of an application as it
//! was left. A swipe sideways goes along the row, a tap opens, and a card swiped up is removed.
//! This is its layout and what a finger does to it; no I/O, so it can be tested.

use rd_interfaces::device::{sized, sizedf};
use rd_interfaces::window::{bar_height, status_height};
use rd_ui::icons::AppIcon;
use rd_ui::theme::Theme;
use rd_ui::{Canvas, Fonts, Rect, centred, screen_size};

/// One application, and the picture of it if there is one to show.
pub struct Card {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub picture: Option<Canvas>,
}

/// What a finger did, once lifted.
#[derive(Debug, PartialEq, Eq)]
pub enum Done {
    Nothing,
    Open(String),
    Remove(String),
    Clear,
    Leave,
}

/// The overview lies between the status bar and the Home bar.
pub fn area() -> (u32, u32) {
    let (width, height) = screen_size();
    (width, height - bar_height() - status_height())
}

/// A card has the shape of an application's part of the screen.
pub fn card_size() -> (u32, u32) {
    let (width, height) = screen_size();
    let card = width * 3 / 5;
    (card, card * (height - bar_height()) / width)
}

fn step() -> i32 {
    (card_size().0 + sized(36)) as i32
}

fn top() -> i32 {
    sized(180) as i32
}

fn clear_all() -> Rect {
    let width = sized(280);
    let (screen, height) = area();
    Rect::new((screen - width) / 2, height - sized(120), width, sized(88))
}

/// Which way a finger that is down has turned out to go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Unknown,
    Along,
    Up,
}

#[derive(Clone, Copy)]
struct Finger {
    from: (i32, i32),
    at: (i32, i32),
    /// How far the row was scrolled when it came down.
    scroll: i32,
    way: Way,
}

pub struct Recents {
    /// The one used last first. It is shown in the middle, older ones to its left.
    pub cards: Vec<Card>,
    scroll: i32,
    finger: Option<Finger>,
}

impl Recents {
    pub fn new(cards: Vec<Card>) -> Self {
        Self {
            cards,
            scroll: 0,
            finger: None,
        }
    }

    fn furthest(&self) -> i32 {
        self.cards.len().saturating_sub(1) as i32 * step()
    }

    /// Where the left edge of a card is, and how far it has been lifted.
    fn place(&self, at: usize) -> (i32, i32) {
        let middle = (screen_size().0 - card_size().0) as i32 / 2;
        let x = middle - at as i32 * step() + self.scroll;
        let lifted = self.finger.filter(|f| f.way == Way::Up);
        let under = lifted.and_then(|f| self.card_at(f.from));
        let up = match (lifted, under == Some(at)) {
            (Some(f), true) => (f.at.1 - f.from.1).min(0),
            _ => 0,
        };
        (x, top() + up)
    }

    /// The card a point is on, where the cards rest.
    fn card_at(&self, (x, y): (i32, i32)) -> Option<usize> {
        let (width, height) = (card_size().0 as i32, card_size().1 as i32);
        let middle = (screen_size().0 as i32 - width) / 2;
        (0..self.cards.len()).find(|&at| {
            let left = middle - at as i32 * step() + self.scroll;
            (left..left + width).contains(&x) && (top()..top() + height).contains(&y)
        })
    }

    pub fn press(&mut self, at: (i32, i32)) {
        self.finger = Some(Finger {
            from: at,
            at,
            scroll: self.scroll,
            way: Way::Unknown,
        });
    }

    pub fn drag(&mut self, to: (i32, i32)) {
        let furthest = self.furthest();
        let Some(mut finger) = self.finger else {
            return;
        };
        finger.at = to;
        let (across, down) = (to.0 - finger.from.0, to.1 - finger.from.1);
        let slop = sized(16) as i32;
        if finger.way == Way::Unknown && across.abs().max(down.abs()) > slop {
            finger.way = if across.abs() >= down.abs() {
                Way::Along
            } else {
                Way::Up
            };
        }
        if finger.way == Way::Along {
            self.scroll = (finger.scroll + across).clamp(0, furthest);
        }
        self.finger = Some(finger);
    }

    pub fn release(&mut self, at: (i32, i32)) -> Done {
        self.drag(at);
        let Some(finger) = self.finger.take() else {
            return Done::Nothing;
        };
        let touched = self.card_at(finger.from);
        match finger.way {
            Way::Along => {
                // Comes to rest on the nearest card.
                let nearest = (self.scroll + step() / 2) / step();
                self.scroll = (nearest * step()).clamp(0, self.furthest());
                Done::Nothing
            }
            Way::Up => match touched {
                Some(card) if finger.from.1 - at.1 > sized(200) as i32 => {
                    let id = self.cards.remove(card).id;
                    self.scroll = self.scroll.min(self.furthest());
                    Done::Remove(id)
                }
                _ => Done::Nothing,
            },
            Way::Unknown => {
                let (x, y) = finger.from;
                if !self.cards.is_empty() && clear_all().contains(x, y) {
                    Done::Clear
                } else {
                    match touched {
                        Some(card) => Done::Open(self.cards[card].id.clone()),
                        None => Done::Leave,
                    }
                }
            }
        }
    }

    pub fn draw(&self, canvas: &mut Canvas, fonts: &Fonts, theme: &Theme, backdrop: &Canvas) {
        canvas.blit(backdrop, 0, 0, 0, area().1);
        let (screen, height) = area();
        if self.cards.is_empty() {
            let (x, y) = (screen / 2, height / 2);
            centred(
                canvas,
                &fonts.regular,
                "No recent apps",
                x,
                y,
                sizedf(34.0),
                theme.muted,
            );
            return;
        }
        let (width, tall) = card_size();
        for (at, card) in self.cards.iter().enumerate() {
            let (x, y) = self.place(at);
            // Only those any part of which is on screen.
            if x + width as i32 <= 0 || x >= screen as i32 || y + (tall as i32) <= 0 {
                continue;
            }
            // Drawn apart, as a card may be partly off the screen.
            let mut face = Canvas::new(width, tall);
            match &card.picture {
                Some(picture) => face.blit(picture, 0, 0, 0, tall),
                None => {
                    face.fill(Rect::new(0, 0, width, tall), theme.bottom);
                    let size = sized(160);
                    let icon = Rect::new((width - size) / 2, (tall - size) / 2, size, size);
                    let symbol = AppIcon::of(&card.id, &card.icon);
                    face.app_icon(fonts, theme, symbol, &card.name, icon);
                }
            }
            canvas.card_at(&face, (x, y), sizedf(44.0));
            let middle = x + width as i32 / 2;
            if (0..screen as i32).contains(&middle) {
                let size = sized(80);
                let (left, up) = (middle as u32 - size / 2, (y - sized(110) as i32).max(0));
                let icon = Rect::new(left, up as u32, size, size);
                let symbol = AppIcon::of(&card.id, &card.icon);
                canvas.app_icon(fonts, theme, symbol, &card.name, icon);
                centred(
                    canvas,
                    &fonts.regular,
                    &card.name,
                    middle as u32,
                    up as u32 + size + tall + sized(52),
                    sizedf(28.0),
                    theme.text,
                );
            }
        }
        let button = clear_all();
        canvas.round(button, sizedf(44.0), theme.card, theme.card_alpha);
        centred(
            canvas,
            &fonts.semibold,
            "Clear all",
            screen / 2,
            button.y + sized(26),
            sizedf(30.0),
            theme.text,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cards() -> Recents {
        let card = |id: &str| Card {
            id: id.into(),
            name: id.into(),
            icon: String::new(),
            picture: None,
        };
        Recents::new(vec![card("newest"), card("older")])
    }

    fn middle() -> (i32, i32) {
        (screen_size().0 as i32 / 2, top() + card_size().1 as i32 / 2)
    }

    fn swipe(recents: &mut Recents, from: (i32, i32), to: (i32, i32)) -> Done {
        recents.press(from);
        recents.drag(to);
        recents.release(to)
    }

    #[test]
    fn a_tap_opens_and_one_beside_the_cards_leaves() {
        let mut recents = cards();
        recents.press(middle());
        assert_eq!(recents.release(middle()), Done::Open("newest".into()));
        recents.press((5, 5));
        assert_eq!(recents.release((5, 5)), Done::Leave);
        let button = clear_all();
        let on = (button.x as i32 + 5, button.y as i32 + 5);
        recents.press(on);
        assert_eq!(recents.release(on), Done::Clear);
    }

    #[test]
    fn a_swipe_sideways_goes_to_the_older_one() {
        let mut recents = cards();
        let (x, y) = middle();
        assert_eq!(swipe(&mut recents, (x, y), (x + step(), y)), Done::Nothing);
        recents.press(middle());
        assert_eq!(recents.release(middle()), Done::Open("older".into()));
    }

    #[test]
    fn a_card_swiped_far_enough_up_is_removed() {
        let mut recents = cards();
        let (x, y) = middle();
        let short = (x, y - sized(100) as i32);
        assert_eq!(swipe(&mut recents, (x, y), short), Done::Nothing);
        let far = (x, y - sized(300) as i32);
        assert_eq!(
            swipe(&mut recents, (x, y), far),
            Done::Remove("newest".into())
        );
        assert_eq!(recents.cards.len(), 1);
    }
}
