# Glorious Control

A small, open-source Windows utility for the **Glorious Model D Wireless** mouse: DPI, polling
rate, debounce, buttons, lighting, profiles and low-battery notifications.

- No network access, telemetry, accounts, services or administrator rights.
- Started in the notification area, it uses about 2 MB of memory and no measurable CPU.
- One executable of under 5 MB. Nothing to install.

> **Programmed with AI.** The code, the tests and the documentation were written by Claude, an AI
> model by Anthropic, from a person's specification. See [How it was made](#how-it-was-made).

> **Status: 0.1.0, not yet confirmed on hardware for writing.** Reading the battery and the
> firmware is tested on a real mouse, by cable and over the air. The settings are sent exactly
> as [mxw](https://github.com/korkje/mxw) sends them and are tested against a simulated mouse,
> but nobody has reported applying them to a real one from this program yet.
> See [docs/HARDWARE.md](docs/HARDWARE.md).

This project is not affiliated with or endorsed by Glorious. "Glorious" and "Model D" belong
to their owners and are used only to say which mouse this works with.

## What it can and cannot do

| | |
|---|---|
| DPI | Four stages of 200 to 19,000 with their colors, and which one is in use |
| Polling rate | 125, 250, 500 and 1000 Hz |
| Debounce | 4 to 16 ms, the range given by the manufacturer |
| Sensor and power | Lift-off distance of 1 or 2 mm, sleep delay |
| Buttons | All six and the wheel: mouse, keyboard, media and DPI functions, or nothing |
| Lighting | The nine effects, with speed, colors and separate brightness by cable and over the air |
| Profiles | Up to 64 on the computer, each applied to one of the three slots in the mouse |
| Battery | Level, charging, and notifications at 20 % and 10 % (configurable) |

Limits of the mouse itself:

- **It cannot be asked for its settings**, only for battery and firmware. The program shows
  the values it applied last, and says so.
- It does not announce battery changes, so the level is read every 5 minutes (configurable).
- It always has four DPI stages. Switching single ones off is not known to be possible.

Not included: macros, firmware updates, and any mouse other than the Model D Wireless
(USB ids 258A:2012 and 258A:2023). The wired Model D uses a different protocol.

## Use

Run `glorious-control.exe`. Choose the settings and press **Apply**: until then nothing changes
in the mouse. Applying one section leaves the others alone.

Closing the window leaves the battery monitor in the notification area. Right-click its icon
to quit, or turn this off in **Settings**.

To start it with Windows, press <kbd>Win</kbd> + <kbd>R</kbd>, open `shell:startup` and leave a
shortcut to the program there. Add `--hidden` to the shortcut to start without the window. The
program never does this by itself.

| Option | |
|---|---|
| `--hidden` | Start in the notification area |
| `--data-dir <path>` | Use another folder for settings, profiles and log |
| `--demo[=<percent>]` | Use a simulated mouse with that battery level |

Files are in `%APPDATA%\glorious-control`. To uninstall, delete that folder and the executable.

**If a setting goes wrong**, hold the left, right and wheel buttons for five seconds. The lights
flash green and the mouse returns to factory settings, which erases its three slots.

Do not apply settings while the official software is running: both write to the same mouse.

## Build

Needs [Rust](https://rustup.rs) 1.95 or later with the MSVC toolchain.

```sh
cargo build --release --locked
```

The result is `target\release\glorious-control.exe`. See
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for reproducible builds and measurements, and
[CONTRIBUTING.md](CONTRIBUTING.md) to take part.

## How it was made

A person decided what the program had to do and set the rules on security, performance and
hardware support. Claude (Opus 5.6, through [Claude Code](https://claude.com/claude-code)) did the
research, the design, the code, the tests and these documents.

What that means for you:

- **The protocol was not made up by the AI.** Every command comes from
  [mxw](https://github.com/korkje/mxw), or was seen on a real mouse.
  [docs/HARDWARE.md](docs/HARDWARE.md) says which is which.
- **It was checked by running it**: automated tests, the linter, dependency audits, and the
  program itself with a simulated mouse. With a real mouse, only reading was checked.
- **It has had no independent human review.** AI-written code can contain mistakes that look
  right. Read it before trusting it with anything important, and please report what you find.

Contributions made with AI are welcome under the same [rules](CONTRIBUTING.md) as any other.

## License

[MIT](LICENSE). The protocol comes from the work of korkje/mxw, also MIT.
