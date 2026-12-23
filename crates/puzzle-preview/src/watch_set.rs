//! Which file events matter.
//!
//! Directories are registered with the OS, not single files: an editor that
//! saves by writing a temporary file and renaming it replaces the file's inode,
//! and a watch on the old file would go silent. Events are then filtered by
//! path.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use puzzle_config::{Target, Workspace};

use crate::schedule::Request;

const TARGETS_FILE: &str = "build-targets.toml";
const DOTENV_FILE: &str = ".env";
const CONFIG_DIR: &str = "config";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WatchSet {
    targets_file: PathBuf,
    dotenv_file: PathBuf,
    workspace_root: PathBuf,
    config_dir: PathBuf,
    /// `<target root>/src`: anything in it can be an include or an image the
    /// last build did not get to read (for instance because of the error that
    /// the edit is about to fix).
    source_dir: PathBuf,
    /// The files the last build read.
    inputs: BTreeSet<PathBuf>,
    /// The comment file of a review. A change to it is not a reason to build.
    review_file: Option<PathBuf>,
}

impl WatchSet {
    pub fn new(workspace: &Workspace, target: &Target) -> Self {
        Self::from_parts(&workspace.root, &target.root.join("src"))
    }

    fn from_parts(workspace_root: &Path, source_dir: &Path) -> Self {
        Self {
            targets_file: workspace_root.join(TARGETS_FILE),
            dotenv_file: workspace_root.join(DOTENV_FILE),
            workspace_root: workspace_root.to_path_buf(),
            config_dir: workspace_root.join(CONFIG_DIR),
            source_dir: source_dir.to_path_buf(),
            inputs: BTreeSet::new(),
            review_file: None,
        }
    }

    pub fn set_review_file(&mut self, file: Option<PathBuf>) {
        self.review_file = file;
    }

    pub fn is_review_file(&self, path: &Path) -> bool {
        self.review_file.as_deref() == Some(path)
    }

    pub fn set_inputs(&mut self, inputs: impl IntoIterator<Item = PathBuf>) {
        self.inputs = inputs.into_iter().collect();
    }

    /// Adds the files of an earlier build. A failed build reports only the
    /// files it reached; the others still matter for the next attempt.
    pub fn keep_inputs_of(&mut self, earlier: &WatchSet) {
        self.inputs.extend(earlier.inputs.iter().cloned());
    }

    /// What a change to `path` asks for; `None` when it is not ours.
    pub fn classify(&self, path: &Path) -> Option<Request> {
        if self.is_review_file(path) {
            return None;
        }
        if path == self.targets_file || path == self.dotenv_file {
            return Some(Request {
                reload_config: true,
            });
        }
        if path.starts_with(&self.config_dir) {
            return (!is_editor_scratch(path)).then_some(Request {
                reload_config: true,
            });
        }
        if self.inputs.contains(path)
            || (path.starts_with(&self.source_dir) && !is_editor_scratch(path))
        {
            return Some(Request::default());
        }
        None
    }

    /// The directories to register, each flagged recursive or not. Paths that
    /// do not exist are left for the caller to skip.
    pub fn directories(&self) -> BTreeMap<PathBuf, bool> {
        let mut dirs = BTreeMap::new();
        dirs.insert(self.workspace_root.clone(), false);
        dirs.insert(self.config_dir.clone(), true);
        dirs.insert(self.source_dir.clone(), true);
        for input in self.inputs.iter().chain(&self.review_file) {
            let Some(parent) = input.parent() else {
                continue;
            };
            if parent.starts_with(&self.source_dir) || parent.starts_with(&self.config_dir) {
                continue;
            }
            dirs.entry(parent.to_path_buf()).or_insert(false);
        }
        dirs
    }
}

/// The request a batch of debounced events adds up to: a config change wins.
#[allow(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "names are matched exactly as the build tools write them; case-folding would change behaviour"
)]
pub(crate) fn classify_batch<'a>(
    set: &WatchSet,
    paths: impl IntoIterator<Item = &'a PathBuf>,
) -> Option<Request> {
    paths
        .into_iter()
        .filter_map(|path| set.classify(path))
        .reduce(|a, b| Request {
            reload_config: a.reload_config || b.reload_config,
        })
}

