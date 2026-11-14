#![allow(dead_code)]
use keyknob_core::transport::{FeatureTransport, Sleeper};
use keyknob_core::Error;
use std::cell::Cell;
use std::collections::VecDeque;

/// Records every SetFeature and answers GetFeature from a queue.
#[derive(Default)]
pub struct MockTransport {
    pub sent: Vec<Vec<u8>>,
    pub replies: VecDeque<Vec<u8>>,
    /// Fail this many upcoming sends.
    pub fail_sends: usize,
    pub send_attempts: usize,
    /// Simulates the cable being pulled.
    pub gone: bool,
}

impl FeatureTransport for MockTransport {
    fn still_present(&mut self) -> bool {
        !self.gone
    }
    fn send_feature(&mut self, buf: &[u8]) -> Result<(), Error> {
        self.send_attempts += 1;
        if self.fail_sends > 0 {
            self.fail_sends -= 1;
            return Err(Error::Hid("mock send failure".into()));
        }
        self.sent.push(buf.to_vec());
        Ok(())
    }
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize, Error> {
        let r = self.replies.pop_front().ok_or_else(|| Error::Hid("mock: no reply queued".into()))?;
        let n = r.len().min(buf.len());
        buf[..n].copy_from_slice(&r[..n]);
        Ok(n)
    }
}

#[derive(Default)]
pub struct NoSleep {
    pub total_ms: Cell<u64>,
}

impl Sleeper for NoSleep {
    fn sleep_ms(&self, ms: u64) {
        self.total_ms.set(self.total_ms.get() + ms);
    }
}
