use super::*;
use crate::design::Tone;
use crate::design::{
    Cell, Drawing, Height, Justify, Measure, TextStyle, dialog, item, menu, popup,
};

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
    // The buttons at the end of a stepper, the one that adds last. A segmented control and a
    // stepper are each a card holding a row of parts, so the stepper's card is the sixth.
    assert_eq!(tapped(5, 96, 50), Some(Hit::Message(21)));
    assert_eq!(tapped(5, 60, 50), Some(Hit::Message(20)));
    assert_eq!(tapped(5, 20, 50), None);
}

#[test]
fn a_drawing_takes_only_the_drag_that_lands_on_it() {
    let drawing = Drawing::new(Height::Units(100), |_| {}).drag(|dy| dy as u32);
    let page: Page<u32> = Page::new("Draw").text("Above").drawing(drawing);
    let layout = Layout::new(&page, &Fixed, PHONE, 0, 0);
    let (x, y) = within(&layout, 1, 50, 50);
    assert_eq!(layout.dragged(x, y, 7), Some(7));
    let (x, y) = within(&layout, 0, 50, 50);
    assert_eq!(layout.dragged(x, y, 7), None);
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

#[test]
fn what_is_disabled_answers_nothing() {
    let page: Page<u32> = Page::new("Off")
        .item(item("Row").tap(1).dismiss(2).enabled(false))
        .button("Button", 3, Tone::Usual)
        .enabled(false);
    let layout = Layout::new(&page, &Fixed, PHONE, 0, 0);
    for block in 0..2 {
        let (x, y) = within(&layout, block, 50, 50);
        assert_eq!(layout.tapped(x, y), None);
        assert_eq!(layout.touched(x, y), None);
        assert_eq!(layout.dismissed(x, y), None);
    }
}

#[test]
fn chips_go_on_to_another_line_and_each_answers() {
    let chips = (0..8).map(|n| (format!("Choice {n}"), n == 0, n));
    let page: Page<u32> = Page::new("Chips").chips(chips);
    let layout = Layout::new(&page, &Fixed, PHONE, 0, 0);
    let last = layout.chips[0][7];
    assert!(last.y > 0);
    let block = layout.blocks[0];
    let x = (block.x + last.x + 1) as i32;
    let y = (layout.view.y + block.y + last.y + 1) as i32;
    assert_eq!(layout.tapped(x, y), Some(Hit::Message(7)));
}

#[test]
fn what_floats_is_in_front_of_the_rows() {
    let page = list().floating("Add", 200).snackbar("Deleted", "Undo", 201);
    let layout = Layout::new(&page, &Fixed, PHONE, 0, 0);
    let middle = |a: Rect| ((a.x + a.width / 2) as i32, (a.y + a.height / 2) as i32);
    let (x, y) = middle(layout.floating.unwrap());
    assert_eq!(layout.tapped(x, y), Some(Hit::Message(200)));
    let (x, y) = middle(layout.offer.unwrap());
    assert_eq!(layout.tapped(x, y), Some(Hit::Message(201)));
    assert!(layout.floating.unwrap().y < layout.toast.unwrap().y);
}

#[test]
fn a_swipe_finds_the_row_and_then_the_tab_beside() {
    let page: Page<u32> = Page::new("Swipe")
        .tabs(0, [("a", 10), ("b", 11)])
        .list(3, false, |n| item(n.to_string()).dismiss(n as u32));
    let layout = Layout::new(&page, &Fixed, PHONE, 0, 0);
    let (x, y) = within(&layout, 0, 50, 50);
    assert_eq!(layout.dismissed(x, y), Some(1));
    assert_eq!(layout.beside(1), Some(11));
    assert_eq!(layout.beside(-1), None);
}

#[test]
fn the_side_panel_holds_the_places_and_covers_the_page() {
    let page: Page<u32> = Page::new("App")
        .drawer(0, [("One", 10), ("Two", 11)])
        .item(item("Row").tap(1));
    let shut = Layout::new(&page, &Fixed, PHONE, 0, 0);
    let middle = |a: Rect| ((a.x + a.width / 2) as i32, (a.y + a.height / 2) as i32);
    let (x, y) = middle(shut.menu.unwrap());
    assert_eq!(shut.tapped(x, y), Some(Hit::Menu));
    let (x, y) = within(&shut, 0, 50, 50);
    assert_eq!(shut.tapped(x, y), Some(Hit::Message(1)));

    let open = Layout::new(&page, &Fixed, PHONE, 0, 0).opened(1000, 0);
    let (x, y) = middle(open.tabs[1]);
    assert_eq!(open.tapped(x, y), Some(Hit::Message(11)));
    assert_eq!(open.tapped(PHONE.width as i32 - 5, y), Some(Hit::Menu));
    assert_eq!(open.touched(x, y), None);
}

#[test]
fn a_row_shares_the_width_and_each_answers() {
    let page: Page<u32> = Page::new("Row").row(|row| {
        row.button("No", 1, Tone::Quiet)
            .button("Yes", 2, Tone::Usual)
    });
    let layout = Layout::new(&page, &Fixed, PHONE, 0, 0);
    let (no, yes) = (layout.blocks[1], layout.blocks[2]);
    assert_eq!((no.y, no.width), (yes.y, yes.width));
    assert!(yes.x >= no.x + no.width);
}

#[test]
fn parts_of_a_row_take_the_width_they_ask_for() {
    let page: Page<u32> = Page::new("Row").row(|row| {
        row.button("Wide", 1, Tone::Usual)
            .weight(3)
            .button("Narrow", 2, Tone::Usual)
    });
    let layout = Layout::new(&page, &Fixed, PHONE, 0, 0);
    let (wide, narrow) = (layout.blocks[1].width, layout.blocks[2].width);
    assert!(wide.abs_diff(narrow * 3) <= 3);
}

#[test]
fn parts_of_no_weight_are_as_wide_as_their_words_and_go_where_said() {
    let page: Page<u32> = Page::new("Row")
        .row(|row| row.button("Go", 1, Tone::Usual).weight(0))
        .justify(Justify::End);
    let layout = Layout::new(&page, &Fixed, PHONE, 0, 0);
    let (row, button) = (layout.blocks[0], layout.blocks[1]);
    assert!(button.width < row.width / 2);
    assert_eq!(button.x + button.width, row.x + row.width);
}

#[test]
fn a_touch_within_a_card_that_nothing_takes_goes_to_the_card() {
    let page: Page<u32> = Page::new("Card")
        .card(|card| card.text("Open").button("Other", 2, Tone::Usual))
        .tap(1);
    let layout = Layout::new(&page, &Fixed, PHONE, 0, 0);
    let middle = |at: usize| {
        let area = layout.blocks[at];
        let y = area.y + layout.view.y + area.height / 2;
        layout.tapped((area.x + area.width / 2) as i32, y as i32)
    };
    assert_eq!(middle(1), Some(Hit::Message(1)));
    assert_eq!(middle(2), Some(Hit::Message(2)));
}

#[test]
fn a_box_scrolls_by_itself_and_cuts_off_what_is_past_it() {
    let page: Page<u32> = Page::new("Box").scroll(112, |within| {
        within.items((0..10).map(|i| item(format!("{i}")).tap(i)))
    });
    let layout = Layout::new(&page, &Fixed, PHONE, 0, 0);
    assert_eq!(layout.most(), 0);
    let (x, y) = (360, (layout.view.y + 40) as i32);
    assert_eq!(layout.tapped(x, y), Some(Hit::Message(0)));
    assert_eq!(layout.tapped(x, y + 400), None);
    let (id, to) = layout.drag_box(x, y, -116, &[]).unwrap();
    let layout = layout.scrolled(&[(id, to)]);
    assert_eq!(layout.tapped(x, y), Some(Hit::Message(1)));
}

#[test]
fn a_narrow_screen_shows_one_pane() {
    let page: Page<u32> = Page::new("Mail").panes(
        true,
        |list| list.button("In the list", 1, Tone::Usual),
        |detail| detail.button("Chosen", 2, Tone::Usual),
    );
    let layout = Layout::new(&page, &Fixed, PHONE, 0, 0);
    let widths: Vec<u32> = layout.blocks.iter().map(|b| b.width).collect();
    assert_eq!(widths.len(), 5);
    // The list, and what it holds, take no room.
    assert_eq!((widths[1], widths[2]), (0, 0));
    assert!(widths[3] > 0 && widths[4] > 0);
}

#[test]
fn a_sheet_takes_every_touch_while_it_is_up() {
    let page: Page<u32> = Page::new("Page")
        .button("Under", 1, Tone::Usual)
        .sheet(9, |sheet| sheet.button("On it", 2, Tone::Usual));
    let layout = Layout::new(&page, &Fixed, PHONE, 0, 0);
    let (_, sheet) = layout.sheet().unwrap();
    assert_eq!(sheet.y + sheet.height, PHONE.height);
    let middle = (sheet.x + sheet.width / 2) as i32;
    let on = (sheet.y + sheet.height / 2) as i32;
    assert_eq!(layout.tapped(middle, on), Some(Hit::Message(2)));
    assert_eq!(layout.tapped(middle, 200), Some(Hit::Message(9)));
}

#[test]
fn a_handle_under_a_sheet_is_not_taken() {
    let rows = || Page::new("Order").reorderable([item("One")], |_, _| 1);
    let alone = rows();
    let layout = Layout::new(&alone, &Fixed, PHONE, 0, 0);
    let row = layout.blocks[1];
    let (x, y) = (
        (row.x + row.width - 20) as i32,
        (layout.view.y + row.y + row.height / 2) as i32,
    );
    assert_eq!(layout.handle_at(x, y), Some(1));
    let page = rows().sheet(9, |sheet| sheet.button("On it", 2, Tone::Usual));
    assert_eq!(
        Layout::new(&page, &Fixed, PHONE, 0, 0).handle_at(x, y),
        None
    );
}

#[test]
fn a_drop_down_hangs_at_the_top_right_or_from_its_row() {
    let page = |under: &'static str| {
        Page::new("Set")
            .item(item("First"))
            .item(item("Second"))
            .dialog(Some(popup(0).under(under).choice("A", 1, Tone::Quiet)))
    };
    let area = Rect::new(0, 0, 360, 720);
    let top = page("");
    let top = Layout::new(&top, &Fixed, area, 0, 0);
    let top = top.dialog.as_ref().unwrap().panel;
    let under = page("Second");
    let under = Layout::new(&under, &Fixed, area, 0, 0);
    assert!(under.dialog.as_ref().unwrap().panel.y > top.y + 56);
    assert!(matches!(under.tapped(1, 700), Some(Hit::Message(0))));
}

#[test]
fn an_open_dropdown_is_over_the_page_and_picks() {
    let page = Page::new("Set")
        .dropdown("Size", &["S", "L"], 0, true, 9, |at| at as u32)
        .dialog(None);
    let layout = Layout::new(&page, &Fixed, Rect::new(0, 0, 360, 720), 0, 0);
    let choice = layout.dialog.as_ref().unwrap().choices[1];
    let (x, y) = (choice.x as i32 + 1, choice.y as i32 + 1);
    assert!(matches!(layout.tapped(x, y), Some(Hit::Message(1))));
    assert!(matches!(layout.tapped(1, 700), Some(Hit::Message(9))));
}
