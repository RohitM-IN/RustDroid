use super::{Canvas, NEAR, blend, changes};
use crate::{Font, Rect};

fn pixel(canvas: &Canvas, x: u32, y: u32) -> u32 {
    let at = ((y * canvas.width + x) * 4) as usize;
    u32::from_le_bytes(canvas.pixels[at..at + 4].try_into().unwrap())
}

#[test]
fn rectangles_are_clipped_and_hit_tested() {
    let mut canvas = Canvas::new(4, 4);
    canvas.fill(Rect::new(2, 2, 100, 100), 0x0011_2233);
    assert_eq!(pixel(&canvas, 3, 3), 0x0011_2233);
    assert_eq!(pixel(&canvas, 1, 3), 0);

    let rect = Rect::new(2, 2, 3, 3);
    assert!(rect.contains(2, 4));
    assert!(!rect.contains(5, 2));
    assert!(!rect.contains(-1, 2));
}

#[test]
fn only_differences_are_reported_and_near_ones_together() {
    let size = (4, NEAR + 8);
    let before = vec![0; 4 * 4 * size.1 as usize];
    let mut after = before.clone();
    assert!(changes(&before, &after, size).is_empty());
    let far = 2 + NEAR + 1;
    for (x, y) in [(1, 0), (2, 1), (3, far)] {
        after[(y as usize * 4 + x) * 4] = 1;
    }
    assert_eq!(
        changes(&before, &after, size),
        [Rect::new(1, 0, 2, 2), Rect::new(3, far, 1, 1)]
    );
    // One row nearer, and they are sent as one.
    after[(far as usize * 4 + 3) * 4] = 0;
    after[((far as usize - 1) * 4 + 3) * 4] = 1;
    assert_eq!(changes(&before, &after, size), [Rect::new(1, 0, 3, far)]);
    assert_eq!(changes(&[], &after, (4, 4)), [Rect::new(0, 0, 4, 4)]);
}

#[test]
fn coverage_blends_between_the_colours() {
    assert_eq!(blend(10, 200, 0), 10);
    assert_eq!(blend(10, 200, 255), 200);
    assert_eq!(blend(0, 255, 128), 128);
}

/// Uses the font the image ships, which the development container also has.
#[cfg(target_os = "linux")]
#[test]
fn text_marks_pixels_and_stays_inside() {
    let font = Font::load("/usr/share/fonts/opentype/inter/Inter-Regular.otf").unwrap();
    let mut canvas = Canvas::new(40, 20);
    canvas.text(&font, "Hi", 0, 0, 16.0, 0x00FF_FFFF);
    assert!(canvas.pixels.contains(&255));
    assert!(font.width("Hi", 16.0) > font.width("i", 16.0));
    canvas.text(&font, "clipped text", 30, 15, 40.0, 0x00FF_FFFF);
}
