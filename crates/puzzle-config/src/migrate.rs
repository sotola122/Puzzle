//! `migrate`: converts a version 1 workspace (the TypeScript predecessor's
//! profile, overlays and textlint configuration) to version 2.
//!
//! Nothing is written here. [`migrate`] returns the complete content of every
//! file to write, so the caller decides how to write or print them.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Display;
use std::fmt::Write as _;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use puzzle_diag::{Diagnostic, Diagnostics, Span, codes, slash_path};
use toml::{Table, Value};

use crate::profile::{OVERLAY_SECTIONS, OverlayShape, PROFILE_VERSION, Profile};
use crate::{normalize_lexically, parse_table};

const TARGETS_FILE: &str = "build-targets.toml";
const PROFILE_FILE: &str = "config/build-profile.toml";
const PROFILE_V1_COPY: &str = "config/build-profile.v1.toml";
const LEGACY_ENTRY: &str = "docs/src/index.md";
const DEFAULT_TEXTLINT_CONFIG: &str = ".textlintrc.json";
/// `ja-spacing` rules that the preset version of the TypeScript predecessor
/// does not run; `migrate` writes them as `false`.
const SPACING_RULES_OFF_BY_MIGRATION: [&str; 4] = [
    "ja-space-around-code",
    "ja-space-around-link",
    "ja-space-around-emphasis",
    "ja-space-around-strong",
];
const DEFAULT_PATTERNS: [&str; 1] = ["docs/src/**/*.md"];

/// The result of a conversion: files to write and remarks for the user.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Migration {
    /// Complete file contents, with paths relative to the workspace root and
    /// written with `/` on every OS.
    /// Empty when the workspace is already version 2.
    pub writes: Vec<(PathBuf, String)>,
    /// What was dropped, not copied or left behind. A note that stands for a
    /// diagnostic starts with its code in brackets, like `[W_CONFIG_UNUSED_FILE]`.
    pub notes: Vec<String>,
}

/// Converts the workspace at `root` from version 1 to version 2.
///
/// Reads `config/build-profile.toml`, the overlays (the files
/// `build-targets.toml` points at and `config/profiles/*.toml`), the textlint
/// configuration and `.gitignore`. Errors: `E_WORKSPACE_NOT_FOUND`,
/// `E_CONFIG_NOT_FOUND`, `E_CONFIG_PARSE`, `E_CONFIG_VERSION`,
/// `E_CONFIG_SCHEMA` (a v1 value of the wrong type or outside its range) and
/// `E_MIGRATE_CONFLICT` (a `*.v1.toml` copy already exists).
#[allow(
    clippy::expect_used,
    reason = "invariant: no errors, so the profile was converted"
)]
pub fn migrate(root: &Path) -> Result<Migration, Diagnostics> {
    let targets_path = root.join(TARGETS_FILE);
    let targets_text = read_opt(&targets_path)?;
    let legacy = targets_text.is_none() && root.join(LEGACY_ENTRY).is_file();
    if targets_text.is_none() && !legacy {
        return Err(Diagnostic::new(
            codes::E_WORKSPACE_NOT_FOUND,
            format!(
                "neither {TARGETS_FILE} nor {LEGACY_ENTRY} found in {}",
                root.display()
            ),
        )
        .into());
    }

    let profile_path = root.join(PROFILE_FILE);
    let Some(profile_text) = read_opt(&profile_path)? else {
        return Err(Diagnostic::new(
            codes::E_CONFIG_NOT_FOUND,
            format!("{PROFILE_FILE} not found in {}", root.display()),
        )
        .into());
    };
    let table = parse_table(&profile_path, &profile_text)?;
    match table.get("version") {
        Some(Value::String(v)) if v == PROFILE_VERSION => {
            return Ok(Migration {
                writes: Vec::new(),
                notes: vec![format!(
                    "{PROFILE_FILE} is already version {PROFILE_VERSION}; nothing to convert"
                )],
            });
        }
        Some(Value::String(v)) if v == "1" => {}
        other => {
            let found = other.map_or_else(|| "no version".to_owned(), |v| format!("version {v}"));
            return Err(Diagnostic::new(
                codes::E_CONFIG_VERSION,
                format!("{PROFILE_FILE} has {found}; only versions 1 and 2 are known"),
            )
            .into());
        }
    }

    let mut notes = Vec::new();
    let mut errors = Diagnostics::new();

    let shared = convert(root, Path::new(PROFILE_FILE), &table, false);
    let shared_text = finish(shared, &mut notes, &mut errors);

    let overlays = overlay_files(root, targets_text.as_deref(), &targets_path, &mut notes)?;
    let mut converted_overlays = Vec::new();
    for rel in overlays {
        let path = root.join(&rel);
        let text = read_opt(&path)?.unwrap_or_default();
        let parsed = parse_table(&path, &text)?;
        if matches!(parsed.get("version"), Some(Value::String(v)) if v == PROFILE_VERSION) {
            notes.push(format!(
                "{}: already version 2; left as it is",
                rel.display()
            ));
            continue;
        }
        let conv = convert(root, &rel, &parsed, true);
        if let Some(out) = finish(conv, &mut notes, &mut errors) {
            converted_overlays.push((rel, text, out));
        }
    }
    if errors.has_errors() {
        return Err(errors);
    }
    let shared_text = shared_text.expect("no errors, so the profile was converted");

    let mut writes: Vec<(PathBuf, String)> = Vec::new();
    if legacy {
        writes.push((PathBuf::from(TARGETS_FILE), legacy_targets()));
        notes.push(format!(
            "created {TARGETS_FILE} with the target `docs` (root `docs`); its PDF is written to dist/docs/docs.pdf"
        ));
    }
    writes.push((PathBuf::from(PROFILE_V1_COPY), profile_text));
    writes.push((PathBuf::from(PROFILE_FILE), shared_text));
    for (rel, original, converted) in converted_overlays {
        writes.push((v1_copy(&rel), original));
        writes.push((rel, converted));
    }

    let conflicts: Diagnostics = writes
        .iter()
        .filter(|(path, _)| {
            path.to_string_lossy().ends_with(".v1.toml") && root.join(path).exists()
        })
        .map(|(path, _)| {
            Diagnostic::new(
                codes::E_MIGRATE_CONFLICT,
                format!("{} already exists", path.display()),
            )
            .with_hint("move or delete the file, then run `puzzle migrate` again")
        })
        .collect();
    if !conflicts.is_empty() {
        return Err(conflicts);
    }

    let gitignore = root.join(".gitignore");
    let existing = read_opt(&gitignore)?;
    if let Some(text) = gitignore_with_puzzle_dir(existing.as_deref()) {
        writes.push((PathBuf::from(".gitignore"), text));
    }

    for (file, what) in [
        (".prettierrc", "formatting uses dprint-plugin-markdown"),
        ("package.json", "the Node.js toolchain is not used"),
        (
            "config/styles",
            "workspace CSS does not apply to PDF output",
        ),
    ] {
        if root.join(file).exists() {
            notes.push(format!(
                "[{}] {file} is no longer read; {what}",
                codes::W_CONFIG_UNUSED_FILE
            ));
        }
    }
    Ok(Migration { writes, notes })
}

