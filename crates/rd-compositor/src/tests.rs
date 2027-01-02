//! Tests of window stacking, input routing and limits.

use super::*;
use rd_hal::InputEvent;
use rd_interfaces::ids;
use rd_interfaces::window::Phase;
use rd_interfaces::window::Typed;

const A: Owner = Owner {
    pid: 1,
    uid: 10_000,
};
const B: Owner = Owner {
    pid: 2,
    uid: 10_001,
};

fn window(manager: &mut Manager, owner: Owner, x: u32) -> u32 {
    let at = Placement {
        x,
        y: 0,
        width: 60,
        height: 100,
    };
    let id = manager.create(owner, at).unwrap();
    manager
        .commit(owner, id, area(0, 0, 60, 100), vec![0; 60 * 100 * 4])
        .unwrap();
    id
}

fn area(x: u32, y: u32, width: u32, height: u32) -> Placement {
    Placement {
        x,
        y,
        width,
        height,
    }
}

fn click(manager: &mut Manager, x: u32) {
    let x = (x * u32::from(u16::MAX) / 99) as u16;
    manager.input(InputEvent::Pointer { x, y: 0 });
    for value in [1, 0] {
        manager.input(InputEvent::Key {
            code: BUTTON,
            value,
        });
    }
}

fn drain(manager: &mut Manager, owner: Owner) -> Vec<Event> {
    manager.take_events(owner)
}

fn key(manager: &mut Manager) {
    manager.input(InputEvent::Key { code: 30, value: 1 });
}

#[test]
fn clicks_and_keys_reach_only_the_topmost_and_focused_surface() {
    let mut m = Manager::new(100, 100, 0);
    let a = window(&mut m, A, 0);
    let b = window(&mut m, B, 40);

    // In the overlap, the later surface is on top.
    click(&mut m, 50);
    assert!(drain(&mut m, A).is_empty());
    assert_eq!(drain(&mut m, B).len(), 3);

    // Clicking the other raises it, so the overlap is now its.
    click(&mut m, 10);
    click(&mut m, 50);
    let to_a = drain(&mut m, A);
    assert_eq!(
        to_a[0],
        Event::Focus {
            surface: a,
            focused: true
        }
    );
    let press = Event::Button {
        surface: a,
        x: 50,
        y: 0,
        pressed: true,
    };
    assert!(to_a.contains(&press));
    assert_eq!(
        drain(&mut m, B),
        [Event::Focus {
            surface: b,
            focused: false
        }]
    );

    key(&mut m);
    assert_eq!(drain(&mut m, A).len(), 1);
    assert!(drain(&mut m, B).is_empty());
}

#[test]
fn surfaces_belong_to_their_creator_and_die_with_it() {
    let mut m = Manager::new(100, 100, 0);
    let a = window(&mut m, A, 0);
    let all = area(0, 0, 60, 100);
    assert!(m.commit(B, a, all, vec![0; 60 * 100 * 4]).is_err());
    assert!(m.destroy(B, a).is_err());
    assert!(m.commit(A, a, all, vec![0; 4]).is_err());
    assert!(m.commit(A, a, area(59, 0, 2, 1), vec![0; 8]).is_err());

    click(&mut m, 10);
    assert!(m.retain_clients(|owner| owner != A));
    assert!(m.frame().layers.is_empty());
    key(&mut m);
    assert!(drain(&mut m, A).is_empty());
}

#[test]
fn sizes_and_counts_are_limited() {
    let mut m = Manager::new(100, 100, 0);
    let at = |width| Placement {
        x: 0,
        y: 0,
        width,
        height: 1,
    };
    assert!(m.create(A, at(101)).is_err());
    assert!(m.create(A, at(0)).is_err());
    for _ in 0..SURFACES_PER_APP {
        m.create(A, at(1)).unwrap();
    }
    assert!(m.create(A, at(1)).is_err());
    assert!(m.create(B, at(1)).is_ok());
}

#[test]
fn the_home_surface_stays_at_the_bottom() {
    let mut m = Manager::new(100, 100, 0).with_home(B.uid);
    let a = window(&mut m, A, 0);
    // Created later, and then clicked: still beneath.
    window(&mut m, B, 40);
    click(&mut m, 90);
    drain(&mut m, B);
    click(&mut m, 50);
    assert!(
        drain(&mut m, B)
            .iter()
            .all(|e| matches!(e, Event::Focus { .. }))
    );
    assert!(drain(&mut m, A).contains(&Event::Focus {
        surface: a,
        focused: true
    }));
}

