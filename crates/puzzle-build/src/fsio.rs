//! File writes shared by the build steps.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use puzzle_diag::Diagnostic;

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Writes through a temporary file in the same directory, then renames, so a
/// reader never sees a half-written file and a failure leaves the old file.
/// The temporary name is unique per call: two threads may write the same path.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let name = path
        .file_name()
        .map_or_default(|n| n.to_string_lossy().into_owned());
    let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let temp = parent.join(format!(".{name}.{}.{sequence}.tmp", std::process::id()));
    let result = fs::write(&temp, bytes).and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Like [`write_atomic`], but leaves a file that already has these bytes
/// alone, so its modification time stays put (a `watch` that observes the
/// file would otherwise rebuild forever).
pub(crate) fn write_if_changed(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if fs::read(path).is_ok_and(|old| old == bytes) {
        return Ok(());
    }
    write_atomic(path, bytes)
}

/// The diagnostic for a failed write; `code` is the one of the step that
/// wrote the file.
pub(crate) fn write_error(code: &'static str, path: &Path, error: &io::Error) -> Diagnostic {
    Diagnostic::new(code, format!("cannot write {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::time::Duration;

    #[test]
    fn write_atomic_creates_directories_and_replaces() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a/b/out.pdf");
        write_atomic(&path, b"one").unwrap();
        write_atomic(&path, b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        // No temporary file is left behind.
        let names: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, [OsString::from("out.pdf")]);
    }

    #[test]
    fn write_atomic_failure_names_the_path() {
        let dir = tempfile::tempdir().unwrap();
        // A file where a directory is needed.
        let blocker = dir.path().join("blocker");
        fs::write(&blocker, b"x").unwrap();
        let path = blocker.join("out.pdf");
        let error = write_atomic(&path, b"x").unwrap_err();
        let d = write_error(puzzle_diag::codes::E_PDF_COMPILE, &path, &error);
        assert!(d.message.starts_with("cannot write"));
        assert!(d.message.contains("out.pdf"));
    }

    #[test]
    fn write_if_changed_keeps_the_modification_time_of_equal_content() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.svg");
        write_if_changed(&path, b"same").unwrap();
        let before = fs::metadata(&path).unwrap().modified().unwrap();
        std::thread::sleep(Duration::from_millis(30));
        write_if_changed(&path, b"same").unwrap();
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), before);
        write_if_changed(&path, b"other").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"other");
    }
}
