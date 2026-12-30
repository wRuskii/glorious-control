//! What the application needs from the operating system besides HID: a tray icon,
//! notifications, device events, file dialogs and a single running copy.

pub mod icon;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(not(windows))]
compile_error!("Only Windows is supported for now. The library half builds elsewhere: cargo build --lib");

/// Something that happened outside the window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    OpenWindow,
    Quit,
    /// The mouse was plugged in or out, or the computer woke up.
    DeviceChanged,
    /// The device thread has news.
    DeviceState,
    /// Windows is about to end the session. There is no time for anything but saving.
    SessionEnding,
}
