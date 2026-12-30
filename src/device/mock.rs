//! A pretend mouse for the tests and for `--demo`. It never touches USB.

use crate::device::{
    detection::Link,
    hid::{Backend, HidError, Transport},
    protocol::{REPORT_LEN, Report},
};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Debug)]
pub struct MockState {
    pub link: Option<Link>,
    pub percent: u8,
    pub asleep: bool,
    /// Answers this command id with "refused".
    pub refuse: Option<u8>,
    /// Every setting received, in order. Queries are left out.
    pub written: Vec<Report>,
    pub scans: usize,
    pub battery_queries: usize,
}

/// Clones share the same pretend mouse, so a test can keep one and change the state.
#[derive(Clone, Debug)]
pub struct MockMouse(Arc<Mutex<MockState>>);

impl MockMouse {
    pub fn new(link: Option<Link>, percent: u8) -> Self {
        Self(Arc::new(Mutex::new(MockState {
            link,
            percent,
            asleep: false,
            refuse: None,
            written: Vec::new(),
            scans: 0,
            battery_queries: 0,
        })))
    }

    pub fn state(&self) -> MutexGuard<'_, MockState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Backend for MockMouse {
    fn scan(&mut self) -> Result<Option<Link>, HidError> {
        let mut state = self.state();
        state.scans += 1;
        Ok(state.link)
    }

    fn open(&mut self) -> Result<Box<dyn Transport>, HidError> {
        match self.state().link {
            Some(_) => Ok(Box::new(MockConnection { mouse: self.clone(), reply: [0; REPORT_LEN] })),
            None => Err(HidError("the mouse is not connected".into())),
        }
    }
}

struct MockConnection {
    mouse: MockMouse,
    reply: Report,
}

impl Transport for MockConnection {
    fn send(&mut self, report: &Report) -> Result<(), HidError> {
        let mut state = self.mouse.state();
        if state.link.is_none() {
            return Err(HidError("unplugged".into()));
        }
        self.reply = *report;
        let id = report[6];
        self.reply[1] = match () {
            () if state.asleep => 0xA4,
            () if state.refuse == Some(id) => 0xA2,
            () => 0xA1,
        };
        match id {
            0x83 => {
                state.battery_queries += 1;
                self.reply[8] = state.percent;
            }
            0x81 => self.reply[7..11].copy_from_slice(&[0, 3, 8, 1]),
            _ if self.reply[1] == 0xA1 => state.written.push(*report),
            _ => {}
        }
        Ok(())
    }

    fn receive(&mut self, buffer: &mut Report) -> Result<usize, HidError> {
        *buffer = self.reply;
        Ok(REPORT_LEN)
    }
}
