use super::*;

const AREA: Rect = Rect::new(0, 0, 100, 100);

fn boxed() -> Kind {
    Kind::Box {
        colour: None,
        radius: 0,
    }
}

#[test]
fn a_touch_lands_on_the_view_on_top() {
    let mut views = Views::default();
    for tag in [1, 2] {
        views.create(tag, boxed()).unwrap();
        views.place(tag, Rect::new(10, 10, 50, 50)).unwrap();
    }
    views.insert(ROOT, 1, 0).unwrap();
    views.insert(1, 2, 0).unwrap();
    assert_eq!(views.hit(AREA, 25, 25), Some(2));
    assert_eq!(views.hit(AREA, 15, 15), Some(1));
    assert_eq!(views.hit(AREA, 5, 5), Some(ROOT));
}

#[test]
fn a_view_cannot_come_to_hold_itself() {
    let mut views = Views::default();
    views.create(1, boxed()).unwrap();
    views.create(2, boxed()).unwrap();
    views.insert(1, 2, 0).unwrap();
    assert_eq!(views.insert(2, 1, 0), Err(Error::Held(1)));
    assert_eq!(views.delete(2), Err(Error::Held(2)));
    views.remove(1, 2).unwrap();
    assert_eq!(views.delete(2), Ok(()));
}

#[test]
fn a_box_scrolls_as_far_as_there_is_to_see_and_cuts_off_the_rest() {
    let mut views = Views::default();
    views.create(1, Kind::Scroll).unwrap();
    views.create(2, boxed()).unwrap();
    views.place(1, Rect::new(0, 0, 100, 50)).unwrap();
    views.place(2, Rect::new(0, 0, 100, 80)).unwrap();
    views.insert(ROOT, 1, 0).unwrap();
    views.insert(1, 2, 0).unwrap();
    assert_eq!(views.hit(AREA, 5, 60), Some(ROOT));
    assert_eq!(views.scroller(2), Some(1));
    assert_eq!(views.scroll_by(1, -100), Ok(true));
    assert_eq!(views.scroll_by(1, -100), Ok(false));
    assert_eq!(views.hit(AREA, 5, 45), Some(2));
}
