use super::*;
use crate::design::Tone;
use crate::design::{Cell, Height, Measure, TextStyle, dialog, item, menu};

const PHONE: Rect = Rect::new(0, 0, 720, 1368);

/// Every character 16 pixels wide, so that no fonts are needed.
struct Fixed;

impl Measure for Fixed {
    fn width(&self, text: &str, _: TextStyle, _: bool) -> u32 {
        text.chars().count() as u32 * 16
    }
}

fn list() -> Page<u32> {
    Page::new("List")
        .back(100)
        .action("New", 101)
        .items((0..30).map(|i| item(format!("{i}")).tap(i)))
}

#[test]
fn rows_scroll_under_the_bar_and_answer_where_they_are_shown() {
    let page = list();
    let at = |scroll, x, y| Layout::new(&page, &Fixed, PHONE, scroll, 0).tapped(x, y);
    assert_eq!(at(0, 116, 96), Some(Hit::Message(100)));
    assert_eq!(at(0, 640, 96), Some(Hit::Message(101)));
    assert_eq!(at(0, 360, 170), Some(Hit::Message(0)));
    assert_eq!(at(120, 360, 170), Some(Hit::Message(1)));
    assert!(Layout::new(&page, &Fixed, PHONE, 0, 0).most() > 0);
}

#[test]
fn parts_are_as_large_in_the_hand_on_a_denser_screen() {
    let page = list();
    let units = Units {
        scale: 4.0,
        area: Rect::new(0, 0, 1440, 2736),
    };
    let dense = Layout::in_units(&page, &Fixed, units, 0, 0);
    assert_eq!(dense.tapped(720, 340), Some(Hit::Message(0)));
}

#[test]
fn a_question_takes_every_touch() {
    let page = list().dialog(Some(dialog(
        "Sure?",
        "",
        ("No", 1),
        ("Yes", 2, Tone::Danger),
    )));
    let layout = Layout::new(&page, &Fixed, PHONE, 0, 0);
    assert_eq!(layout.tapped(116, 96), Some(Hit::Message(1)));
    let confirm = layout.dialog.as_ref().unwrap().choices[0];
    let inside = (confirm.x as i32 + 1, confirm.y as i32 + 1);
    assert_eq!(layout.tapped(inside.0, inside.1), Some(Hit::Message(2)));
}

#[test]
fn text_wraps_and_what_holds_it_grows() {
    let long = "a word ".repeat(40);
    let page: Page<u32> = Page::new("Text")
        .item(item("Short").detail("one line"))
        .item(item("Long").detail(long.clone()))
        .text(long.clone());
    let layout = Layout::new(&page, &Fixed, PHONE, 0, 0);
    assert!(layout.blocks[1].height > layout.blocks[0].height);
    assert_eq!(layout.words[1].len(), 3);
    assert!(layout.words[2].len() > 3);

    let asked = Page::new("Ask").dialog(Some(
        menu("Which?", ("Cancel", 0))
            .text(long)
            .choice("One", 1, Tone::Usual)
            .choice("Two", 2, Tone::Usual),
    ));
    let layout = Layout::new(&asked, &Fixed, PHONE, 0, 0);
    let at = layout.dialog.as_ref().unwrap();
    assert!(at.text.len() > 1);
    assert!(at.choices[1].y > at.choices[0].y && at.cancel.y > at.choices[1].y);
    assert!(at.panel.y + at.panel.height <= PHONE.height);
}

#[test]
fn a_long_list_makes_only_the_rows_asked_about() {
    use std::cell::Cell;
    use std::rc::Rc;
    let made = Rc::new(Cell::new(0));
    let count = Rc::clone(&made);
    let page: Page<usize> = Page::new("Long").list(100_000, false, move |n| {
        count.set(count.get() + 1);
        item(n.to_string()).tap(n)
    });
    let layout = Layout::new(&page, &Fixed, PHONE, 1_160_000, 0);
    assert_eq!(layout.tapped(360, 170), Some(Hit::Message(10_000)));
    assert_eq!(made.get(), 1);
}