fn read_opt(path: &Path) -> Result<Option<String>, Diagnostics> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Diagnostic::new(
            codes::E_CONFIG_PARSE,
            format!("cannot read {}: {e}", path.display()),
        )
        .into()),
    }
}

fn legacy_targets() -> String {
    "# Puzzle build targets, created by `puzzle migrate` from the single-document layout.\n\n[[targets]]\nid = \"docs\"\nroot = \"docs\"\n"
        .to_owned()
}

/// `<dir>/<name>.toml` -> `<dir>/<name>.v1.toml`.
fn v1_copy(rel: &Path) -> PathBuf {
    rel.with_extension("v1.toml")
}

/// The new text of `.gitignore`, or `None` when it already ignores `.puzzle/`.
fn gitignore_with_puzzle_dir(existing: Option<&str>) -> Option<String> {
    let Some(text) = existing else {
        return Some(".puzzle/\n".to_owned());
    };
    let ignored = text
        .lines()
        .map(str::trim)
        .any(|line| matches!(line, ".puzzle" | ".puzzle/" | "/.puzzle" | "/.puzzle/"));
    if ignored {
        return None;
    }
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = text.to_owned();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push_str(eol);
    }
    out.push_str(".puzzle/");
    out.push_str(eol);
    Some(out)
}

/// The overlay files to convert, relative to the root, in a stable order:
/// the ones `build-targets.toml` points at, then `config/profiles/*.toml`.
#[allow(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "names are matched exactly as the build tools write them; case-folding would change behaviour"
)]
fn overlay_files(
    root: &Path,
    targets_text: Option<&str>,
    targets_path: &Path,
    notes: &mut Vec<String>,
) -> Result<BTreeSet<PathBuf>, Diagnostics> {
    let mut written: Vec<String> = Vec::new();
    if let Some(text) = targets_text {
        let table = parse_table(targets_path, text)?;
        let default = table
            .get("defaults")
            .and_then(Value::as_table)
            .and_then(|d| d.get("profile"));
        let per_target = table
            .get("targets")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|t| t.get("profile"));
        written.extend(
            default
                .into_iter()
                .chain(per_target)
                .filter_map(|v| v.as_str().map(str::to_owned)),
        );
    }

    let mut files = BTreeSet::new();
    for value in written {
        let rel = PathBuf::from(slash_path(&normalize_lexically(Path::new(
            &value.replace('\\', "/"),
        ))));
        if rel == Path::new(PROFILE_FILE) {
            continue;
        }
        if !rel.starts_with("config") || rel.is_absolute() {
            notes.push(format!(
                "{TARGETS_FILE}: the profile `{value}` is outside config/ and is not converted; move it into config/profiles/"
            ));
            continue;
        }
        if !root.join(&rel).is_file() {
            notes.push(format!(
                "{TARGETS_FILE}: the profile `{value}` was not found; skipped"
            ));
            continue;
        }
        files.insert(rel);
    }

    if let Ok(entries) = std::fs::read_dir(root.join("config/profiles")) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".toml") && !name.ends_with(".v1.toml") && entry.path().is_file() {
                files.insert(PathBuf::from(format!("config/profiles/{name}")));
            }
        }
    }
    Ok(files)
}

// ---------------------------------------------------------------------------
// Output document
// ---------------------------------------------------------------------------

/// Sections of a version 2 profile in the order of the design's key table,
/// each with its keys in that order. `lint.rules` has free-form keys.
const LAYOUT: &[(&str, &[&str])] = &[
    ("", &["version"]),
    (
        "document",
        &[
            "company",
            "department",
            "author",
            "copyright-year",
            "logo",
            "confidential",
            "confidential-color",
            "watermark",
            "stamps",
        ],
    ),
    ("cover", &["theme", "ratio", "seed"]),
    ("theme", &["id", "accent", "accent2"]),
    ("fonts", &["body", "heading", "mono", "dirs"]),
    ("toc", &["enabled", "depth"]),
    ("numbering", &["enabled", "depth", "style"]),
    (
        "tables",
        &[
            "break",
            "directives",
            "wide-columns",
            "long-cell",
            "multiline-cell",
        ],
    ),
    ("html", &["stylesheets"]),
    ("pdf", &["standard"]),
    ("dsl.packet", &["width"]),
    (
        "dsl.packet.font-sizes",
        &[
            "ruler",
            "label",
            "size",
            "value",
            "detail-title",
            "detail-body",
            "detail-stack",
            "badge",
        ],
    ),
    ("format", &["enabled", "list-marker", "patterns"]),
    (
        "lint",
        &["enabled", "patterns", "presets", "prh", "dictionary"],
    ),
    ("lint.rules", &[]),
    ("verify", &["lint"]),
    ("preview", &["port"]),
    ("tools", &["drawio"]),
];

#[derive(Default)]
struct Out {
    /// (section, key) -> rendered TOML value.
    values: BTreeMap<(&'static str, String), String>,
}

impl Out {
    fn set(&mut self, section: &'static str, key: &str, rendered: String) {
        debug_assert!(
            LAYOUT
                .iter()
                .any(|(s, keys)| *s == section && (keys.contains(&key) || *s == "lint.rules")),
            "unknown output key {section}.{key}"
        );
        self.values.insert((section, key.to_owned()), rendered);
    }