#[test]
fn only_changed_areas_are_damaged() {
    let mut m = Manager::new(100, 100, 0);
    let a = window(&mut m, A, 10);
    m.frame();
    assert!(m.frame().damage.is_empty());

    m.commit(A, a, area(5, 6, 2, 1), vec![9; 8]).unwrap();
    let frame = m.frame();
    assert_eq!(frame.damage, [area(15, 6, 2, 1)]);
    let row = (6 * 60 + 5) * 4;
    assert_eq!(
        frame.layers[0].pixels[row..row + 9],
        [9, 9, 9, 9, 9, 9, 9, 9, 0]
    );

    m.destroy(A, a).unwrap();
    assert_eq!(m.frame().damage, [area(10, 0, 60, 100)]);
}

#[test]
fn dragging_reports_positions_and_bounds_the_backlog() {
    let mut m = Manager::new(100, 100, 0);
    let a = window(&mut m, A, 0);
    let to = |x: u32| InputEvent::Pointer {
        x: (x * u32::from(u16::MAX) / 99) as u16,
        y: 0,
    };
    m.input(to(10));
    m.input(InputEvent::Key {
        code: BUTTON,
        value: 1,
    });
    drain(&mut m, A);
    let motion = |x| Event::Motion {
        surface: a,
        x,
        y: 0,
    };
    m.input(to(20));
    m.input(to(80));
    assert_eq!(drain(&mut m, A), [motion(20), motion(80)]);

    for x in 0..50 {
        m.input(to(x));
    }
    let waiting = drain(&mut m, A);
    assert_eq!(waiting.len(), BACKLOG);
    assert_eq!(waiting.last(), Some(&motion(49)));
}

#[test]
fn applications_cannot_take_every_surface() {
    let mut m = Manager::new(100, 100, 0);
    let one = area(0, 0, 1, 1);
    let app = |n: u32| Owner {
        pid: 1,
        uid: ids::FIRST_APP + n,
    };
    for n in 0..APP_SURFACES as u32 {
        m.create(app(n), one).unwrap();
    }
    assert!(m.create(app(99), one).is_err());
    let system = Owner {
        pid: 2,
        uid: ids::SETTINGS,
    };
    assert!(m.create(system, one).is_ok());
}

#[test]
fn only_the_foreground_application_is_seen_and_the_bar_stays_on_top() {
    let system = |uid| Owner { pid: 9, uid };
    let bar = system(ids::BAR);
    let mut m = Manager::new(100, 100, 0).with_bar(ids::BAR).with_apps();
    let low = window(&mut m, bar, 0);
    let a = window(&mut m, A, 0);
    window(&mut m, B, 0);
    assert_eq!(m.frame().layers.len(), 1);

    assert!(m.set_foreground(Some(A.uid)));
    assert_eq!(m.frame().layers.len(), 2);
    assert_eq!(
        drain(&mut m, A),
        [Event::Visible {
            surface: a,
            visible: true
        }]
    );
    // The bar was created first, and still gets the click.
    click(&mut m, 10);
    assert!(drain(&mut m, A).is_empty());
    assert!(
        drain(&mut m, bar)
            .iter()
            .any(|e| matches!(e, Event::Button { surface, .. } if *surface == low))
    );

    assert!(m.set_foreground(None));
    assert_eq!(m.frame().layers.len(), 1);
}

#[test]
fn only_the_dialog_is_blended() {
    let dialog = Owner {
        pid: 9,
        uid: ids::DIALOG,
    };
    let mut m = Manager::new(100, 100, 0).with_dialog(ids::DIALOG);
    window(&mut m, dialog, 0);
    window(&mut m, A, 0);
    let blended: Vec<_> = m.frame().layers.iter().map(|l| l.blend).collect();
    assert_eq!(blended, [false, true]);
}

#[test]
fn only_what_the_bar_shows_narrower_than_the_screen_is_blended() {
    let bar = Owner {
        pid: 9,
        uid: ids::BAR,
    };
    // A window is 60 wide: narrow on the first screen, the whole width of the second.
    for (screen, expected) in [(100, true), (60, false)] {
        let mut m = Manager::new(screen, 100, 0).with_bar(ids::BAR);
        window(&mut m, bar, 0);
        assert_eq!(m.frame().layers[0].blend, expected);
    }
}

#[test]
fn the_dialog_covers_the_application_that_asked() {
    let dialog = Owner {
        pid: 9,
        uid: ids::DIALOG,
    };
    let mut m = Manager::new(100, 100, 0)
        .with_dialog(ids::DIALOG)
        .with_apps();
    let asking = window(&mut m, dialog, 0);
    window(&mut m, A, 0);
    m.set_foreground(Some(A.uid));
    drain(&mut m, A);
    click(&mut m, 10);
    assert!(drain(&mut m, A).is_empty());
    assert!(
        drain(&mut m, dialog)
            .iter()
            .any(|e| matches!(e, Event::Button { surface, .. } if *surface == asking))
    );
}