/// Swap files, backup files and lock files editors leave next to the real one.
#[allow(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "names are matched exactly as the build tools write them; case-folding would change behaviour"
)]
fn is_editor_scratch(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(OsStr::to_str) else {
        return false;
    };
    name.starts_with(".#")
        || (name.starts_with('#') && name.ends_with('#'))
        || name.ends_with('~')
        || name.ends_with(".swp")
        || name.ends_with(".swx")
        || name.ends_with(".tmp")
        || name == "4913"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set() -> WatchSet {
        let mut set = WatchSet::from_parts(Path::new("/w"), Path::new("/w/docs/src"));
        set.set_inputs([
            PathBuf::from("/w/docs/src/index.md"),
            PathBuf::from("/w/shared/part.md"),
        ]);
        set
    }

    fn kind(set: &WatchSet, path: &str) -> Option<bool> {
        set.classify(Path::new(path)).map(|r| r.reload_config)
    }

    #[test]
    fn config_files_ask_for_a_reload() {
        let set = set();
        assert_eq!(kind(&set, "/w/build-targets.toml"), Some(true));
        assert_eq!(kind(&set, "/w/.env"), Some(true));
        assert_eq!(kind(&set, "/w/config/build-profile.toml"), Some(true));
        assert_eq!(kind(&set, "/w/config/profiles/docs.toml"), Some(true));
        assert_eq!(kind(&set, "/w/config/assets/fonts/New.otf"), Some(true));
    }

    #[test]
    fn sources_and_inputs_ask_for_a_plain_rebuild() {
        let set = set();
        assert_eq!(kind(&set, "/w/docs/src/index.md"), Some(false));
        assert_eq!(kind(&set, "/w/docs/src/new/chapter.md"), Some(false));
        assert_eq!(kind(&set, "/w/shared/part.md"), Some(false));
    }

    #[test]
    fn other_files_are_ignored() {
        let set = set();
        assert_eq!(kind(&set, "/w/dist/docs/docs.pdf"), None);
        assert_eq!(kind(&set, "/w/.puzzle/docs/assembled.md"), None);
        assert_eq!(kind(&set, "/w/shared/other.md"), None);
        assert_eq!(kind(&set, "/w/README.md"), None);
        assert_eq!(kind(&set, "/w/docs/assets/generated/a.svg"), None);
    }

    #[test]
    fn editor_scratch_files_are_ignored_except_exact_inputs() {
        let set = set();
        for name in [
            "/w/docs/src/.index.md.swp",
            "/w/docs/src/index.md~",
            "/w/docs/src/.#index.md",
            "/w/docs/src/#index.md#",
            "/w/docs/src/4913",
            "/w/config/build-profile.toml.tmp",
        ] {
            assert_eq!(kind(&set, name), None, "{name}");
        }
        let mut set = set;
        set.set_inputs([PathBuf::from("/w/shared/x.tmp")]);
        assert_eq!(kind(&set, "/w/shared/x.tmp"), Some(false));
    }

    #[test]
    fn a_batch_asks_for_a_reload_when_any_event_does() {
        let set = set();
        let source = PathBuf::from("/w/docs/src/index.md");
        let config = PathBuf::from("/w/config/build-profile.toml");
        let noise = PathBuf::from("/w/dist/docs/docs.pdf");
        let batch = |paths: &[&PathBuf]| classify_batch(&set, paths.iter().copied());
        assert_eq!(batch(&[&noise]), None);
        assert_eq!(batch(&[&noise, &source]), Some(Request::default()));
        assert_eq!(
            batch(&[&source, &noise, &config]),
            Some(Request {
                reload_config: true
            })
        );
        assert_eq!(batch(&[]), None);
    }

    #[test]
    fn directories_cover_inputs_outside_the_source_tree_once() {
        let set = set();
        let dirs = set.directories();
        assert_eq!(dirs.get(Path::new("/w")), Some(&false));
        assert_eq!(dirs.get(Path::new("/w/config")), Some(&true));
        assert_eq!(dirs.get(Path::new("/w/docs/src")), Some(&true));
        assert_eq!(dirs.get(Path::new("/w/shared")), Some(&false));
        assert_eq!(dirs.len(), 4);
    }

    #[test]
    fn the_comment_file_is_watched_and_never_asks_for_a_build() {
        // Also when it is in a directory where every other file does.
        for file in ["/w/reviews/docs.json", "/w/config/reviews/docs.json"] {
            let mut set = set();
            assert!(!set.is_review_file(Path::new(file)));
            set.set_review_file(Some(PathBuf::from(file)));
            assert!(set.is_review_file(Path::new(file)));
            assert_eq!(kind(&set, file), None);
        }
        let mut set = set();
        set.set_review_file(Some(PathBuf::from("/w/reviews/docs.json")));
        assert_eq!(set.directories().get(Path::new("/w/reviews")), Some(&false));
    }

    #[test]
    fn a_failed_build_keeps_the_files_of_the_earlier_one() {
        let earlier = set();
        let mut now = WatchSet::from_parts(Path::new("/w"), Path::new("/w/docs/src"));
        now.set_inputs([PathBuf::from("/w/docs/src/index.md")]);
        now.keep_inputs_of(&earlier);
        assert_eq!(kind(&now, "/w/shared/part.md"), Some(false));
    }
}