    /// Removes a top-level section and its sub-tables; returns whether
    /// anything was there.
    fn remove_top(&mut self, top: &str) -> bool {
        let before = self.values.len();
        self.values
            .retain(|(section, _), _| section.split('.').next() != Some(top));
        self.values.len() != before
    }

    fn render(&self, header: &str) -> String {
        let mut text = format!("# {header}\n");
        for (section, keys) in LAYOUT {
            let mut lines: Vec<String> = Vec::new();
            if *section == "lint.rules" {
                for ((s, key), value) in &self.values {
                    if *s == "lint.rules" {
                        lines.push(format!("{} = {value}", rule_key(key)));
                    }
                }
            } else {
                for key in *keys {
                    if let Some(value) = self.values.get(&(*section, (*key).to_owned())) {
                        lines.push(format!("{key} = {value}"));
                    }
                }
            }
            if lines.is_empty() {
                continue;
            }
            if section.is_empty() {
                text.push('\n');
            } else {
                let _ = write!(text, "\n[{section}]\n");
            }
            for line in lines {
                text.push_str(&line);
                text.push('\n');
            }
        }
        text
    }
}

/// A TOML key for a lint rule id: bare when possible.
fn rule_key(key: &str) -> String {
    if !key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        key.to_owned()
    } else {
        Value::String(key.to_owned()).to_string()
    }
}

fn r_str(value: &str) -> String {
    Value::String(value.to_owned()).to_string()
}

fn r_bool(value: bool) -> String {
    value.to_string()
}

/// What `render.markdownTocDepth` (1..=6, H1 counted) makes of `[toc]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TocDepth {
    /// `enabled = false`, no depth.
    Disabled,
    /// `depth` counted from H2 (1..=5).
    Depth(i64),
    /// Not set in v1: the default applies.
    Unset,
}

fn toc_depth(markdown_toc_depth: Option<i64>) -> TocDepth {
    match markdown_toc_depth {
        Some(1) => TocDepth::Disabled,
        Some(n) => TocDepth::Depth(n - 1),
        None => TocDepth::Unset,
    }
}

/// What `format.sectionNumbers.levels` (each 1..=6) makes of `[numbering]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NumberingDepth {
    /// `enabled = false`, no depth.
    Disabled,
    /// `depth` counted from H2 (1..=5). `contiguous` is false when the levels are not the
    /// run `2..=max`, so that some level in between would be skipped in v1.
    Depth { depth: i64, contiguous: bool },
}

fn numbering_depth(levels: &[i64]) -> NumberingDepth {
    let max = levels.iter().copied().max().unwrap_or(0);
    if max <= 1 {
        return NumberingDepth::Disabled;
    }
    // The levels, without duplicates and in any order, are exactly 2..=max.
    let contiguous =
        levels.iter().all(|l| (2..=max).contains(l)) && (2..=max).all(|l| levels.contains(&l));
    NumberingDepth::Depth {
        depth: max - 1,
        contiguous,
    }
}

fn r_int(value: i64) -> String {
    value.to_string()
}

fn r_strs(values: &[String]) -> String {
    Value::Array(values.iter().cloned().map(Value::String).collect()).to_string()
}

/// The id of a theme written as `@<scope>/<id>` in a version 1 profile, for any
/// scope but `local`. Version 1 bundled its themes under one scope; the scope
/// is not checked, so the name of the predecessor is not needed here.
fn bundled_theme_id(entry: &str) -> Option<&str> {
    let (scope, id) = entry.strip_prefix('@')?.split_once('/')?;
    (!scope.is_empty() && scope != "local" && !id.is_empty() && !id.contains('/')).then_some(id)
}

// ---------------------------------------------------------------------------
// Conversion of one profile file
// ---------------------------------------------------------------------------

struct Conv<'a> {
    root: &'a Path,
    /// The file being converted, relative to the root; prefixes notes and errors.
    file: PathBuf,
    overlay: bool,
    out: Out,
    notes: Vec<String>,
    errors: Diagnostics,
    presets: BTreeSet<&'static str>,
    prh: Vec<String>,
}

fn convert<'a>(root: &'a Path, file: &Path, table: &Table, overlay: bool) -> Conv<'a> {
    let mut conv = Conv {
        root,
        file: file.to_path_buf(),
        overlay,
        out: Out::default(),
        notes: Vec::new(),
        errors: Diagnostics::new(),
        presets: BTreeSet::new(),
        prh: Vec::new(),
    };
    conv.run(table);
    conv
}

/// Validates the converted text and hands notes and errors over.
fn finish(conv: Conv<'_>, notes: &mut Vec<String>, errors: &mut Diagnostics) -> Option<String> {
    let Conv {
        file,
        overlay,
        mut out,
        notes: conv_notes,
        errors: conv_errors,
        ..
    } = conv;
    notes.extend(conv_notes);
    if conv_errors.has_errors() {
        errors.extend(conv_errors);
        return None;
    }
    let mut notes_out = Vec::new();
    if overlay {
        let tops: BTreeSet<&'static str> = out
            .values
            .keys()
            .filter_map(|(section, _)| section.split('.').next())
            .filter(|top| !top.is_empty() && !OVERLAY_SECTIONS.contains(top))
            .collect();
        for section in tops {
            out.remove_top(section);
            notes_out.push(format!(
                "{}: [{section}] is not allowed in an overlay and was dropped; it belongs in config/build-profile.toml",
                file.display()
            ));
        }
    } else {
        out.set("", "version", r_str(PROFILE_VERSION));
    }
    notes.extend(notes_out);

    let copy = v1_copy(&file);
    let header = format!(
        "Converted from version 1 by `puzzle migrate`; the original is {}.",
        copy.display()
    );
    let text = out.render(&header);

    let problem = if overlay {
        toml::from_str::<OverlayShape>(&text)
            .err()
            .map(|e| e.message().trim().to_owned())
    } else {
        match toml::from_str::<Profile>(&text) {
            Err(e) => Some(e.message().trim().to_owned()),
            Ok(profile) => profile.problems().into_iter().next(),
        }
    };
    if let Some(problem) = problem {
        errors.push(Diagnostic::new(
            codes::E_CONFIG_SCHEMA,
            format!(
                "{}: the converted profile is invalid: {problem}",
                file.display()
            ),
        ));
        return None;
    }
    Some(text)
}

