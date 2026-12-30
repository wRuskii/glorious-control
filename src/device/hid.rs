//! Access to the mouse through the operating system's HID driver.

use crate::device::{
    detection::{self, Identity, Link},
    protocol::{REPORT_LEN, Report},
};
use hidapi::{DeviceInfo, HidApi, HidDevice};
use std::{ffi::CString, fmt};

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HidError(pub String);

impl fmt::Display for HidError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<hidapi::HidError> for HidError {
    fn from(error: hidapi::HidError) -> Self {
        Self(error.to_string())
    }
}

/// An open mouse.
pub trait Transport {
    fn send(&mut self, report: &Report) -> Result<(), HidError>;

    /// Reads the last reply into `buffer` and returns how many bytes the device gave.
    fn receive(&mut self, buffer: &mut Report) -> Result<usize, HidError>;
}

/// Finds and opens the mouse. [`HidBackend`] is the real one, [`crate::device::mock`] the
/// one for tests and `--demo`.
pub trait Backend {
    /// Looks for the mouse again. The cable wins when both ways are present.
    fn scan(&mut self) -> Result<Option<Link>, HidError>;

    /// Opens the mouse found by the last scan.
    fn open(&mut self) -> Result<Box<dyn Transport>, HidError>;
}

/// The device is opened for each operation and closed right after, so no handle is kept.
#[derive(Default)]
pub struct HidBackend {
    api: Option<HidApi>,
    path: Option<CString>,
}

impl Backend for HidBackend {
    fn scan(&mut self) -> Result<Option<Link>, HidError> {
        let api = match &mut self.api {
            Some(api) => {
                api.reset_devices()?;
                api.add_devices(detection::VENDOR_ID, 0)?;
                api
            }
            // The first call lists the devices already.
            none => none.insert(HidApi::new()?),
        };
        let found = api
            .device_list()
            .filter_map(|device| Some((detection::control_link(identity(device))?, device.path())))
            .min_by_key(|(link, _)| *link != Link::Wired);
        self.path = found.map(|(_, path)| path.to_owned());
        Ok(found.map(|(link, _)| link))
    }

    fn open(&mut self) -> Result<Box<dyn Transport>, HidError> {
        match (&self.api, &self.path) {
            (Some(api), Some(path)) => Ok(Box::new(api.open_path(path)?)),
            _ => Err(HidError("the mouse is not connected".into())),
        }
    }
}

fn identity(device: &DeviceInfo) -> Identity {
    Identity {
        vendor_id: device.vendor_id(),
        product_id: device.product_id(),
        interface: device.interface_number(),
        usage_page: device.usage_page(),
    }
}

impl Transport for HidDevice {
    fn send(&mut self, report: &Report) -> Result<(), HidError> {
        Ok(self.send_feature_report(report)?)
    }

    fn receive(&mut self, buffer: &mut Report) -> Result<usize, HidError> {
        *buffer = [0; REPORT_LEN];
        Ok(self.get_feature_report(buffer)?.min(REPORT_LEN))
    }
}
