//! Local log for what has no window to show in: panics, startup failures and
//! background errors. One file under the app data folder, rotated at 1 MiB.
//! Messages are `AppError` texts and fixed strings; tokens never reach here.
use std::{
    fs::OpenOptions,
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

const MAX_BYTES: u64 = 1 << 20;
static PATH: OnceLock<PathBuf> = OnceLock::new();
static WRITE: Mutex<()> = Mutex::new(());

/// Starts logging to `<root>/logs/vectrcap.log` and records panics there.
pub fn init(root: &Path) {
    let dir = root.join("logs");
    if std::fs::create_dir_all(&dir).is_err() || PATH.set(dir.join("vectrcap.log")).is_err() {
        return;
    }
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        write(&format!(
            "panic: {info}\n{}",
            std::backtrace::Backtrace::force_capture()
        ));
        previous(info);
    }));
}

/// Appends one timestamped line; before `init` (tests, tools) it goes to stderr.
pub fn write(message: &str) {
    let Some(path) = PATH.get() else {
        eprintln!("{message}");
        return;
    };
    let _guard = WRITE.lock().unwrap_or_else(|e| e.into_inner());
    append(
        path,
        &chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        message,
    );
}

fn append(path: &Path, time: &str, message: &str) {
    if std::fs::metadata(path).is_ok_and(|m| m.len() > MAX_BYTES) {
        let _ = std::fs::rename(path, path.with_extension("log.old"));
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{time} {message}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_once_the_file_passes_the_cap() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vectrcap.log");
        append(&path, "t", "first");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "t first\n");
        std::fs::write(&path, vec![b'x'; MAX_BYTES as usize + 1]).unwrap();
        append(&path, "t", "after rotation");
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "t after rotation\n"
        );
        assert!(path.with_extension("log.old").exists());
    }
}
