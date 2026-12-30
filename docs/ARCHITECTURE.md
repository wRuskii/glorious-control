# Architecture

## Overview

```text
 main thread                                      device thread
┌──────────────────────────────────────────┐     ┌──────────────────────────┐
│ platform   hidden window: tray, menu,    │     │ worker    waits for a    │
│            notifications, device events  │     │           request or the │
│    │ Event                               │     │           next check     │
│    ▼                                     │     │    │                     │
│ app::Core  settings, profiles, alerts ───┼────►│    ▼                     │
│    ▲                                     │◄────┼─ state + wake-up message │
│    │ only while it is open               │     │ connection → protocol    │
│ ui         egui window                   │     │    → hid (or mock)       │
└──────────────────────────────────────────┘     └──────────────────────────┘
```

| Module | Responsibility |
|---|---|
| `device` | Finding the mouse, building and checking packets, the device thread |
| `features` | One type per setting, with its limits and its commands |
| `profiles`, `config` | Profiles and preferences, validation, files |
| `notifications` | When to notify. Decisions only, no Windows code |
| `platform` | Everything specific to Windows. The only unsafe code |
| `app` | Joins the above |
| `ui` | The window. It knows nothing about packets |

The first four are a library without Windows code of its own, which is what the tests use. For
Linux, `platform` is what is missing.

## Decisions

**The window is not the program.** It is created when opened and destroyed when closed. What
stays is a hidden window waiting for messages, so there is nothing to draw and no graphics driver
loaded if the window was never opened.

**One extra thread.** USB exchanges take tens of milliseconds and cannot be done while drawing.
The thread sleeps with a single deadline, the next battery check, and with none at all when there
is no mouse.

**Events where there are any.** Windows announces when the mouse is plugged in or out. The battery
is the only thing that is polled, because the mouse does not announce it.

**Validated settings are the only way to a command.** `Command::new` is private to the library,
and every feature validates before building one.

**A write is confirmed or it is not.** A command counts as applied only if the reply names it. If
the mouse stops halfway, the message says after how many commands, and the values in doubt go back
to "Unknown".

**No handle is kept open.** The mouse is opened for each exchange, so other programs can use it.

## Dependencies

| Crate | Why | Alternatives |
|---|---|---|
| `eframe` (egui, OpenGL) | Window and controls | Win32 controls use less memory but need far more unsafe code. The `wgpu` renderer is much larger. |
| `hidapi` | HID access | Its Rust backend for Windows is used, so there is no C code. It also covers Linux. |
| `windows-sys` | Tray, notifications, device events, dialogs | `tray-icon`, `notify-rust` and `rfd` would add three trees of dependencies for a few calls |
| `serde`, `toml` | Files a person can read and edit | |
| `log` | Logging interface, already used by eframe | The file logger is 40 lines |

egui is built without accessibility support (`accesskit`), so screen readers cannot read the
window. It is a trade-off for size that can be revisited.

## Measurements

Release build 0.1.0 on Windows 11 (26100), Ryzen 7 5800X3D, GeForce RTX 3060 Ti. Processor time has
a resolution of 15.6 ms, so 0 means less than that. The number of threads includes the ones that
Windows and the graphics driver create. The program itself has two.

| State | Processor time | Private memory | Working set | Threads |
|---|---|---|---|---|
| In the tray, window never opened (real mouse) | 0 ms in 20 s | 2.0 MB | 11 MB | 2 to 5 |
| The same, with one battery check | 0 ms in 38 s | 1.9 MB | 11 MB | 2 |
| Window open, idle | 0 ms in 10 s | 78 MB | 73 MB | 12 |
| Window minimized | 0 ms in 8 s | 87 MB | 110 MB | 20 |
| In the tray, after closing the window | 0 ms in 10 s | 60 MB | 69 MB | 9 |

| | |
|---|---|
| Start to visible window | 0.2 s, and 1.0 s the first time after building |
| Start, search for the mouse and first reading | 63 ms of processor time |
| Executable | 4.7 MB |

These are single runs, good for the order of magnitude. The minimized one came after using file
dialogs, which load parts of the Windows shell into the program.

Most of the memory with the window open belongs to the graphics driver, and part of it stays after
closing the window until the program ends. Start with `--hidden` to avoid it.

## Reproducible builds

`Cargo.lock` is committed, paths are left out of the executable (`trim-paths`) and the linker
writes a hash instead of the time (`/Brepro`). Two builds of the same
source in different folders of the same computer gave identical files. Different computers have not
been compared.

The version of Rust and of the MSVC linker have to be the same.
