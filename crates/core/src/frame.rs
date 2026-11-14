//! Wired (USB-C) packet framing: feature report 0x06, 520 bytes.
//!
//! `[0]=0x06 [1]=cmd [2]=sub [3]=0 [4]=total [5]=index [6..8]=len u16 LE [8..]=payload`

use crate::Error;

pub const REPORT_ID: u8 = 0x06;
pub const REPORT_LEN: usize = 520;
pub const MAX_PAYLOAD: usize = 512;
const HEADER: usize = 8;

fn header(buf: &mut [u8; REPORT_LEN], cmd: u8, sub: u8, total: u8, index: u8, len: u16) {
    buf[0] = REPORT_ID;
    buf[1] = cmd;
    buf[2] = sub;
    buf[3] = 0;
    buf[4] = total;
    buf[5] = index;
    buf[6..8].copy_from_slice(&len.to_le_bytes());
}

/// Splits `payload` into ≤512-byte write packets.
pub fn encode_write(cmd: u8, sub: u8, payload: &[u8]) -> Result<Vec<[u8; REPORT_LEN]>, Error> {
    if payload.is_empty() {
        return Err(Error::EmptyPayload);
    }
    let chunks: Vec<&[u8]> = payload.chunks(MAX_PAYLOAD).collect();
    let total = u8::try_from(chunks.len()).map_err(|_| Error::PayloadTooLarge)?;
    Ok(chunks
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let mut buf = [0u8; REPORT_LEN];
            header(&mut buf, cmd, sub, total, i as u8, c.len() as u16);
            buf[HEADER..HEADER + c.len()].copy_from_slice(c);
            buf
        })
        .collect())
}

/// Header-only read request (`cmd | 0x80`). The length field must carry how
/// many bytes we want back; with 0 the board answers with an empty echo.
pub fn encode_read_request(cmd: u8, sub: u8, len: u16) -> [u8; REPORT_LEN] {
    let mut buf = [0u8; REPORT_LEN];
    header(&mut buf, cmd | 0x80, sub, 1, 0, len);
    buf
}

/// One packet of a multi-packet read (`total` packets, this is `index`).
pub fn encode_read_request_at(cmd: u8, sub: u8, total: u8, index: u8, len: u16) -> [u8; REPORT_LEN] {
    let mut buf = [0u8; REPORT_LEN];
    header(&mut buf, cmd | 0x80, sub, total, index, len);
    buf
}

/// Validates a GetFeature reply for `cmd` and returns the `len` payload bytes
/// we asked for (taken from byte 8, as the vendor driver does).
pub fn decode_reply(cmd: u8, len: usize, buf: &[u8]) -> Result<Vec<u8>, Error> {
    if buf.len() < HEADER {
        return Err(Error::BadReply(format!("only {} bytes", buf.len())));
    }
    if buf[0] != REPORT_ID {
        return Err(Error::BadReply(format!("report id {:#04x}", buf[0])));
    }
    if buf[1] & 0x7f != cmd & 0x7f {
        return Err(Error::BadReply(format!(
            "answered command {:#04x}, expected {:#04x}",
            buf[1] & 0x7f,
            cmd & 0x7f
        )));
    }
    if len > MAX_PAYLOAD {
        return Err(Error::BadReply(format!("asked for {len} bytes, max {MAX_PAYLOAD}")));
    }
    if HEADER + len > buf.len() {
        return Err(Error::BadReply(format!("short reply: {} bytes for a {len}-byte read", buf.len())));
    }
    Ok(buf[HEADER..HEADER + len].to_vec())
}
