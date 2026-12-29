//! The home screen: what is stored, the kinds of file and the places.

use super::{Msg, WHITE, kind_colour};
use crate::disk::Root;
use crate::{At, Category, Files, Kind, items, size};
use rd_sdk::design::{self, Art, Cell, Drawing, Height, Page, Paint};
use rd_sdk::{Canvas, Glyph, Rect};

/// The bar's parts, in the order of the summary's bytes.
const KINDS: [(&str, u32); 4] = [
    ("Pictures", WHITE),
    ("Text", 0xFF_D166),
    ("Zip", 0x7F_E7DC),
    ("Other", 0xC4_B5FD),
];

/// A rounded panel shading from one colour to another, corner to corner.
fn shaded(canvas: &mut Canvas, area: Rect, radius: f32, from: u32, to: u32) {
    let mix = |a: u32, b: u32, part: f32| {
        let channel = |shift: u32| {
            let (a, b) = ((a >> shift & 0xFF) as f32, (b >> shift & 0xFF) as f32);
            ((a + (b - a) * part) as u32) << shift
        };
        channel(16) | channel(8) | channel(0)
    };
    let middle = mix(from, to, 0.5);
    canvas.round(area, radius, from, 255);
    let lower = Rect::new(
        area.x,
        area.y + area.height / 3,
        area.width,
        area.height * 2 / 3,
    );
    canvas.round(lower, radius, middle, 120);
    let corner = Rect::new(
        area.x + area.width / 2,
        lower.y,
        area.width / 2,
        lower.height,
    );
    canvas.round(corner, radius, to, 160);
}

/// How much is stored, and of what.
fn summary(files: &Files) -> Drawing<Msg> {
    let (bytes, count) = (files.summary.bytes, files.summary.files);
    let key = bytes
        .iter()
        .fold(count as u64, |all, &b| all.wrapping_mul(31).wrapping_add(b));
    Drawing::new(Height::Units(150), move |paint: Paint| {
        let Paint {
            canvas,
            fonts,
            area,
            units,
            ..
        } = paint;
        let px = |u| units.px(u);
        shaded(canvas, area, px(24) as f32, 0x5B_4BD6, 0xD9_467A);
        let x = px(20);
        let total: u64 = bytes.iter().sum();
        let small = units.text(28.0);
        canvas.text(&fonts.regular, "Stored by you", x, px(14), small, 0xF1_E4FA);
        canvas.text(
            &fonts.semibold,
            &size(total),
            x,
            px(34),
            units.text(72.0),
            WHITE,
        );
        let held = match count {
            1 => "1 file".into(),
            n => format!("{n} files"),
        };
        canvas.text(&fonts.regular, &held, x, px(84), small, 0xF1_E4FA);
        let wide = area.width.saturating_sub(x * 2);
        let track = Rect::new(x, px(108), wide, px(7));
        canvas.round(track, px(3) as f32, WHITE, 60);
        let mut from = x;
        for ((_, colour), &part) in KINDS.iter().zip(&bytes) {
            let width = (part * u64::from(wide)).checked_div(total).unwrap_or(0) as u32;
            if width > 0 {
                let part = Rect::new(from, track.y, width.min(x + wide - from), track.height);
                canvas.round(part, px(3) as f32, *colour, 255);
                from += width;
            }
        }
        for (at, (name, colour)) in (0u32..).zip(KINDS) {
            let left = x + at * (wide / 4);
            let dot = Rect::new(left, px(128), px(8), px(8));
            canvas.round(dot, px(4) as f32, colour, 255);
            canvas.text(
                &fonts.regular,
                name,
                left + px(14),
                px(124),
                units.text(24.0),
                WHITE,
            );
        }
    })
    .key(key)
    .tap(|_| Msg::Go(At::Storage))
}

pub(super) fn page(files: &Files) -> Page<Msg> {
    let kinds = [Kind::Picture, Kind::Text, Kind::Archive, Kind::Other];
    let chips = Category::ALL
        .into_iter()
        .zip(kinds)
        .map(|(category, kind)| {
            let art = Art::Folder(kind_colour(kind));
            Cell::chip(category.name(), art, Msg::Go(At::Category(category)))
        })
        .collect();
    let places = files.summary.places.iter().map(|&(root, count)| {
        let art = match root {
            Root::Shared => Art::Symbol(Glyph::Files, 0x6D_5BD0),
            Root::System => Art::Symbol(Glyph::Settings, 0x4A_5568),
            Root::Card => Art::Tag("SD".into(), 0x17_9C8B),
        };
        let holds = if root == Root::System {
            "Read only".into()
        } else {
            items(count)
        };
        design::item(root.name())
            .detail(holds)
            .art(art)
            .tap(Msg::Place(root))
    });
    Page::new("Files")
        .drawing(summary(files))
        .grid(4, Height::Units(68), chips)
        .section("Locations", places)
        .gap()
        .item(
            design::item("Favourites")
                .detail(items(files.favourites.len()))
                .tap(Msg::Go(At::Favourites)),
        )
        .item(
            design::item("Recycle bin")
                .detail("Deleted files")
                .tap(Msg::Go(At::Bin)),
        )
}
