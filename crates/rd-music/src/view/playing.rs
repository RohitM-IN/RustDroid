//! The page of the song playing.

use super::{by, span};
use crate::art;
use crate::player::{Message, Music};
use rd_sdk::design::{Drawing, Height, Icon, Page, TextStyle, Tone};
use rd_sdk::{Picture, Rect};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

/// The cover, as large as the room left allows.
fn cover(title: String, own: Option<Rc<Picture>>) -> Drawing<Message> {
    let mut hasher = DefaultHasher::new();
    (&title, own.as_ref().map(Rc::as_ptr)).hash(&mut hasher);
    Drawing::new(Height::Fill, move |paint| {
        let room = paint.area;
        let side = room
            .width
            .min(room.height.saturating_sub(paint.units.px(16)));
        let area = Rect::new(
            (room.width - side) / 2,
            (room.height - side) / 2,
            side,
            side,
        );
        match &own {
            Some(picture) => art::framed(paint.canvas, area, picture),
            None => art::cover(paint.canvas, area, &title),
        }
    })
    .key(hasher.finish())
    .swipe(Message::Swipe)
}

/// How far into the song it is at one end, and how long it is at the other.
fn times(position: u64, length: u64) -> Drawing<Message> {
    Drawing::new(Height::Units(18), move |paint| {
        let units = paint.units;
        let font = &paint.fonts.regular;
        let size = units.text(23.0);
        let (at, end) = (span(position), span(length));
        let inset = units.px(12);
        let right = paint
            .area
            .width
            .saturating_sub(inset + font.width(&end, size));
        for (text, x) in [(at, inset), (end, right)] {
            paint
                .canvas
                .text(font, &text, x, 0, size, paint.theme.muted);
        }
    })
}

impl Music {
    pub(super) fn playing_page(&self) -> Page<Message> {
        let heard = &self.heard;
        let track = self.current.and_then(|at| self.tracks.get(at));
        let own = track.and_then(|track| self.covers.get(&track.path).cloned().flatten());
        let title = if self.refused {
            "Cannot play this file".to_owned()
        } else {
            heard.title.clone()
        };
        let length = heard.duration_ms;
        let (done, position) = match self.seeking {
            Some(at) => (at, length * u64::from(at) / 1000),
            None => {
                let done = heard.position_ms * 1000 / length.max(1);
                (done.min(1000) as u32, heard.position_ms)
            }
        };
        let (symbol, round) = if heard.playing {
            (Icon::Pause, Message::Toggle)
        } else {
            (Icon::Play, Message::Toggle)
        };
        Page::new("Now playing")
            .close(Message::Close)
            .drawing(cover(heard.title.clone(), own))
            .label(title, TextStyle::Title)
            .note(track.map_or("", by))
            .slider(done, Message::Seek)
            .released(Message::Seeked)
            .margin(0)
            .drawing(times(position, length))
            .chips([
                ("Shuffle".to_owned(), self.shuffle, Message::Shuffle),
                ("Repeat".to_owned(), self.repeat, Message::Repeat),
            ])
            .round(Icon::SkipBack, Message::Previous, Tone::Quiet)
            .round(symbol, round, Tone::Usual)
            .round(Icon::SkipForward, Message::Next, Tone::Quiet)
    }
}
