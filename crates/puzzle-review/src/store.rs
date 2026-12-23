//! The comment file of one target.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use puzzle_diag::{Diagnostic, Diagnostics, codes};

use crate::{FORMAT, Review};

/// Reads and changes `<dir>/<target>.json`. The review server and `puzzle review reply` do it
/// at the same time, so a change is made under a lock and the file is replaced in one step.
#[derive(Debug, Clone)]
pub struct Store {
    path: PathBuf,
    lock: PathBuf,
    target: String,
}

impl Store {
    /// `root` is the workspace and `dir` the directory `[review] dir` names.
    pub fn new(root: &Path, dir: &Path, target: &str) -> Self {
        Self {
            path: dir.join(format!("{target}.json")),
            // Always here, so that a `dir` in version control holds comments only.
            lock: root.join(puzzle_dir()).join(format!("{target}.lock")),
            target: target.to_owned(),
        }
    }

    /// The file, which does not exist before the first comment.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The comments; none when there is no file.
    pub fn read(&self) -> Result<Review, Diagnostics> {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Review::new(&self.target)),
            Err(e) => return Err(self.error("read", &e.to_string())),
        };
        let review: Review =
            serde_json::from_str(&text).map_err(|e| self.error("read", &e.to_string()))?;
        if review.format != FORMAT {
            return Err(self.error("read", &format!("unknown format `{}`", review.format)));
        }
        Ok(review)
    }

    /// Changes the comments and returns what `change` returns. The file is written only when
    /// something is different, and never when it could not be read.
    pub fn update<T>(&self, change: impl FnOnce(&mut Review) -> T) -> Result<T, Diagnostics> {
        let error = |action: &str, e: io::Error| self.error(action, &e.to_string());
        for path in [&self.path, &self.lock] {
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir).map_err(|e| error("create the directory of", e))?;
            }
        }
        let lock = File::create(&self.lock).map_err(|e| error("lock", e))?;
        // Released when `lock` is dropped.
        lock.lock().map_err(|e| error("lock", e))?;

        let before = self.read()?;
        let mut review = before.clone();
        let result = change(&mut review);
        if review != before {
            let mut text = serde_json::to_string_pretty(&review)
                .map_err(|e| self.error("write", &e.to_string()))?;
            text.push('\n');
            let temporary = self.path.with_extension("json.tmp");
            fs::write(&temporary, text)
                .and_then(|()| fs::rename(&temporary, &self.path))
                .map_err(|e| error("write", e))?;
        }
        Ok(result)
    }

    fn error(&self, action: &str, reason: &str) -> Diagnostics {
        Diagnostic::new(
            codes::E_REVIEW_STORE,
            format!("cannot {action} {}: {reason}", self.path.display()),
        )
        .into()
    }
}

/// The directory of the lock files, which `puzzle clean` leaves alone.
fn puzzle_dir() -> PathBuf {
    [".puzzle", "_review"].iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(root: &Path) -> Store {
        Store::new(root, &root.join("reviews"), "spec")
    }

    #[test]
    fn two_writers_lose_nothing() {
        let dir = tempfile::tempdir().unwrap();
        std::thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| {
                    for _ in 0..25 {
                        store(dir.path()).update(|r| r.add(None, 1)).unwrap();
                    }
                });
            }
        });
        let review = store(dir.path()).read().unwrap();
        let mut ids: Vec<u64> = review.comments.iter().map(|c| c.id).collect();
        ids.sort_unstable();
        assert_eq!(ids, (1..=50).collect::<Vec<_>>());
        assert!(dir.path().join(".puzzle/_review/spec.lock").exists());
        let files = fs::read_dir(dir.path().join("reviews")).unwrap().count();
        assert_eq!(files, 1);
    }

    #[test]
    fn no_change_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        store(dir.path()).update(|_| ()).unwrap();
        assert!(!store(dir.path()).path().exists());
    }

    #[test]
    fn a_file_that_cannot_be_read_stays_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(dir.path());
        fs::create_dir_all(dir.path().join("reviews")).unwrap();
        for text in [
            "{",
            "{\"format\": \"puzzle-review/v9\", \"target\": \"spec\", \"next\": 1, \"comments\": []}",
        ] {
            fs::write(store.path(), text).unwrap();
            let error = store.update(|r| r.add(None, 1)).unwrap_err();
            assert_eq!(error.iter().next().unwrap().code, codes::E_REVIEW_STORE);
            assert_eq!(fs::read_to_string(store.path()).unwrap(), text);
        }
    }
}
