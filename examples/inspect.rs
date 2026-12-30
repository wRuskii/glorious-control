//! Looks at the real mouse without changing anything in it:
//!
//! 1. Lists its HID collections.
//! 2. Asks for battery and firmware, the only two things it is known to answer.
//! 3. Listens for a while to its vendor-defined input reports and prints them.
//!
//! The third step is for research: those reports are not documented. Press the DPI button,
//! change the on-board slot or plug the cable while it listens.
//!
//! Usage: `cargo run --example inspect [seconds]`

use glorious_control::device::{
    connection::{REPLY_PAUSE, exchange},
    detection::{Identity, VENDOR_ID, control_link},
    protocol::Command,
};
use hidapi::{HidApi, HidDevice, HidError};
use std::time::{Duration, Instant};

/// Vendor-defined input collections on interface 1.
const EVENT_USAGE_PAGES: [u16; 2] = [0xFFA0, 0xFFFF];

fn main() -> Result<(), HidError> {
    let seconds = std::env::args().nth(1).and_then(|seconds| seconds.parse().ok()).unwrap_or(30);
    let api = HidApi::new()?;
    let mut listening: Vec<(u16, HidDevice)> = Vec::new();

    for device in api.device_list().filter(|device| device.vendor_id() == VENDOR_ID) {
        let (interface, usage_page) = (device.interface_number(), device.usage_page());
        println!("{:04X} interface {interface} usage {usage_page:04X}:{:04X}", device.product_id(), device.usage());
        let id = Identity { vendor_id: device.vendor_id(), product_id: device.product_id(), interface, usage_page };
        if let Some(link) = control_link(id) {
            let mut mouse = device.open_device(&api)?;
            for command in [Command::battery_query(), Command::firmware_query(link)] {
                println!("  {command:?}\n  -> {:?}", exchange(&mut mouse, &command, REPLY_PAUSE));
            }
        } else if interface == 1 && EVENT_USAGE_PAGES.contains(&usage_page) {
            match device.open_device(&api) {
                Ok(device) => listening.push((usage_page, device)),
                Err(error) => println!("  cannot listen: {error}"),
            }
        }
    }

    println!("\nListening to {} collections for {seconds} s", listening.len());
    let start = Instant::now();
    while !listening.is_empty() && start.elapsed() < Duration::from_secs(seconds) {
        for (usage_page, device) in &listening {
            let mut report = [0; 64];
            let length = device.read_timeout(&mut report, 50)?;
            if length > 0 {
                println!("{:8.3} s  {usage_page:04X}  {:02X?}", start.elapsed().as_secs_f32(), &report[..length]);
            }
        }
    }
    Ok(())
}
