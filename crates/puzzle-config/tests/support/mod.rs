//! Helpers shared by the integration tests: a scratch workspace on disk.
#![allow(dead_code)]

use std::fs;
use std::path::Path;

use puzzle_config::Migration;

pub struct Workspace {
    pub dir: tempfile::TempDir,
}

impl Workspace {
    pub fn new(files: &[(&str, &str)]) -> Self {
        let ws = Workspace {
            dir: tempfile::tempdir().unwrap(),
        };
        for (path, text) in files {
            ws.write(path, text);
        }
        ws
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    pub fn write(&self, rel: &str, text: &str) {
        let path = self.dir.path().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    pub fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.dir.path().join(rel)).unwrap()
    }

    /// Writes a migration's files, as the CLI does.
    pub fn apply(&self, migration: &Migration) {
        for (path, text) in &migration.writes {
            self.write(&path.to_string_lossy(), text);
        }
    }
}

/// The text written for `rel`.
pub fn written<'a>(migration: &'a Migration, rel: &str) -> &'a str {
    migration
        .writes
        .iter()
        .find(|(p, _)| p == Path::new(rel))
        .map_or_else(
            || panic!("{rel} was not written; writes: {:?}", paths(migration)),
            |(_, t)| t.as_str(),
        )
}

pub fn paths(migration: &Migration) -> Vec<String> {
    migration
        .writes
        .iter()
        .map(|(p, _)| p.to_string_lossy().into_owned())
        .collect()
}

/// Parses TOML text and looks up a dotted path.
pub fn at(text: &str, path: &str) -> Option<toml::Value> {
    let mut value: toml::Value = toml::from_str(text).unwrap();
    for key in path.split('.') {
        value = value.get(key)?.clone();
    }
    Some(value)
}

pub fn has_note(migration: &Migration, needle: &str) -> bool {
    migration.notes.iter().any(|n| n.contains(needle))
}
