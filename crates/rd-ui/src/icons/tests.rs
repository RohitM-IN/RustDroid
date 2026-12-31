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

#[test]
fn an_application_gets_the_packs_drawing_of_the_name_it_asks_for() {
    let pack = |id: &str, radius: u32| {
        let mut text = format!("name = \"{id}\"\nauthor = \"x\"\n[icons.symbols]\n");
        for name in crate::icons::REQUIRED {
            text.push_str(&format!("{name} = [{{ dot = [0, 0, 20] }}]\n"));
        }
        text.push_str(&format!("mail = [{{ dot = [0, 0, {radius}] }}]\n"));
        Pack::add(id, &text).unwrap()
    };
    let (one, other) = (pack("one", 9), pack("two", 11));
    let mail = AppIcon::of("com.example.post", "mail");
    // Each pack's own, whichever application asks.
    assert_eq!(mail.shapes(one), one.own("mail"));
    assert_eq!(mail.shapes(other), other.own("mail"));
    assert_ne!(mail.shapes(one), mail.shapes(other));
    // A pack without it leaves the initial.
    assert_eq!(mail.shapes(Pack::ORBIT), None);
}

#[test]
fn an_applications_own_icon_gives_way_to_the_packs() {
    let apps = std::env::temp_dir().join(format!("rd-ui-apps-{}", std::process::id()));
    let assets = apps.join("com.example.post").join("assets");
    std::fs::create_dir_all(&assets).unwrap();
    std::fs::write(assets.join("icon.rdicon"), "shapes = [{ dot = [0, 0, 7] }]").unwrap();
    let mut text = String::from("name = \"Mail\"\nauthor = \"x\"\n[icons.symbols]\n");
    for name in crate::icons::REQUIRED {
        text.push_str(&format!("{name} = [{{ dot = [0, 0, 20] }}]\n"));
    }
    text.push_str("mail = [{ dot = [0, 0, 9] }]\n");
    let pack = Pack::add("with-mail", &text).unwrap();
    let of = |icon: &str| AppIcon::installed(&apps, "com.example.post", icon);
    let own = of("").own.unwrap().0;
    // The pack's drawing of the name it asks for, when it has one.
    assert_eq!(of("mail").shapes(pack), pack.own("mail"));
    assert_eq!(of("music").shapes(pack), pack.own("music"));
    // Otherwise its own, even before the system's symbol.
    assert_eq!(of("mail").shapes(Pack::ORBIT), Some(own));
    assert_eq!(of("music").shapes(Pack::ORBIT), Some(own));
    assert_eq!(of("").shapes(pack), Some(own));
    assert_eq!(of("mail"), of("mail"));
    assert_eq!(AppIcon::installed(&apps, "com.example.other", "").own, None);
    assert!(crate::icons::check_app_icon("shapes = []").is_err());
    assert!(crate::icons::check_app_icon("shapes = [{ run = 1 }]").is_err());
    std::fs::remove_dir_all(apps).unwrap();
}
