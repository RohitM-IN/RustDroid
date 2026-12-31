//! The small player that stays at the bottom of the list.

use crate::art;
use crate::player::{Message, Music};
use rd_sdk::design::{Drawing, Height, Icon, Point};
use rd_sdk::{Rect, sized};

/// How tall it is, in units.
const TALL: u32 = 64;

/// The play button and the next are squares at the right end; anywhere else opens the page of
/// the song.
fn touched(point: Point) -> Message {
    let (x, side) = (point.x.max(0) as u32, point.height);
    if x >= point.width.saturating_sub(side) {
        Message::Next
    } else if x >= point.width.saturating_sub(side * 2) {
        Message::Toggle
    } else {
        Message::Open
    }
}

impl Music {
    pub(super) fn small_player(&self) -> Drawing<Message> {
        let title = self.heard.title.clone();
        let playing = self.heard.playing;
        let done = self.heard.position_ms * 1000 / self.heard.duration_ms.max(1);
        let own = self
            .current
            .and_then(|at| self.tracks.get(at))
            .and_then(|track| self.covers.get(&track.path).cloned().flatten());
        Drawing::new(Height::Units(TALL), move |mut paint| {
            let units = paint.units;
            let theme = paint.theme;
            let (area, side) = (paint.area, paint.area.height);
            paint
                .canvas
                .round(area, units.px(20) as f32, theme.text, 30);
            let cover = Rect::new(units.px(8), units.px(8), units.px(48), units.px(48));
            match &own {
                Some(picture) => art::framed(paint.canvas, cover, picture),
                None => art::sleeve(paint.canvas, cover, &title),
            }
            let left = units.px(68);
            let room = area.width.saturating_sub(left + side * 2);
            let font = &paint.fonts.semibold;
            let size = units.text(30.0);
            let name = art::fitted(font, &title, size, room);
            paint
                .canvas
                .text(font, &name, left, units.px(12), size, theme.text);
            let state = if playing { "Playing" } else { "Paused" };
            let small = units.text(23.0);
            let under = units.px(36);
            paint
                .canvas
                .text(&paint.fonts.regular, state, left, under, small, theme.muted);
            let button = |from: u32| Rect::new(area.width.saturating_sub(from), 0, side, side);
            let symbol = if playing { Icon::Pause } else { Icon::Play };
            paint.icon(button(side * 2), units.px(30), symbol, theme.text);
            paint.icon(button(side), units.px(30), Icon::SkipForward, theme.text);
            let track = area.width.saturating_sub(units.px(32));
            let filled = (u64::from(track) * done.min(1000) / 1000) as u32;
            let line = Rect::new(units.px(16), side - units.px(3), filled, sized(4));
            paint.canvas.round(line, sized(2) as f32, theme.accent, 255);
        })
        .tap(touched)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_are_at_the_right_end() {
        let at = |x| {
            touched(Point {
                x,
                y: 10,
                width: 600,
                height: 100,
            })
        };
        assert_eq!(at(10), Message::Open);
        assert_eq!(at(450), Message::Toggle);
        assert_eq!(at(550), Message::Next);
    }
}
