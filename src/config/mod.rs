//! Reading and writing the application's files.

pub mod settings;

use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
};

/// Far above any real file. Keeps a huge or endless one from filling the memory.
pub const FILE_MAX: u64 = 512 * 1024;

pub fn read_text(path: &Path) -> io::Result<String> {
    let mut text = String::new();
    let read = File::open(path)?.take(FILE_MAX + 1).read_to_string(&mut text)?;
    if read as u64 > FILE_MAX {
        return Err(io::Error::new(io::ErrorKind::FileTooLarge, "the file is too large"));
    }
    Ok(text)
}

/// Replaces the file in one step: after a crash or a power cut it holds either the old
/// contents or the new ones, never a mix.
pub fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = Path::new(&temporary);
    let written = File::create(temporary)
        .and_then(|mut file| {
            file.write_all(text.as_bytes())?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(temporary, path));
    if written.is_err() {
        let _ = fs::remove_file(temporary);
    }
    written
}
