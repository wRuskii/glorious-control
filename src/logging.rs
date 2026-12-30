//! A small log file with one `key=value` line per event. Nothing is written, and no file
//! is created, until there is something to log at the chosen level.
//!
//! No profile names, file contents, serial numbers or device paths are ever logged.

use log::{LevelFilter, Log, Metadata, Record};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    panic,
    path::PathBuf,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

const SIZE_MAX: u64 = 256 * 1024;

struct Logger {
    path: PathBuf,
    file: Mutex<Option<File>>,
}

pub fn start(path: PathBuf, level: LevelFilter) {
    if fs::metadata(&path).is_ok_and(|file| file.len() > SIZE_MAX) {
        let _ = fs::rename(&path, path.with_extension("old.log"));
    }
    if log::set_boxed_logger(Box::new(Logger { path, file: Mutex::new(None) })).is_ok() {
        log::set_max_level(level);
    }
    panic::set_hook(Box::new(|panic| log::error!("event=panic what={:?}", panic.to_string())));
}

impl Log for Logger {
    /// Only this application's own events, not those of its libraries.
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.target().starts_with("glorious_control")
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let Ok(mut file) = self.file.lock() else { return };
        if file.is_none() {
            *file = OpenOptions::new().create(true).append(true).open(&self.path).ok();
        }
        if let Some(file) = file.as_mut() {
            let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
            // There is nowhere to report that the log itself fails.
            let _ = writeln!(
                file,
                "time={}.{:03} level={} {}",
                time.as_secs(),
                time.subsec_millis(),
                record.level(),
                record.args()
            );
        }
    }

    fn flush(&self) {}
}
