# Security

This program is designed to be small enough to audit. That is not a promise that it has no
vulnerabilities: its author has reviewed it, but there has been no outside security audit.

## Reporting a vulnerability

Use **Security > Report a vulnerability** in the GitHub repository, which is private. Please do
not open a public issue. Include the version, what happens, and how to repeat it. Only the
latest version gets fixes.

## What is protected, and from what

| Threat | Defense |
|---|---|
| A damaged or hostile profile or settings file | Size limit, strict parsing with unknown fields rejected, and range checks on every value. Unusable files are renamed, not overwritten. |
| Commands reaching another device | The vendor id, product id, interface and usage page must all match before a device is opened. |
| Settings that leave the mouse unusable | Commands can only be built from validated settings. One button always has to be left click. |
| A malformed reply from the mouse, or a fake one | Length, report id, status and command echo are checked. Nothing else in the reply is used if one fails. |
| A crash or power cut while saving | Files are replaced in one step. |
| A compromised dependency | Few direct dependencies, a committed `Cargo.lock`, only crates.io, and `cargo audit` and `cargo deny` on every change. |

What the program does not do, on purpose: connect to the network, start other programs, ask for
administrator rights, install services, register itself to start with Windows, update itself,
or touch the firmware.

## What is not protected

- **Other programs of the same user.** They can change the files in `%APPDATA%`, replace the
  executable or talk to the mouse directly. Windows does not separate them.
- **A malicious mouse as a USB device.** It can type and click like any other. This program
  only protects its own handling of the replies.
- **The Windows HID driver and the graphics driver**, which run code the project does not
  control.
- **The executable is not signed**, so Windows cannot tell who built it. Build it yourself or
  compare its hash with your own build.

## Unsafe code

The compiler rejects `unsafe` everywhere except in `src/platform/windows.rs`, which calls the
Windows API for the tray icon, notifications, device events and file dialogs. Every block there
says why it is sound, and the linter requires it. Dependencies contain unsafe code of their own,
mostly to draw the window and to reach the HID driver.

## Dependency policy

- A dependency is added only if doing without it is clearly worse.
- It has to be open source with a license listed in `deny.toml`, maintained, and on crates.io.
- Default features are turned off when they are not needed. `hidapi` uses its Rust backend, so
  no C code is compiled.
- A vulnerability or a withdrawn version makes the checks fail.

## Privacy

The log is off below warnings by default, stays on the computer, and never contains profile
names, device paths or serial numbers. If a saved file cannot be used, the message on screen
includes its path, but the log does not.
