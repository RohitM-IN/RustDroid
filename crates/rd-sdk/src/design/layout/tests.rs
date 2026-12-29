use super::*;
use crate::design::{dialog, item};
use crate::ui::Tone;

const PHONE: Rect = Rect::new(0, 0, 720, 1368);

fn list() -> Page<u32> {
    Page::new("List")
        .back(100)
        .action("New", 101)
        .items((0..30).map(|i| item(format!("{i}")).tap(i)))
}

#[test]
fn rows_scroll_under_the_bar_and_answer_where_they_are_shown() {
    let page = list();
    let at = |scroll, x, y| Layout::new(&page, PHONE, scroll, 0).tapped(x, y);
    assert_eq!(at(0, 116, 96), Some(Hit::Message(100)));
    assert_eq!(at(0, 640, 96), Some(Hit::Message(101)));
    assert_eq!(at(0, 360, 170), Some(Hit::Message(0)));
    assert_eq!(at(120, 360, 170), Some(Hit::Message(1)));
    assert!(Layout::new(&page, PHONE, 0, 0).most() > 0);
}

#[test]
fn parts_are_as_large_in_the_hand_on_a_denser_screen() {
    let page = list();
    let units = Units {
        scale: 4.0,
        area: Rect::new(0, 0, 1440, 2736),
    };
    let dense = Layout::in_units(&page, units, 0, 0);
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
    let layout = Layout::new(&page, PHONE, 0, 0);
    assert_eq!(layout.tapped(116, 96), Some(Hit::Message(1)));
    let [_, _, confirm] = layout.dialog.unwrap();
    let inside = (confirm.x as i32 + 1, confirm.y as i32 + 1);
    assert_eq!(layout.tapped(inside.0, inside.1), Some(Hit::Message(2)));
}
