use super::*;

#[test]
fn glyphs_are_found_by_name_and_each_draws_inside_its_square() {
    for &glyph in Glyph::ALL {
        assert_eq!(Glyph::named(glyph.name()), Some(glyph));
        let mut canvas = Canvas::new(100, 100);
        canvas.glyph((Pack::ORBIT, glyph), (50, 50), 100, 0x00FF_FFFF, 0);
        assert!(canvas.pixels().contains(&255), "{}", glyph.name());
        assert_eq!(canvas.colour_at(2, 2), 0, "{}", glyph.name());
    }
    assert_eq!(AppIcon::of("a.b", "nothing").glyph, None);
}

/// Writes the whole pack as raw pixels, to be looked at.
#[test]
#[ignore = "run by hand with RD_SHEET set to a file"]
fn sheet() {
    let mut canvas = Canvas::new(960, 800);
    canvas.fill(Rect::new(0, 0, 960, 800), 0x17_1426);
    for (at, &glyph) in (0u32..).zip(Glyph::ALL) {
        let area = Rect::new(at % 6 * 160 + 20, at / 6 * 160 + 20, 120, 120);
        canvas.round(area, 38.0, glyph.colour(), 255);
        let middle = (area.x + 60, area.y + 60);
        canvas.glyph(
            (Pack::ORBIT, glyph),
            middle,
            120,
            0x00FF_FFFF,
            glyph.colour(),
        );
    }
    std::fs::write(std::env::var("RD_SHEET").unwrap(), canvas.pixels()).unwrap();
}
