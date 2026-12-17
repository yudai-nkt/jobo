//! The Hardware section: what the input boundary needs of the hardware
//! (Rules 4.9, 4.11, 4.13). Its words: the scan period and the delivery
//! bound *L* (two words each, low then high, in µs), the key count, per
//! key its press and release debounce (a mode word, then a duration in
//! two words), the encoder count, per encoder its resolution and
//! whether it is reversed, and the host connection: remote wakeup (0 or
//! 1) and the report capacity (0 for unlimited).

use crate::format::{Bytecode, Section};

/// A debounce mode (Rule 4.11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Eager,
    Deferred,
}

/// One debounce setting: a mode and a duration in µs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Debounce {
    pub mode: Mode,
    pub duration: u64,
}

/// A key's debounce settings for presses and for releases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeySetting {
    pub press: Debounce,
    pub release: Debounce,
}

/// An encoder's resolution (1, 2 or 4 phase changes per detent) and
/// whether its directions are reversed (Rule 4.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncoderSetting {
    pub resolution: u8,
    pub reversed: bool,
}

/// The scan period and the delivery bound *L*, in µs (Rules 4.12, 4.13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Timing {
    pub scan_period: u64,
    pub latency: u64,
}

/// The host connection's settings (Rules 4.21, 4.22): whether a change
/// committed while the host is suspended asks it to resume, and the
/// report capacity, `None` for unlimited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HostSetting {
    pub remote_wakeup: bool,
    pub capacity: Option<u16>,
}

/// The words of the host connection.
const HOST_WORDS: u32 = 2;

/// The words of a key's settings, and of an encoder's.
const KEY_WORDS: u32 = 6;
const ENCODER_WORDS: u32 = 2;
/// Where the key count is.
const KEYS_AT: u32 = 4;

impl Bytecode<'_> {
    fn hw(&self, at: u32) -> Option<u32> {
        self.at(Section::Hardware, at)
    }

    fn hw_long(&self, at: u32) -> Option<u64> {
        Some(self.hw(at)? as u64 | (self.hw(at.checked_add(1)?)? as u64) << 32)
    }

    /// Where the encoder count is, once the section's counts agree with
    /// Info's and the section holds every entry they promise.
    fn hw_encoders_at(&self) -> Option<u32> {
        let info = self.info()?;
        let keys = self.hw(KEYS_AT)?;
        if keys != info.keys as u32 {
            return None;
        }
        let at = KEYS_AT + 1 + keys * KEY_WORDS;
        let encoders = self.hw(at)?;
        if encoders != info.encoders as u32 {
            return None;
        }
        let (_, len) = self.section(Section::Hardware);
        (len == at + 1 + encoders * ENCODER_WORDS + HOST_WORDS).then_some(at)
    }

    /// The scan period and *L*; `None` if the section is ill-formed or
    /// the scan period is 0.
    pub fn timing(&self) -> Option<Timing> {
        self.hw_encoders_at()?;
        let scan_period = self.hw_long(0)?;
        (scan_period > 0).then_some(Timing {
            scan_period,
            latency: self.hw_long(2)?,
        })
    }

    fn debounce(&self, at: u32) -> Option<Debounce> {
        let mode = match self.hw(at)? {
            0 => Mode::Eager,
            1 => Mode::Deferred,
            _ => return None,
        };
        Some(Debounce {
            mode,
            duration: self.hw_long(at + 1)?,
        })
    }

    /// Key `k`'s debounce settings.
    pub fn key_setting(&self, k: u32) -> Option<KeySetting> {
        self.hw_encoders_at()?;
        if k >= self.hw(KEYS_AT)? {
            return None;
        }
        let at = KEYS_AT + 1 + k * KEY_WORDS;
        Some(KeySetting {
            press: self.debounce(at)?,
            release: self.debounce(at + 3)?,
        })
    }

    /// Encoder `e`'s setting.
    pub fn encoder_setting(&self, e: u32) -> Option<EncoderSetting> {
        let base = self.hw_encoders_at()?;
        if e >= self.hw(base)? {
            return None;
        }
        let at = base + 1 + e * ENCODER_WORDS;
        let resolution = match self.hw(at)? {
            r @ (1 | 2 | 4) => r as u8,
            _ => return None,
        };
        let reversed = match self.hw(at + 1)? {
            0 => false,
            1 => true,
            _ => return None,
        };
        Some(EncoderSetting {
            resolution,
            reversed,
        })
    }

    /// The host connection's settings; `None` if the section is
    /// ill-formed or a word is out of range.
    pub fn host(&self) -> Option<HostSetting> {
        let base = self.hw_encoders_at()?;
        let at = base + 1 + self.hw(base)? * ENCODER_WORDS;
        let remote_wakeup = match self.hw(at)? {
            0 => false,
            1 => true,
            _ => return None,
        };
        let capacity = match self.hw(at + 1)? {
            0 => None,
            c => Some(u16::try_from(c).ok()?),
        };
        Some(HostSetting {
            remote_wakeup,
            capacity,
        })
    }
}