#[test]
fn what_fills_takes_the_room_left() {
    let page: Page<u32> = Page::new("Fill")
        .space(Height::Units(100))
        .space(Height::Fill)
        .button("Under", 1, Tone::Usual);
    let layout = Layout::new(&page, &Fixed, PHONE, 0, 0);
    assert_eq!(layout.most(), 0);
    let button = layout.blocks[2];
    // The room under it is the gap after a button and the margin of the page.
    assert_eq!(layout.view.y + button.y + button.height + 40, PHONE.height);
}

/// A point of a block, `across` and `down` its area in parts of a hundred.
fn within(layout: &Layout<'_, u32>, block: usize, across: u32, down: u32) -> (i32, i32) {
    let area = layout.blocks[block];
    (
        (area.x + area.width * across / 100) as i32,
        (layout.view.y + area.y + area.height * down / 100) as i32,
    )
}

#[test]
fn the_parts_of_a_block_answer_where_they_are() {
    let keys = (1..=4)
        .map(|n| Cell::key(n.to_string(), n, false))
        .collect();
    let page: Page<u32> = Page::new("Parts")
        .grid(2, Height::Units(100), keys)
        .segmented(0, [("a", 10), ("b", 11)])
        .stepper("Size", "3", 20, 21);
    let layout = Layout::new(&page, &Fixed, PHONE, 0, 0);
    let tapped = |block, across, down| {
        let (x, y) = within(&layout, block, across, down);
        layout.tapped(x, y)
    };
    assert_eq!(tapped(0, 25, 25), Some(Hit::Message(1)));
    assert_eq!(tapped(0, 75, 75), Some(Hit::Message(4)));
    assert_eq!(tapped(1, 75, 50), Some(Hit::Message(11)));
    // The buttons at the end of a stepper, the one that adds last.
    assert_eq!(tapped(2, 96, 50), Some(Hit::Message(21)));
    assert_eq!(tapped(2, 60, 50), Some(Hit::Message(20)));
    assert_eq!(tapped(2, 20, 50), None);
}

#[test]
fn a_slider_takes_the_finger_that_lands_on_it() {
    let page: Page<u32> = Page::new("Slide").slider(500, |done| done);
    let layout = Layout::new(&page, &Fixed, PHONE, 0, 0);
    let (x, y) = within(&layout, 0, 50, 50);
    assert_eq!(layout.slider_at(x, y), Some(0));
    assert_eq!(layout.slide(0, 0), Some(0));
    assert_eq!(layout.slide(0, x), Some(500));
    assert_eq!(layout.slide(0, 10_000), Some(1000));
}

#[test]
fn leaving_a_question_need_not_be_its_cancel() {
    let asked = dialog("Save?", "", ("Discard", 1), ("Save", 2, Tone::Usual)).dismiss(3);
    let page: Page<u32> = Page::new("Edit").dialog(Some(asked));
    let layout = Layout::new(&page, &Fixed, PHONE, 0, 0);
    assert_eq!(layout.tapped(5, 5), Some(Hit::Message(3)));
    let cancel = layout.dialog.as_ref().unwrap().cancel;
    let on = (cancel.x as i32 + 1, cancel.y as i32 + 1);
    assert_eq!(layout.tapped(on.0, on.1), Some(Hit::Message(1)));
}

#[test]
fn a_bar_at_the_bottom_takes_room_from_the_page() {
    let page: Page<u32> = Page::new("Tools")
        .space(Height::Fill)
        .tool("Copy", 1, Tone::Quiet)
        .tool("Delete", 2, Tone::Danger);
    let layout = Layout::new(&page, &Fixed, PHONE, 0, 0);
    let second = layout.bar[1];
    assert!(layout.view.y + layout.view.height <= second.y);
    let on = (second.x as i32 + 1, second.y as i32 + 1);
    assert_eq!(layout.tapped(on.0, on.1), Some(Hit::Message(2)));
}
