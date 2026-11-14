//! The 128-byte lighting/settings block (cmd 0x04). Read-only view in Plan 1.

use crate::Error;

pub const LED_BYTES: usize = 128;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LedBlock([u8; LED_BYTES]);

impl LedBlock {
    pub fn parse(bytes: &[u8]) -> Result<LedBlock, Error> {
        let b: [u8; LED_BYTES] = bytes.try_into().map_err(|_| Error::BadLedBlock)?;
        if b[126] != 0x5a || b[127] != 0xa5 {
            return Err(Error::BadLedBlock);
        }
        Ok(LedBlock(b))
    }
    /// Hardware effect id (0 = off).
    pub fn effect(&self) -> u8 {
        self.0[0x0a]
    }
    /// Sleep timeout code (2,3,4,6,8,10,20,30,40 ↔ 60…1200 s; 0 = never).
    pub fn sleep_code(&self) -> u8 {
        self.0[0x18]
    }
    /// 1 when a long knob press put the firmware in its own backlight mode.
    pub fn firmware_mode_flag(&self) -> u8 {
        self.0[0x1a]
    }
    pub fn as_bytes(&self) -> &[u8; LED_BYTES] {
        &self.0
    }
}

/// Brightness 0–9, speed 0–4, colour 0–7 (0 red … 6 white, 7 random).
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct EffectSettings {
    pub brightness: u8,
    pub speed: u8,
    pub colour: u8,
}

/// Sleep timer choices in seconds (plus "never").
pub const SLEEP_CHOICES: [u32; 9] = [60, 90, 120, 180, 240, 300, 600, 900, 1200];
const SLEEP_CODES: [u8; 9] = [2, 3, 4, 6, 8, 10, 20, 30, 40];
const SELF_DEFINE: u8 = 21;
const SLOTS_AT: usize = 0x3a;
const SLOT_COUNT: usize = 34;

/// (hardware id, name) for every effect the keyboard has.
pub fn effects() -> Vec<(u8, &'static str)> {
    vec![
        (0, "Off"),
        (1, "Fixed on"),
        (2, "Breathing"),
        (3, "Rainbow"),
        (4, "Flash away"),
        (5, "Raindrops"),
        (6, "Rainbow wheel"),
        (7, "Ripples shining"),
        (8, "Stars twinkle"),
        (9, "Shadow disappear"),
        (10, "Retro snake"),
        (11, "Neon stream"),
        (12, "Reaction"),
        (13, "Sine wave"),
        (14, "Retinue scanning"),
        (15, "Rotating windmill"),
        (16, "Colourful waterfall"),
        (17, "Blossoming"),
        (18, "Rotating storm"),
        (SELF_DEFINE, "Per-key colours"),
    ]
}

impl LedBlock {
    fn slot_offset(effect: u8) -> Option<usize> {
        let i = (effect as usize).checked_sub(1)?;
        (effect != 0 && i < SLOT_COUNT).then_some(SLOTS_AT + 2 * i)
    }

    pub fn set_effect(&mut self, id: u8) -> Result<(), Error> {
        if !effects().iter().any(|(e, _)| *e == id) {
            return Err(Error::Parse(format!("unknown lighting effect {id}")));
        }
        self.0[0x0a] = id;
        self.0[0x09] = u8::from(id == SELF_DEFINE);
        Ok(())
    }

    pub fn effect_settings(&self, effect: u8) -> Option<EffectSettings> {
        let o = Self::slot_offset(effect)?;
        Some(EffectSettings { brightness: self.0[o], speed: self.0[o + 1] >> 4, colour: self.0[o + 1] & 0x0f })
    }

    pub fn set_effect_settings(&mut self, effect: u8, s: EffectSettings) -> Result<(), Error> {
        let o = Self::slot_offset(effect).ok_or_else(|| Error::Parse(format!("effect {effect} has no settings")))?;
        self.0[o] = s.brightness.min(9);
        self.0[o + 1] = (s.speed.min(4) << 4) | s.colour.min(7);
        Ok(())
    }

    /// `None` = never sleeps.
    pub fn sleep_seconds(&self) -> Option<u32> {
        SLEEP_CODES.iter().position(|c| *c == self.sleep_code()).map(|i| SLEEP_CHOICES[i])
    }

    pub fn set_sleep_seconds(&mut self, secs: Option<u32>) -> Result<(), Error> {
        self.0[0x18] = match secs {
            None => 0,
            Some(s) => {
                let i = SLEEP_CHOICES
                    .iter()
                    .position(|c| *c == s)
                    .ok_or_else(|| Error::Parse(format!("sleep after {s} s isn't one of the keyboard's choices")))?;
                SLEEP_CODES[i]
            }
        };
        Ok(())
    }
}
