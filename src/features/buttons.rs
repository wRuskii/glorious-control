//! What each button does.

use crate::{
    device::{capabilities::KEY_USAGE_MAX, protocol::Command},
    features::{Invalid, Slot},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    Left,
    Right,
    Middle,
    Forward,
    Back,
    Dpi,
    ScrollUp,
    ScrollDown,
}

impl Button {
    pub const ALL: [Self; 8] =
        [Self::Left, Self::Right, Self::Middle, Self::Forward, Self::Back, Self::Dpi, Self::ScrollUp, Self::ScrollDown];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Left => "Left button",
            Self::Right => "Right button",
            Self::Middle => "Wheel click",
            Self::Forward => "Side, front",
            Self::Back => "Side, back",
            Self::Dpi => "DPI button",
            Self::ScrollUp => "Wheel up",
            Self::ScrollDown => "Wheel down",
        }
    }

    const fn id(self) -> u8 {
        match self {
            Self::Left => 1,
            Self::Right => 2,
            Self::Middle => 3,
            Self::Back => 4,
            Self::Forward => 5,
            Self::ScrollUp => 16,
            Self::ScrollDown => 17,
            Self::Dpi => 20,
        }
    }
}

/// Declares a set of functions with their labels and the bytes that select them.
macro_rules! functions {
    ($name:ident { $($variant:ident = $label:literal => $bytes:expr,)* }) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($variant),* }

        impl $name {
            pub const ALL: &[Self] = &[$(Self::$variant),*];

            pub const fn label(self) -> &'static str {
                match self { $(Self::$variant => $label),* }
            }

            const fn bytes(self) -> [u8; 4] {
                match self { $(Self::$variant => $bytes),* }
            }
        }
    };
}

functions!(MouseFunction {
    Left = "Left click" => [1, 1, 1, 0],
    Right = "Right click" => [1, 1, 2, 0],
    Middle = "Middle click" => [1, 1, 3, 0],
    Back = "Back" => [1, 1, 4, 0],
    Forward = "Forward" => [1, 1, 5, 0],
    ScrollUp = "Scroll up" => [1, 1, 16, 0],
    ScrollDown = "Scroll down" => [1, 1, 17, 0],
    NextSlot = "Next on-board slot" => [8, 1, 4, 0],
    PreviousSlot = "Previous on-board slot" => [8, 1, 3, 0],
    ShowBattery = "Show battery on the mouse" => [12, 1, 1, 0],
});

functions!(DpiFunction {
    CycleUp = "Next stage (cycles)" => [7, 1, 6, 0],
    CycleDown = "Previous stage (cycles)" => [7, 1, 7, 0],
    Up = "Stage up" => [7, 1, 1, 0],
    Down = "Stage down" => [7, 1, 2, 0],
});

functions!(MediaFunction {
    PlayPause = "Play / pause" => [5, 2, 0, 0xCD],
    Next = "Next track" => [5, 2, 0, 0xB5],
    Previous = "Previous track" => [5, 2, 0, 0xB6],
    Stop = "Stop" => [5, 2, 0, 0xB7],
    Mute = "Mute" => [5, 2, 0, 0xE2],
    VolumeUp = "Volume up" => [5, 2, 0, 0xE9],
    VolumeDown = "Volume down" => [5, 2, 0, 0xEA],
    Player = "Open media player" => [5, 2, 1, 0x83],
});

/// Modifier bits as in a HID keyboard report, with the names used in files and on screen.
pub const MODIFIERS: [(u8, &str); 4] = [(0x01, "Ctrl"), (0x02, "Shift"), (0x04, "Alt"), (0x08, "Win")];

/// A key with its modifiers. Either can be missing, but not both.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyStroke {
    /// HID usage, 0 for modifiers alone.
    pub usage: u8,
    #[serde(default)]
    pub modifiers: u8,
}

impl KeyStroke {
    pub fn label(self) -> String {
        let modifiers = MODIFIERS.iter().filter(|(bit, _)| self.modifiers & bit != 0).map(|(_, name)| *name);
        let parts: Vec<_> = modifiers.chain(key_name(self.usage)).collect();
        parts.join(" + ")
    }

