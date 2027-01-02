//! Asking a time server the time, as RFC 4330 describes it: one packet each way.

use std::time::Duration;

/// Seconds from 1900, which the protocol counts from, to 1970.
const ERA: u64 = 2_208_988_800;

fn stamp(bytes: &[u8]) -> Duration {
    let word = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap_or_default());
    // A clear top bit means the count has started over, in 2036.
    let mut seconds = u64::from(word(0));
    if seconds < 1 << 31 {
        seconds += 1 << 32;
    }
    let nanos = (u64::from(word(4)) * 1_000_000_000) >> 32;
    Duration::new(seconds.saturating_sub(ERA), nanos as u32)
}

/// A question. The server sends `mark` back, which shows the answer is to this one.
pub fn request(mark: u64) -> [u8; 48] {
    let mut packet = [0; 48];
    // Version 4, from a client.
    packet[0] = 0x23;
    packet[40..].copy_from_slice(&mark.to_be_bytes());
    packet
}

/// The time since 1970 as the server said it as it sent the answer, and how long it had the
/// question. `None` for what is no good answer.
pub fn answer(packet: &[u8], mark: u64) -> Option<(Duration, Duration)> {
    let header = packet.get(..48)?;
    let (unsynchronised, mode, stratum) = (header[0] >> 6 == 3, header[0] & 7, header[1]);
    let ours = header[24..32] == mark.to_be_bytes();
    if unsynchronised || mode != 4 || !(1..=15).contains(&stratum) || !ours {
        return None;
    }
    if header[40..48] == [0; 8] {
        return None;
    }
    let (received, sent) = (stamp(&header[32..40]), stamp(&header[40..48]));
    Some((sent, sent.saturating_sub(received)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(mark: u64, seconds: u32) -> [u8; 48] {
        let mut packet = [0; 48];
        (packet[0], packet[1]) = (0x24, 2);
        packet[24..32].copy_from_slice(&mark.to_be_bytes());
        packet[32..36].copy_from_slice(&seconds.to_be_bytes());
        packet[40..44].copy_from_slice(&seconds.to_be_bytes());
        packet
    }

    #[test]
    fn an_answer_to_the_question_tells_the_time() {
        let year_2027 = ERA as u32 + 1_798_761_600;
        let (time, held) = answer(&reply(7, year_2027), 7).unwrap();
        assert_eq!(time.as_secs(), 1_798_761_600);
        assert_eq!(held, Duration::ZERO);
        // After the count starts over.
        let (time, _) = answer(&reply(7, 100), 7).unwrap();
        assert_eq!(time.as_secs(), (1 << 32) + 100 - ERA);
    }

    #[test]
    fn what_is_no_answer_is_refused() {
        let good = reply(7, 3_900_000_000);
        assert!(answer(&good, 8).is_none());
        assert!(answer(&good[..47], 7).is_none());
        for (at, value) in [(0, 0xe4), (0, 0x23), (1, 0), (1, 16)] {
            let mut bad = good;
            bad[at] = value;
            assert!(answer(&bad, 7).is_none(), "{at} {value}");
        }
    }
}
