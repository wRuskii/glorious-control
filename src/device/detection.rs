//! Tells the mouse apart from every other HID device on the computer.

pub const VENDOR_ID: u16 = 0x258A;

/// The vendor-defined collection that takes commands.
const CONTROL_INTERFACE: i32 = 2;
const CONTROL_USAGE_PAGE: u16 = 0xFFFF;

/// How the mouse is reached. Each way has its own USB product id.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Link {
    Wired,
    Wireless,
}

impl Link {
    pub const fn product_id(self) -> u16 {
        match self {
            Self::Wired => 0x2012,
            Self::Wireless => 0x2023,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Wired => "USB cable",
            Self::Wireless => "2.4 GHz receiver",
        }
    }
}

/// What identifies one HID collection.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Identity {
    pub vendor_id: u16,
    pub product_id: u16,
    pub interface: i32,
    pub usage_page: u16,
}

/// `Some` only for the control collection of a Model D Wireless. All four fields have to
/// match: vendor id 258A is shared by unrelated products, and other devices have an
/// interface 2 as well.
pub fn control_link(id: Identity) -> Option<Link> {
    if id.vendor_id != VENDOR_ID || id.interface != CONTROL_INTERFACE || id.usage_page != CONTROL_USAGE_PAGE {
        return None;
    }
    [Link::Wired, Link::Wireless].into_iter().find(|link| link.product_id() == id.product_id)
}

/// Whether a Windows device path belongs to the mouse, in any of its interfaces.
pub fn is_mouse_path(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    [Link::Wired, Link::Wireless]
        .into_iter()
        .any(|link| path.contains(&format!("vid_{VENDOR_ID:04x}&pid_{:04x}", link.product_id())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(vendor_id: u16, product_id: u16, interface: i32, usage_page: u16) -> Identity {
        Identity { vendor_id, product_id, interface, usage_page }
    }

    /// Collections seen on a real computer.
    #[test]
    fn only_the_control_collection_matches() {
        assert_eq!(control_link(id(0x258A, 0x2012, 2, 0xFFFF)), Some(Link::Wired));
        assert_eq!(control_link(id(0x258A, 0x2023, 2, 0xFFFF)), Some(Link::Wireless));
        for other in [
            id(0x258A, 0x2012, 0, 0x0001),
            id(0x258A, 0x2012, 1, 0x000C),
            id(0x258A, 0x2012, 1, 0xFFFF),
            id(0x258A, 0x0033, 2, 0xFFFF), // the wired Model D speaks another protocol
            id(0x3434, 0x0281, 2, 0x000C), // a keyboard
            id(0x03F0, 0x089D, 3, 0xFFC0),
        ] {
            assert_eq!(control_link(other), None, "{other:?}");
        }
    }

    #[test]
    fn device_paths() {
        assert!(is_mouse_path(
            r"\\?\HID#VID_258A&PID_2012&MI_02#8&1517b7e5&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}"
        ));
        assert!(is_mouse_path(r"\\?\hid#vid_258a&pid_2023&mi_00#7&1&0&0000#{4d1e55b2}"));
        assert!(!is_mouse_path(r"\\?\HID#VID_3434&PID_0281&MI_02#8&0&0&0000#{4d1e55b2}"));
        assert!(!is_mouse_path(r"\\?\HID#VID_258A&PID_0033&MI_01#8&0&0&0000#{4d1e55b2}"));
        assert!(!is_mouse_path(""));
    }
}
