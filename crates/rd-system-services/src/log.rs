//! The log service's: what may reach the console.

use crate::MAX_VALUE;

/// Makes a message safe to print on one console line.
pub fn sanitize(message: &str) -> String {
    message
        .chars()
        .take(MAX_VALUE)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_messages_cannot_forge_lines() {
        assert_eq!(sanitize("a\n[READY]\x1b"), "a [READY] ");
    }
}
