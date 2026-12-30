use super::*;

const TOP: u32 = 1000;

fn tap(keyboard: &mut Keyboard, key: Key, now: Instant) -> Option<Typed> {
    let (area, _) = keys(TOP, keyboard.look())
        .find(|&(_, k)| k == key)
        .expect("the key is showing");
    let typed = keyboard.press(TOP, area.x as i32 + 1, area.y as i32 + 1, now);
    keyboard.release();
    typed
}

#[test]
fn shift_is_for_one_letter_and_twice_locks() {
    let (mut keyboard, now) = (Keyboard::default(), Instant::now());
    tap(&mut keyboard, Key::Shift, now);
    assert_eq!(
        tap(&mut keyboard, Key::Char('A'), now),
        Some(Typed::Char('A'))
    );
    assert_eq!(
        tap(&mut keyboard, Key::Char('a'), now),
        Some(Typed::Char('a'))
    );

    let later = now + 2 * DOUBLE;
    tap(&mut keyboard, Key::Shift, later);
    tap(&mut keyboard, Key::Shift, later);
    tap(&mut keyboard, Key::Char('A'), later);
    assert_eq!(
        tap(&mut keyboard, Key::Char('B'), later),
        Some(Typed::Char('B'))
    );
    tap(&mut keyboard, Key::Shift, later);
    assert_eq!(
        tap(&mut keyboard, Key::Char('b'), later),
        Some(Typed::Char('b'))
    );
}

#[test]
fn symbols_have_two_pages() {
    let (mut keyboard, now) = (Keyboard::default(), Instant::now());
    tap(&mut keyboard, Key::Layer, now);
    assert_eq!(
        tap(&mut keyboard, Key::Char('7'), now),
        Some(Typed::Char('7'))
    );
    tap(&mut keyboard, Key::Shift, now);
    assert_eq!(
        tap(&mut keyboard, Key::Char('{'), now),
        Some(Typed::Char('{'))
    );
    tap(&mut keyboard, Key::Layer, now);
    assert_eq!(
        tap(&mut keyboard, Key::Char('q'), now),
        Some(Typed::Char('q'))
    );
}

#[test]
fn delete_repeats_while_held() {
    let (mut keyboard, now) = (Keyboard::default(), Instant::now());
    let typed = keyboard.press(TOP, 650, TOP as i32 + 250, now);
    assert_eq!(typed, Some(Typed::Delete));
    assert_eq!(keyboard.repeat(now + HELD / 2), None);
    assert_eq!(keyboard.repeat(now + HELD), Some(Typed::Delete));
    assert_eq!(keyboard.repeat(now + HELD), None);
    assert_eq!(keyboard.repeat(now + HELD + AGAIN), Some(Typed::Delete));
    keyboard.release();
    assert!(!keyboard.repeating());
}

#[test]
fn every_key_is_on_the_screen_and_apart_from_the_others() {
    for symbols in [false, true] {
        for shift in [Shift::Off, Shift::Once] {
            let all: Vec<_> = keys(
                TOP,
                Look {
                    symbols,
                    shift,
                    ..Look::default()
                },
            )
            .collect();
            for (at, (a, key)) in all.iter().enumerate() {
                assert!(a.x + a.width <= screen_size().0, "{key:?}");
                assert!(a.y + a.height <= TOP + height(), "{key:?}");
                for (b, other) in &all[at + 1..] {
                    let apart = a.x + a.width <= b.x
                        || b.x + b.width <= a.x
                        || a.y + a.height <= b.y
                        || b.y + b.height <= a.y;
                    assert!(apart, "{key:?} and {other:?}");
                }
            }
        }
    }
}
