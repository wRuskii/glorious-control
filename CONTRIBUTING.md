# Contributing

## Most useful right now

Reports from other units and firmware versions. If you have a Model D Wireless:

- **Did applying each section work?** Include the message at the bottom of the window and the
  firmware shown in the dashboard.
- **What does the mouse announce?** Run `cargo run --example inspect 60`, press the DPI button,
  switch slots and plug the cable while it listens, and share what it prints. It changes nothing
  in the mouse. These events could make it possible to show the DPI in use.

## Rules

1. **No invented commands.** A new command needs a source: another project, a USB capture, or a
   documented test. Add it to `docs/HARDWARE.md` with what was and was not checked.
2. Nothing is sent to the mouse unless the user asks for it, except the battery and firmware
   queries.
3. Limits live in `src/device/capabilities.rs`, and values outside them are an error.
4. No network access, and no starting other programs.
5. Unsafe code only in `src/platform/windows.rs`, with a comment that says why it is sound.
6. Say on screen what is known and what is not.

## Before sending a change

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo audit
cargo deny check
```

The last two are installed with `cargo install --locked cargo-audit cargo-deny`. The tests use a
simulated mouse and never touch a real one. To try the window without a mouse, use
`cargo run -- --demo`.
