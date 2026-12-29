//! Where each part goes. It depends only on the tree and the room, so that drawing and finding
//! what was tapped cannot disagree.

use super::{Kind, Length, View};
use crate::Rect;

fn inset(area: Rect, (sides, ends): (u32, u32)) -> Rect {
    Rect::new(
        area.x + sides,
        area.y + ends,
        area.width.saturating_sub(sides * 2),
        area.height.saturating_sub(ends * 2),
    )
}

/// Cuts `room` pixels among the parts: fixed ones first, the rest shared equally.
fn lengths<M>(parts: &[View<M>], gap: u32, room: u32) -> Vec<u32> {
    let gaps = gap * (parts.len() as u32).saturating_sub(1);
    let (mut fixed, mut filling) = (0, 0);
    for part in parts {
        match part.length {
            Length::Fixed(pixels) => fixed += pixels,
            Length::Fill => filling += 1,
        }
    }
    let share = room.saturating_sub(gaps + fixed) / filling.max(1);
    parts
        .iter()
        .map(|part| match part.length {
            Length::Fixed(pixels) => pixels,
            Length::Fill => share,
        })
        .collect()
}

impl<M> View<M> {
    /// Every part with the area it has, a container before what is in it.
    pub(super) fn places(&self, area: Rect) -> Vec<(Rect, &Self)> {
        let mut found = Vec::new();
        self.place(area, &mut found);
        found
    }

    fn place<'a>(&'a self, area: Rect, found: &mut Vec<(Rect, &'a Self)>) {
        found.push((area, self));
        let inside = inset(area, self.pad);
        match &self.kind {
            Kind::Column(parts, gap) => {
                let mut y = inside.y;
                for (part, height) in parts.iter().zip(lengths(parts, *gap, inside.height)) {
                    part.place(Rect::new(inside.x, y, inside.width, height), found);
                    y += height + gap;
                }
            }
            Kind::Row(parts, gap) => {
                let mut x = inside.x;
                for (part, width) in parts.iter().zip(lengths(parts, *gap, inside.width)) {
                    part.place(Rect::new(x, inside.y, width, inside.height), found);
                    x += width + gap;
                }
            }
            Kind::List {
                items,
                height,
                gap,
                scroll,
            } => {
                for (at, item) in (0u32..).zip(items) {
                    // Those scrolled off the top, or past the bottom, are not there.
                    let Some(down) = (at * (height + gap)).checked_sub(*scroll) else {
                        continue;
                    };
                    if down >= inside.height {
                        break;
                    }
                    let area = Rect::new(inside.x, inside.y + down, inside.width, *height);
                    item.place(area, found);
                }
            }
            _ => {}
        }
    }

    fn chosen(&self, area: Rect, x: i32, y: i32, of: impl Fn(&Self) -> Option<&M>) -> Option<M>
    where
        M: Clone,
    {
        // The innermost part under the finger that has something to say.
        self.places(area)
            .into_iter()
            .rev()
            .filter(|(area, _)| area.contains(x, y))
            .find_map(|(_, part)| of(part).cloned())
    }

    /// The message of what was tapped, with the screen laid out in `area`.
    pub fn tapped(&self, area: Rect, x: i32, y: i32) -> Option<M>
    where
        M: Clone,
    {
        self.chosen(area, x, y, |part| part.tap.as_ref())
    }

    /// The message of what a finger is resting on.
    pub fn held(&self, area: Rect, x: i32, y: i32) -> Option<M>
    where
        M: Clone,
    {
        self.chosen(area, x, y, |part| part.hold.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::Rect;

    const SCREEN: Rect = Rect::new(0, 0, 720, 1368);

    #[test]
    fn a_number_pad_fills_the_room_left_for_it() {
        let keys = (0..5)
            .map(|r| (0..4).map(|c| key("k", false).tap((r, c))).collect())
            .collect();
        let pad = column(vec![
            space().height(500),
            grid(keys, (8, 12)),
            space().height(40),
        ])
        .pad(36, 0);
        assert_eq!(pad.tapped(SCREEN, 36, 500), Some((0, 0)));
        assert_eq!(pad.tapped(SCREEN, 200, 668), Some((1, 1)));
        assert_eq!(pad.tapped(SCREEN, 683, 1327), Some((4, 3)));
        // The gap between two keys, and the margin.
        assert_eq!(pad.tapped(SCREEN, 194, 600), None);
        assert_eq!(pad.tapped(SCREEN, 10, 600), None);
    }

    #[test]
    fn a_scrolled_list_answers_for_what_is_shown() {
        let items = (0..100).map(|i| space().tap(i)).collect();
        let shown = list(items, 112, 16, 256);
        assert_eq!(shown.tapped(SCREEN, 50, 0), Some(2));
        assert_eq!(shown.tapped(SCREEN, 50, 130), Some(3));
        assert_eq!(most_scroll(100, 112, 16, 1368), 11_432);
        assert_eq!(most_scroll(2, 112, 16, 1368), 0);
    }
}