const TOP_KEYS: &[&str] = &[
    "version",
    "runtime",
    "fonts",
    "render",
    "samples",
    "template",
    "tables",
    "lint",
    "verify",
    "packetDsl",
    "format",
];

impl Conv<'_> {
    fn run(&mut self, table: &Table) {
        self.check_keys(table, "", TOP_KEYS);
        self.runtime(table);
        self.fonts(table);
        self.template(table);
        self.render(table);
        self.tables(table);
        self.format(table);
        self.lint(table);
        self.verify(table);
        self.packet(table);
        if !self.overlay && self.root.join("config/assets/logo.svg").is_file() {
            self.out
                .set("document", "logo", r_str("config/assets/logo.svg"));
        }
    }

    // -- reporting ----------------------------------------------------------

    fn err(&mut self, message: impl Display) {
        self.errors.push(Diagnostic::new(
            codes::E_CONFIG_SCHEMA,
            format!("{}: {message}", self.file.display()),
        ));
    }

    fn note(&mut self, message: impl Display) {
        self.notes
            .push(format!("{}: {message}", self.file.display()));
    }

    fn unused_file(&mut self, file: &str, why: &str) {
        self.notes
            .push(format!("[{}] {file}: {why}", codes::W_CONFIG_UNUSED_FILE));
    }

    // -- typed reads --------------------------------------------------------

    fn check_keys(&mut self, table: &Table, path: &str, known: &[&str]) {
        for key in table.keys() {
            if !known.contains(&key.as_str()) {
                let name = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                self.note(format!("unknown key `{name}` ignored"));
            }
        }
    }

    fn section<'t>(&mut self, table: &'t Table, path: &str, key: &str) -> Option<&'t Table> {
        match table.get(key)? {
            Value::Table(t) => Some(t),
            other => {
                self.err(format!(
                    "{path}{key} must be a table, got {}",
                    other.type_str()
                ));
                None
            }
        }
    }

    fn boolean(&mut self, table: &Table, path: &str, key: &str) -> Option<bool> {
        match table.get(key)? {
            Value::Boolean(b) => Some(*b),
            other => {
                self.err(format!(
                    "{path}{key} must be a boolean, got {}",
                    other.type_str()
                ));
                None
            }
        }
    }

    fn string<'t>(&mut self, table: &'t Table, path: &str, key: &str) -> Option<&'t str> {
        match table.get(key)? {
            Value::String(s) => Some(s),
            other => {
                self.err(format!(
                    "{path}{key} must be a string, got {}",
                    other.type_str()
                ));
                None
            }
        }
    }

    fn int(&mut self, table: &Table, path: &str, key: &str, min: i64, max: i64) -> Option<i64> {
        match table.get(key)? {
            Value::Integer(i) if (min..=max).contains(i) => Some(*i),
            Value::Integer(i) => {
                self.err(format!(
                    "{path}{key} must be between {min} and {max}, got {i}"
                ));
                None
            }
            other => {
                self.err(format!(
                    "{path}{key} must be an integer, got {}",
                    other.type_str()
                ));
                None
            }
        }
    }

    /// A positive number, as written (integer or float).
    fn positive(&mut self, table: &Table, path: &str, key: &str) -> Option<Value> {
        let value = table.get(key)?;
        let n = match value {
            Value::Integer(i) => *i as f64,
            Value::Float(f) => *f,
            other => {
                self.err(format!(
                    "{path}{key} must be a number, got {}",
                    other.type_str()
                ));
                return None;
            }
        };
        if n.is_finite() && n > 0.0 {
            Some(value.clone())
        } else {
            self.err(format!("{path}{key} must be greater than 0, got {n}"));
            None
        }
    }

    fn strings(&mut self, table: &Table, path: &str, key: &str) -> Option<Vec<String>> {
        let Value::Array(items) = table.get(key)? else {
            self.err(format!("{path}{key} must be an array of strings"));
            return None;
        };
        let mut out = Vec::new();
        for item in items {
            let Value::String(s) = item else {
                self.err(format!("{path}{key} must be an array of strings"));
                return None;
            };
            out.push(s.clone());
        }
        Some(out)
    }

    fn choice(&mut self, table: &Table, path: &str, key: &str, allowed: &[&str]) -> Option<String> {
        let value = self.string(table, path, key)?;
        if allowed.contains(&value) {
            Some(value.to_owned())
        } else {
            let list = allowed
                .iter()
                .map(|a| format!("\"{a}\""))
                .collect::<Vec<_>>()
                .join(", ");
            self.err(format!(
                "{path}{key} must be one of {list}, got \"{value}\""
            ));
            None
        }
    }

    // -- sections -----------------------------------------------------------

    fn runtime(&mut self, table: &Table) {
        let Some(runtime) = self.section(table, "", "runtime") else {
            return;
        };
        self.check_keys(
            runtime,
            "runtime",
            &[
                "defaultRuntime",
                "composeCommand",
                "serviceName",
                "drawioServiceName",
                "watchPort",
                "workspaceDir",
                "drawioPath",
                "xvfbRun",
            ],
        );
        if let Some(port) = self.int(runtime, "runtime.", "watchPort", 1, 65535) {
            self.out.set("preview", "port", r_int(port));
        }
        if let Some(path) = self.string(runtime, "runtime.", "drawioPath") {
            self.out.set("tools", "drawio", r_strs(&[path.to_owned()]));
        }
    }

    fn fonts(&mut self, table: &Table) {
        let Some(fonts) = self.section(table, "", "fonts") else {
            return;
        };
        self.check_keys(fonts, "fonts", &["body", "heading", "mono", "watermark"]);
        for role in ["body", "heading", "mono", "watermark"] {
            let Some(family) = self.section(fonts, "fonts.", role) else {
                continue;
            };
            let families = self.strings(family, &format!("fonts.{role}."), "families");
            let mut text = families.map_or_default(|f| f.join(", "));
            for extra in ["weight", "style"] {
                if let Some(v) = self.string(family, &format!("fonts.{role}."), extra) {
                    let _ = write!(text, "; {extra} {v}");
                }
            }
            self.note(format!(
                "fonts.{role} ({text}) is not copied; Puzzle uses the theme's fonts. Set [fonts] in the profile to change them"
            ));
        }
    }

    fn template(&mut self, table: &Table) {
        let Some(template) = self.section(table, "", "template") else {
            return;
        };
        self.check_keys(
            template,
            "template",
            &[
                "watermarkText",
                "companyName",
                "copyrightYear",
                "confidentialText",
                "footerBandLight",
                "footerBandDark",
            ],
        );
        if let Some(v) = self.string(template, "template.", "watermarkText") {
            self.out.set("document", "watermark", r_str(v));
        }
        if let Some(v) = self.string(template, "template.", "companyName") {
            self.out.set("document", "company", r_str(v));
        }
        if let Some(v) = self.int(
            template,
            "template.",
            "copyrightYear",
            i64::from(i32::MIN),
            i64::from(i32::MAX),
        ) {
            self.out.set("document", "copyright-year", r_int(v));
        }
        if let Some(v) = self.string(template, "template.", "confidentialText") {
            self.out.set("document", "confidential", r_str(v));
        }
    }

    fn render(&mut self, table: &Table) {
        let Some(render) = self.section(table, "", "render") else {
            return;
        };
        self.check_keys(
            render,
            "render",
            &[
                "mainTitle",
                "mainEntry",
                "mainOutput",
                "themes",
                "injectHeader",
                "injectToc",
                "markdownTocDepth",
                "pdfTocDepth",
                "template",
                "targets",
            ],
        );

        if let Some(themes) = self.strings(render, "render.", "themes") {
            self.themes(&themes);
        }

        let inject = self.boolean(render, "render.", "injectToc");
        let depth = self.int(render, "render.", "markdownTocDepth", 1, 6);
        match toc_depth(depth) {
            TocDepth::Disabled => self.out.set("toc", "enabled", r_bool(false)),
            TocDepth::Depth(n) => {
                if let Some(enabled) = inject {
                    self.out.set("toc", "enabled", r_bool(enabled));
                }
                self.out.set("toc", "depth", r_int(n));
            }
            TocDepth::Unset => {
                if let Some(enabled) = inject {
                    self.out.set("toc", "enabled", r_bool(enabled));
                }
                if !self.overlay {
                    self.out.set("toc", "depth", r_int(1));
                }
            }
        }
        // Validated for its type; the PDF outline always holds every heading.
        self.int(render, "render.", "pdfTocDepth", 1, 6);

        let Some(flags) = self.section(render, "render.", "template") else {
            return;
        };
        self.check_keys(
            flags,
            "render.template",
            &[
                "watermark",
                "confidential",
                "copyright",
                "footerBand",
                "pageNumber",
            ],
        );
        if self.boolean(flags, "render.template.", "watermark") == Some(false) {
            self.out.set("document", "watermark", r_str(""));
        }
        if self.boolean(flags, "render.template.", "confidential") == Some(false) {
            self.out.set("document", "confidential", r_str(""));
        }
        for (key, what) in [
            ("copyright", "the copyright line"),
            ("pageNumber", "the page number"),
        ] {
            if self.boolean(flags, "render.template.", key) == Some(false) {
                self.note(format!(
                    "render.template.{key} = false is not copied; Puzzle always shows {what}"
                ));
            }
        }
        self.boolean(flags, "render.template.", "footerBand");
    }

    fn themes(&mut self, themes: &[String]) {
        let mut sheets: Vec<String> = Vec::new();
        for entry in themes {
            let written = entry.replace('\\', "/");
            let path = written.strip_prefix("./").unwrap_or(&written);
            if let Some(id) = entry.strip_prefix("@local/") {
                sheets.push(format!("config/themes/{id}/theme.css"));
            } else if let Some(id) = bundled_theme_id(entry) {
                if id == "technical-blue" {
                    self.out.set("theme", "id", r_str("@puzzle/blueprint"));
                    self.note(
                        "the bundled theme technical-blue of a version 1 workspace is now @puzzle/blueprint",
                    );
                } else {
                    self.note(format!(
                        "theme {id} from the version 1 profile was not copied: pick a bundled theme with [theme] id"
                    ));
                }
            } else if path == "config/styles/base.css" || path == "config/styles/print.css" {
                self.unused_file(
                    path,
                    "listed in render.themes, but workspace CSS does not apply to PDF output",
                );
            } else if let Some(rest) = written.strip_prefix('@') {
                // The scope in front of the id belongs to the predecessor, and
                // the CLI prints notes where captured logs keep them, so a note
                // names the id alone.
                let id = rest.split_once('/').map_or(rest, |(_, id)| id);
                if id.is_empty() {
                    self.note("a theme in render.themes has no id and is not copied");
                } else {
                    self.note(format!(
                        "theme {id} from the version 1 profile was not copied"
                    ));
                }
            } else {
                sheets.push(path.to_owned());
            }
        }
        let mut unique: Vec<String> = Vec::new();
        for sheet in sheets {
            if !unique.contains(&sheet) {
                unique.push(sheet);
            }
        }
        if !unique.is_empty() {
            self.out.set("html", "stylesheets", r_strs(&unique));
            self.note(format!(
                "[html] stylesheets ({}) apply to HTML output only",
                unique.join(", ")
            ));
        }
    }

    fn tables(&mut self, table: &Table) {
        let Some(tables) = self.section(table, "", "tables") else {
            return;
        };
        self.check_keys(
            tables,
            "tables",
            &[
                "defaultBreakMode",
                "splitEnabled",
                "splitRowCount",
                "wideColumnThreshold",
                "longCellThreshold",
                "multilineCellThreshold",
                "allowCommentDirectives",
                "supportedDirectives",
            ],
        );
        if let Some(v) = self.choice(tables, "tables.", "defaultBreakMode", &["auto", "keep"]) {
            self.out.set("tables", "break", r_str(&v));
        }
        if let Some(v) = self.boolean(tables, "tables.", "allowCommentDirectives") {
            self.out.set("tables", "directives", r_bool(v));
        }
        for (v1, v2, min) in [
            ("wideColumnThreshold", "wide-columns", 2),
            ("longCellThreshold", "long-cell", 20),
            ("multilineCellThreshold", "multiline-cell", 1),
        ] {
            if let Some(v) = self.int(tables, "tables.", v1, min, i64::from(u32::MAX)) {
                self.out.set("tables", v2, r_int(v));
            }
        }
        // Validated for their types; Typst splits tables itself.
        self.boolean(tables, "tables.", "splitEnabled");
        self.int(tables, "tables.", "splitRowCount", 1, i64::MAX);
    }

    fn format(&mut self, table: &Table) {
        let Some(format) = self.section(table, "", "format") else {
            return;
        };
        self.check_keys(
            format,
            "format",
            &[
                "enabled",
                "prettier",
                "sectionNumbers",
                "headingDecoration",
                "listEditing",
                "listMarker",
                "targetPatterns",
                "sectionNumberDepth",
                "sectionNumbersStyle",
                "gfmTable",
            ],
        );
        if let Some(v) = self.boolean(format, "format.", "enabled") {
            self.out.set("format", "enabled", r_bool(v));
        }
        if let Some(v) = self.choice(format, "format.", "listMarker", &["-", "*", "+"]) {
            self.out.set("format", "list-marker", r_str(&v));
        }
        if let Some(patterns) = self.strings(format, "format.", "targetPatterns")
            && patterns != DEFAULT_PATTERNS
        {
            self.out.set("format", "patterns", r_strs(&patterns));
        }
        for key in ["prettier", "listEditing"] {
            if self.boolean(format, "format.", key) == Some(false) {
                self.note(format!(
                    "format.{key} = false is not copied; Puzzle always runs every formatting step"
                ));
            }
        }
        self.section_numbers(format);
    }

    /// `format.sectionNumbers` (and the two older keys beside it) -> `[numbering]`.
    fn section_numbers(&mut self, format: &Table) {
        let legacy_depth = self.int(format, "format.", "sectionNumberDepth", 0, 6);
        let legacy_style = self.choice(format, "format.", "sectionNumbersStyle", &["1.", "1"]);
        let legacy_levels = legacy_depth.map(|n| (2..=n).collect::<Vec<i64>>());

        let (enabled, levels, style, plain_bool) = match format.get("sectionNumbers") {
            Some(Value::Boolean(b)) => (
                Some(*b),
                legacy_levels,
                legacy_style,
                legacy_depth.is_none(),
            ),
            Some(Value::Table(t)) => {
                self.check_keys(t, "format.sectionNumbers", &["enabled", "levels", "style"]);
                let enabled = self.boolean(t, "format.sectionNumbers.", "enabled");
                let levels = self.levels(t);
                let style = self.choice(t, "format.sectionNumbers.", "style", &["1.", "1"]);
                (enabled, levels, style, false)
            }
            Some(other) => {
                self.err(format!(
                    "format.sectionNumbers must be a boolean or a table, got {}",
                    other.type_str()
                ));
                return;
            }
            None if legacy_depth.is_some() || legacy_style.is_some() => {
                (Some(false), legacy_levels, legacy_style, false)
            }
            None => return,
        };

        let mut enabled = enabled;
        if plain_bool {
            self.out.set("numbering", "depth", r_int(2));
        } else {
            match levels {
                None => {
                    if !self.overlay {
                        self.out.set("numbering", "depth", r_int(1));
                    }
                }
                Some(levels) => match numbering_depth(&levels) {
                    NumberingDepth::Disabled => enabled = Some(false),
                    NumberingDepth::Depth { depth, contiguous } => {
                        self.out.set("numbering", "depth", r_int(depth));
                        if !contiguous {
                            self.note(format!(
                                "format.sectionNumbers.levels {levels:?} is not a run from 2; Puzzle numbers every level down to depth {depth}"
                            ));
                        }
                    }
                },
            }
        }
        if let Some(enabled) = enabled {
            self.out.set("numbering", "enabled", r_bool(enabled));
        }
        if let Some(style) = style {
            self.out.set("numbering", "style", r_str(&style));
        }
    }

    fn levels(&mut self, table: &Table) -> Option<Vec<i64>> {
        let Value::Array(items) = table.get("levels")? else {
            self.err("format.sectionNumbers.levels must be an array of integers");
            return None;
        };
        let mut levels = Vec::new();
        for item in items {
            match item {
                Value::Integer(i) if (1..=6).contains(i) => levels.push(*i),
                _ => {
                    self.err("format.sectionNumbers.levels must hold integers between 1 and 6");
                    return None;
                }
            }
        }
        Some(levels)
    }

    fn lint(&mut self, table: &Table) {
        let lint = self.section(table, "", "lint");
        let mut config_file = None;
        let mut prh_file = None;
        if let Some(lint) = lint {
            self.check_keys(
                lint,
                "lint",
                &["enabled", "targetPatterns", "configFile", "prhFile"],
            );
            if let Some(v) = self.boolean(lint, "lint.", "enabled") {
                self.out.set("lint", "enabled", r_bool(v));
            }
            if let Some(patterns) = self.strings(lint, "lint.", "targetPatterns")
                && patterns != DEFAULT_PATTERNS
            {
                self.out.set("lint", "patterns", r_strs(&patterns));
            }
            config_file = self.string(lint, "lint.", "configFile").map(str::to_owned);
            prh_file = self.string(lint, "lint.", "prhFile").map(str::to_owned);
        }
        if self.overlay {
            return;
        }

        let config_file = config_file.unwrap_or_else(|| DEFAULT_TEXTLINT_CONFIG.to_owned());
        let mut rules: BTreeMap<String, String> = BTreeMap::new();
        self.textlint(&config_file, &mut rules);
        if let Some(file) = prh_file {
            self.add_prh(&file);
        }

        if !self.presets.is_empty() {
            let presets: Vec<String> = self.presets.iter().map(|p| (*p).to_owned()).collect();
            self.out.set("lint", "presets", r_strs(&presets));
        }
        if !self.prh.is_empty() {
            let prh = self.prh.clone();
            self.out.set("lint", "prh", r_strs(&prh));
        }
        for (id, rendered) in rules {
            self.out.set("lint.rules", &id, rendered);
        }
    }

    fn add_prh(&mut self, path: &str) {
        let path = path.replace('\\', "/");
        let path = path.strip_prefix("./").unwrap_or(&path).to_owned();
        if !self.prh.contains(&path) {
            self.prh.push(path);
        }
    }

    /// Converts the textlint configuration the profile points at.
    fn textlint(&mut self, config_file: &str, rules: &mut BTreeMap<String, String>) {
        let path = self.root.join(config_file);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == ErrorKind::NotFound => return,
            Err(e) => {
                self.errors.push(Diagnostic::new(
                    codes::E_CONFIG_PARSE,
                    format!("cannot read {}: {e}", path.display()),
                ));
                return;
            }
        };
        let is_json = Path::new(config_file)
            .extension()
            .is_none_or(|ext| ext.eq_ignore_ascii_case("json"));
        if !is_json {
            self.note(format!(
                "lint.configFile `{config_file}` is not JSON and is not converted"
            ));
            return;
        }
        let json: serde_json::Value = match serde_json::from_str(&text) {
            Ok(json) => json,
            Err(e) => {
                self.errors.push(
                    Diagnostic::new(codes::E_CONFIG_PARSE, e.to_string()).with_span(Span {
                        file: PathBuf::from(config_file),
                        line: e.line() as u32,
                        column: e.column() as u32,
                    }),
                );
                return;
            }
        };
        let Some(root) = json.as_object() else {
            self.note(format!(
                "{config_file}: not a JSON object; nothing converted"
            ));
            return;
        };

        let mut skipped: Vec<String> = Vec::new();
        if let Some(rule_table) = root.get("rules").and_then(|r| r.as_object()) {
            for (name, value) in rule_table {
                match bare_rule_name(name) {
                    "preset-ja-spacing" => self.preset("ja-spacing", value, rules, &mut skipped),
                    "preset-ja-technical-writing" => {
                        self.preset("ja-technical-writing", value, rules, &mut skipped);
                    }
                    "prh" => self.prh_rule(config_file, value),
                    "no-unmatched-pair" => {
                        Self::rule_setting("no-unmatched-pair", value, rules, &mut skipped);
                    }
                    other => {
                        if value != &serde_json::Value::Bool(false) {
                            skipped.push(other.to_owned());
                        }
                    }
                }
            }
        }
        for key in ["filters", "plugins"] {
            let names: Vec<String> = match root.get(key) {
                Some(serde_json::Value::Object(o)) => o.keys().cloned().collect(),
                Some(serde_json::Value::Array(a)) => a
                    .iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect(),
                _ => Vec::new(),
            };
            if !names.is_empty() {
                self.note(format!(
                    "{config_file}: {key} ({}) are not converted",
                    names.join(", ")
                ));
            }
        }
        if !skipped.is_empty() {
            skipped.sort();
            skipped.dedup();
            self.note(format!(
                "{config_file}: the rules {} are not converted",
                skipped.join(", ")
            ));
        }
        self.unused_file(
            config_file,
            "converted into [lint]; Puzzle no longer reads it",
        );
    }

    fn preset(
        &mut self,
        id: &'static str,
        value: &serde_json::Value,
        rules: &mut BTreeMap<String, String>,
        skipped: &mut Vec<String>,
    ) {
        let empty = serde_json::Map::new();
        let members = match value {
            serde_json::Value::Bool(true) => &empty,
            serde_json::Value::Object(members) => members,
            _ => return,
        };
        self.presets.insert(id);
        for (rule, setting) in members {
            Self::rule_setting(bare_rule_name(rule), setting, rules, skipped);
        }
        if id == "ja-spacing" {
            self.keep_old_spacing_rules_off(members, rules);
        }
    }

    /// The predecessor's installed `ja-spacing` preset (2.x) does not run the
    /// `ja-space-around-*` rules; the 3.x preset Puzzle implements does. Writing
    /// them as `false` keeps today's lint results, unless the textlint
    /// configuration sets them itself.
    fn keep_old_spacing_rules_off(
        &mut self,
        members: &serde_json::Map<String, serde_json::Value>,
        rules: &mut BTreeMap<String, String>,
    ) {
        let mut added = Vec::new();
        for rule in SPACING_RULES_OFF_BY_MIGRATION.iter().copied() {
            if members.keys().any(|key| bare_rule_name(key) == rule) {
                continue;
            }
            rules.insert(rule.to_owned(), r_bool(false));
            added.push(rule);
        }
        if !added.is_empty() {
            self.note(format!(
                "{} set to false in [lint.rules]: the ja-spacing preset the TypeScript predecessor had installed does not run them, and Puzzle's version does. Remove the lines to turn them on",
                added.join(", ")
            ));
        }
    }

    fn rule_setting(
        id: &str,
        value: &serde_json::Value,
        rules: &mut BTreeMap<String, String>,
        skipped: &mut Vec<String>,
    ) {
        match value {
            serde_json::Value::Bool(b) => {
                rules.insert(id.to_owned(), r_bool(*b));
            }
            serde_json::Value::Object(_) => match json_to_toml(value) {
                Some(options) => {
                    rules.insert(id.to_owned(), options.to_string());
                }
                None => skipped.push(id.to_owned()),
            },
            _ => skipped.push(id.to_owned()),
        }
    }

    fn prh_rule(&mut self, config_file: &str, value: &serde_json::Value) {
        let serde_json::Value::Object(options) = value else {
            return;
        };
        if let Some(serde_json::Value::Array(paths)) = options.get("rulePaths") {
            for path in paths.iter().filter_map(|p| p.as_str()) {
                self.add_prh(path);
            }
        }
        if options.keys().any(|k| k != "rulePaths") {
            self.note(format!(
                "{config_file}: prh options other than rulePaths are not converted"
            ));
        }
    }

    fn verify(&mut self, table: &Table) {
        let Some(verify) = self.section(table, "", "verify") else {
            return;
        };
        self.check_keys(verify, "verify", &["lintBeforeBuild"]);
        if let Some(v) = self.boolean(verify, "verify.", "lintBeforeBuild") {
            self.out.set("verify", "lint", r_bool(v));
        }
    }

    fn packet(&mut self, table: &Table) {
        let Some(packet) = self.section(table, "", "packetDsl") else {
            return;
        };
        self.check_keys(packet, "packetDsl", &["width", "fontFamily", "fontSizes"]);
        if let Some(v) = self.choice(packet, "packetDsl.", "width", &["available", "fixed"]) {
            self.out.set("dsl.packet", "width", r_str(&v));
        }
        self.string(packet, "packetDsl.", "fontFamily");
        let Some(sizes) = self.section(packet, "packetDsl.", "fontSizes") else {
            return;
        };
        self.check_keys(
            sizes,
            "packetDsl.fontSizes",
            &[
                "title",
                "meta",
                "ruler",
                "label",
                "size",
                "value",
                "detailTitle",
                "detailBody",
                "detailStack",
                "badge",
            ],
        );
        for (v1, v2) in [
            ("ruler", "ruler"),
            ("label", "label"),
            ("size", "size"),
            ("value", "value"),
            ("detailTitle", "detail-title"),
            ("detailBody", "detail-body"),
            ("detailStack", "detail-stack"),
            ("badge", "badge"),
        ] {
            if let Some(v) = self.positive(sizes, "packetDsl.fontSizes.", v1) {
                self.out.set("dsl.packet.font-sizes", v2, v.to_string());
            }
        }
        // The title and meta lines no longer exist.
        self.positive(sizes, "packetDsl.fontSizes.", "title");
        self.positive(sizes, "packetDsl.fontSizes.", "meta");
    }
}

