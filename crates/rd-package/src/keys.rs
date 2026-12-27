//! Developer keys, as files: 64 hex digits of secret.

use crate::SigningKey;
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::Path;

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn parse_key(text: &str) -> Option<SigningKey> {
    let text = text.trim();
    if text.len() != 64 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut seed = [0; 32];
    for (i, byte) in seed.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(SigningKey::from_bytes(&seed))
}

/// Writes a new key to `path`, and returns its public half as hex.
pub fn keygen(path: &Path) -> io::Result<String> {
    let mut seed = [0; 32];
    getrandom::fill(&mut seed).map_err(|e| io::Error::other(e.to_string()))?;
    // Losing a key loses the ability to update, so never write over one.
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    writeln!(options.open(path)?, "{}", hex(&seed))?;
    Ok(hex(SigningKey::from_bytes(&seed)
        .verifying_key()
        .as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_files_are_read_strictly() {
        let key = parse_key(&format!("{}\n", "0a".repeat(32))).unwrap();
        assert_eq!(key.to_bytes(), [10; 32]);
        for bad in ["", "0a", &"g".repeat(64), &"+1".repeat(32), &"é".repeat(32)] {
            assert!(parse_key(bad).is_none(), "{bad}");
        }
    }
}
