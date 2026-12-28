//! Fingers and keys, passed on to the page in front.

use super::{Engine, PAGE};
use servo::{
    DevicePoint, DeviceVector2D, InputEvent, Key, KeyState, KeyboardEvent, MouseButton,
    MouseButtonAction, MouseButtonEvent, MouseMoveEvent, NamedKey, Scroll, WebViewPoint,
    WebViewVector,
};

impl Engine {
    /// A tap on the page, `x` and `y` from its top left corner.
    pub fn tap(&mut self, x: i32, y: i32) {
        let point = WebViewPoint::Device(DevicePoint::new(x as f32, y as f32));
        let webview = &self.tab().webview;
        webview.notify_input_event(InputEvent::MouseMove(MouseMoveEvent::new(point)));
        for action in [MouseButtonAction::Down, MouseButtonAction::Up] {
            webview.notify_input_event(InputEvent::MouseButton(MouseButtonEvent::new(
                action,
                MouseButton::Primary,
                point,
            )));
        }
    }

    /// A finger moved `dy` pixels down the page.
    pub fn scroll(&mut self, dy: i32) {
        let by = WebViewVector::Device(DeviceVector2D::new(0.0, -dy as f32));
        let at = DevicePoint::new(PAGE.0 as f32 / 2.0, PAGE.1 as f32 / 2.0);
        self.tab()
            .webview
            .notify_scroll_event(Scroll::Delta(by), WebViewPoint::Device(at));
    }

    fn press(&self, key: Key) {
        for state in [KeyState::Down, KeyState::Up] {
            let event = KeyboardEvent::from_state_and_key(state, key.clone());
            self.tab()
                .webview
                .notify_input_event(InputEvent::Keyboard(event));
        }
    }

    /// Types into the field of the page.
    pub fn character(&mut self, c: char) {
        self.press(Key::Character(c.to_string()));
    }

    pub fn delete(&mut self) {
        self.press(Key::Named(NamedKey::Backspace));
    }

    pub fn enter(&mut self) {
        self.press(Key::Named(NamedKey::Enter));
    }

    /// Stops typing into the page.
    pub fn leave_field(&mut self) {
        self.tab().events.field.borrow_mut().take();
    }
}
