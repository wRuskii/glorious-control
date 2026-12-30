//! Sends one command and waits for the mouse to confirm it.

use crate::device::{
    hid::{HidError, Transport},
    protocol::{Answer, Command, Malformed, REPORT_LEN, Reply, parse_reply},
};
use std::{fmt, thread, time::Duration};

const SENDS: usize = 3;
const READS_PER_SEND: usize = 8;

/// Pause before each read. The recorded replies were ready within 20 ms over the cable; the
/// reference implementation waits 50 ms in all.
pub const REPLY_PAUSE: Duration = Duration::from_millis(30);

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ExchangeError {
    Hid(HidError),
    Asleep,
    Refused,
    /// Sent, but no reply named the command.
    Unconfirmed,
    Malformed(Malformed),
}

impl fmt::Display for ExchangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Hid(error) => write!(f, "USB error: {error}"),
            Self::Asleep => f.write_str("the mouse is asleep or switched off; move it and try again"),
            Self::Refused => f.write_str("the mouse refused the command"),
            Self::Unconfirmed => f.write_str("the mouse did not confirm the command"),
            Self::Malformed(why) => write!(f, "invalid reply from the mouse ({why})"),
        }
    }
}

impl From<HidError> for ExchangeError {
    fn from(error: HidError) -> Self {
        Self::Hid(error)
    }
}

/// Takes at most `SENDS * READS_PER_SEND * pause`.
pub fn exchange(mouse: &mut dyn Transport, command: &Command, pause: Duration) -> Result<Answer, ExchangeError> {
    for _ in 0..SENDS {
        mouse.send(command.bytes())?;
        match wait_for_reply(mouse, command, pause)? {
            Reply::Done(answer) => return Ok(answer),
            Reply::Asleep => return Err(ExchangeError::Asleep),
            Reply::Busy | Reply::Stale => return Err(ExchangeError::Unconfirmed),
            Reply::Refused => {} // the official software sends it again
        }
    }
    Err(ExchangeError::Refused)
}

fn wait_for_reply(mouse: &mut dyn Transport, command: &Command, pause: Duration) -> Result<Reply, ExchangeError> {
    let mut last = Reply::Stale;
    for _ in 0..READS_PER_SEND {
        thread::sleep(pause);
        let mut buffer = [0; REPORT_LEN];
        let length = mouse.receive(&mut buffer)?;
        let raw = buffer.get(..length).unwrap_or(&buffer);
        last = parse_reply(raw, command).map_err(ExchangeError::Malformed)?;
        if matches!(last, Reply::Done(_) | Reply::Refused) {
            break;
        }
    }
    Ok(last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::protocol::Report;
    use std::collections::VecDeque;

    /// Gives fixed replies, one per read, and repeats the last one.
    struct Script {
        replies: VecDeque<Vec<u8>>,
        sent: usize,
    }

    impl Transport for Script {
        fn send(&mut self, _: &Report) -> Result<(), HidError> {
            self.sent += 1;
            Ok(())
        }

        fn receive(&mut self, buffer: &mut Report) -> Result<usize, HidError> {
            let reply = if self.replies.len() > 1 { self.replies.pop_front() } else { self.replies.front().cloned() };
            let reply = reply.ok_or_else(|| HidError("unplugged".into()))?;
            let length = reply.len().min(REPORT_LEN);
            buffer[..length].copy_from_slice(&reply[..length]);
            Ok(reply.len())
        }
    }

    fn reply(status: u8, id: u8) -> Vec<u8> {
        let mut reply = vec![0; REPORT_LEN];
        (reply[1], reply[6], reply[8]) = (status, id, 42);
        reply
    }

    fn run(replies: Vec<Vec<u8>>) -> (Result<Answer, ExchangeError>, usize) {
        let mut script = Script { replies: replies.into(), sent: 0 };
        let result = exchange(&mut script, &Command::battery_query(), Duration::ZERO);
        (result, script.sent)
    }

    #[test]
    fn waits_while_busy_or_stale() {
        let (result, sent) = run(vec![reply(0xA0, 0x83), reply(0xA1, 0x81), reply(0xA1, 0x83)]);
        assert_eq!(result.unwrap().battery_percent(), Some(42));
        assert_eq!(sent, 1);
    }

    #[test]
    fn sends_again_when_refused() {
        assert_eq!(run(vec![reply(0xA2, 0x83), reply(0xA1, 0x83)]).1, 2);
        assert_eq!(run(vec![reply(0xA2, 0x83)]), (Err(ExchangeError::Refused), SENDS));
    }

    #[test]
    fn gives_up_without_a_confirmation() {
        assert_eq!(run(vec![reply(0xA4, 0x83)]), (Err(ExchangeError::Asleep), 1));
        assert_eq!(run(vec![reply(0xA1, 0x81)]), (Err(ExchangeError::Unconfirmed), 1));
        assert_eq!(run(vec![reply(0xA0, 0x83)]), (Err(ExchangeError::Unconfirmed), 1));
    }

    #[test]
    fn stops_at_malformed_replies_and_usb_errors() {
        assert!(matches!(run(vec![vec![0; 3]]).0, Err(ExchangeError::Malformed(Malformed::Length(3)))));
        assert!(matches!(run(vec![vec![0; 200]]).0, Err(ExchangeError::Malformed(_))));
        assert!(matches!(run(vec![reply(0x17, 0x83)]).0, Err(ExchangeError::Malformed(Malformed::Status(0x17)))));
        assert!(matches!(run(vec![]).0, Err(ExchangeError::Hid(_))));
    }
}
