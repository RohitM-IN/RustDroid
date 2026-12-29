use super::*;
use crate::design::Tone;
use crate::design::{Height, Measure, TextStyle, dialog, item, menu};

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
