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
