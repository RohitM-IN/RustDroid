//! Breaking text into lines.

/// The lines `text` takes in `width`, broken between words where there are any.
pub fn wrap(text: &str, width: u32, measure: impl Fn(&str) -> u32) -> Vec<String> {
    let mut lines = Vec::new();
    for written in text.split('\n') {
        let mut line = String::new();
        for c in written.chars() {
            line.push(c);
            if measure(&line) > width && line.chars().count() > 1 {
                // Back to the last space, or else just before this character.
                let at = match line.rfind(' ') {
                    Some(space) if space > 0 && c != ' ' => space + 1,
                    _ => line.len() - c.len_utf8(),
                };
                let rest = line.split_off(at);
                lines.push(std::mem::replace(&mut line, rest));
            }
        }
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_break_between_words_or_else_anywhere() {
        let count = |line: &str| line.chars().count() as u32;
        assert_eq!(wrap("one two three", 8, count), ["one two ", "three"]);
        assert_eq!(
            wrap("abcdefgh\n\ni", 3, count),
            ["abc", "def", "gh", "", "i"]
        );
        assert_eq!(wrap("", 3, count), [""]);
    }
}
