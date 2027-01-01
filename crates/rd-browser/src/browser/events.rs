//! What taps, keys and the passing of time do to the browser.

use super::{Browser, Mode};
use crate::address;
use crate::ui::{self, chrome::Control, menu, start, tabs};
use rd_sdk::{App, Device, Screen, Typed};
use std::time::Duration;

/// The longest address that can be typed.
const LONGEST: usize = 200;

impl Browser {
    fn tap_start_page(&mut self, x: i32, y: i32) {
        match start::hit(x, y, self.history.sites()) {
            Some(start::Choice::Search) => self.type_address(),
            Some(start::Choice::Open(url)) => self.go(&url),
            None => self.mode = Mode::Page,
        }
    }

    /// A tap while the three dots' list is down: a row of it, or anywhere else to put it away.
    fn tap_menu(&mut self, x: i32, y: i32, device: &mut Device) {
        let item = menu::hit(x, y, self);
        self.mode = if self.mode == Mode::TabsMenu {
            Mode::Tabs
        } else {
            Mode::Page
        };
        let (Some(item), Some(engine)) = (item, self.engine.clone()) else {
            return;
        };
        match item {
            menu::Item::NewTab => engine.borrow_mut().open(),
            menu::Item::Reload => engine.borrow_mut().reload(),
            menu::Item::CopyLink => {
                if device.copy(&self.view.url) {
                    println!("[BROWSER] link copied");
                }
            }
            menu::Item::ClearRecent => self.history.clear(),
            menu::Item::CloseAll => {
                engine.borrow_mut().close_all();
                self.mode = Mode::Page;
            }
        }
    }

    fn tap_tab_list(&mut self, x: i32, y: i32) {
        if menu::DOTS.contains(x, y) {
            self.mode = Mode::TabsMenu;
            println!("[BROWSER] menu");
            return;
        }
        let Some(engine) = self.engine.clone() else {
            return;
        };
        let mut engine = engine.borrow_mut();
        match tabs::hit(x, y, self.view.tabs) {
            Some(tabs::Choice::Close(at)) => {
                engine.close(at);
                self.view = engine.spin();
            }
            Some(tabs::Choice::Show(at)) => {
                engine.choose(at);
                self.mode = Mode::Page;
            }
            Some(tabs::Choice::New) => {
                engine.open();
                self.mode = Mode::Page;
            }
            None => {}
        }
    }

    fn tap_control(&mut self, control: Control) {
        let Some(engine) = self.engine.clone() else {
            return;
        };
        match control {
            Control::Back => engine.borrow_mut().back(),
            Control::Forward => engine.borrow_mut().forward(),
            Control::Home => {
                self.mode = Mode::Page;
                engine.borrow_mut().load(address::home());
            }
            Control::Tabs => self.show_tabs(),
            // While typing, the whole of the address is the field.
            Control::Reload | Control::Address | Control::Menu if self.mode == Mode::Typing => {}
            Control::Menu => {
                self.mode = Mode::Menu;
                println!("[BROWSER] menu");
            }
            Control::Reload => engine.borrow_mut().reload(),
            Control::Address => self.type_address(),
        }
    }
}

impl App for Browser {
    fn draw(&self, screen: &mut Screen) {
        ui::draw(self, screen);
    }

    fn tap(&mut self, x: i32, y: i32, device: &mut Device) {
        if self.engine.is_none() {
            return;
        }
        if matches!(self.mode, Mode::Menu | Mode::TabsMenu) {
            self.tap_menu(x, y, device);
        } else if self.mode == Mode::Tabs {
            self.tap_tab_list(x, y);
        } else if let Some(control) = ui::chrome::hit(x, y) {
            self.tap_control(control);
        } else if ui::in_page(y) {
            if self.at_start() {
                self.tap_start_page(x, y);
            } else if let Some(engine) = &self.engine {
                self.mode = Mode::Page;
                engine.borrow_mut().tap(x, y - ui::TOP as i32);
            }
        }
    }

    fn drag(&mut self, dy: i32) {
        if self.mode == Mode::Page
            && !self.at_start()
            && let Some(engine) = &self.engine
        {
            engine.borrow_mut().scroll(dy);
        }
    }

    fn back(&mut self) -> bool {
        if self.mode == Mode::TabsMenu {
            self.mode = Mode::Tabs;
            return true;
        }
        if self.mode != Mode::Page {
            self.mode = Mode::Page;
            return true;
        }
        if let Some(engine) = &self.engine
            && self.view.back
        {
            engine.borrow_mut().back();
            return true;
        }
        false
    }

    fn keyboard(&self) -> bool {
        self.mode == Mode::Typing || (self.mode == Mode::Page && self.view.field)
    }

    fn typed(&mut self, typed: Typed, _device: &mut Device) {
        if self.mode == Mode::Typing {
            match typed {
                Typed::Char(c) if self.typed.len() < LONGEST => self.typed.push(c),
                Typed::Delete => {
                    self.typed.pop();
                }
                Typed::Enter => {
                    let to = std::mem::take(&mut self.typed);
                    self.go(&to);
                }
                _ => {}
            }
        } else if let Some(engine) = &self.engine {
            let mut engine = engine.borrow_mut();
            match typed {
                Typed::Char(c) => engine.character(c),
                Typed::Delete => engine.delete(),
                Typed::Enter => {
                    engine.enter();
                    engine.leave_field();
                }
                _ => {}
            }
        }
    }

    fn copy(&self) -> Option<String> {
        (self.mode == Mode::Typing).then(|| self.typed.clone())
    }

    /// Servo only works when asked to.
    fn every(&self) -> Option<Duration> {
        Some(Duration::from_millis(16))
    }

    fn update(&mut self, _device: &mut Device) {
        let Some(engine) = &self.engine else { return };
        let view = engine.borrow_mut().spin();
        let changed = (view.loading, &view.url, &view.title)
            != (self.view.loading, &self.view.url, &self.view.title);
        if changed && !view.loading && address::is_web(&view.url) {
            self.history.visit(&view.title, &view.url);
        }
        self.view = view;
    }

    fn visibility(&mut self, visible: bool, _device: &mut Device) {
        if visible {
            self.start_engine();
        }
    }
}