    fn validate(self) -> Result<(), Invalid> {
        let known_modifiers = MODIFIERS.iter().fold(0, |all, (bit, _)| all | bit);
        let valid_key = self.usage == 0 || (self.usage <= KEY_USAGE_MAX && key_name(self.usage).is_some());
        if !valid_key || self.modifiers & !known_modifiers != 0 {
            return Err(Invalid(format!("the mouse cannot send key {} with modifiers {}", self.usage, self.modifiers)));
        }
        if self.usage == 0 && self.modifiers == 0 {
            return Err(Invalid("a button has an empty key".into()));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Mouse(MouseFunction),
    Key(KeyStroke),
    Media(MediaFunction),
    Dpi(DpiFunction),
    Disabled,
}

impl Action {
    fn bytes(self) -> [u8; 4] {
        match self {
            Self::Mouse(function) => function.bytes(),
            Self::Key(key) => [4, 2, key.modifiers, key.usage],
            Self::Media(function) => function.bytes(),
            Self::Dpi(function) => function.bytes(),
            Self::Disabled => [0; 4],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ButtonMap {
    pub left: Action,
    pub right: Action,
    pub middle: Action,
    pub forward: Action,
    pub back: Action,
    pub dpi: Action,
    pub scroll_up: Action,
    pub scroll_down: Action,
}

/// The factory mapping.
impl Default for ButtonMap {
    fn default() -> Self {
        Self {
            left: Action::Mouse(MouseFunction::Left),
            right: Action::Mouse(MouseFunction::Right),
            middle: Action::Mouse(MouseFunction::Middle),
            forward: Action::Mouse(MouseFunction::Forward),
            back: Action::Mouse(MouseFunction::Back),
            dpi: Action::Dpi(DpiFunction::CycleUp),
            scroll_up: Action::Mouse(MouseFunction::ScrollUp),
            scroll_down: Action::Mouse(MouseFunction::ScrollDown),
        }
    }
}

impl ButtonMap {
    pub fn get(&self, button: Button) -> Action {
        match button {
            Button::Left => self.left,
            Button::Right => self.right,
            Button::Middle => self.middle,
            Button::Forward => self.forward,
            Button::Back => self.back,
            Button::Dpi => self.dpi,
            Button::ScrollUp => self.scroll_up,
            Button::ScrollDown => self.scroll_down,
        }
    }

    pub fn get_mut(&mut self, button: Button) -> &mut Action {
        match button {
            Button::Left => &mut self.left,
            Button::Right => &mut self.right,
            Button::Middle => &mut self.middle,
            Button::Forward => &mut self.forward,
            Button::Back => &mut self.back,
            Button::Dpi => &mut self.dpi,
            Button::ScrollUp => &mut self.scroll_up,
            Button::ScrollDown => &mut self.scroll_down,
        }
    }

    pub fn validate(&self) -> Result<(), Invalid> {
        for button in Button::ALL {
            if let Action::Key(key) = self.get(button) {
                key.validate()?;
            }
        }
        // Without a left click there would be no way to undo the change with this mouse.
        let on_wheel = |button| matches!(button, Button::ScrollUp | Button::ScrollDown);
        let left_click = Action::Mouse(MouseFunction::Left);
        if Button::ALL.into_iter().any(|button| !on_wheel(button) && self.get(button) == left_click) {
            Ok(())
        } else {
            Err(Invalid("one button has to stay as left click".into()))
        }
    }

    pub fn commands(&self, slot: Slot) -> Result<Vec<Command>, Invalid> {
        self.validate()?;
        let bind = |button: Button| {
            let [a, b, c, d] = self.get(button).bytes();
            Command::new(3, 0x00, [slot.number(), button.id(), 0, a, b, c, d, 0, 0])
        };
        // Left click goes last: if the mouse disconnects halfway, it is the one left as it was.
        Ok(Button::ALL.into_iter().rev().map(bind).collect())
    }
}

/// Keys the mouse can send, by HID usage. Names follow the US layout, because the mouse sends
/// positions and Windows turns them into characters.
#[rustfmt::skip]
pub const KEYS: &[(u8, &str)] = &[
    (0x04, "A"), (0x05, "B"), (0x06, "C"), (0x07, "D"), (0x08, "E"), (0x09, "F"), (0x0A, "G"),
    (0x0B, "H"), (0x0C, "I"), (0x0D, "J"), (0x0E, "K"), (0x0F, "L"), (0x10, "M"), (0x11, "N"),
    (0x12, "O"), (0x13, "P"), (0x14, "Q"), (0x15, "R"), (0x16, "S"), (0x17, "T"), (0x18, "U"),
    (0x19, "V"), (0x1A, "W"), (0x1B, "X"), (0x1C, "Y"), (0x1D, "Z"),
    (0x1E, "1"), (0x1F, "2"), (0x20, "3"), (0x21, "4"), (0x22, "5"), (0x23, "6"), (0x24, "7"),
    (0x25, "8"), (0x26, "9"), (0x27, "0"),
    (0x28, "Enter"), (0x29, "Escape"), (0x2A, "Backspace"), (0x2B, "Tab"), (0x2C, "Space"),
    (0x2D, "-"), (0x2E, "="), (0x2F, "["), (0x30, "]"), (0x31, "\\"), (0x33, ";"), (0x34, "'"),
    (0x35, "`"), (0x36, ","), (0x37, "."), (0x38, "/"), (0x39, "Caps Lock"),
    (0x3A, "F1"), (0x3B, "F2"), (0x3C, "F3"), (0x3D, "F4"), (0x3E, "F5"), (0x3F, "F6"),
    (0x40, "F7"), (0x41, "F8"), (0x42, "F9"), (0x43, "F10"), (0x44, "F11"), (0x45, "F12"),
    (0x46, "Print Screen"), (0x47, "Scroll Lock"), (0x48, "Pause"), (0x49, "Insert"),
    (0x4A, "Home"), (0x4B, "Page Up"), (0x4C, "Delete"), (0x4D, "End"), (0x4E, "Page Down"),
    (0x4F, "Right"), (0x50, "Left"), (0x51, "Down"), (0x52, "Up"),
    (0x53, "Num Lock"), (0x54, "Num /"), (0x55, "Num *"), (0x56, "Num -"), (0x57, "Num +"),
    (0x58, "Num Enter"), (0x59, "Num 1"), (0x5A, "Num 2"), (0x5B, "Num 3"), (0x5C, "Num 4"),
    (0x5D, "Num 5"), (0x5E, "Num 6"), (0x5F, "Num 7"), (0x60, "Num 8"), (0x61, "Num 9"),
    (0x62, "Num 0"), (0x63, "Num ."), (0x64, "< > (ISO)"), (0x65, "Menu"),
];

pub fn key_name(usage: u8) -> Option<&'static str> {
    KEYS.iter().find(|(known, _)| *known == usage).map(|(_, name)| *name)
}
