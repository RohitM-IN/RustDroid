//! Calculator: a sum is typed and worked out, multiplying and dividing first.

use rd_sdk::{App, Device, Rect, Screen, WIDTH};

const KEYS: [[&str; 4]; 5] = [
    ["C", "Del", "%", "÷"],
    ["7", "8", "9", "×"],
    ["4", "5", "6", "−"],
    ["1", "2", "3", "+"],
    ["±", "0", ".", "="],
];
const LONGEST: usize = 40;

#[derive(Clone, PartialEq, Default)]
struct Calculator {
    sum: String,
    /// `=` has been pressed: a digit starts afresh, an operator goes on from the answer.
    done: bool,
}

fn key_area(row: usize, column: usize) -> Rect {
    Rect::new(36 + column as u32 * 164, 500 + row as u32 * 168, 156, 156)
}

fn operator(c: char) -> bool {
    matches!(c, '÷' | '×' | '−' | '+')
}

/// What a sum comes to. An operator still waiting for its number is left out; `None` for one
/// that has no answer.
fn work_out(sum: &str) -> Option<f64> {
    let sum = sum.trim_end_matches(operator);
    // Terms being added up, the last still open to being multiplied or divided.
    let mut terms: Vec<f64> = Vec::new();
    let mut pending = '+';
    let mut number = String::new();
    for c in sum.chars().chain(['=']) {
        // A minus where a number is expected is its sign.
        if c.is_ascii_digit() || c == '.' || (c == '-' && number.is_empty()) {
            number.push(c);
            continue;
        }
        let (digits, percent) = match number.strip_suffix('%') {
            Some(digits) => (digits, true),
            None => (number.as_str(), false),
        };
        if c == '%' {
            number.push(c);
            continue;
        }
        let mut value: f64 = digits.parse().ok()?;
        if percent {
            value /= 100.0;
        }
        match pending {
            '×' => *terms.last_mut()? *= value,
            '÷' => *terms.last_mut()? /= value,
            '−' => terms.push(-value),
            _ => terms.push(value),
        }
        pending = c;
        number.clear();
    }
    let total: f64 = terms.iter().sum();
    total.is_finite().then_some(total)
}

/// A number as it is shown: no more figures than are exact, and no trailing noughts.
fn show(value: f64) -> String {
    if value != 0.0 && !(1e-9..1e12).contains(&value.abs()) {
        return format!("{value:.6e}");
    }
    let whole = value.abs().max(1.0).log10() as usize + 1;
    let mut text = format!("{value:.*}", 12_usize.saturating_sub(whole));
    if text.contains('.') {
        text = text.trim_end_matches('0').trim_end_matches('.').to_owned();
    }
    if text == "-0" { "0".into() } else { text }
}

impl Calculator {
    /// The number at the end of the sum, the one being typed.
    fn last(&self) -> &str {
        let after = self.sum.rfind(operator);
        after.map_or(&self.sum, |at| {
            let width = self.sum[at..].chars().next().map_or(1, char::len_utf8);
            &self.sum[at + width..]
        })
    }

    fn press(&mut self, key: &str) {
        let done = std::mem::take(&mut self.done);
        match key {
            "C" => self.sum.clear(),
            "Del" => {
                self.sum.pop();
            }
            "=" => {
                if let Some(value) = work_out(&self.sum) {
                    self.sum = show(value);
                    self.done = true;
                }
            }
            "±" => {
                let start = self.sum.len() - self.last().len();
                if self.sum[start..].starts_with('-') {
                    self.sum.remove(start);
                } else if start < self.sum.len() {
                    self.sum.insert(start, '-');
                }
            }
            _ if self.sum.chars().count() >= LONGEST => {}
            "÷" | "×" | "−" | "+" => {
                if self.sum.ends_with(operator) {
                    self.sum.pop();
                }
                if !self.sum.is_empty() {
                    self.sum.push_str(key);
                }
            }
            "%" => {
                if self.last().ends_with(|c: char| c.is_ascii_digit()) {
                    self.sum.push('%');
                }
            }
            "." if self.last().contains(['.', '%']) && !done => {}
            _ => {
                if done {
                    self.sum.clear();
                }
                if self.sum.ends_with('%') {
                    return;
                }
                if key == "." && !self.last().ends_with(|c: char| c.is_ascii_digit()) {
                    self.sum.push('0');
                }
                self.sum.push_str(key);
            }
        }
    }
}

