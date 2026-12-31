//! The choices about alarms and the timer: what they are, and what a tap does to them.

use crate::alarms::TONES;

/// How long ringing goes on, unanswered: what each is called, and the seconds.
pub(super) const DURATIONS: [(&str, u32); 3] =
    [("1 minute", 60), ("5 minutes", 300), ("10 minutes", 600)];
pub(super) const WEEK_STARTS: [&str; 2] = ["Monday", "Sunday"];
/// The quietest the alarm can be made, in percent: it is never silent.
const QUIETEST: u32 = 10;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Settings {
    /// What a new alarm sounds like, by its place in [`TONES`].
    pub(super) tone: usize,
    /// By its place in [`DURATIONS`].
    pub(super) duration: usize,
    /// Percent of the device's volume.
    pub(super) volume: u32,
    /// An alarm begins quietly.
    pub(super) gradual: bool,
    pub(super) sunday: bool,
    pub(super) timer_tone: usize,
    pub(super) timer_gradual: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            tone: 0,
            duration: 0,
            volume: 100,
            gradual: false,
            sunday: false,
            timer_tone: 0,
            timer_gradual: false,
        }
    }
}

/// The rows of the page that open.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Choice {
    Tone,
    Duration,
    Week,
    TimerTone,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Change {
    Open(Choice),
    Tone(usize),
    Duration(usize),
    /// In thousandths, as a slider gives it.
    Volume(u32),
    Gradual,
    Week(usize),
    TimerTone(usize),
    TimerGradual,
}

impl Settings {
    pub(super) fn change(&mut self, change: Change) {
        match change {
            Change::Open(_) => {}
            Change::Tone(tone) => self.tone = tone,
            Change::Duration(duration) => self.duration = duration,
            Change::Volume(done) => {
                self.volume = QUIETEST + done.min(1000) * (100 - QUIETEST) / 1000;
            }
            Change::Gradual => self.gradual = !self.gradual,
            Change::Week(day) => self.sunday = day == 1,
            Change::TimerTone(tone) => self.timer_tone = tone,
            Change::TimerGradual => self.timer_gradual = !self.timer_gradual,
        }
    }

    /// How far along its slider the volume is, in thousandths.
    pub(super) fn slid(&self) -> u32 {
        (self.volume - QUIETEST) * 1000 / (100 - QUIETEST)
    }

    pub(super) fn write(&self) -> String {
        format!(
            "{} {} {} {} {} {} {}",
            self.tone,
            self.duration,
            self.volume,
            u8::from(self.gradual),
            u8::from(self.sunday),
            self.timer_tone,
            u8::from(self.timer_gradual),
        )
    }

    /// What [`Settings::write`] wrote; the usual ones if it is not that.
    pub(super) fn read(line: &str) -> Self {
        let numbers: Vec<u32> = line.split(' ').filter_map(|w| w.parse().ok()).collect();
        let [
            tone,
            duration,
            volume,
            gradual,
            sunday,
            timer_tone,
            timer_gradual,
        ] = numbers[..]
        else {
            return Self::default();
        };
        let tone_of = |n: u32| (n as usize).min(TONES.len() - 1);
        Self {
            tone: tone_of(tone),
            duration: (duration as usize).min(DURATIONS.len() - 1),
            volume: volume.clamp(QUIETEST, 100),
            gradual: gradual == 1,
            sunday: sunday == 1,
            timer_tone: tone_of(timer_tone),
            timer_gradual: timer_gradual == 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_read_as_written_and_the_volume_never_silent() {
        let mut settings = Settings::default();
        settings.change(Change::Volume(0));
        assert_eq!((settings.volume, settings.slid()), (QUIETEST, 0));
        settings.change(Change::Duration(2));
        settings.change(Change::Week(1));
        assert_eq!(Settings::read(&settings.write()), settings);
        assert_eq!(Settings::read(""), Settings::default());
    }
}
