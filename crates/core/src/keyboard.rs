//! Timed reads/writes and verified layer writes on top of a `FeatureTransport`.

use crate::frame::{decode_reply, encode_read_request, encode_read_request_at, encode_write, MAX_PAYLOAD, REPORT_ID, REPORT_LEN};
use crate::layer::{Layer, LAYER_BYTES};
use crate::led::{LedBlock, LED_BYTES};
use crate::transport::{FeatureTransport, Sleeper};
use crate::Error;

pub const CMD_KEYMAP: u8 = 0x03;
pub const CMD_LED: u8 = 0x04;
pub const LAYERS: u8 = 4;
const PRE_SEND_MS: u64 = 20;
const READ_WAIT_MS: u64 = 20;
const RETRY_MS: u64 = 70;
const ATTEMPTS: usize = 3;

pub struct Keyboard<T: FeatureTransport, S: Sleeper> {
    t: T,
    s: S,
}

impl<T: FeatureTransport, S: Sleeper> Keyboard<T, S> {
    pub fn new(t: T, s: S) -> Self {
        Keyboard { t, s }
    }

    #[doc(hidden)]
    pub fn t(&self) -> &T {
        &self.t
    }
    #[doc(hidden)]
    pub fn t_mut(&mut self) -> &mut T {
        &mut self.t
    }
    #[doc(hidden)]
    pub fn s(&self) -> &S {
        &self.s
    }

    pub fn read(&mut self, cmd: u8, sub: u8, len: u16) -> Result<Vec<u8>, Error> {
        let buf = self.read_reply_raw(cmd, sub, len)?;
        decode_reply(cmd, len as usize, &buf)
    }

    /// The undecoded GetFeature reply, for diagnostics.
    pub fn read_reply_raw(&mut self, cmd: u8, sub: u8, len: u16) -> Result<Vec<u8>, Error> {
        self.t.send_feature(&encode_read_request(cmd, sub, len))?;
        self.s.sleep_ms(READ_WAIT_MS);
        let mut buf = [0u8; REPORT_LEN];
        buf[0] = REPORT_ID;
        let n = self.t.get_feature(&mut buf)?;
        Ok(buf[..n].to_vec())
    }

    /// Reads `len` bytes as several ≤512-byte packets (e.g. the macro bank).
    pub fn read_long(&mut self, cmd: u8, sub: u8, len: usize) -> Result<Vec<u8>, Error> {
        let total = len.div_ceil(MAX_PAYLOAD);
        let total_u8 = u8::try_from(total).map_err(|_| Error::PayloadTooLarge)?;
        let mut out = Vec::with_capacity(len);
        for i in 0..total {
            let size = (len - i * MAX_PAYLOAD).min(MAX_PAYLOAD);
            self.t.send_feature(&encode_read_request_at(cmd, sub, total_u8, i as u8, size as u16))?;
            self.s.sleep_ms(READ_WAIT_MS);
            let mut buf = [0u8; REPORT_LEN];
            buf[0] = REPORT_ID;
            let n = self.t.get_feature(&mut buf)?;
            out.extend(decode_reply(cmd, size, &buf[..n])?);
        }
        Ok(out)
    }

    pub fn write(&mut self, cmd: u8, sub: u8, payload: &[u8]) -> Result<(), Error> {
        for packet in encode_write(cmd, sub, payload)? {
            self.s.sleep_ms(PRE_SEND_MS);
            let mut attempt = 1;
            loop {
                match self.t.send_feature(&packet) {
                    Ok(()) => break,
                    Err(e) if attempt >= ATTEMPTS => return Err(e),
                    Err(_) => {
                        attempt += 1;
                        self.s.sleep_ms(RETRY_MS);
                    }
                }
            }
        }
        Ok(())
    }

    /// Layer read with only the end-marker check (no Esc check). For probing,
    /// never as the basis for a write.
    pub fn read_layer_raw(&mut self, layer: u8) -> Result<Layer, Error> {
        if layer >= LAYERS {
            return Err(Error::BadLayer(format!("layer {layer} does not exist (0..{})", LAYERS - 1)));
        }
        let payload = self.read(CMD_KEYMAP, layer, LAYER_BYTES as u16)?;
        Layer::parse(layer, &payload)
    }

    pub fn read_layer(&mut self, layer: u8) -> Result<Layer, Error> {
        let l = self.read_layer_raw(layer)?;
        l.check_sane()?;
        Ok(l)
    }

    pub fn read_led(&mut self) -> Result<LedBlock, Error> {
        LedBlock::parse(&self.read(CMD_LED, 0, LED_BYTES as u16)?)
    }

    /// Read → write → read back for the lighting block; restores on mismatch.
    pub fn write_led_verified(&mut self, new: &LedBlock) -> Result<(), Error> {
        let before = self.read_led()?;
        self.write(CMD_LED, 0, new.as_bytes())?;
        match self.read_led() {
            Ok(after) if after == *new => Ok(()),
            _ => {
                let restored = self.write(CMD_LED, 0, before.as_bytes()).is_ok()
                    && matches!(self.read_led(), Ok(l) if l == before);
                Err(Error::BadReply(format!(
                    "the lighting settings didn't read back as written; {}",
                    if restored { "the previous ones were restored" } else { "restoring the previous ones also failed" }
                )))
            }
        }
    }

    /// Read → write → read back. On a mismatch the previous layer is written
    /// back and `VerifyFailed` says whether that restore stuck.
    pub fn write_layer_verified(&mut self, new: &Layer) -> Result<(), Error> {
        let before = self.read_layer(new.index)?;
        self.write(CMD_KEYMAP, new.index, new.as_bytes())?;
        match self.read_layer_raw(new.index) {
            Ok(after) if after == *new => Ok(()),
            _ => {
                let restored = self.write(CMD_KEYMAP, before.index, before.as_bytes()).is_ok()
                    && matches!(self.read_layer_raw(before.index), Ok(l) if l == before);
                Err(Error::VerifyFailed { layer: new.index, restored })
            }
        }
    }
}
