//! The PIN, kept only as a salted Argon2id hash, and how often one may be tried. A PIN is short,
//! so the limit on tries is what protects it; the hash is for a disk that is read.

use argon2::Argon2;
use rd_interfaces::lock::{Answer, PIN_DIGITS};
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Wrong tries allowed before each further one has to be waited for.
const FREE: u32 = 5;
/// The first wait, which doubles with each wrong try after it.
const WAIT: Duration = Duration::from_secs(30);
const LONGEST_WAIT: Duration = Duration::from_secs(60 * 60);
const SALT: usize = 16;
const HASH: usize = 32;

fn hash(pin: &str, salt: &[u8]) -> io::Result<[u8; HASH]> {
    let mut hash = [0; HASH];
    Argon2::default()
        .hash_password_into(pin.as_bytes(), salt, &mut hash)
        .map_err(|e| io::Error::other(e.to_string()))?;
    Ok(hash)
}

struct Kept {
    wrong: u32,
    salt: [u8; SALT],
    hash: [u8; HASH],
}

pub struct Pin {
    file: PathBuf,
    kept: Option<Kept>,
    /// Not before this is another tried.
    until: Option<Instant>,
}

/// How long to wait after this many wrong tries.
fn wait_after(wrong: u32) -> Option<Duration> {
    let over = wrong.checked_sub(FREE)?;
    Some(WAIT.saturating_mul(1 << over.min(16)).min(LONGEST_WAIT))
}

impl Pin {
    /// Reads what was kept. The count of wrong tries is kept too, and the wait they earned
    /// begins again, so restarting does not shorten it. A file that cannot be understood is an
    /// error: taking it for no PIN would unlock the device.
    pub fn open(file: impl Into<PathBuf>) -> io::Result<Self> {
        let file = file.into();
        let kept = match fs::read(&file) {
            Ok(bytes) => {
                let parts = bytes.split_first_chunk::<4>().and_then(|(wrong, rest)| {
                    let (salt, hash) = rest.split_first_chunk::<SALT>()?;
                    Some(Kept {
                        wrong: u32::from_le_bytes(*wrong),
                        salt: *salt,
                        hash: hash.try_into().ok()?,
                    })
                });
                Some(parts.ok_or(io::ErrorKind::InvalidData)?)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        let until = kept
            .as_ref()
            .and_then(|k| wait_after(k.wrong))
            .map(|wait| Instant::now() + wait);
        Ok(Self { file, kept, until })
    }

    pub fn set_up(&self) -> bool {
        self.kept.is_some()
    }

    fn save(&self) -> io::Result<()> {
        let Some(kept) = &self.kept else {
            return match fs::remove_file(&self.file) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            };
        };
        let temporary = self.file.with_extension("tmp");
        let mut file = fs::File::create(&temporary)?;
        file.write_all(&kept.wrong.to_le_bytes())?;
        file.write_all(&kept.salt)?;
        file.write_all(&kept.hash)?;
        file.sync_all()?;
        fs::rename(temporary, &self.file)
    }

    /// Tries `pin` at `now`. With no PIN set, anything will do.
    pub fn check(&mut self, pin: &str, now: Instant) -> io::Result<Answer> {
        if let Some(until) = self.until
            && now < until
        {
            let left = (until - now).as_secs_f32().ceil();
            return Ok(Answer::Wait(left as u32));
        }
        let Some(kept) = &mut self.kept else {
            return Ok(Answer::Done);
        };
        // Counted before it is compared, so that cutting the power cannot gain a try.
        kept.wrong = kept.wrong.saturating_add(1);
        let wrong = kept.wrong;
        let (salt, expected) = (kept.salt, kept.hash);
        self.save()?;
        if hash(pin, &salt)? != expected {
            self.until = wait_after(wrong).map(|wait| now + wait);
            return Ok(Answer::Wrong);
        }
        if let Some(kept) = &mut self.kept {
            kept.wrong = 0;
        }
        self.until = None;
        self.save()?;
        Ok(Answer::Done)
    }

    /// Replaces the PIN, if `present` is right. An empty `new` removes it.
    pub fn change(&mut self, present: &str, new: &str, now: Instant) -> io::Result<Answer> {
        let digits = new.bytes().all(|b| b.is_ascii_digit());
        if !new.is_empty() && !(digits && PIN_DIGITS.contains(&new.len())) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let answer = self.check(present, now)?;
        if answer != Answer::Done {
            return Ok(answer);
        }
        self.kept = if new.is_empty() {
            None
        } else {
            let mut salt = [0; SALT];
            getrandom::fill(&mut salt).map_err(|e| io::Error::other(e.to_string()))?;
            Some(Kept {
                wrong: 0,
                salt,
                hash: hash(new, &salt)?,
            })
        };
        self.save()?;
        Ok(Answer::Done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pin_is_checked_and_wrong_tries_are_held_back() {
        let file = std::env::temp_dir().join(format!("rd-pin-{}", std::process::id()));
        let _ = fs::remove_file(&file);
        let now = Instant::now();
        let mut pin = Pin::open(&file).unwrap();
        assert!(!pin.set_up());
        assert!(pin.change("", "12a4", now).is_err());
        assert!(pin.change("", "123", now).is_err());
        assert_eq!(pin.change("", "2468", now).unwrap(), Answer::Done);
        assert!(!fs::read(&file).unwrap().windows(4).any(|w| w == b"2468"));

        for _ in 0..FREE {
            assert_eq!(pin.check("0000", now).unwrap(), Answer::Wrong);
        }
        assert_eq!(pin.check("2468", now).unwrap(), Answer::Wait(30));
        // Restarting keeps both the PIN and the wait.
        let mut pin = Pin::open(&file).unwrap();
        assert!(matches!(
            pin.check("2468", Instant::now()).unwrap(),
            Answer::Wait(_)
        ));
        let later = now + WAIT * 2;
        assert_eq!(pin.check("2468", later).unwrap(), Answer::Done);
        assert_eq!(pin.change("1111", "", later).unwrap(), Answer::Wrong);
        assert_eq!(pin.change("2468", "", later).unwrap(), Answer::Done);
        assert!(!pin.set_up() && !file.exists());

        fs::write(&file, b"damaged").unwrap();
        assert!(Pin::open(&file).is_err());
        fs::remove_file(file).unwrap();
    }
}