#[test]
fn home_and_bar_are_reported_once_they_have_drawn() {
    let mut m = Manager::new(100, 100, 0).with_home(A.uid).with_bar(B.uid);
    let at = area(0, 0, 100, 100);
    let home = m.create(A, at).unwrap();
    assert_eq!(m.drawn(), (false, false, false));
    m.commit(A, home, at, vec![0; 100 * 100 * 4]).unwrap();
    assert_eq!(m.drawn(), (true, false, false));
    window(&mut m, B, 0);
    assert_eq!(m.drawn(), (true, true, false));
}

#[test]
fn a_swipe_in_from_a_side_goes_back_and_a_tap_there_is_still_a_tap() {
    let mut m = Manager::new(200, 100, 0).with_back_gesture();
    let id = m.create(A, area(0, 0, 200, 100)).unwrap();
    m.commit(A, id, area(0, 0, 200, 100), vec![0; 200 * 100 * 4])
        .unwrap();
    let at = |m: &mut Manager, x: u32| {
        let x = (x * u32::from(u16::MAX) / 199) as u16;
        m.input(InputEvent::Pointer { x, y: 0 });
    };
    let button = |m: &mut Manager, value| {
        m.input(InputEvent::Key {
            code: BUTTON,
            value,
        });
    };
    let presses = |events: &[Event]| {
        let pressed = |e: &&Event| matches!(e, Event::Button { .. });
        events.iter().filter(pressed).count()
    };

    at(&mut m, 2);
    button(&mut m, 1);
    at(&mut m, 120);
    button(&mut m, 0);
    let swiped = drain(&mut m, A);
    assert!(swiped.contains(&Event::Back { surface: id }));
    assert_eq!(presses(&swiped), 0);

    at(&mut m, 197);
    button(&mut m, 1);
    button(&mut m, 0);
    let tapped = drain(&mut m, A);
    assert_eq!(presses(&tapped), 2);
    assert!(!tapped.contains(&Event::Back { surface: id }));
}

fn touch(manager: &mut Manager, finger: u8, x: u32, phase: Phase) {
    let x = (x * u32::from(u16::MAX) / 99) as u16;
    manager.input(InputEvent::Touch {
        finger,
        x,
        y: 0,
        phase,
    });
}

#[test]
fn a_second_finger_belongs_to_the_window_of_the_first() {
    let mut m = Manager::new(100, 100, 0);
    let a = window(&mut m, A, 0);
    let _b = window(&mut m, B, 60);
    touch(&mut m, 0, 10, Phase::Down);
    drain(&mut m, A);
    touch(&mut m, 1, 80, Phase::Down);
    // The first lifts before the second.
    touch(&mut m, 0, 10, Phase::Up);
    touch(&mut m, 1, 70, Phase::Move);
    touch(&mut m, 1, 70, Phase::Up);
    let finger = |x, phase| Event::Finger {
        surface: a,
        finger: 1,
        x,
        y: 0,
        phase,
    };
    let release = Event::Button {
        surface: a,
        x: 10,
        y: 0,
        pressed: false,
    };
    assert_eq!(
        drain(&mut m, A),
        [
            finger(80, Phase::Down),
            release,
            finger(70, Phase::Move),
            finger(70, Phase::Up)
        ]
    );
    assert!(drain(&mut m, B).is_empty());
    assert_eq!(m.frame().pointer, None);
}

#[test]
fn applications_grow_into_place_and_shrink_away() {
    let mut m = Manager::new(100, 100, 0).with_apps().with_transitions();
    let _a = window(&mut m, A, 0);
    assert!(!m.animating());
    m.set_foreground(Some(A.uid));
    let opening = m.frame().layers[0].effect.unwrap();
    assert_eq!((opening.opacity, opening.scale), (0, 860));
    m.step(1.0);
    assert!(!m.animating());
    assert_eq!(m.frame().layers[0].effect, None);
    // Still drawn while it leaves.
    m.set_foreground(None);
    m.step(0.1);
    assert!(m.frame().layers[0].effect.unwrap().scale < 1000);
    m.step(1.0);
    assert!(m.frame().layers.is_empty());
}

#[test]
fn the_lock_screen_covers_the_bar_and_takes_the_keyboard() {
    let system = |uid| Owner { pid: 9, uid };
    let lock = system(ids::LOCK);
    let mut m = Manager::new(100, 100, 0)
        .with_bar(ids::BAR)
        .with_lock(ids::LOCK);
    let covering = window(&mut m, lock, 0);
    window(&mut m, system(ids::BAR), 0);
    assert_eq!(m.surface_at(0, 0), Some(covering));
    assert_eq!(m.focus, Some(covering));
}

