//! Starts the application and decides whether there is a window or only the tray icon.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod logging;
mod platform;
mod ui;

use app::Core;
use platform::{Instance, Shell};
use std::{cell::RefCell, path::PathBuf, rc::Rc};

const HELP: &str = "\
Options:
  --hidden            start in the notification area, without opening the window
  --data-dir <path>   keep settings, profiles and log in this directory
  --demo[=<percent>]  use a pretend mouse with this battery level";

#[derive(Default, Debug, PartialEq)]
struct Arguments {
    hidden: bool,
    data_dir: Option<PathBuf>,
    demo: Option<u8>,
}

impl Arguments {
    fn parse(arguments: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut parsed = Self::default();
        let mut arguments = arguments;
        while let Some(argument) = arguments.next() {
            match argument.split_once('=').unwrap_or((&argument, "")) {
                ("--hidden", "") => parsed.hidden = true,
                ("--data-dir", "") => {
                    parsed.data_dir = Some(arguments.next().ok_or("--data-dir needs a path")?.into());
                }
                ("--demo", "") => parsed.demo = Some(64),
                ("--demo", percent) => {
                    parsed.demo = Some(percent.parse().map_err(|_| "--demo needs a number from 0 to 100")?);
                }
                _ => return Err(format!("Unknown option: {argument}\n\n{HELP}")),
            }
        }
        Ok(parsed)
    }
}

fn main() {
    if let Err(error) = run() {
        log::error!("event=fatal error={error:?}");
        platform::show_error(&error);
    }
}

fn run() -> Result<(), String> {
    let arguments = Arguments::parse(std::env::args().skip(1))?;
    // The demo can run next to the real one, with files of its own.
    let name = if arguments.demo.is_some() { "glorious-control-demo" } else { "glorious-control" };
    let Some(instance) = Instance::acquire(name) else {
        if !arguments.hidden {
            Instance::show_running(name);
        }
        return Ok(());
    };
    let data_dir = match arguments.data_dir {
        Some(directory) => directory,
        None => PathBuf::from(std::env::var_os("APPDATA").ok_or("%APPDATA% is not set")?).join(name),
    };

    let shell = Shell::new(&instance)?;
    let core = Rc::new(RefCell::new(Core::new(shell, data_dir, arguments.demo, arguments.hidden)?));
    let for_events = core.clone();
    platform::set_handler(move |event| match for_events.try_borrow_mut() {
        Ok(mut core) => core.on_event(event),
        Err(_) => log::error!("event=core_busy lost={event:?}"),
    });

    loop {
        if core.borrow_mut().take_open_request() {
            let result = ui::show_window(&core);
            core.borrow_mut().window_closed(result);
        }
        if core.borrow().should_quit() {
            break;
        }
        platform::run_until(|| {
            let core = core.borrow();
            core.should_quit() || core.wants_window()
        });
    }
    core.borrow_mut().save();
    // The handler holds the core as well. Without this the core would be dropped when the
    // process is already ending, too late to stop the device thread in order.
    platform::clear_handler();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(arguments: &[&str]) -> Result<Arguments, String> {
        Arguments::parse(arguments.iter().map(|argument| argument.to_string()))
    }

    #[test]
    fn arguments() {
        assert_eq!(parse(&[]), Ok(Arguments::default()));
        assert_eq!(
            parse(&["--hidden", "--data-dir", "C:\\a=b", "--demo=15"]),
            Ok(Arguments { hidden: true, data_dir: Some("C:\\a=b".into()), demo: Some(15) })
        );
        assert_eq!(parse(&["--demo"]).unwrap().demo, Some(64));
        for bad in [&["--data-dir"][..], &["--demo=x"], &["--demo=300"], &["--hidden=1"], &["file.toml"]] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
    }
}
