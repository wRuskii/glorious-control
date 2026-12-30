//! Framing of the vendor protocol: 65-byte HID feature reports on interface 2.
//!
//! | Byte | Command             | Reply                    |
//! |------|---------------------|--------------------------|
//! | 0    | report id, always 0 | 0                        |
//! | 1    | 0                   | status                   |
//! | 3    | target              | echo                     |
//! | 4    | payload length      | echo                     |
//! | 5, 6 | group, command id   | echo                     |
//! | 7..  | payload             | answer (queries)         |
//!
//! The layout comes from korkje/mxw (MIT, (c) 2023 Ola Næss Kaldestad). The replies to both
//! queries were checked on a real Model D Wireless. This module only builds and checks bytes.

use crate::device::detection::Link;
use std::fmt;

pub const REPORT_LEN: usize = 65;
pub type Report = [u8; REPORT_LEN];

const HEADER_LEN: usize = 7;
const MAX_PAYLOAD: usize = REPORT_LEN - HEADER_LEN;

const TARGET_RECEIVER: u8 = 0x00;
const TARGET_MOUSE: u8 = 0x02;

const STATUS_BUSY: u8 = 0xA0;
const STATUS_DONE: u8 = 0xA1;
const STATUS_REFUSED: u8 = 0xA2;
const STATUS_ASLEEP: u8 = 0xA4;

/// A packet ready to be sent. Only this crate's feature modules can create one, and they do
/// it from validated settings.
#[derive(Clone, PartialEq, Eq)]
pub struct Command(Report);

impl Command {
    /// The payload size is checked against the report size at compile time.
    pub(crate) fn new<const N: usize>(group: u8, id: u8, payload: [u8; N]) -> Self {
        const { assert!(N <= MAX_PAYLOAD) };
        let mut report = [0; REPORT_LEN];
        report[3] = TARGET_MOUSE;
        report[4] = N as u8;
        report[5] = group;
        report[6] = id;
        report[HEADER_LEN..HEADER_LEN + N].copy_from_slice(&payload);
        Self(report)
    }

    /// Some official packets declare a length that is not the length of what they carry.
    /// They are reproduced as they are.
    pub(crate) fn declaring(mut self, length: u8) -> Self {
        self.0[4] = length;
        self
    }

    pub fn battery_query() -> Self {
        Self::new(0, 0x83, [0, 0])
    }

    /// Over the air this asks the receiver, and over the cable the mouse itself.
    pub fn firmware_query(link: Link) -> Self {
        let mut command = Self::new(0, 0x81, [0, 0, 0]);
        command.0[3] = match link {
            Link::Wired => TARGET_MOUSE,
            Link::Wireless => TARGET_RECEIVER,
        };
        command
    }

    pub fn bytes(&self) -> &Report {
        &self.0
    }

    fn is_echoed_by(&self, reply: &Report) -> bool {
        reply[5..7] == self.0[5..7]
    }
}

impl fmt::Debug for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let used = self.0.iter().rposition(|&b| b != 0).map_or(0, |last| last + 1);
        write!(f, "Command({:02X?})", &self.0[..used])
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reply {
    Done(Answer),
    /// A finished reply, but to some earlier command.
    Stale,
    Busy,
    /// The receiver answers, the mouse does not: it is asleep or switched off.
    Asleep,
    Refused,
}

/// A reply that does not follow the protocol. Its contents are never used.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Malformed {
    Length(usize),
    ReportId(u8),
    Status(u8),
}

impl fmt::Display for Malformed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Length(n) => write!(f, "reply of {n} bytes instead of {REPORT_LEN}"),
            Self::ReportId(id) => write!(f, "unexpected report id {id:#04x}"),
            Self::Status(status) => write!(f, "unknown status {status:#04x}"),
        }
    }
}

pub fn parse_reply(raw: &[u8], command: &Command) -> Result<Reply, Malformed> {
    let report: &Report = raw.try_into().map_err(|_| Malformed::Length(raw.len()))?;
    if report[0] != 0 {
        return Err(Malformed::ReportId(report[0]));
    }
    match report[1] {
        STATUS_DONE if command.is_echoed_by(report) => Ok(Reply::Done(Answer(*report))),
        STATUS_DONE => Ok(Reply::Stale),
        STATUS_BUSY => Ok(Reply::Busy),
        STATUS_ASLEEP => Ok(Reply::Asleep),
        STATUS_REFUSED => Ok(Reply::Refused),
        status => Err(Malformed::Status(status)),
    }
}

