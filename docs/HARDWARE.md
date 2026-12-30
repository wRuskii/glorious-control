# Hardware research

## Device

| | By cable | Over the air |
|---|---|---|
| USB id | 258A:2012 | 258A:2023 (receiver) |
| Name given | Model D Wireless | Model D Wireless |
| Firmware seen | 0.3.8.1 | 0.3.8.1 |

Bluetooth does not appear in the manufacturer's specifications, which list USB 2.0 and 2.4 GHz.
The wired Model D (258A:0033) speaks another protocol.

## HID collections

Seen on a real unit. The list is the same both ways. The contents come from the report descriptors
read over the air.

| Interface | Usage page | Contents |
|---|---|---|
| 0 | 0001:0002 | Mouse: 5 buttons, 16-bit movement, wheel |
| 1 | 0001:0006 | Keyboard, report 3, keys up to usage 0x65 (so no F13 to F24) |
| 1 | 000C:0001 | Media keys, report 1 |
| 1 | 0001:0080 | System control, report 2 |
| 1 | FFA0:0001 | Vendor input, report 4, 8 bytes. **Meaning unknown** |
| 1 | FFFF:0001 | Vendor input, report 5, 8 bytes. **Meaning unknown** |
| 2 | FFFF:0000 | Vendor feature report, 64 bytes. **Takes the commands** |

## Protocol

Each command is a 65-byte feature report (report id 0 included) sent to interface 2. The reply
is read from the same place. Byte 3 is the target, 4 the payload length, 5 and 6 the command,
and the payload starts at 7. In the reply, byte 1 is the status:

| Status | Meaning |
|---|---|
| A1 | Done |
| A0 | Busy, read again |
| A4 | The receiver answers but the mouse does not: asleep or off |
| A2 | Refused, send again |

## Evidence

- **Measured**: seen on a real Model D Wireless with this project's code.
- **Reference**: implemented by [korkje/mxw](https://github.com/korkje/mxw), whose author
  captured the traffic of the official software. This project sends the same bytes, which the
  tests check. The project's author has applied settings with this program to a real Model D
  Wireless, and they work.
- **Manufacturer**: stated in the
  [product guide](https://www.gloriousgaming.com/pages/guide-model-d-wireless).

| Function | Command (5, 6) | Evidence | Limits used |
|---|---|---|---|
| Battery percentage | 00 83 | Measured, both ways | 0 to 100, anything else is rejected |
| Firmware version | 00 81 | Measured, both ways | |
| Active slot | 00 05 | Reference | 1 to 3 |
| Sleep delay | 00 07 | Reference | 1 to 60 min, or never |
| Debounce | 00 08 | Reference | 4 to 16 ms (manufacturer) |
| Polling rate | 01 00 | Reference | 125, 250, 500, 1000 Hz |
| DPI stages | 01 01 | Reference | 200 to 19,000, four stages |
| Active DPI stage | 01 02 | Reference | 1 to 4 |
| Lift-off distance | 01 07 | Reference | 1 or 2 mm |
| Lighting effect | 02 00 | Reference | Nine effects |
| DPI stage colors | 02 01 | Reference | |
| Brightness | 02 02 | Reference | 0 to 255, by cable and over the air |
| Button function | 03 00 | Reference | |

Over the air, the firmware query goes to the receiver: the reply ends in 20 23, its own product
id, and by cable it ends in 20 12.

According to the author of mxw, polling rate, lift-off and brightness go to the active slot, so
every write starts by activating the slot of the profile.

## What the mouse does not offer

- **Reading its settings.** Only battery and firmware can be read
  ([mxw issue #8](https://github.com/korkje/mxw/issues/8)). The official software keeps its own
  copy too.
- **A charging flag.** Charging is inferred: by cable and below 100 % is charging, by cable and
  at 100 % is full.
- **Battery events.** None are known, so the level is read at an interval.
- **Switching DPI stages off.** The packet has a count field, but only the value 4 has been seen.
- **Macros.** mxw does not implement them, and their format is not known here.

## Assumptions

- DPI is offered in steps of 50, the usual for this sensor. The mouse may round other values.
- Debounce below 4 ms is accepted by the mouse but not offered. The manufacturer does not list
  it, and users report double clicks with it
  ([mxw issue #3](https://github.com/korkje/mxw/issues/3)).

## Open questions

- What reports 4 and 5 carry. The author of mxw mentions that slot changes are announced on one
  of the interfaces. If DPI changes are too, the stage in use could be shown live. Run
  `cargo run --example inspect 60` to help.
- Whether asking for the battery delays the sleep of the mouse. The default interval of 5 minutes
  is a precaution.
