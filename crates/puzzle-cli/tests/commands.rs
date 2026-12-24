//! Process-level checks of the workspace commands: what they print, their
//! exit codes, and which files they write. Every workspace is a temporary
//! directory with made-up content, and nothing reads system fonts or the
//! network.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::cargo::cargo_bin_cmd;
use tempfile::TempDir;

struct Workspace {
    dir: TempDir,
}

impl Workspace {
    /// An empty directory.
    fn empty() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    /// The seed `puzzle init` writes.
    fn init() -> Self {
        let ws = Self::empty();
        let out = ws.run(&["init"]);
        assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
        ws
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.dir.path().join(rel)
    }

    fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.path(rel)).unwrap()
    }

    fn write(&self, rel: &str, text: &str) {
        let path = self.path(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn exists(&self, rel: &str) -> bool {
        self.path(rel).exists()
    }

    fn run(&self, args: &[&str]) -> Output {
        run_in(self.dir.path(), args)
    }
}

fn run_in(dir: &Path, args: &[&str]) -> Output {
    cargo_bin_cmd!("puzzle")
        .args(args)
        .arg("--cwd")
        .arg(dir)
        .args(["--color", "never"])
        .env_remove("PUZZLE_PROFILE")
        .env_remove("PUZZLE_DRAWIO")
        .env_remove("SOURCE_DATE_EPOCH")
        .env_remove("NO_COLOR")
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn code(output: &Output) -> i32 {
    output.status.code().expect("exited with a code")
}

/// A second document next to `docs`, for the commands that take `--target`.
fn two_documents() -> Workspace {
    let ws = Workspace::init();
    let out = ws.run(&["init", "--root", "guide"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    ws
}

/// Only the bundled fonts, so a PDF build needs no font from the system.
const BUNDLED_FONTS: &str =
    "\n[fonts]\nbody = [\"Inter\"]\nheading = [\"Inter\"]\nmono = [\"Intel One Mono\"]\n";

/// A document that makes the PDF template print nothing but Latin text: no
/// front matter (the cover labels for document number, date and author are
/// Japanese), no table of contents (its heading is Japanese), no revision
/// history, stamps or figures. With the bundled fonts only, the build then
/// needs no CJK font from the system.
const LATIN_DOCUMENT: &str = "# Sample Manual\n\n## Overview\n\nThis document has plain text only.\n\n## Details\n\nMore plain text.\n";

fn buildable() -> Workspace {
    let ws = Workspace::init();
    let profile = ws.read("config/build-profile.toml");
    ws.write(
        "config/build-profile.toml",
        &format!("{profile}\n[toc]\nenabled = false\n{BUNDLED_FONTS}"),
    );
    ws.write("docs/src/index.md", LATIN_DOCUMENT);
    ws
}

/// The base names of the fonts a PDF embeds, without the subset prefix.
fn pdf_fonts(path: &Path) -> Vec<String> {
    let document = lopdf::Document::load(path).unwrap();
    let mut names: Vec<String> = document
        .objects
        .values()
        .filter_map(|object| object.as_dict().ok())
        .filter(|dict| {
            dict.get(b"Type")
                .and_then(|t| t.as_name())
                .is_ok_and(|t| t == b"Font")
        })
        .filter_map(|dict| dict.get(b"BaseFont").ok()?.as_name().ok())
        .map(|name| {
            let name = String::from_utf8_lossy(name);
            name.split_once('+')
                .map_or(name.to_string(), |(_, n)| n.to_string())
        })
        .collect();
    names.sort();
    names.dedup();
    names
}

/// Fails when the PDF uses a font the test profile did not ask for: a glyph
/// the bundled fonts lack would be drawn from a system font, or be missing.
fn assert_only_bundled_fonts(path: &Path) {
    let fonts = pdf_fonts(path);
    assert!(!fonts.is_empty(), "no fonts found in {}", path.display());
    for font in &fonts {
        assert!(
            font.starts_with("Inter") || font.starts_with("IntelOneMono"),
            "{font} is not a bundled font: {fonts:?}"
        );
    }
}

/// A copy of the public sample workspace.
fn sample() -> Workspace {
    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy(&entry.path(), &target);
            } else {
                fs::copy(entry.path(), target).unwrap();
            }
        }
    }
    let ws = Workspace::empty();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sample");
    copy(&fixture, ws.dir.path());
    ws
}

mod init {
    use super::*;

    #[test]
    fn seeds_a_workspace() {
        let ws = Workspace::empty();
        let out = ws.run(&["init"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        for file in [
            "build-targets.toml",
            "config/build-profile.toml",
            "config/assets/logo.svg",
            "docs/src/index.md",
            "docs/assets/resources/drawio/.gitkeep",
            "docs/assets/resources/wavedrom/json/.gitkeep",
            ".gitignore",
        ] {
            assert!(ws.exists(file), "{file}");
        }
        assert!(ws.read("config/build-profile.toml").contains("ja-spacing"));
        // The seed is a workspace `puzzle` can load.
        let out = ws.run(&["lint"]);
        assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
    }

    #[test]
    fn an_existing_file_is_a_conflict_until_force() {
        let ws = Workspace::empty();
        ws.write("build-targets.toml", "# mine\n");
        let out = ws.run(&["init"]);
        assert_eq!(code(&out), 1);
        assert!(
            stderr(&out).contains("[E_INIT_CONFLICT]"),
            "{}",
            stderr(&out)
        );
        assert!(stderr(&out).contains("build-targets.toml"));
        // Nothing was written.
        assert_eq!(ws.read("build-targets.toml"), "# mine\n");
        assert!(!ws.exists("config/build-profile.toml"));

        let out = ws.run(&["init", "--force"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert!(ws.read("build-targets.toml").contains("[[targets]]"));
        assert!(ws.exists("docs/src/index.md"));
    }

    #[test]
    fn root_names_the_first_document_of_a_new_workspace() {
        let ws = Workspace::empty();
        let out = ws.run(&["init", "--root", "manual"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert!(ws.exists("manual/src/index.md"));
        assert!(!ws.exists("docs"));
        let targets = ws.read("build-targets.toml");
        assert!(targets.contains("id = \"manual\""), "{targets}");
        assert!(targets.contains("root = \"manual\""), "{targets}");
    }

    #[test]
    fn root_adds_a_document_to_an_existing_workspace() {
        let ws = Workspace::init();
        let profile = ws.read("config/build-profile.toml");
        let docs = ws.read("docs/src/index.md");
        let out = ws.run(&["init", "--root", "guide"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));

        assert!(ws.exists("guide/src/index.md"));
        let targets = ws.read("build-targets.toml");
        assert!(targets.contains("id = \"docs\""), "{targets}");
        assert!(targets.contains("id = \"guide\""), "{targets}");
        // The shared configuration and the first document are as they were.
        assert_eq!(ws.read("config/build-profile.toml"), profile);
        assert_eq!(ws.read("docs/src/index.md"), docs);
        // Both documents are targets now.
        let out = ws.run(&["lint", "--target", "guide"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
    }

    #[test]
    fn root_conflicts_are_not_forced_away() {
        let ws = Workspace::init();
        // The id exists.
        let before = ws.read("build-targets.toml");
        let out = ws.run(&["init", "--root", "docs", "--force"]);
        assert_eq!(code(&out), 1);
        assert!(
            stderr(&out).contains("[E_INIT_CONFLICT]"),
            "{}",
            stderr(&out)
        );
        assert_eq!(ws.read("build-targets.toml"), before);

        // The directory is not empty.
        ws.write("notes/keep.txt", "keep\n");
        let out = ws.run(&["init", "--root", "notes", "--force"]);
        assert_eq!(code(&out), 1);
        assert!(
            stderr(&out).contains("[E_INIT_CONFLICT]"),
            "{}",
            stderr(&out)
        );
        assert_eq!(ws.read("build-targets.toml"), before);
        assert!(!ws.exists("notes/src/index.md"));
    }

    #[test]
    fn a_bad_name_is_a_usage_error() {
        let ws = Workspace::empty();
        let out = ws.run(&["init", "--root", "Bad Name"]);
        assert_eq!(code(&out), 2);
        assert!(stderr(&out).contains("[E_USAGE]"), "{}", stderr(&out));
        assert!(!ws.exists("build-targets.toml"));
    }
}

mod migrate {
    use super::*;

    /// A version 1 workspace with a textlint configuration.
    fn legacy() -> Workspace {
        let ws = Workspace::empty();
        ws.write(
            "build-targets.toml",
            "[[targets]]\nid = \"docs\"\nroot = \"docs\"\n",
        );
        ws.write("docs/src/index.md", "# Title\n\nText.\n");
        ws.write(
            "config/build-profile.toml",
            "version = \"1\"\n\n[template]\ncompanyName = \"Example Co.\"\n",
        );
        ws.write(
            ".textlintrc.json",
            "{\"rules\": {\"preset-ja-spacing\": true}}\n",
        );
        ws
    }

    #[test]
    fn dry_run_shows_the_files_and_writes_nothing() {
        let ws = legacy();
        let before = ws.read("config/build-profile.toml");
        let out = ws.run(&["migrate", "--dry-run"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        let shown = stdout(&out);
        assert!(
            shown.contains("--- config/build-profile.toml ---"),
            "{shown}"
        );
        assert!(shown.contains("version = \"2\""), "{shown}");
        assert!(shown.contains("config/build-profile.v1.toml"), "{shown}");
        assert_eq!(ws.read("config/build-profile.toml"), before);
        assert!(!ws.exists("config/build-profile.v1.toml"));
    }

    #[test]
    fn converts_the_profile_and_keeps_a_copy() {
        let ws = legacy();
        let before = ws.read("config/build-profile.toml");
        let out = ws.run(&["migrate"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert_eq!(ws.read("config/build-profile.v1.toml"), before);
        let profile = ws.read("config/build-profile.toml");
        assert!(profile.contains("version = \"2\""), "{profile}");
        assert!(profile.contains("Example Co."), "{profile}");
        // The result loads.
        let out = ws.run(&["lint", "--target", "docs"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));

        // A second run has nothing to do and writes nothing.
        let out = ws.run(&["migrate"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert_eq!(ws.read("config/build-profile.toml"), profile);
    }

    #[test]
    fn an_existing_copy_is_a_conflict() {
        let ws = legacy();
        ws.write("config/build-profile.v1.toml", "# older copy\n");
        let before = ws.read("config/build-profile.toml");
        let out = ws.run(&["migrate"]);
        assert_eq!(code(&out), 1);
        assert!(
            stderr(&out).contains("[E_MIGRATE_CONFLICT]"),
            "{}",
            stderr(&out)
        );
        assert_eq!(ws.read("config/build-profile.toml"), before);
        assert_eq!(ws.read("config/build-profile.v1.toml"), "# older copy\n");
    }

    #[test]
    fn a_directory_without_a_workspace_fails() {
        let ws = Workspace::empty();
        let out = ws.run(&["migrate"]);
        assert_eq!(code(&out), 1);
        assert!(
            stderr(&out).contains("[E_WORKSPACE_NOT_FOUND]"),
            "{}",
            stderr(&out)
        );
    }
}

mod format {
    use super::*;

    const MESSY: &str = "# Title\n\n## Overview\n\n* one\n* two\n\n## Details\n\nText.\n";

    fn messy() -> Workspace {
        let ws = Workspace::init();
        ws.write("docs/src/index.md", MESSY);
        ws
    }

    #[test]
    fn rewrites_the_sources_and_is_stable() {
        let ws = messy();
        let out = ws.run(&["format"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert!(
            stdout(&out).contains("formatted docs/src/index.md"),
            "{}",
            stdout(&out)
        );
        let text = ws.read("docs/src/index.md");
        assert!(text.contains("- one\n- two"), "{text}");
        // `[numbering]` is on, so the headings are numbered.
        assert!(text.contains("## 1. Overview"), "{text}");
        assert!(text.contains("## 2. Details"), "{text}");

        let out = ws.run(&["format", "--check"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert_eq!(ws.read("docs/src/index.md"), text);
    }

    #[test]
    fn check_fails_when_a_file_would_change_and_writes_nothing() {
        let ws = messy();
        let out = ws.run(&["format", "--check"]);
        assert_eq!(code(&out), 1);
        assert!(
            stdout(&out).contains("would change docs/src/index.md"),
            "{}",
            stdout(&out)
        );
        assert!(
            stderr(&out).contains("[E_FORMAT_CHECK]"),
            "{}",
            stderr(&out)
        );
        assert_eq!(ws.read("docs/src/index.md"), MESSY);
    }

    #[test]
    fn dry_run_lists_the_files_and_succeeds() {
        let ws = messy();
        let out = ws.run(&["format", "--dry-run"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert!(
            stdout(&out).contains("would change docs/src/index.md"),
            "{}",
            stdout(&out)
        );
        assert_eq!(ws.read("docs/src/index.md"), MESSY);
    }

    #[test]
    fn check_and_dry_run_together_are_a_usage_error() {
        let ws = messy();
        let out = ws.run(&["format", "--check", "--dry-run"]);
        assert_eq!(code(&out), 2);
        assert!(stderr(&out).starts_with("[E_USAGE]"), "{}", stderr(&out));
        assert_eq!(ws.read("docs/src/index.md"), MESSY);
    }

    #[test]
    fn section_numbers_can_be_removed() {
        let ws = messy();
        ws.run(&["format"]);
        let out = ws.run(&["format", "--section-numbers", "remove"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        let text = ws.read("docs/src/index.md");
        assert!(text.contains("## Overview"), "{text}");
        assert!(!text.contains("1. Overview"), "{text}");
    }

    #[test]
    fn target_narrows_the_files() {
        let ws = two_documents();
        ws.write("docs/src/index.md", MESSY);
        ws.write("guide/src/index.md", MESSY);
        let out = ws.run(&["format", "--target", "guide"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert_eq!(ws.read("docs/src/index.md"), MESSY);
        assert!(ws.read("guide/src/index.md").contains("- one"));
    }

    #[test]
    fn an_unknown_target_is_reported() {
        let ws = messy();
        let out = ws.run(&["format", "--target", "nope"]);
        assert_eq!(code(&out), 1);
        assert!(
            stderr(&out).contains("[E_TARGET_UNKNOWN]"),
            "{}",
            stderr(&out)
        );
        assert_eq!(ws.read("docs/src/index.md"), MESSY);
    }

    #[test]
    fn disabled_format_does_nothing() {
        let ws = messy();
        let profile = ws.read("config/build-profile.toml");
        ws.write(
            "config/build-profile.toml",
            &format!("{profile}\n[format]\nenabled = false\n"),
        );
        let out = ws.run(&["format"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert!(
            stdout(&out).contains("format is disabled"),
            "{}",
            stdout(&out)
        );
        assert_eq!(ws.read("docs/src/index.md"), MESSY);
    }

    #[test]
    fn patterns_choose_the_files() {
        let ws = messy();
        let profile = ws.read("config/build-profile.toml");
        ws.write(
            "config/build-profile.toml",
            &format!("{profile}\n[format]\npatterns = [\"notes/*.md\"]\n"),
        );
        ws.write("notes/a.md", "* a\n");
        ws.write("notes/deep/b.md", "* b\n");
        let out = ws.run(&["format"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        // `*` does not cross a directory.
        assert_eq!(ws.read("notes/a.md"), "- a\n");
        assert_eq!(ws.read("notes/deep/b.md"), "* b\n");
        assert_eq!(ws.read("docs/src/index.md"), MESSY);
    }

    const INDEX: &str = "# Manual\n\n## Start\n\n[include](a.md)\n\n[include](b.md)\n\n[include](parts/c.md)\n\n## End\n";

    /// An index that includes three section files, one of which includes a
    /// fourth.
    fn split() -> Workspace {
        let ws = Workspace::init();
        ws.write("docs/src/index.md", INDEX);
        ws.write("docs/src/a.md", "## Alpha\n\n### Alpha sub\n");
        ws.write("docs/src/b.md", "## Beta\n\n### Beta sub\n\n## Beta two\n");
        ws.write(
            "docs/src/parts/c.md",
            "## Gamma\n\n[include](d.md)\n\n## Gamma two\n",
        );
        ws.write("docs/src/parts/d.md", "### Gamma nested\n\n## Nested two\n");
        ws
    }

    #[test]
    fn numbers_continue_across_included_files() {
        let ws = split();
        let out = ws.run(&["format"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert!(ws.read("docs/src/index.md").contains("## 1. Start"));
        assert!(ws.read("docs/src/index.md").contains("## 8. End"));
        assert_eq!(
            ws.read("docs/src/a.md"),
            "## 2. Alpha\n\n### 2.1. Alpha sub\n"
        );
        assert_eq!(
            ws.read("docs/src/b.md"),
            "## 3. Beta\n\n### 3.1. Beta sub\n\n## 4. Beta two\n"
        );
        assert_eq!(
            ws.read("docs/src/parts/c.md"),
            "## 5. Gamma\n\n[include](d.md)\n\n## 7. Gamma two\n"
        );
        assert_eq!(
            ws.read("docs/src/parts/d.md"),
            "### 5.1. Gamma nested\n\n## 6. Nested two\n"
        );
    }

    #[test]
    fn formatting_again_changes_nothing() {
        let ws = split();
        ws.run(&["format"]);
        let before = ws.read("docs/src/parts/d.md");
        let out = ws.run(&["format", "--check"]);
        assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
        assert!(
            stdout(&out).contains(", 0 would change"),
            "{}",
            stdout(&out)
        );
        let out = ws.run(&["format"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert!(stdout(&out).contains(", 0 changed"), "{}", stdout(&out));
        assert_eq!(ws.read("docs/src/parts/d.md"), before);
    }

    #[test]
    fn check_and_dry_run_name_only_the_files_with_wrong_numbers() {
        let ws = split();
        ws.run(&["format"]);
        // Numbered file by file, which is what the build disagrees with.
        let wrong = "## 1. Beta\n\n### 1.1. Beta sub\n\n## 2. Beta two\n";
        ws.write("docs/src/b.md", wrong);
        for flag in ["--check", "--dry-run"] {
            let out = ws.run(&["format", flag]);
            let shown = stdout(&out);
            assert!(shown.contains("would change docs/src/b.md"), "{shown}");
            assert_eq!(shown.matches("would change docs/src").count(), 1, "{shown}");
            assert_eq!(code(&out), i32::from(flag == "--check"), "{shown}");
            assert_eq!(ws.read("docs/src/b.md"), wrong);
        }
        let out = ws.run(&["format"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert_eq!(
            ws.read("docs/src/b.md"),
            "## 3. Beta\n\n### 3.1. Beta sub\n\n## 4. Beta two\n"
        );
    }

    #[test]
    fn a_file_in_two_documents_keeps_its_own_documents_numbers() {
        let ws = split();
        ws.run(&["init", "--root", "guide"]);
        ws.write(
            "guide/src/index.md",
            "# Guide\n\n## Intro\n\n[include](../../docs/src/b.md)\n\n## Outro\n",
        );
        let out = ws.run(&["format"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        // docs numbers b.md in its own document; guide only counts it.
        assert_eq!(
            ws.read("docs/src/b.md"),
            "## 3. Beta\n\n### 3.1. Beta sub\n\n## 4. Beta two\n"
        );
        // Intro 1, then b's two sections (2 and 3), then Outro.
        assert!(ws.read("guide/src/index.md").contains("## 4. Outro"));
        let out = ws.run(&["format", "--check"]);
        assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
    }

    #[test]
    fn a_file_no_document_includes_is_numbered_on_its_own() {
        let ws = split();
        ws.write("docs/src/loose.md", "## Loose\n\n## Loose two\n");
        ws.run(&["format"]);
        assert_eq!(
            ws.read("docs/src/loose.md"),
            "## 1. Loose\n\n## 2. Loose two\n"
        );
    }

    #[test]
    fn a_missing_include_fails_the_document_and_writes_none_of_its_files() {
        let ws = split();
        let broken = format!("{INDEX}\n[include](gone.md)\n");
        ws.write("docs/src/index.md", &broken);
        let out = ws.run(&["format"]);
        assert_eq!(code(&out), 1);
        assert!(
            stderr(&out).contains("[E_DOC_INCLUDE_NOT_FOUND]"),
            "{}",
            stderr(&out)
        );
        assert_eq!(ws.read("docs/src/index.md"), broken);
        assert_eq!(ws.read("docs/src/a.md"), "## Alpha\n\n### Alpha sub\n");
    }

    #[test]
    fn removing_numbers_works_file_by_file() {
        let ws = split();
        ws.run(&["format"]);
        let out = ws.run(&["format", "--section-numbers", "remove"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert_eq!(ws.read("docs/src/a.md"), "## Alpha\n\n### Alpha sub\n");
    }

    #[test]
    fn a_shared_file_included_many_times_numbers_every_place() {
        let ws = Workspace::init();
        let includes = "[include](shared.md)\n\n".repeat(30);
        ws.write(
            "docs/src/index.md",
            &format!("# Manual\n\n## Start\n\n{includes}## End\n"),
        );
        ws.write("docs/src/shared.md", "## Shared\n\n### Sub\n");
        let out = ws.run(&["format"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        // The file is written with the numbers of its first place; the thirty
        // places advance the counters by one section each.
        assert_eq!(
            ws.read("docs/src/shared.md"),
            "## 2. Shared\n\n### 2.1. Sub\n"
        );
        assert!(ws.read("docs/src/index.md").ends_with("## 32. End\n"));
        let out = ws.run(&["format", "--check"]);
        assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
    }

    #[test]
    fn files_that_include_each_other_twice_are_walked_once_each() {
        // Walking every place of a ladder in which each file includes the next
        // twice takes 2^LEVELS steps. Each file is numbered once and then only
        // advances the counters.
        const LEVELS: u32 = 24;
        let ws = Workspace::init();
        ws.write(
            "docs/src/index.md",
            "# Manual\n\n## Start\n\n[include](f0.md)\n\n## End\n",
        );
        for i in 0..LEVELS {
            ws.write(
                &format!("docs/src/f{i}.md"),
                &format!(
                    "## Level {i}\n\n[include](f{n}.md)\n\n[include](f{n}.md)\n",
                    n = i + 1
                ),
            );
        }
        ws.write(&format!("docs/src/f{LEVELS}.md"), "## Leaf\n");
        let out = ws.run(&["format"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        // Start is 1, f0 holds 2^(LEVELS + 1) - 1 sections, End follows them.
        let end = (1u64 << (LEVELS + 1)) + 1;
        assert!(
            ws.read("docs/src/index.md")
                .ends_with(&format!("## {end}. End\n"))
        );
        assert!(ws.read("docs/src/f0.md").starts_with("## 2. Level 0\n"));
        assert!(ws.read("docs/src/f1.md").starts_with("## 3. Level 1\n"));
    }

    /// Writes a chain of `files` files, each including the next, and an index
    /// that includes the first.
    fn chain(ws: &Workspace, files: usize) {
        ws.write(
            "docs/src/index.md",
            "# Manual\n\n## Start\n\n[include](c0.md)\n\n## End\n",
        );
        for i in 0..files {
            let body = if i + 1 < files {
                format!("## Link {i}\n\n[include](c{}.md)\n", i + 1)
            } else {
                format!("## Link {i}\n")
            };
            ws.write(&format!("docs/src/c{i}.md"), &body);
        }
    }

    #[test]
    fn a_long_chain_of_includes_is_numbered() {
        let ws = Workspace::init();
        chain(&ws, 60);
        let out = ws.run(&["format"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert!(ws.read("docs/src/index.md").ends_with("## 62. End\n"));
        assert!(ws.read("docs/src/c59.md").starts_with("## 61. Link 59\n"));
    }

    #[test]
    fn includes_nested_too_deep_fail_the_document_and_write_none_of_its_files() {
        let ws = Workspace::init();
        chain(&ws, 200);
        let index = ws.read("docs/src/index.md");
        let out = ws.run(&["format"]);
        assert_eq!(code(&out), 1, "{}", stderr(&out));
        assert!(
            stderr(&out).contains("[E_DOC_PARSE]") && stderr(&out).contains("nested more than"),
            "{}",
            stderr(&out)
        );
        assert_eq!(ws.read("docs/src/index.md"), index);
        assert_eq!(ws.read("docs/src/c0.md"), "## Link 0\n\n[include](c1.md)\n");
    }

    #[test]
    fn an_included_file_that_starts_with_an_h1_numbers_what_follows_as_the_build_does() {
        let ws = Workspace::init();
        ws.write(
            "docs/src/index.md",
            "# Manual\n\n## Start\n\n[include](part.md)\n\n[include](part.md)\n\n## End\n",
        );
        ws.write("docs/src/part.md", "# Part\n\n## Inner\n");
        let out = ws.run(&["format"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        // The title is the index's H1. Each H1 after it is a chapter: Start is
        // 1, then Part 2 and Inner 3, Part again 4 and Inner 5, so End is 6.
        assert_eq!(ws.read("docs/src/part.md"), "# 2. Part\n\n## 3. Inner\n");
        assert!(ws.read("docs/src/index.md").contains("# Manual\n"));
        assert!(ws.read("docs/src/index.md").ends_with("## 6. End\n"));
        let out = ws.run(&["format", "--check"]);
        assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
    }

    /// Files that must come out of a failed `format` as they went in.
    fn assert_untouched(ws: &Workspace, files: &[(&str, &str)]) {
        for (path, text) in files {
            assert_eq!(ws.read(path), *text, "{path}");
        }
    }

    #[test]
    fn section_numbers_that_overflow_fail_the_document_and_write_nothing() {
        // Each file includes the next twice, so f0 holds more than u32::MAX
        // sections, counted by advancing the numbers and not by walking them.
        const LEVELS: u32 = 33;
        let ws = Workspace::init();
        let index = "# Manual\n\n## Start\n\n[include](f0.md)\n\n## End\n";
        ws.write("docs/src/index.md", index);
        for i in 0..LEVELS {
            ws.write(
                &format!("docs/src/f{i}.md"),
                &format!(
                    "## Level {i}\n\n[include](f{n}.md)\n\n[include](f{n}.md)\n",
                    n = i + 1
                ),
            );
        }
        ws.write(&format!("docs/src/f{LEVELS}.md"), "## Leaf\n");
        let out = ws.run(&["format"]);
        assert_eq!(code(&out), 1, "{}", stderr(&out));
        assert!(
            stderr(&out).contains("[E_DOC_PARSE]")
                && stderr(&out).contains("more sections than a section number can count"),
            "{}",
            stderr(&out)
        );
        assert_untouched(
            &ws,
            &[
                ("docs/src/index.md", index),
                (
                    "docs/src/f0.md",
                    "## Level 0\n\n[include](f1.md)\n\n[include](f1.md)\n",
                ),
                ("docs/src/f33.md", "## Leaf\n"),
            ],
        );
    }

    #[test]
    fn a_file_reached_after_a_failure_is_not_written() {
        let ws = Workspace::init();
        let profile = ws.read("config/build-profile.toml");
        ws.write(
            "config/build-profile.toml",
            &format!("{profile}\n[format]\npatterns = [\"docs/src/**/*.md\", \"shared/*.md\"]\n"),
        );
        let index = "# Manual\n\n[include](c0.md)\n\n[include](../../shared/common.md)\n\n## End\n";
        ws.write("docs/src/index.md", index);
        // The chain is too deep, so the walk stops inside it and never gets to
        // `common.md`, which no target's root holds.
        for i in 0..70 {
            let body = format!("## Link {i}\n\n[include](c{}.md)\n", i + 1);
            ws.write(&format!("docs/src/c{i}.md"), &body);
        }
        ws.write("docs/src/c70.md", "## Last\n");
        ws.write("shared/common.md", "## Common\n");
        let out = ws.run(&["format"]);
        assert_eq!(code(&out), 1, "{}", stderr(&out));
        assert!(
            stderr(&out).contains("nested more than"),
            "{}",
            stderr(&out)
        );
        assert_untouched(
            &ws,
            &[
                ("docs/src/index.md", index),
                ("shared/common.md", "## Common\n"),
            ],
        );
        // A file no failed document reaches is still written.
        ws.write("shared/other.md", "## Other\n");
        ws.run(&["format"]);
        assert_eq!(ws.read("shared/other.md"), "## 1. Other\n");
    }

    #[test]
    fn a_file_a_failed_document_reaches_is_not_written_for_another_target() {
        let ws = Workspace::init();
        ws.run(&["init", "--root", "guide"]);
        // `docs` fails on the depth limit, and includes a file of `guide`.
        let docs =
            "# Manual\n\n[include](c0.md)\n\n[include](../../guide/src/shared.md)\n\n## End\n";
        ws.write("docs/src/index.md", docs);
        for i in 0..70 {
            let body = format!("## Link {i}\n\n[include](c{}.md)\n", i + 1);
            ws.write(&format!("docs/src/c{i}.md"), &body);
        }
        ws.write("docs/src/c70.md", "## Last\n");
        // `guide` is fine, and includes the same file.
        ws.write(
            "guide/src/index.md",
            "# Guide\n\n## Intro\n\n[include](shared.md)\n\n## Outro\n",
        );
        ws.write("guide/src/shared.md", "## Shared\n");
        let out = ws.run(&["format"]);
        assert_eq!(code(&out), 1, "{}", stderr(&out));
        assert!(
            stderr(&out).contains("nested more than"),
            "{}",
            stderr(&out)
        );
        // The failed document reaches `shared.md`, so it stays as it was,
        // though `guide` could number it.
        assert_untouched(&ws, &[("guide/src/shared.md", "## Shared\n")]);
        // The index of `guide` is reached by no failed document.
        assert!(
            ws.read("guide/src/index.md").contains("## 1. Intro"),
            "{}",
            ws.read("guide/src/index.md")
        );
    }

    /// Writes `d0.md` to `d{len - 1}.md`, each including the next, and
    /// `w0.md` to `w{len - 1}.md`, each including the next, the last
    /// including `d0.md`.
    fn two_routes(ws: &Workspace, deep: usize, wrap: usize) {
        for i in 0..deep {
            let body = if i + 1 < deep {
                format!("## Deep {i}\n\n[include](d{}.md)\n", i + 1)
            } else {
                format!("## Deep {i}\n")
            };
            ws.write(&format!("docs/src/d{i}.md"), &body);
        }
        for i in 0..wrap {
            let next = if i + 1 < wrap {
                format!("w{}.md", i + 1)
            } else {
                "d0.md".to_owned()
            };
            ws.write(
                &format!("docs/src/w{i}.md"),
                &format!("## Wrap {i}\n\n[include]({next})\n"),
            );
        }
    }

    #[test]
    fn the_depth_limit_holds_for_a_file_included_again_in_either_order() {
        // The index is 1 file deep, `d` has 40 files, and `w` has 30 before it:
        // `d0.md` is fine straight under the index and too deep under `w`.
        for order in [["d0.md", "w0.md"], ["w0.md", "d0.md"]] {
            let ws = Workspace::init();
            two_routes(&ws, 40, 30);
            let index = format!(
                "# Manual\n\n[include]({})\n\n[include]({})\n",
                order[0], order[1]
            );
            ws.write("docs/src/index.md", &index);
            let out = ws.run(&["format"]);
            assert_eq!(code(&out), 1, "{order:?}: {}", stderr(&out));
            assert!(
                stderr(&out).contains("[E_DOC_PARSE]") && stderr(&out).contains("nested more than"),
                "{order:?}: {}",
                stderr(&out)
            );
            assert_untouched(
                &ws,
                &[
                    ("docs/src/index.md", &index),
                    ("docs/src/d39.md", "## Deep 39\n"),
                ],
            );
        }
    }

    #[test]
    fn a_file_included_again_within_the_depth_limit_is_numbered() {
        for order in [["d0.md", "w0.md"], ["w0.md", "d0.md"]] {
            let ws = Workspace::init();
            two_routes(&ws, 40, 10);
            ws.write(
                "docs/src/index.md",
                &format!(
                    "# Manual\n\n[include]({})\n\n[include]({})\n",
                    order[0], order[1]
                ),
            );
            let out = ws.run(&["format"]);
            assert_eq!(code(&out), 0, "{order:?}: {}", stderr(&out));
        }
    }

    #[test]
    fn remove_strips_chapter_h1_numbers_of_included_files() {
        let ws = Workspace::init();
        ws.write(
            "docs/src/index.md",
            "# Manual\n\n## Start\n\n[include](part.md)\n\n## End\n",
        );
        ws.write("docs/src/part.md", "# Part\n\n## Inner\n");
        // Not included by the index, so it stays a file of its own: its first
        // H1 is a title.
        ws.write("docs/src/loose.md", "# Loose\n\n# Second\n");
        let out = ws.run(&["format"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert_eq!(ws.read("docs/src/part.md"), "# 2. Part\n\n## 3. Inner\n");
        assert_eq!(ws.read("docs/src/loose.md"), "# Loose\n\n# 1. Second\n");

        let out = ws.run(&["format", "--section-numbers", "remove", "--check"]);
        assert_eq!(code(&out), 1, "{}", stdout(&out));
        assert!(stdout(&out).contains("would change docs/src/part.md"));
        let out = ws.run(&["format", "--section-numbers", "remove"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert_eq!(ws.read("docs/src/part.md"), "# Part\n\n## Inner\n");
        assert_eq!(
            ws.read("docs/src/index.md"),
            "# Manual\n\n## Start\n\n[include](part.md)\n\n## End\n"
        );
        assert_eq!(ws.read("docs/src/loose.md"), "# Loose\n\n# Second\n");
        let out = ws.run(&["format", "--section-numbers", "remove", "--check"]);
        assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));

        // Adding again gives what the first run gave.
        let out = ws.run(&["format", "--section-numbers", "add"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert_eq!(ws.read("docs/src/part.md"), "# 2. Part\n\n## 3. Inner\n");
    }

    #[test]
    fn the_style_switch_in_the_docs_works_across_included_files() {
        // `docs/commands.md`: run `remove`, change the style, run `add`.
        let ws = Workspace::init();
        ws.write(
            "docs/src/index.md",
            "# Manual\n\n## Start\n\n[include](part.md)\n\n## End\n",
        );
        ws.write("docs/src/part.md", "# Part\n\n## Inner\n");
        let out = ws.run(&["format"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert_eq!(ws.read("docs/src/part.md"), "# 2. Part\n\n## 3. Inner\n");

        let out = ws.run(&["format", "--section-numbers", "remove"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        let profile = ws.read("config/build-profile.toml");
        ws.write(
            "config/build-profile.toml",
            &format!("{profile}\n[numbering]\nstyle = \"1\"\n"),
        );
        let out = ws.run(&["format"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert_eq!(ws.read("docs/src/part.md"), "# 2 Part\n\n## 3 Inner\n");
        assert!(ws.read("docs/src/index.md").contains("## 4 End"));
        let out = ws.run(&["format", "--check"]);
        assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
    }
}

mod unnumber {
    use super::*;

    const NUMBERED: &str =
        "# Title\n\n## Overview\n\n1.1 First paragraph.\n\n1.2 Second paragraph.\n";

    #[test]
    fn removes_paragraph_numbers() {
        let ws = Workspace::init();
        ws.write("docs/src/index.md", NUMBERED);

        let out = ws.run(&["unnumber", "--check"]);
        assert_eq!(code(&out), 1);
        assert!(
            stderr(&out).contains("[E_UNNUMBER_CHECK]"),
            "{}",
            stderr(&out)
        );
        assert_eq!(ws.read("docs/src/index.md"), NUMBERED);

        let out = ws.run(&["unnumber", "--dry-run"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert_eq!(ws.read("docs/src/index.md"), NUMBERED);

        let out = ws.run(&["unnumber"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert_eq!(
            ws.read("docs/src/index.md"),
            "# Title\n\n## Overview\n\nFirst paragraph.\n\nSecond paragraph.\n"
        );

        let out = ws.run(&["unnumber", "--check"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
    }

    #[test]
    fn check_and_dry_run_together_are_a_usage_error() {
        let ws = Workspace::init();
        let out = ws.run(&["unnumber", "--check", "--dry-run"]);
        assert_eq!(code(&out), 2);
    }
}

mod lint {
    use super::*;

    /// A space inside full-width parentheses, which `ja-spacing` objects to.
    const FLAWED: &str = "# Title\n\n## Overview\n\n（ これは例です）\n";

    #[test]
    fn a_finding_fails_with_1_and_names_the_rule() {
        let ws = Workspace::init();
        ws.write("docs/src/index.md", FLAWED);
        let out = ws.run(&["lint"]);
        assert_eq!(code(&out), 1);
        let shown = stdout(&out);
        assert!(shown.contains("docs/src/index.md"), "{shown}");
        assert!(
            shown.contains("ja-spacing/ja-no-space-around-parentheses"),
            "{shown}"
        );
        assert!(
            stderr(&out).contains("[E_LINT_FAILURE]"),
            "{}",
            stderr(&out)
        );
        assert_eq!(ws.read("docs/src/index.md"), FLAWED);
    }

    #[test]
    fn fix_repairs_the_source() {
        let ws = Workspace::init();
        ws.write("docs/src/index.md", FLAWED);
        let out = ws.run(&["lint", "--fix"]);
        assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
        assert!(stdout(&out).contains("Fixed 1 problem"), "{}", stdout(&out));
        assert_eq!(
            ws.read("docs/src/index.md"),
            "# Title\n\n## Overview\n\n（これは例です）\n"
        );
        let out = ws.run(&["lint"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
    }

    #[test]
    fn warnings_do_not_change_the_exit_code() {
        let ws = Workspace::init();
        let profile = ws.read("config/build-profile.toml");
        // A rule that is not built yet is skipped with a warning.
        ws.write(
            "config/build-profile.toml",
            &format!("{profile}\n[lint.rules]\nno-unknown-rule-xyz = true\n"),
        );
        let out = ws.run(&["lint"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert!(
            stderr(&out).contains("[W_LINT_RULE_UNAVAILABLE]"),
            "{}",
            stderr(&out)
        );

        let out = ws.run(&["lint", "--quiet"]);
        assert_eq!(code(&out), 0);
        assert!(stderr(&out).is_empty(), "{}", stderr(&out));
    }

    #[test]
    fn target_narrows_the_files() {
        let ws = two_documents();
        ws.write("docs/src/index.md", FLAWED);
        let out = ws.run(&["lint", "--target", "guide"]);
        assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
        let out = ws.run(&["lint", "--target", "docs"]);
        assert_eq!(code(&out), 1);
    }

    #[test]
    fn disabled_lint_does_nothing() {
        let ws = Workspace::init();
        ws.write("docs/src/index.md", FLAWED);
        let profile = ws.read("config/build-profile.toml");
        ws.write(
            "config/build-profile.toml",
            &profile.replace("[lint]\n", "[lint]\nenabled = false\n"),
        );
        let out = ws.run(&["lint"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert!(
            stdout(&out).contains("lint is disabled"),
            "{}",
            stdout(&out)
        );
    }

    #[test]
    fn part_of_speech_rules_without_a_dictionary_fail() {
        let ws = Workspace::init();
        let profile = ws.read("config/build-profile.toml");
        ws.write(
            "config/build-profile.toml",
            &profile.replace(
                "presets = [\"ja-spacing\", \"links\"]",
                "presets = [\"ja-technical-writing\"]",
            ),
        );
        let out = ws.run(&["lint"]);
        assert_eq!(code(&out), 1, "{}{}", stdout(&out), stderr(&out));
        assert!(
            stderr(&out).contains("[E_LINT_DICTIONARY]"),
            "{}",
            stderr(&out)
        );
    }

    #[test]
    fn rule_options_reach_the_rule() {
        let ws = Workspace::init();
        ws.write("docs/src/index.md", FLAWED);
        let profile = ws.read("config/build-profile.toml");
        ws.write(
            "config/build-profile.toml",
            &format!("{profile}\n[lint.rules]\nja-no-space-around-parentheses = false\n"),
        );
        let out = ws.run(&["lint"]);
        assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
    }

    /// Appends to `[lint]`, which comes last in the seed profile's `lint` keys.
    fn configure(ws: &Workspace, keys: &str, tables: &str) {
        let profile = ws.read("config/build-profile.toml");
        ws.write(
            "config/build-profile.toml",
            &format!(
                "{}\n{tables}",
                profile.replace("[lint]\n", &format!("[lint]\n{keys}\n"))
            ),
        );
    }

    /// `path:line rule severity` of each finding, and the summary.
    fn json_findings(ws: &Workspace, args: &[&str]) -> (i32, Vec<String>, serde_json::Value) {
        let out = ws.run(&[&["lint", "--json"], args].concat());
        let report: serde_json::Value = serde_json::from_str(&stdout(&out))
            .unwrap_or_else(|e| panic!("{e}: {}{}", stdout(&out), stderr(&out)));
        assert_eq!(report["format"], "puzzle-lint/v1");
        let mut found = Vec::new();
        for file in report["files"].as_array().unwrap() {
            for f in file["findings"].as_array().unwrap() {
                found.push(format!(
                    "{}:{} {} {}",
                    file["path"].as_str().unwrap(),
                    f["line"],
                    f["rule"].as_str().unwrap(),
                    f["severity"].as_str().unwrap()
                ));
            }
        }
        (code(&out), found, report["summary"].clone())
    }

    const FORBID: &str = "[[lint.forbid]]\npattern = \"適宜\"\nmessage = \"条件を書く\"\n[[lint.forbid]]\npattern = \"等\"\nmessage = \"並べて書く\"\n";

    #[test]
    fn json_lists_links_and_forbidden_words() {
        let ws = Workspace::init();
        configure(&ws, "allow = [\"同等\"]", FORBID);
        ws.write(
            "docs/src/index.md",
            "# Title\n\n[a](#nope)\n\n[b](missing.md)\n\n適宜確認する。\n\n同等\n",
        );
        let (code, found, summary) = json_findings(&ws, &[]);
        assert_eq!(code, 1);
        assert_eq!(
            found,
            [
                "docs/src/index.md:3 links/link-heading error",
                "docs/src/index.md:5 links/link-file error",
                "docs/src/index.md:7 forbid error",
            ]
        );
        assert_eq!(
            summary,
            serde_json::json!({"errors": 3, "warnings": 0, "fixable": 0, "fixed": 0})
        );
    }

    #[test]
    fn a_warning_does_not_fail_and_an_override_switches_a_rule_off() {
        let ws = Workspace::init();
        let forbid = FORBID.replace("条件を書く\"", "条件を書く\"\nseverity = \"warning\"");
        configure(&ws, "", &forbid);
        ws.write("docs/src/index.md", "# Title\n\n適宜確認する。\n");
        let (code, found, summary) = json_findings(&ws, &[]);
        assert_eq!((code, found.len()), (0, 1), "{found:?}");
        assert_eq!(summary["warnings"], 1);

        configure(
            &ws,
            "",
            "[[lint.overrides]]\nfiles = [\"docs/**/index.md\"]\nrules = { forbid = false }\n",
        );
        ws.write("docs/src/other.md", "適宜\n");
        let (_, found, _) = json_findings(&ws, &[]);
        assert_eq!(found, ["docs/src/other.md:1 forbid warning"]);
    }

    #[test]
    fn heading_links_are_checked_over_the_whole_document() {
        let ws = Workspace::init();
        ws.write(
            "docs/src/index.md",
            "# Title\n\n[in the part](#12-見出し注)\n\n[include](part.md)\n",
        );
        ws.write(
            "docs/src/part.md",
            "## 1.2. 見出し（注）\n\ntext\n\n[x](#12-見出し（注）)\n",
        );
        let out = ws.run(&["lint"]);
        assert_eq!(code(&out), 1, "{}{}", stdout(&out), stderr(&out));
        let shown = stdout(&out);
        assert!(shown.contains("docs/src/part.md"), "{shown}");
        assert!(!shown.contains("docs/src/index.md"), "{shown}");
        assert!(shown.contains("5:1"), "{shown}");
        assert!(shown.contains("did you mean `#12-見出し注`?"), "{shown}");
    }

    #[test]
    fn a_reference_link_is_reported_where_it_is() {
        let ws = Workspace::init();
        ws.write(
            "docs/src/index.md",
            "# Title\n\n[inline](#gone)\n\n前文 [ref][q]\n\n[q]: #gone\n",
        );
        let shown = stdout(&ws.run(&["lint"]));
        assert!(shown.contains("3:1 "), "{shown}");
        assert!(shown.contains("5:4 "), "{shown}");
        assert!(shown.contains("2 problems"), "{shown}");
    }

    #[test]
    fn json_of_a_disabled_lint_is_empty() {
        let ws = Workspace::init();
        ws.write("docs/src/index.md", FLAWED);
        configure(&ws, "enabled = false", "");
        let (code, found, summary) = json_findings(&ws, &[]);
        assert_eq!((code, found.len()), (0, 0));
        assert_eq!(summary["errors"], 0);
    }

    /// Answers every request with the status in its path (`/404`).
    fn status_server() -> u16 {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                let request = lines.next().unwrap().unwrap();
                while lines.next().is_some_and(|l| l.is_ok_and(|l| !l.is_empty())) {}
                let status = request.split(['/', ' ']).nth(2).unwrap().to_owned();
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
            }
        });
        port
    }

    #[test]
    fn external_asks_the_urls() {
        let ws = Workspace::init();
        let port = status_server();
        // A port that was free a moment ago: the connection is refused.
        let closed = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let at = |path: &str| format!("[x](http://127.0.0.1:{port}/{path})\n\n");
        ws.write(
            "docs/src/index.md",
            &format!(
                "# Title\n\n{}{}{}[x](http://127.0.0.1:{closed}/)\n",
                at("200#top"),
                at("404"),
                at("503")
            ),
        );
        let (code, found, _) = json_findings(&ws, &["--external"]);
        assert_eq!(code, 1);
        assert_eq!(
            found,
            [
                "docs/src/index.md:5 links/link-url error",
                "docs/src/index.md:7 links/link-url warning",
                "docs/src/index.md:9 links/link-url error",
            ]
        );
        let (code, found, _) = json_findings(&ws, &[]);
        assert_eq!((code, found.len()), (0, 0));
    }
}

mod review {
    use super::*;

    /// The comment file of `docs`: 1 waits for the agent, 2 for the reviewer, 3 is resolved,
    /// 4 is a draft.
    fn commented() -> Workspace {
        let ws = Workspace::init();
        let anchor = serde_json::json!({
            "quote": "the interval\nis 60 s", "heading": "2. Sending", "position": "changed",
            "current": "the interval is 30 s",
            "sources": [{"file": "docs/src/index.md", "first": 5, "last": 6}],
            "element": {"id": "main.U1", "source": "model/hardware.yaml:34"},
            "prefix": "", "suffix": "", "before": "", "after": "",
            "nth": 0, "of": 1, "unique": []
        });
        let message = |author: &str, body: &str, draft: bool| serde_json::json!({"author": author, "at": 1_766_467_200, "body": body, "draft": draft});
        let file = serde_json::json!({
            "format": "puzzle-review/v1", "target": "docs", "next": 5,
            "comments": [
                {"id": 1, "resolved": false, "anchor": anchor,
                 "messages": [message("reviewer", "Why?\nSay it.", false)]},
                {"id": 2, "resolved": false, "anchor": null,
                 "messages": [message("reviewer", "Too long.", false), message("agent", "Cut.", false)]},
                {"id": 3, "resolved": true, "anchor": null,
                 "messages": [message("reviewer", "Old.", false)]},
                {"id": 4, "resolved": false, "anchor": null,
                 "messages": [message("reviewer", "Not se", true)]},
            ]
        });
        ws.write(".puzzle/_review/docs.json", &file.to_string());
        ws
    }

    fn ids(out: &Output) -> Vec<String> {
        assert_eq!(code(out), 0, "{}", stderr(out));
        let value: serde_json::Value = serde_json::from_str(&stdout(out)).unwrap();
        assert_eq!(value["format"], "puzzle-review/v1");
        assert_eq!(value["drafts"], 1);
        value["comments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                format!(
                    "{} {}",
                    c["id"].as_str().unwrap(),
                    c["turn"].as_str().unwrap()
                )
            })
            .collect()
    }

    #[test]
    fn list_shows_what_was_sent() {
        let ws = commented();
        assert_eq!(
            ids(&ws.run(&["review", "list", "--json"])),
            ["docs/1 agent", "docs/2 reviewer"]
        );
        assert_eq!(
            ids(&ws.run(&["review", "list", "--json", "--all"])),
            ["docs/1 agent", "docs/2 reviewer", "docs/3 done"]
        );
        let out = ws.run(&["review", "list", "--target", "docs"]);
        assert_eq!(
            stdout(&out),
            "docs/1  [agent]  docs/src/index.md:5-6  2. Sending\n  > the interval is 60 s\n  now: the interval is 30 s\n  element: main.U1 (model/hardware.yaml:34)\n  reviewer: Why?\n    Say it.\ndocs/2  [reviewer]  the whole document\n  reviewer: Too long.\n  agent: Cut.\n2 comments, 1 for the agent; 1 draft not sent\n"
        );

        let out = ws.run(&["review", "list", "--json"]);
        let value: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
        let first = value["comments"][0].as_object().unwrap();
        let mut keys: Vec<&str> = first.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "current", "element", "heading", "id", "messages", "position", "quote", "sources",
                "target", "turn"
            ]
        );
        assert_eq!(first["quote"], "the interval is 60 s");
    }

    #[test]
    fn reply_gives_the_turn_back() {
        let ws = commented();
        let out = ws.run(&["review", "reply", "docs/1", "It is 30 s now."]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert_eq!(
            ids(&ws.run(&["review", "list", "--json"])),
            ["docs/1 reviewer", "docs/2 reviewer"]
        );
        assert!(ws.read(".puzzle/_review/docs.json").contains("Not se"));

        for (id, exit, expected) in [
            ("docs/3", 1, "E_REVIEW_COMMENT"),
            // A draft is not there for the agent.
            ("docs/4", 1, "E_REVIEW_COMMENT"),
            ("docs/9", 1, "E_REVIEW_COMMENT"),
            ("nope/1", 1, "E_TARGET_UNKNOWN"),
            ("docs", 2, "E_USAGE"),
        ] {
            let out = ws.run(&["review", "reply", id, "x"]);
            assert_eq!(code(&out), exit, "{id}: {}", stderr(&out));
            assert!(stderr(&out).contains(expected), "{id}: {}", stderr(&out));
        }
        assert_eq!(code(&ws.run(&["review", "reply", "docs/1", " "])), 2);
    }

    #[test]
    fn reply_reads_standard_input() {
        let ws = commented();
        cargo_bin_cmd!("puzzle")
            .args(["review", "reply", "docs/1", "-", "--cwd"])
            .arg(ws.dir.path())
            .write_stdin("From a pipe.\n")
            .assert()
            .success();
        assert!(
            ws.read(".puzzle/_review/docs.json")
                .contains("\"From a pipe.\"")
        );
    }

    #[test]
    fn wait_ends_with_a_comment_or_with_the_time() {
        let ws = commented();
        assert_eq!(
            ids(&ws.run(&["review", "wait", "--json"])),
            ["docs/1 agent"]
        );
        ws.run(&["review", "reply", "docs/1", "x"]);
        assert!(ids(&ws.run(&["review", "wait", "--json", "--timeout", "0"])).is_empty());
    }

    #[test]
    fn a_broken_comment_file_stops_and_stays() {
        let ws = commented();
        ws.write(".puzzle/_review/docs.json", "{");
        for args in [&["review", "list"][..], &["review", "reply", "docs/1", "x"]] {
            let out = ws.run(args);
            assert_eq!(code(&out), 1);
            assert!(
                stderr(&out).contains("[E_REVIEW_STORE]"),
                "{}",
                stderr(&out)
            );
        }
        assert_eq!(ws.read(".puzzle/_review/docs.json"), "{");
    }

    #[test]
    fn the_directory_is_configurable() {
        let ws = commented();
        let file = ws.read(".puzzle/_review/docs.json");
        ws.write("reviews/docs.json", &file);
        ws.write(".puzzle/_review/docs.json", "{");
        let profile = ws.read("config/build-profile.toml");
        ws.write(
            "config/build-profile.toml",
            &format!("{profile}\n[review]\ndir = \"reviews\"\n"),
        );
        assert_eq!(ids(&ws.run(&["review", "list", "--json"])).len(), 2);
    }

    #[test]
    fn several_targets_need_a_choice() {
        let ws = two_documents();
        let out = ws.run(&["review", "--no-open"]);
        assert_eq!(code(&out), 2);
        assert!(
            stderr(&out).contains("review needs --target"),
            "{}",
            stderr(&out)
        );
        let out = ws.run(&["review", "list", "--no-open"]);
        assert_eq!(code(&out), 2);
    }
}

mod theme {
    use super::*;

    const PROFILE: &str = "# my profile\nversion = \"2\"\n\n[cover]\n# the cover pattern\ntheme = \"mosaic\"  # default\n\n[theme]\nid = \"@puzzle/blueprint\"\n";

    fn themed() -> Workspace {
        let ws = Workspace::init();
        ws.write("config/build-profile.toml", PROFILE);
        ws
    }

    const DESIGNS: [(&str, &str, &str); 5] = [
        ("blueprint", "mosaic", "blue"),
        ("formal", "standard", "navy"),
        ("datasheet", "headerbar", "green"),
        ("report", "dark", "charcoal"),
        ("classic", "frame", "mono"),
    ];
    const PALETTES: [&str; 8] = [
        "blue", "navy", "teal", "green", "orange", "charcoal", "burgundy", "mono",
    ];

    #[test]
    fn list_names_the_designs_and_the_colour_themes_apart() {
        let ws = Workspace::empty();
        let out = ws.run(&["theme", "list"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        let listing = stdout(&out);
        let at = |needle: &str| {
            listing
                .find(needle)
                .unwrap_or_else(|| panic!("{needle}: {listing}"))
        };
        assert!(at("designs:") < at("colour themes:"), "{listing}");
        let (designs, palettes) = listing.split_at(at("colour themes:"));
        for (id, cover, colors) in DESIGNS {
            let line = designs
                .lines()
                .find(|l| l.trim_start().starts_with(&format!("@puzzle/{id} ")))
                .unwrap_or_else(|| panic!("{id}: {designs}"));
            assert!(line.contains(&format!("default: {cover}")), "{line}");
            assert!(
                line.contains(&format!("default colour theme: {colors}")),
                "{line}"
            );
        }
        for id in PALETTES {
            assert!(
                palettes
                    .lines()
                    .any(|l| l.trim_start().starts_with(&format!("{id} "))),
                "{id}: {palettes}"
            );
            assert!(
                !designs.contains(&format!("\n  {id} ")),
                "{id} listed as a design"
            );
        }
    }

    #[test]
    fn show_describes_a_design_and_a_colour_theme() {
        let ws = Workspace::empty();
        for (id, _, colors) in DESIGNS {
            for reference in [id.to_owned(), format!("@puzzle/{id}")] {
                let out = ws.run(&["theme", "show", &reference]);
                assert_eq!(code(&out), 0, "{}", stderr(&out));
                let shown = stdout(&out);
                assert!(shown.contains(&format!("id: @puzzle/{id}")), "{shown}");
                assert!(shown.contains("cover themes:"), "{shown}");
                assert!(shown.contains("fonts: body"), "{shown}");
                assert!(
                    shown.contains(&format!("default colors: {colors}")),
                    "{shown}"
                );
                assert!(shown.contains("  accent  #"), "{shown}");
            }
        }
        let out = ws.run(&["theme", "show", "formal"]);
        assert!(
            stdout(&out).contains("fonts: body Noto Serif CJK JP; heading Noto Sans CJK JP"),
            "{}",
            stdout(&out)
        );

        // A colour theme shows every role.
        for id in PALETTES {
            let out = ws.run(&["theme", "show", id]);
            assert_eq!(code(&out), 0, "{id}: {}", stderr(&out));
            let shown = stdout(&out);
            assert!(shown.contains(&format!("colour theme: {id}")), "{shown}");
            for role in [
                "ink",
                "mute",
                "faint",
                "accent",
                "accent2",
                "confidential",
                "rule",
                "surface",
                "code",
                "tint",
                "watermark",
                "alert-note",
                "alert-tip",
                "alert-important",
                "alert-warning",
                "alert-caution",
            ] {
                assert!(
                    shown.contains(&format!("  {role}  #")),
                    "{id} {role}: {shown}"
                );
            }
            for role in [
                "comment",
                "keyword",
                "string",
                "number",
                "function",
                "type",
                "variable",
                "attribute",
                "operator",
                "invalid",
            ] {
                assert!(
                    shown.contains(&format!("  syntax-{role}  #")),
                    "{id} syntax-{role}: {shown}"
                );
            }
        }

        // Neither a design nor a colour theme: both are named.
        let out = ws.run(&["theme", "show", "nope"]);
        assert_eq!(code(&out), 1);
        let err = stderr(&out);
        assert!(err.contains("[E_THEME_UNKNOWN]"), "{err}");
        for (id, _, _) in DESIGNS {
            assert!(err.contains(&format!("@puzzle/{id}")), "{err}");
        }
        assert!(err.contains("burgundy"), "{err}");
    }

    #[test]
    fn use_colors_sets_the_palette_and_nothing_else() {
        let ws = themed();
        let out = ws.run(&["theme", "use", "--colors", "burgundy"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert!(
            stdout(&out).contains("colour theme: burgundy"),
            "{}",
            stdout(&out)
        );
        let profile = ws.read("config/build-profile.toml");
        assert_eq!(
            profile,
            PROFILE.replace(
                "id = \"@puzzle/blueprint\"\n",
                "id = \"@puzzle/blueprint\"\ncolors = \"burgundy\"\n"
            )
        );
        // The design with its own colours at once, and a palette that does not exist.
        let out = ws.run(&[
            "theme", "use", "formal", "--cover", "standard", "--colors", "mono",
        ]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        let profile = ws.read("config/build-profile.toml");
        assert!(profile.contains("id = \"@puzzle/formal\""), "{profile}");
        assert!(profile.contains("colors = \"mono\""), "{profile}");
        let before = profile;
        let out = ws.run(&["theme", "use", "--colors", "plaid"]);
        assert_eq!(code(&out), 1);
        let err = stderr(&out);
        assert!(err.contains("[E_THEME_COLORS_UNKNOWN]"), "{err}");
        assert!(err.contains("teal"), "{err}");
        assert_eq!(ws.read("config/build-profile.toml"), before);
    }

    #[test]
    fn use_switches_the_theme_with_its_own_title_page() {
        let ws = themed();
        // The profile pins `mosaic`, a pattern of blueprint only: nothing changes.
        let out = ws.run(&["theme", "use", "formal"]);
        assert_eq!(code(&out), 1);
        assert!(
            stderr(&out).contains("[E_COVER_UNKNOWN]"),
            "{}",
            stderr(&out)
        );
        assert!(stderr(&out).contains("standard"), "{}", stderr(&out));
        assert_eq!(ws.read("config/build-profile.toml"), PROFILE);

        let out = ws.run(&["theme", "use", "formal", "--cover", "standard"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        let profile = ws.read("config/build-profile.toml");
        assert!(profile.contains("id = \"@puzzle/formal\""), "{profile}");
        assert!(profile.contains("theme = \"standard\""), "{profile}");

        // Without a pinned cover the id alone is enough.
        let ws = Workspace::init();
        let out = ws.run(&["theme", "use", "formal"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert!(
            ws.read("config/build-profile.toml")
                .contains("id = \"@puzzle/formal\"")
        );
    }

    #[test]
    fn use_rewrites_the_cover_and_keeps_the_comments() {
        let ws = themed();
        let out = ws.run(&["theme", "use", "--cover", "facet"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        let profile = ws.read("config/build-profile.toml");
        assert_eq!(
            profile,
            PROFILE.replace("theme = \"mosaic\"", "theme = \"facet\"")
        );
    }

    #[test]
    fn use_names_the_theme_and_the_cover_together() {
        let ws = themed();
        let out = ws.run(&["theme", "use", "blueprint", "--cover", "hexagon"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        let profile = ws.read("config/build-profile.toml");
        assert!(profile.contains("theme = \"hexagon\""), "{profile}");
        assert!(profile.contains("id = \"@puzzle/blueprint\""), "{profile}");
        assert!(profile.starts_with("# my profile\n"), "{profile}");
        assert!(profile.contains("# the cover pattern"), "{profile}");
    }

    #[test]
    fn an_unknown_cover_changes_nothing() {
        let ws = themed();
        let out = ws.run(&["theme", "use", "--cover", "plaid"]);
        assert_eq!(code(&out), 1);
        assert!(
            stderr(&out).contains("[E_COVER_UNKNOWN]"),
            "{}",
            stderr(&out)
        );
        assert_eq!(ws.read("config/build-profile.toml"), PROFILE);
    }

    #[test]
    fn an_unknown_theme_changes_nothing() {
        let ws = themed();
        let out = ws.run(&["theme", "use", "plaid"]);
        assert_eq!(code(&out), 1);
        assert!(
            stderr(&out).contains("[E_THEME_UNKNOWN]"),
            "{}",
            stderr(&out)
        );
        assert_eq!(ws.read("config/build-profile.toml"), PROFILE);
    }

    #[test]
    fn use_without_arguments_needs_a_terminal() {
        let ws = themed();
        let out = ws.run(&["theme", "use"]);
        assert_eq!(code(&out), 2);
        assert!(stderr(&out).contains("[E_USAGE]"), "{}", stderr(&out));
        assert_eq!(ws.read("config/build-profile.toml"), PROFILE);
    }

    #[test]
    fn use_needs_a_profile() {
        let ws = Workspace::empty();
        let out = ws.run(&["theme", "use", "blueprint"]);
        assert_eq!(code(&out), 1);
        assert!(
            stderr(&out).contains("[E_CONFIG_NOT_FOUND]"),
            "{}",
            stderr(&out)
        );
    }
}

mod schema {
    use super::*;

    #[test]
    fn prints_json_for_the_profile_and_the_targets_file() {
        // No workspace is needed.
        let ws = Workspace::empty();
        for (args, title) in [
            (&["schema"][..], "Puzzle build profile, version 2"),
            (&["schema", "profile"], "Puzzle build profile, version 2"),
            (&["schema", "targets"], "Puzzle build targets"),
        ] {
            let out = ws.run(args);
            assert_eq!(code(&out), 0, "{args:?}: {}", stderr(&out));
            let schema: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
            assert_eq!(schema["title"], title, "{args:?}");
        }
    }

    #[test]
    fn the_profile_schema_names_every_bundled_theme() {
        let out = Workspace::empty().run(&["schema", "profile"]);
        let schema = stdout(&out);
        for id in ["blueprint", "formal", "datasheet", "report", "classic"] {
            assert!(schema.contains(&format!("@puzzle/{id}")), "{id}");
        }
        // `[theme] colors` is in the schema, with the colour themes it takes.
        let value: serde_json::Value = serde_json::from_str(&schema).unwrap();
        let colors = &value["$defs"]["ThemeSelection"]["properties"]["colors"];
        assert!(colors.is_object(), "{value}");
        for id in [
            "blue", "navy", "teal", "green", "orange", "charcoal", "burgundy", "mono",
        ] {
            assert!(colors["description"].as_str().unwrap().contains(id), "{id}");
        }
    }

    #[test]
    fn an_unknown_kind_is_a_usage_error() {
        let out = Workspace::empty().run(&["schema", "other"]);
        assert_eq!(code(&out), 2);
    }
}

mod watch {
    use super::*;

    #[test]
    fn without_a_target_it_needs_exactly_one_enabled_target() {
        let ws = two_documents();
        let out = ws.run(&["watch"]);
        assert_eq!(code(&out), 2);
        assert!(stderr(&out).contains("[E_USAGE]"), "{}", stderr(&out));
        assert!(
            stderr(&out).contains("enabled targets: docs, guide"),
            "{}",
            stderr(&out)
        );
    }

    #[test]
    fn more_than_one_target_is_a_usage_error() {
        let ws = two_documents();
        let out = ws.run(&["watch", "--target", "docs", "--target", "guide"]);
        assert_eq!(code(&out), 2);
    }

    #[test]
    fn an_unknown_target_is_reported_before_anything_starts() {
        let ws = Workspace::init();
        let out = ws.run(&["watch", "--target", "nope"]);
        assert_eq!(code(&out), 1);
        assert!(
            stderr(&out).contains("[E_TARGET_UNKNOWN]"),
            "{}",
            stderr(&out)
        );
    }

    #[test]
    fn a_bad_port_is_a_usage_error() {
        let ws = Workspace::init();
        let out = ws.run(&["watch", "--port", "99999"]);
        assert_eq!(code(&out), 2);
    }
}

mod verify {
    use super::*;

    #[test]
    fn builds_and_checks_the_pdf() {
        let ws = buildable();
        let out = ws.run(&["verify"]);
        assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
        let shown = stdout(&out);
        assert!(
            shown.contains("docs: verifying dist/docs/docs.pdf"),
            "{shown}"
        );
        assert!(shown.contains("pass file"), "{shown}");
        assert!(!shown.contains("FAIL"), "{shown}");
        assert!(ws.exists("dist/docs/docs.pdf"));
        assert_only_bundled_fonts(&ws.path("dist/docs/docs.pdf"));
    }

    #[test]
    fn lint_runs_first_when_the_profile_asks_for_it() {
        let ws = buildable();
        ws.write(
            "docs/src/index.md",
            "# Title\n\n## Overview\n\n（ これは例です）\n",
        );
        let profile = ws.read("config/build-profile.toml");
        ws.write(
            "config/build-profile.toml",
            &format!("{profile}\n[verify]\nlint = true\n"),
        );
        let out = ws.run(&["verify"]);
        assert_eq!(code(&out), 1);
        assert!(
            stderr(&out).contains("[E_LINT_FAILURE]"),
            "{}",
            stderr(&out)
        );
        // The build did not start.
        assert!(!ws.exists("dist/docs/docs.pdf"));
    }

    #[test]
    fn a_missing_dictionary_fails_the_lint_step() {
        let ws = buildable();
        let profile = ws.read("config/build-profile.toml");
        ws.write(
            "config/build-profile.toml",
            &profile
                .replace(
                    "presets = [\"ja-spacing\", \"links\"]",
                    "presets = [\"ja-technical-writing\"]",
                )
                .replace("[fonts]", "[verify]\nlint = true\n\n[fonts]"),
        );
        let out = ws.run(&["verify"]);
        assert_eq!(code(&out), 1, "{}{}", stdout(&out), stderr(&out));
        assert!(
            stderr(&out).contains("[E_LINT_DICTIONARY]"),
            "{}",
            stderr(&out)
        );
        assert!(!ws.exists("dist/docs/docs.pdf"));
    }

    #[test]
    fn an_unknown_target_is_reported() {
        let ws = buildable();
        let out = ws.run(&["verify", "--target", "nope"]);
        assert_eq!(code(&out), 1);
        assert!(
            stderr(&out).contains("[E_TARGET_UNKNOWN]"),
            "{}",
            stderr(&out)
        );
    }

    #[test]
    fn a_failed_build_fails_the_command() {
        let ws = buildable();
        ws.write("docs/src/index.md", "[include](missing.md)\n");
        let out = ws.run(&["verify"]);
        assert_eq!(code(&out), 1);
        assert!(
            stderr(&out).contains("[E_DOC_INCLUDE_NOT_FOUND]"),
            "{}",
            stderr(&out)
        );
    }
}

mod build {
    use super::*;

    #[test]
    fn html_needs_no_fonts_and_writes_only_the_html() {
        let ws = sample();
        let out = ws.run(&["build", "--format", "html"]);
        assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
        assert!(
            stdout(&out).contains("sample: dist/sample/sample.html"),
            "{}",
            stdout(&out)
        );
        let html = ws.read("dist/sample/sample.html");
        assert!(html.contains("<html"), "{}", &html[..html.len().min(200)]);
        assert!(!ws.exists("dist/sample/sample.pdf"));
    }

    #[test]
    fn all_writes_both_and_reports_both_paths() {
        let ws = buildable();
        let out = ws.run(&["build", "--format", "all"]);
        assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
        let shown = stdout(&out);
        assert!(shown.contains("docs: dist/docs/docs.pdf"), "{shown}");
        assert!(shown.contains("docs: dist/docs/docs.html"), "{shown}");
        assert!(ws.exists("dist/docs/docs.pdf"));
        assert!(ws.exists("dist/docs/docs.html"));
        assert_only_bundled_fonts(&ws.path("dist/docs/docs.pdf"));
    }

    #[test]
    fn the_default_is_the_pdf_only() {
        let ws = buildable();
        let out = ws.run(&["build"]);
        assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
        assert!(ws.exists("dist/docs/docs.pdf"));
        assert!(!ws.exists("dist/docs/docs.html"));
        assert_only_bundled_fonts(&ws.path("dist/docs/docs.pdf"));
    }
}

mod themes {
    use super::*;

    /// Intel One Mono is the one face every bundled theme bundles (the formal theme has no
    /// Inter), so a build needs no font from the system.
    const MONO_ONLY: &str = "\n[fonts]\nbody = [\"Intel One Mono\"]\nheading = [\"Intel One Mono\"]\nmono = [\"Intel One Mono\"]\n";

    /// The public sample, built in `theme` with the bundled mono face only: the sample's
    /// Japanese text has no glyphs there, which a build accepts.
    fn built_in(theme: &str, colors: Option<&str>) -> (Workspace, Vec<u8>, String) {
        let ws = sample();
        let profile = ws.read("config/build-profile.toml");
        assert!(profile.contains("id = \"@puzzle/blueprint\""), "{profile}");
        ws.write(
            "config/build-profile.toml",
            &format!(
                "{}{MONO_ONLY}",
                profile.replace(
                    "id = \"@puzzle/blueprint\"",
                    &format!(
                        "id = \"@puzzle/{theme}\"{}",
                        colors.map_or_else(String::new, |c| format!("\ncolors = \"{c}\""))
                    )
                )
            ),
        );
        let out = ws.run(&["build", "--format", "all"]);
        assert_eq!(code(&out), 0, "{theme}: {}{}", stdout(&out), stderr(&out));
        let pdf = fs::read(ws.path("dist/sample/sample.pdf")).unwrap();
        let html = ws.read("dist/sample/sample.html");
        (ws, pdf, html)
    }

    const ALL: [&str; 5] = ["blueprint", "formal", "datasheet", "report", "classic"];

    #[test]
    fn the_sample_builds_in_every_design_by_changing_the_id_alone() {
        let mut outputs = Vec::new();
        for theme in ALL {
            let (ws, pdf, html) = built_in(theme, None);
            assert!(pdf.starts_with(b"%PDF"), "{theme}");
            let document = lopdf::Document::load(ws.path("dist/sample/sample.pdf")).unwrap();
            assert!(document.get_pages().len() >= 4, "{theme}");
            assert!(html.contains("class=\"doc-title\""), "{theme}");
            // The revision history names who made each revision.
            assert!(html.contains("<th>担当</th>"), "{theme}");
            // The sample has `features`: every design's page lists them in HTML, and only the
            // datasheet shows the list (the others hide it in their stylesheet).
            assert!(html.contains("<ul class=\"doc-features\">"), "{theme}");
            assert_eq!(
                html.contains(".doc-features {\n  display: none;"),
                theme != "datasheet",
                "{theme}"
            );
            outputs.push((theme, pdf, html));
        }
        // A design changes both outputs.
        for (i, (a, pdf_a, html_a)) in outputs.iter().enumerate() {
            for (b, pdf_b, html_b) in &outputs[i + 1..] {
                assert_ne!(pdf_a, pdf_b, "{a} and {b} made the same PDF");
                assert_ne!(html_a, html_b, "{a} and {b} made the same HTML");
            }
        }
    }

    #[test]
    fn the_sample_builds_in_every_design_with_the_mono_palette_and_another() {
        for theme in ALL {
            let (_, pdf_blue, html_blue) = built_in(theme, Some("burgundy"));
            let (_, pdf_mono, html_mono) = built_in(theme, Some("mono"));
            assert!(
                pdf_blue.starts_with(b"%PDF") && pdf_mono.starts_with(b"%PDF"),
                "{theme}"
            );
            // The diagrams are drawn in the palette too, so the pages differ beyond the variables.
            assert_ne!(html_blue, html_mono, "{theme}");
            assert_ne!(pdf_blue, pdf_mono, "{theme}");
        }
    }

    #[test]
    fn a_document_may_name_its_own_colour_theme_over_the_profile() {
        let ws = sample();
        let profile = ws.read("config/build-profile.toml");
        ws.write(
            "config/build-profile.toml",
            &format!(
                "{}{MONO_ONLY}",
                profile.replace(
                    "id = \"@puzzle/blueprint\"",
                    "id = \"@puzzle/formal\"\ncolors = \"burgundy\""
                )
            ),
        );
        let out = ws.run(&["build", "--format", "html"]);
        assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
        let burgundy = ws.read("dist/sample/sample.html");
        assert!(burgundy.contains("--accent: #7f1d2d;"), "{burgundy}");

        let index = ws.read("sample/src/index.md");
        ws.write(
            "sample/src/index.md",
            &index.replacen("doc-id:", "color-theme: teal\ndoc-id:", 1),
        );
        let out = ws.run(&["build", "--format", "html"]);
        assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
        let teal = ws.read("dist/sample/sample.html");
        assert!(teal.contains("--accent: #0f766e;"), "{teal}");
        assert!(
            !teal.contains("#7f1d2d"),
            "the profile's palette is replaced"
        );

        ws.write(
            "sample/src/index.md",
            &index.replacen("doc-id:", "color-theme: plaid\ndoc-id:", 1),
        );
        let out = ws.run(&["build", "--format", "html"]);
        assert_eq!(code(&out), 1);
        assert!(
            stderr(&out).contains("[E_THEME_COLORS_UNKNOWN]"),
            "{}",
            stderr(&out)
        );
    }

    #[test]
    fn a_cover_pinned_for_another_theme_fails_the_build_with_a_hint() {
        let ws = sample();
        let profile = ws.read("config/build-profile.toml");
        ws.write(
            "config/build-profile.toml",
            &format!(
                "{}\n[cover]\ntheme = \"mosaic\"\n{MONO_ONLY}",
                profile.replace("@puzzle/blueprint", "@puzzle/formal")
            ),
        );
        let out = ws.run(&["build", "--format", "pdf"]);
        assert_eq!(code(&out), 1);
        let err = stderr(&out);
        assert!(err.contains("[E_COVER_UNKNOWN]"), "{err}");
        assert!(err.contains("standard"), "{err}");
        assert!(!ws.exists("dist/sample/sample.pdf"));
    }
}

mod assets {
    use super::*;

    #[test]
    fn without_sources_it_does_nothing() {
        let ws = Workspace::init();
        let out = ws.run(&["assets"]);
        assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
        assert!(stderr(&out).is_empty(), "{}", stderr(&out));
        assert!(!ws.exists("docs/assets/generated"));
    }

    #[test]
    fn an_unknown_target_is_reported() {
        let ws = Workspace::init();
        let out = ws.run(&["assets", "--target", "nope"]);
        assert_eq!(code(&out), 1);
        assert!(
            stderr(&out).contains("[E_TARGET_UNKNOWN]"),
            "{}",
            stderr(&out)
        );
    }
}

mod clean {
    use super::*;

    #[test]
    fn removes_the_outputs_and_the_intermediate_files() {
        let ws = buildable();
        let out = ws.run(&["build", "--format", "all"]);
        assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
        assert!(ws.exists("dist/docs/docs.pdf"));
        assert!(ws.exists(".puzzle"));

        let out = ws.run(&["clean"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert!(!ws.exists("dist/docs/docs.pdf"));
        assert!(!ws.exists("dist/docs/docs.html"));
        assert!(!ws.exists(".puzzle"));
        // Sources stay.
        assert!(ws.exists("docs/src/index.md"));
    }

    #[test]
    fn a_target_keeps_the_other_documents_outputs() {
        let ws = two_documents();
        let profile = ws.read("config/build-profile.toml");
        ws.write(
            "config/build-profile.toml",
            &format!("{profile}{BUNDLED_FONTS}"),
        );
        let out = ws.run(&["build", "--format", "html"]);
        assert_eq!(code(&out), 0, "{}{}", stdout(&out), stderr(&out));
        assert!(ws.exists("dist/docs/docs.html"));
        assert!(ws.exists("dist/guide/guide.html"));

        let out = ws.run(&["clean", "--target", "guide"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert!(!ws.exists("dist/guide/guide.html"));
        assert!(ws.exists("dist/docs/docs.html"));
    }

    #[test]
    fn an_unknown_target_is_reported_and_nothing_is_removed() {
        let ws = Workspace::init();
        ws.run(&["build", "--format", "html"]);
        let out = ws.run(&["clean", "--target", "nope"]);
        assert_eq!(code(&out), 1);
        assert!(
            stderr(&out).contains("[E_TARGET_UNKNOWN]"),
            "{}",
            stderr(&out)
        );
        assert!(ws.exists("dist/docs/docs.html"));
    }

    #[test]
    fn a_clean_workspace_is_not_an_error() {
        let ws = Workspace::init();
        let out = ws.run(&["clean"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
    }
}

mod model {
    use super::*;

    const INDEX: &str = "format: puzzle-model/v1\nid: sensor-gateway\ntitle: Sensor Gateway\nsources:\n  - requirements.yaml\n  - test.yaml\n";

    const REQUIREMENTS: &str = "format: puzzle-requirements/v1\nrequirements:\n  - id: REQ-PWR-001\n    text: The gateway starts when power is applied.\n  - id: REQ-PWR-002\n    text: The gateway keeps running through a brownout.\n";

    /// One suite with two items.
    const TESTS: &str = "\
format: puzzle-test/v1
suite: sys
title: Sensor Gateway system tests
product: Sensor Gateway
purpose: Check the gateway.
categories:
  - {id: func, tab: Functional, description: Functions}
areas:
  - {id: PWR, label: Power}
methods:
  - {id: manual, label: Manual}
classes:
  - {id: normal}
environments:
  - {id: bench, title: Bench}
defaults: {area: PWR, category: func, environment: bench, method: manual}
items:
  - id: PWR-001
    group: Power
    title: Power on
    class: normal
    summary: The gateway boots.
    steps: [Apply power.]
    expected: [The status LED lights.]
    requirements: [REQ-PWR-001]
  - id: PWR-002
    group: Power
    title: Brownout
    class: normal
    summary: The gateway rides through a dip.
    steps: [Lower the supply to 3 V for one second.]
    expected: [The gateway does not reset.]
";

    /// `TESTS` with the second item's ID taken out.
    fn without_second_id() -> String {
        TESTS.replace("  - id: PWR-002\n    group", "  - group")
    }

    /// A workspace with a model of its own; the document is the `puzzle init` seed.
    fn workspace() -> Workspace {
        let ws = Workspace::init();
        ws.write("model/index.yaml", INDEX);
        ws.write("model/requirements.yaml", REQUIREMENTS);
        ws.write("model/test.yaml", TESTS);
        ws
    }

    #[test]
    fn check_passes_and_prints_warnings_without_failing() {
        let ws = workspace();
        let out = ws.run(&["model", "check"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        // The second requirement is approved and no test verifies it.
        let found = stderr(&out);
        assert!(found.contains("[W_MODEL_REQ_UNVERIFIED]"), "{found}");
        assert!(found.contains("model/requirements.yaml:"), "{found}");
    }

    #[test]
    fn check_fails_with_the_position_of_the_error() {
        let ws = workspace();
        ws.write(
            "model/test.yaml",
            &TESTS.replace(
                "requirements: [REQ-PWR-001]",
                "requirements: [REQ-NONE-001]",
            ),
        );
        let out = ws.run(&["model", "check"]);
        assert_eq!(code(&out), 1);
        let found = stderr(&out);
        assert!(found.contains("model/test.yaml:"), "{found}");
        assert!(found.contains("[E_MODEL_LINK_UNKNOWN]"), "{found}");
    }

    #[test]
    fn a_workspace_without_a_model_passes() {
        let ws = Workspace::init();
        let out = ws.run(&["model", "check"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
    }

    #[test]
    fn export_writes_json_that_the_export_schema_accepts() {
        let ws = workspace();
        let schema = run_in(ws.dir.path(), &["model", "schema", "export"]);
        assert_eq!(code(&schema), 0, "{}", stderr(&schema));
        let schema: serde_json::Value = serde_json::from_str(&stdout(&schema)).unwrap();

        let out = ws.run(&["model", "export", "--out", "dist/model/model.json"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert_eq!(stdout(&out), "");
        let text = ws.read("dist/model/model.json");
        assert!(text.starts_with("{\n  \""), "{text}");
        assert!(text.ends_with("}\n"));
        let exported: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(exported["format"], "puzzle-model-export/v1");
        assert_eq!(exported["puzzle"], env!("CARGO_PKG_VERSION"));

        let validator = jsonschema::validator_for(&schema).unwrap();
        if let Err(error) = validator.validate(&exported) {
            panic!("the export does not match its schema: {error}");
        }

        // Without `--out` the same document goes to standard output.
        let out = ws.run(&["model", "export"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert_eq!(stdout(&out), text);
    }

    #[test]
    fn export_of_a_broken_model_writes_nothing() {
        let ws = workspace();
        ws.write(
            "model/requirements.yaml",
            "format: puzzle-requirements/v1\nrequirements: [\n",
        );
        let out = ws.run(&["model", "export", "--out", "dist/model.json"]);
        assert_eq!(code(&out), 1);
        assert!(stderr(&out).contains("[E_MODEL_"), "{}", stderr(&out));
        assert!(!ws.exists("dist/model.json"));
        assert_eq!(stdout(&out), "");
    }

    #[test]
    fn show_prints_an_element_with_its_links() {
        let ws = workspace();
        let out = ws.run(&["model", "show", "REQ-PWR-001"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        let text = stdout(&out);
        assert!(text.contains("id: REQ-PWR-001"), "{text}");
        assert!(text.contains("kind: requirements.requirement"), "{text}");
        assert!(text.contains("source: model/requirements.yaml:"), "{text}");
        assert!(text.contains("verifies: sys/PWR-001"), "{text}");

        let out = ws.run(&["model", "show", "REQ-PWR-001", "--json"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        let shown: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
        assert_eq!(shown["root"], "REQ-PWR-001");
        let ids: Vec<&str> = shown["elements"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|e| e["id"].as_str())
            .collect();
        assert!(ids.contains(&"REQ-PWR-001"), "{ids:?}");
        assert!(
            ids.contains(&"sys/PWR-001"),
            "depth 1 follows the incoming link: {ids:?}"
        );
    }

    #[test]
    fn show_of_an_unknown_id_fails() {
        let ws = workspace();
        let out = ws.run(&["model", "show", "REQ-NONE-001"]);
        assert_eq!(code(&out), 1);
        assert!(stderr(&out).contains("REQ-NONE-001"), "{}", stderr(&out));
        assert_eq!(stdout(&out), "");
    }

    #[test]
    fn ids_gives_an_id_to_each_item_without_one_and_rewrites_the_file() {
        let ws = workspace();
        ws.write("model/test.yaml", &without_second_id());
        let out = ws.run(&["model", "check"]);
        assert_eq!(code(&out), 1);
        assert!(
            stderr(&out).contains("[E_MODEL_TEST_ID_MISSING]"),
            "{}",
            stderr(&out)
        );
        let out = ws.run(&["model", "ids"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        let printed = stdout(&out);
        assert!(printed.contains("model/test.yaml:"), "{printed}");
        assert!(printed.trim_end().ends_with("PWR-002"), "{printed}");
        assert_eq!(printed.lines().count(), 1, "{printed}");
        let file = ws.read("model/test.yaml");
        assert!(
            file.contains("  - id: PWR-002\n    group: Power\n    title: Brownout\n"),
            "{file}"
        );
        // Every item has an ID now: the model is valid and a second run changes nothing.
        let out = ws.run(&["model", "check"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        let out = ws.run(&["model", "ids"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert_eq!(stdout(&out), "");
        assert_eq!(ws.read("model/test.yaml"), file);
    }

    #[test]
    fn ids_reports_flow_items_but_still_rewrites_other_files() {
        let ws = workspace();
        ws.write(
            "model/index.yaml",
            "format: puzzle-model/v1\nid: sensor-gateway\ntitle: Sensor Gateway\nsources:\n  - requirements.yaml\n  - test.yaml\n  - flow.yaml\n",
        );
        ws.write("model/test.yaml", &without_second_id());
        let flow = "format: puzzle-test/v1\nsuite: sys\nitems:\n  - {area: PWR, group: Power}\n";
        ws.write("model/flow.yaml", flow);
        let out = ws.run(&["model", "ids"]);
        assert_eq!(code(&out), 1, "{}{}", stdout(&out), stderr(&out));
        let printed = stdout(&out);
        assert!(printed.contains("model/test.yaml:"), "{printed}");
        assert!(printed.trim_end().ends_with("PWR-002"), "{printed}");
        assert!(
            stderr(&out).contains("[E_MODEL_TEST_ID_FLOW]"),
            "{}",
            stderr(&out)
        );
        assert!(
            stderr(&out).contains("model/flow.yaml:"),
            "{}",
            stderr(&out)
        );
        assert!(
            ws.read("model/test.yaml")
                .contains("  - id: PWR-002\n    group: Power\n"),
            "{}",
            ws.read("model/test.yaml")
        );
        assert_eq!(ws.read("model/flow.yaml"), flow);
    }

    #[test]
    fn ids_writes_nothing_when_a_file_fails_to_parse() {
        let ws = workspace();
        let before = without_second_id();
        ws.write("model/test.yaml", &before);
        ws.write(
            "model/index.yaml",
            "format: puzzle-model/v1\nid: sensor-gateway\ntitle: Sensor Gateway\nsources:\n  - requirements.yaml\n  - test.yaml\n  - broken.yaml\n",
        );
        let broken = "format: puzzle-test/v1\nsuite: sys\nitems: [\n";
        ws.write("model/broken.yaml", broken);
        let out = ws.run(&["model", "ids"]);
        assert_eq!(code(&out), 1);
        assert_eq!(stdout(&out), "");
        assert!(stderr(&out).contains("[E_MODEL_PARSE]"), "{}", stderr(&out));
        assert_eq!(ws.read("model/test.yaml"), before);
        assert_eq!(ws.read("model/broken.yaml"), broken);
    }

    #[test]
    fn schema_prints_json_for_every_kind() {
        let ws = Workspace::empty();
        for kind in [
            "model",
            "requirements",
            "test",
            "hardware",
            "software",
            "memory",
            "parameters",
            "events",
            "glossary",
            "hazards",
            "records",
            "frame",
            "view",
            "export",
        ] {
            let out = ws.run(&["model", "schema", kind]);
            assert_eq!(code(&out), 0, "{kind}: {}", stderr(&out));
            let schema: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
            assert!(schema.is_object(), "{kind}");
        }
        let out = ws.run(&["model", "schema", "other"]);
        assert_eq!(code(&out), 2);
    }

    #[test]
    fn glossary_avoid_words_become_lint_findings() {
        let ws = workspace();
        ws.write("model/index.yaml", &format!("{INDEX}  - glossary.yaml\n"));
        ws.write(
            "model/glossary.yaml",
            "format: puzzle-glossary/v1\nterms:\n  - id: gateway\n    term: ゲートウェイ\n    avoid: [ゲイトウェイ]\n    definition: センサーの中継機器。\n",
        );
        ws.write(
            "docs/src/index.md",
            "# 題\n\n## 概要\n\nゲイトウェイを使う。\n",
        );
        let out = ws.run(&["lint"]);
        assert_eq!(code(&out), 1, "{}{}", stdout(&out), stderr(&out));
        assert!(stdout(&out).contains("ゲートウェイ"), "{}", stdout(&out));
        assert!(ws.exists(".puzzle/model/glossary.prh.yml"));
    }

    #[test]
    fn a_broken_glossary_fails_the_lint() {
        let ws = workspace();
        ws.write("model/index.yaml", &format!("{INDEX}  - glossary.yaml\n"));
        ws.write(
            "model/glossary.yaml",
            "format: puzzle-glossary/v1\nterms: [\n",
        );
        let out = ws.run(&["lint"]);
        assert_eq!(code(&out), 1);
        assert!(stderr(&out).contains("[E_MODEL_"), "{}", stderr(&out));
    }

    #[test]
    fn the_skill_has_a_model_page() {
        let out = cargo_bin_cmd!("puzzle")
            .args(["--skill", "model"])
            .output()
            .unwrap();
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert!(stdout(&out).starts_with("# "));
        assert!(stdout(&out).contains("E_MODEL_"));
    }
}