/// `@textlint-rule/textlint-rule-x`, `textlint-rule-x` and `x` name one rule;
/// so do the preset-qualified forms `ja-spacing/x` and `preset-ja-spacing/x`.
fn bare_rule_name(name: &str) -> &str {
    let name = name.strip_prefix("@textlint-rule/").unwrap_or(name);
    let name = name.strip_prefix("textlint-rule-").unwrap_or(name);
    for group in [
        "preset-ja-spacing/",
        "ja-spacing/",
        "preset-ja-technical-writing/",
        "ja-technical-writing/",
    ] {
        if let Some(rest) = name.strip_prefix(group) {
            return rest;
        }
    }
    name
}

fn json_to_toml(value: &serde_json::Value) -> Option<Value> {
    use serde_json::Value as J;
    Some(match value {
        J::Null => return None,
        J::Bool(b) => Value::Boolean(*b),
        J::Number(n) => match n.as_i64() {
            Some(i) => Value::Integer(i),
            None => Value::Float(n.as_f64()?),
        },
        J::String(s) => Value::String(s.clone()),
        J::Array(items) => Value::Array(items.iter().filter_map(json_to_toml).collect()),
        J::Object(members) => Value::Table(
            members
                .iter()
                .filter_map(|(k, v)| json_to_toml(v).map(|v| (k.clone(), v)))
                .collect(),
        ),
    })
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// `render.markdownTocDepth` is validated to 1..=6 before it is converted. 1 turns the table
    /// of contents off; 2..=6 become depth 1..=5 (counted from H2); nothing stays unset. The
    /// subtraction cannot underflow and the depth is always inside the v2 range 1..=5.
    #[kani::proof]
    fn toc_depth_follows_the_spec_table() {
        let n: i64 = kani::any();
        kani::assume((1..=6).contains(&n));
        match toc_depth(Some(n)) {
            TocDepth::Disabled => assert!(n == 1),
            TocDepth::Depth(depth) => {
                assert!(n >= 2 && depth == n - 1);
                assert!((1..=5).contains(&depth));
            }
            TocDepth::Unset => unreachable!(),
        }
        assert!(toc_depth(None) == TocDepth::Unset);
    }

    /// `format.sectionNumbers.levels`, three levels in 1..=6 (duplicates and disorder
    /// included): numbering is off when the deepest level is 1; otherwise the depth is the
    /// deepest level minus 1, inside 1..=5, and `contiguous` is true exactly when the levels
    /// are the run 2..=max.
    #[kani::proof]
    #[kani::unwind(10)]
    fn numbering_depth_follows_the_spec_table() {
        let levels: [i64; 3] = kani::any();
        for level in levels {
            kani::assume((1..=6).contains(&level));
        }
        let max = levels[0].max(levels[1]).max(levels[2]);
        match numbering_depth(&levels) {
            NumberingDepth::Disabled => assert!(max <= 1),
            NumberingDepth::Depth { depth, contiguous } => {
                assert!(max >= 2 && depth == max - 1 && (1..=5).contains(&depth));
                // A run from 2 holds every level from 2 to max and nothing below 2.
                // Counted differently from the code: every level is at least 2 and the distinct
                // ones number max - 1, which for levels up to max means all of 2..=max.
                let [a, b, c] = levels;
                let distinct = 1 + i64::from(b != a) + i64::from(c != a && c != b);
                let is_run = a >= 2 && b >= 2 && c >= 2 && distinct == max - 1;
                assert!(contiguous == is_run);
            }
        }
    }

    /// No levels at all turns numbering off. The legacy `format.sectionNumberDepth` 0..=6 makes
    /// the levels `2..=n`: depth `n - 1` for n >= 2, numbering off below that, always a run.
    #[kani::proof]
    #[kani::unwind(10)]
    fn legacy_section_number_depth_is_a_contiguous_run() {
        assert!(numbering_depth(&[]) == NumberingDepth::Disabled);
        for n in 0..=6 {
            let levels: Vec<i64> = (2..=n).collect();
            match numbering_depth(&levels) {
                NumberingDepth::Disabled => assert!(n <= 1),
                NumberingDepth::Depth { depth, contiguous } => {
                    assert!(depth == n - 1 && contiguous);
                }
            }
        }
    }
}