/// A finished reply that names the command it answers.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Answer(Report);

impl Answer {
    /// `None` if the value is not a percentage. An empty battery is shown as 1 %, like the
    /// official software does.
    pub fn battery_percent(&self) -> Option<u8> {
        let percent = self.0[8];
        (percent <= 100).then(|| percent.max(1))
    }

    pub fn firmware(&self) -> Firmware {
        Firmware([self.0[7], self.0[8], self.0[9], self.0[10]])
    }
}

impl fmt::Debug for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Answer({:02X?})", &self.0[..16])
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Firmware([u8; 4]);

impl fmt::Display for Firmware {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c, d] = self.0;
        write!(f, "{a}.{b}.{c}.{d}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Replies recorded from a real Model D Wireless.
    const BATTERY_WIRED: [u8; 13] = [0, 0xA1, 0, 2, 2, 0, 0x83, 0, 0x64, 0, 0, 0, 0];
    const BATTERY_WIRELESS: [u8; 13] = [0, 0xA1, 0, 2, 2, 0, 0x83, 0, 0x1F, 0, 0, 0, 0];
    const FIRMWARE_WIRED: [u8; 13] = [0, 0xA1, 0, 2, 3, 0, 0x81, 0, 3, 8, 1, 0x20, 0x12];

    fn report(start: &[u8]) -> Report {
        let mut report = [0; REPORT_LEN];
        report[..start.len()].copy_from_slice(start);
        report
    }

    fn answer(start: &[u8], command: &Command) -> Answer {
        match parse_reply(&report(start), command) {
            Ok(Reply::Done(answer)) => answer,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn queries_match_the_reference() {
        assert_eq!(*Command::battery_query().bytes(), report(&[0, 0, 0, 2, 2, 0, 0x83]));
        assert_eq!(*Command::firmware_query(Link::Wired).bytes(), report(&[0, 0, 0, 2, 3, 0, 0x81]));
        assert_eq!(*Command::firmware_query(Link::Wireless).bytes(), report(&[0, 0, 0, 0, 3, 0, 0x81]));
    }

    #[test]
    fn recorded_replies_are_understood() {
        let battery = Command::battery_query();
        assert_eq!(answer(&BATTERY_WIRED, &battery).battery_percent(), Some(100));
        assert_eq!(answer(&BATTERY_WIRELESS, &battery).battery_percent(), Some(31));
        let firmware = answer(&FIRMWARE_WIRED, &Command::firmware_query(Link::Wired)).firmware();
        assert_eq!(firmware.to_string(), "0.3.8.1");
    }

    #[test]
    fn an_answer_to_another_command_is_stale() {
        assert_eq!(parse_reply(&report(&FIRMWARE_WIRED), &Command::battery_query()), Ok(Reply::Stale));
    }

    #[test]
    fn malformed_replies_are_rejected() {
        let command = Command::battery_query();
        assert_eq!(parse_reply(&[], &command), Err(Malformed::Length(0)));
        assert_eq!(parse_reply(&[0; 64], &command), Err(Malformed::Length(64)));
        assert_eq!(parse_reply(&[0; 66], &command), Err(Malformed::Length(66)));
        assert_eq!(parse_reply(&report(&[7, 0xA1]), &command), Err(Malformed::ReportId(7)));
        for status in (0..=0xFF).filter(|s| ![0xA0, 0xA1, 0xA2, 0xA4].contains(s)) {
            assert_eq!(parse_reply(&report(&[0, status]), &command), Err(Malformed::Status(status)));
        }
    }

    #[test]
    fn an_impossible_percentage_is_not_a_reading() {
        let with = |percent| answer(&[0, 0xA1, 0, 2, 2, 0, 0x83, 0, percent], &Command::battery_query());
        assert_eq!(with(0).battery_percent(), Some(1));
        assert_eq!(with(100).battery_percent(), Some(100));
        assert_eq!(with(101).battery_percent(), None);
        assert_eq!(with(255).battery_percent(), None);
    }
}