#[test]
fn the_keyboard_is_up_while_asked_for_and_leaves_the_focus_alone() {
    let keys = Owner {
        pid: 9,
        uid: ids::KEYBOARD,
    };
    let mut m = Manager::new(100, 200, 0).with_keyboard(ids::KEYBOARD);
    let a = window(&mut m, A, 0);
    let board = window(&mut m, keys, 0);
    assert_eq!(m.frame().layers.len(), 1);
    assert!(m.typing(B, a, Some(Keys::Text)).is_err());
    m.typing(A, a, Some(Keys::Text)).unwrap();
    assert_eq!(m.frame().layers.len(), 2);
    drain(&mut m, A);
    assert!(m.type_key(A, Typed::Enter).is_err());
    m.type_key(keys, Typed::Enter).unwrap();
    let typed = Typed::Enter;
    assert_eq!(drain(&mut m, A), [Event::Typed { surface: a, typed }]);
    m.typing(A, a, None).unwrap();
    assert_eq!(m.frame().layers.len(), 1);
    assert_ne!(m.focus, Some(board));
}

#[test]
fn only_what_is_in_use_reaches_the_clipboard() {
    let mut m = Manager::new(100, 100, 0);
    let a = window(&mut m, A, 0);
    window(&mut m, B, 0);
    m.focus_on(Some(a));
    assert!(m.copy(B, "no").is_err());
    m.copy(A, "yes").unwrap();
    m.copy(A, "").unwrap();
    assert!(m.paste(B).is_err());
    assert_eq!(m.paste(A).unwrap(), Some("yes".into()));
}

#[test]
fn only_the_application_on_screen_goes_over_the_lock_screen_and_alone_is_touched() {
    let system = |uid| Owner { pid: 9, uid };
    let mut m = Manager::new(100, 100, 0).with_apps().with_lock(ids::LOCK);
    let ringing = window(&mut m, A, 0);
    let covering = window(&mut m, system(ids::LOCK), 0);
    // Not on screen, so not let over.
    assert!(!m.set_over_lock(Some(A.uid)));
    m.set_foreground(Some(A.uid));
    assert_eq!(m.surface_at(0, 0), Some(covering));
    assert!(m.set_over_lock(Some(A.uid)));
    assert_eq!(m.surface_at(0, 0), Some(ringing));
    assert!(m.set_over_lock(None));
    assert_eq!(m.surface_at(0, 0), Some(covering));
    m.set_over_lock(Some(A.uid));
    m.set_foreground(None);
    assert_eq!(m.surface_at(0, 0), Some(covering));
}

#[test]
fn volume_keys_go_to_the_bar_and_to_no_application() {
    let mut m = Manager::new(100, 100, 0).with_bar(B.uid);
    let app = window(&mut m, A, 0);
    let bar = window(&mut m, B, 40);
    click(&mut m, 10);
    drain(&mut m, A);
    drain(&mut m, B);
    for (code, value) in [(VOLUME_UP, 1), (VOLUME_UP, 0), (VOLUME_DOWN, 2)] {
        m.input(InputEvent::Key { code, value });
    }
    assert_eq!(drain(&mut m, A), []);
    let heard = |up| Event::Volume { surface: bar, up };
    assert_eq!(drain(&mut m, B), [heard(true), heard(false)]);
    assert_ne!(app, bar);
}

#[test]
fn a_dimmed_screen_is_redrawn_and_never_black() {
    let mut m = Manager::new(100, 100, 0);
    m.frame();
    assert!(!m.set_brightness(100));
    assert!(m.set_brightness(0));
    let frame = m.frame();
    assert_eq!((frame.dim, frame.damage.len()), (215, 1));
    assert!(m.set_brightness(50));
    assert_eq!(m.frame().dim, 108);
}

#[test]
fn an_application_opens_from_the_icon_pressed_and_follows_a_finger_home() {
    let home = Owner {
        pid: 9,
        uid: ids::LAUNCHER,
    };
    let mut m = Manager::new(100, 100, 0)
        .with_home(ids::LAUNCHER)
        .with_apps()
        .with_transitions();
    window(&mut m, home, 0);
    let _a = window(&mut m, A, 0);
    m.input(InputEvent::Pointer { x: 0, y: 0 });
    m.button(true);
    m.button(false);
    m.set_foreground(Some(A.uid));
    let opening = m.frame().layers[1].effect.unwrap();
    // The window's centre is at 30, 50, and it starts where the finger was.
    assert_eq!(
        (opening.scale, opening.right, opening.down),
        (160, -30, -50)
    );
    m.step(1.0);

    assert!(m.lift(50));
    let lifted = m.frame().layers[1].effect.unwrap();
    assert_eq!((lifted.scale, lifted.down, lifted.opacity), (700, -25, 255));
    m.set_foreground(None);
    // It shrinks away from there, and back to the icon.
    assert_eq!(m.frame().layers[1].effect.unwrap().scale, 700);
    m.step(1.0);
    assert_eq!(m.frame().layers.len(), 1);
    assert!(!m.lift(10));
}