impl App for Calculator {
    /// A mark for a finished sum, then the sum.
    fn save(&self) -> Option<Vec<u8>> {
        let mark = if self.done { '=' } else { ' ' };
        Some(format!("{mark}{}", self.sum).into_bytes())
    }

    fn restore(&mut self, saved: &[u8]) {
        let saved = String::from_utf8_lossy(saved);
        let mut characters = saved.chars();
        self.done = characters.next() == Some('=');
        self.sum = characters.take(LONGEST).collect();
    }

    fn draw(&self, screen: &mut Screen) {
        let theme = screen.theme;
        screen.title("Calculator");
        screen.card(Rect::new(36, 180, WIDTH - 72, 296));
        let fonts = screen.fonts;
        let mut right = |text: &str, y, size: f32, colour| {
            // Smaller until it fits.
            let mut size = size;
            while fonts.semibold.width(text, size) > WIDTH - 136 && size > 20.0 {
                size -= 2.0;
            }
            let x = (WIDTH - 68).saturating_sub(fonts.semibold.width(text, size));
            screen
                .canvas
                .text(&fonts.semibold, text, x, y, size, colour);
        };
        let sum = if self.sum.is_empty() { "0" } else { &self.sum };
        right(sum, 240, 72.0, theme.text);
        let answer = match work_out(&self.sum) {
            _ if self.done || !self.sum.contains(|c| operator(c) || c == '%') => String::new(),
            Some(value) => format!("= {}", show(value)),
            None => "No answer".into(),
        };
        right(&answer, 380, 44.0, theme.muted);
        for (row, keys) in KEYS.iter().enumerate() {
            for (column, key) in keys.iter().enumerate() {
                let area = key_area(row, column);
                let strong = column == 3;
                let (fill, alpha, ink) = if strong {
                    (theme.accent, 255, theme.on_accent)
                } else {
                    (theme.card, theme.card_alpha, theme.text)
                };
                screen.canvas.round(area, 48.0, fill, alpha);
                let font = &fonts.semibold;
                let x = area.x + area.width.saturating_sub(font.width(key, 48.0)) / 2;
                screen.canvas.text(font, key, x, area.y + 48, 48.0, ink);
            }
        }
    }

    /// Holding the figures copies the answer.
    fn hold(&mut self, x: i32, y: i32, device: &mut Device) -> bool {
        if !Rect::new(36, 180, WIDTH - 72, 296).contains(x, y) || self.sum.is_empty() {
            return false;
        }
        let answer = work_out(&self.sum).map_or_else(|| self.sum.clone(), show);
        if device.copy(&answer) {
            println!("[CALCULATOR] copied {answer}");
        }
        true
    }

    fn tap(&mut self, x: i32, y: i32, _device: &mut Device) {
        for (row, keys) in KEYS.iter().enumerate() {
            for (column, key) in keys.iter().enumerate() {
                if key_area(row, column).contains(x, y) {
                    self.press(key);
                    println!("[CALCULATOR] {}", self.sum);
                }
            }
        }
    }
}

fn main() {
    rd_sdk::run(Calculator::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(keys: &str) -> Calculator {
        let mut calculator = Calculator::default();
        keys.split(' ').for_each(|key| calculator.press(key));
        calculator
    }

    #[test]
    fn multiplying_and_dividing_come_first() {
        assert_eq!(typed("2 + 3 × 4 =").sum, "14");
        assert_eq!(typed("1 0 − 8 ÷ 4 =").sum, "8");
        assert_eq!(typed(". 1 + . 2 =").sum, "0.3");
        assert_eq!(typed("5 0 % × 8 =").sum, "4");
        assert_eq!(typed("3 ± × 3 =").sum, "-9");
        assert_eq!(typed("9 − 4 ± =").sum, "13");
    }

    #[test]
    fn odd_presses_leave_a_sum_that_makes_sense() {
        assert_eq!(typed("+ 2 + × 3").sum, "2×3");
        assert_eq!(typed("1 . 2 . 3").sum, "1.23");
        assert_eq!(typed("2 + 2 = 7").sum, "7");
        assert_eq!(typed("2 + 2 = + 1 =").sum, "5");
        assert_eq!(work_out("1÷0"), None);
        assert_eq!(typed("1 ÷ 0 =").sum, "1÷0");
        assert_eq!(typed("8 +").sum, "8+");
        assert_eq!(work_out("8+"), Some(8.0));
    }
}
