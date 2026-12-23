//! `load`: workspace file, shared profile, overlays.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use puzzle_diag::{Diagnostic, Diagnostics, codes};

use crate::profile::{
    ForbidRule, LintOverride, LintPreset, ListMarker, OVERLAY_SECTIONS, OverlayShape,
    PROFILE_VERSION, Preview, Profile, RuleSetting, Tools,
};
use crate::targets::{self, TargetDef};
use crate::{dotenv, normalize_lexically, parse_table, toml_diagnostic};

const TARGETS_FILE: &str = "build-targets.toml";
const PROFILE_FILE: &str = "config/build-profile.toml";
const DOTENV_FILE: &str = ".env";

/// Values read from the environment, passed in by the caller.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Env {
    /// `PUZZLE_PROFILE`: an overlay applied to every target of the run.
    pub profile: Option<PathBuf>,
    /// `PUZZLE_DRAWIO`: the draw.io executable of this machine. Replaces the
    /// `PUZZLE_DRAWIO` of `<workspace>/.env` and `[tools] drawio`.
    pub drawio: Option<String>,
}

/// One enabled target.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub id: String,
    /// Absolute target root.
    pub root: PathBuf,
    /// `<root>/src/index.md`.
    pub entry: PathBuf,
    /// Absolute path of the PDF.
    pub pdf: PathBuf,
    /// The PDF path with the extension `.html`.
    pub html: PathBuf,
    /// The shared profile with this target's overlay applied.
    pub profile: Profile,
}

/// `[format]` with the default patterns filled in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatSettings {
    pub enabled: bool,
    pub list_marker: ListMarker,
    /// Globs relative to the workspace root.
    pub patterns: Vec<String>,
}

/// `[lint]` with the default patterns filled in and paths made absolute.
#[derive(Debug, Clone, PartialEq)]
pub struct LintSettings {
    pub enabled: bool,
    pub patterns: Vec<String>,
    pub presets: Vec<LintPreset>,
    pub prh: Vec<PathBuf>,
    pub dictionary: Option<PathBuf>,
    pub rules: BTreeMap<String, RuleSetting>,
    pub allow: Vec<String>,
    pub forbid: Vec<ForbidRule>,
    pub overrides: Vec<LintOverride>,
}

/// `[review]` with the path made absolute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewSettings {
    /// The directory of the comment files.
    pub dir: PathBuf,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Workspace {
    /// Absolute workspace root.
    pub root: PathBuf,
    /// Enabled targets, in file order.
    pub targets: Vec<Target>,
    pub format: FormatSettings,
    pub lint: LintSettings,
    pub preview: Preview,
    pub review: ReviewSettings,
    pub tools: Tools,
}

fn read(
    path: &Path,
    missing: &'static str,
    message: impl FnOnce() -> String,
) -> Result<String, Diagnostics> {
    std::fs::read_to_string(path).map_err(|e| {
        if e.kind() == ErrorKind::NotFound {
            Diagnostic::new(missing, message()).into()
        } else {
            Diagnostic::new(
                codes::E_CONFIG_PARSE,
                format!("cannot read {}: {e}", path.display()),
            )
            .into()
        }
    })
}

fn schema_problems(path: &Path, problems: Vec<String>) -> Diagnostics {
    problems
        .into_iter()
        .map(|p| Diagnostic::new(codes::E_CONFIG_SCHEMA, format!("{}: {p}", path.display())))
        .collect()
}

/// Reads the workspace at `root`. The directory is not searched upwards.
pub fn load(root: &Path, env: &Env) -> Result<Workspace, Diagnostics> {
    let root = std::path::absolute(root).map_err(|e| {
        Diagnostics::from(Diagnostic::new(
            codes::E_WORKSPACE_NOT_FOUND,
            format!("cannot resolve {}: {e}", root.display()),
        ))
    })?;
    let root = normalize_lexically(&root);

    let targets_path = root.join(TARGETS_FILE);
    let targets_text = read(&targets_path, codes::E_WORKSPACE_NOT_FOUND, || {
        format!("{TARGETS_FILE} not found in {}", root.display())
    })?;
    let defs = targets::parse(&targets_path, &targets_text)?;

    let profile_path = root.join(PROFILE_FILE);
    let base = load_base(&profile_path, &root)?;

    let mut diagnostics = Diagnostics::new();
    let mut overlays: BTreeMap<PathBuf, Result<Profile, Diagnostics>> = BTreeMap::new();
    let mut targets = Vec::new();

    for def in &defs.targets {
        let target_root = root.join(&def.root);
        let entry = target_root.join("src").join("index.md");
        if !entry.is_file() {
            diagnostics.push(
                Diagnostic::new(
                    codes::E_TARGET_ROOT,
                    format!("target `{}`: {} not found", def.id, entry.display()),
                )
                .with_hint("a target needs <root>/src/index.md"),
            );
            continue;
        }

        let overlay = match overlay_for(
            &root,
            &profile_path,
            env,
            defs.default_profile.as_deref(),
            def,
        ) {
            Ok(overlay) => overlay,
            Err(d) => {
                diagnostics.extend(d);
                continue;
            }
        };
        let profile = match overlay {
            None => base.profile.clone(),
            Some(path) => {
                let result = overlays
                    .entry(path.clone())
                    .or_insert_with(|| apply_overlay(&base, &path, &root));
                match result {
                    Ok(profile) => profile.clone(),
                    Err(d) => {
                        diagnostics.extend(d.clone());
                        continue;
                    }
                }
            }
        };

        let pdf = root.join(&def.output);
        targets.push(Target {
            id: def.id.clone(),
            root: target_root,
            entry,
            html: pdf.with_extension("html"),
            pdf,
            profile,
        });
    }

    if diagnostics.has_errors() {
        return Err(diagnostics);
    }

    let default_patterns: Vec<String> = defs.targets.iter().map(source_pattern).collect();
    let p = &base.profile;
    let tools = match machine_drawio(&root, env)? {
        Some(drawio) => Tools {
            drawio: vec![drawio],
        },
        None => p.tools.clone(),
    };
    Ok(Workspace {
        format: FormatSettings {
            enabled: p.format.enabled,
            list_marker: p.format.list_marker,
            patterns: p
                .format
                .patterns
                .clone()
                .unwrap_or_else(|| default_patterns.clone()),
        },
        lint: LintSettings {
            enabled: p.lint.enabled,
            patterns: p.lint.patterns.clone().unwrap_or(default_patterns),
            presets: p.lint.presets.clone(),
            prh: p.lint.prh.clone(),
            dictionary: p.lint.dictionary.clone(),
            rules: p.lint.rules.clone(),
            allow: p.lint.allow.clone(),
            forbid: p.lint.forbid.clone(),
            overrides: p.lint.overrides.clone(),
        },
        preview: p.preview,
        review: ReviewSettings {
            dir: normalize_lexically(&root.join(&p.review.dir)),
        },
        tools,
        root,
        targets,
    })
}

/// The draw.io executable set for this machine: `PUZZLE_DRAWIO` of the
/// environment, then of `<workspace>/.env`.
fn machine_drawio(root: &Path, env: &Env) -> Result<Option<String>, Diagnostics> {
    if env.drawio.is_some() {
        return Ok(env.drawio.clone());
    }
    let path = root.join(DOTENV_FILE);
    match std::fs::read_to_string(&path) {
        Ok(text) => Ok(dotenv::value(&text, "PUZZLE_DRAWIO").map(str::to_owned)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Diagnostic::new(
            codes::E_CONFIG_PARSE,
            format!("cannot read {}: {e}", path.display()),
        )
        .into()),
    }
}

fn source_pattern(target: &TargetDef) -> String {
    let root = target.root.to_string_lossy().replace('\\', "/");
    if root.is_empty() {
        "src/**/*.md".to_owned()
    } else {
        format!("{root}/src/**/*.md")
    }
}

struct Base {
    profile: Profile,
    table: toml::Table,
}

/// Makes the paths that name locations on disk absolute.
fn resolve_paths(profile: &mut Profile, root: &Path) {
    let join = |p: &mut PathBuf| *p = normalize_lexically(&root.join(&*p));
    profile.fonts.dirs.iter_mut().for_each(join);
    profile.html.stylesheets.iter_mut().for_each(join);
    profile.lint.prh.iter_mut().for_each(join);
    if let Some(dictionary) = &mut profile.lint.dictionary {
        join(dictionary);
    }
}

fn load_base(path: &Path, root: &Path) -> Result<Base, Diagnostics> {
    let text = read(path, codes::E_CONFIG_NOT_FOUND, || {
        format!("{PROFILE_FILE} not found in {}", root.display())
    })?;
    let table = parse_table(path, &text)?;

    match table.get("version") {
        None => {
            return Err(Diagnostic::new(
                codes::E_CONFIG_SCHEMA,
                format!("{}: missing key `version`", path.display()),
            )
            .with_hint(format!(
                "write version = \"{PROFILE_VERSION}\" at the top of the file"
            ))
            .into());
        }
        Some(toml::Value::String(v)) if v == PROFILE_VERSION => {}
        Some(toml::Value::String(v)) if v == "1" => {
            return Err(Diagnostic::new(
                codes::E_CONFIG_VERSION,
                format!(
                    "{}: profile version 1 is not supported; version {PROFILE_VERSION} is required",
                    path.display()
                ),
            )
            .with_hint("run `puzzle migrate` to convert the profile")
            .into());
        }
        Some(other) => {
            return Err(Diagnostic::new(
                codes::E_CONFIG_VERSION,
                format!(
                    "{}: unsupported profile version {other}; version {PROFILE_VERSION} is required",
                    path.display()
                ),
            )
            .into());
        }
    }

    let mut profile: Profile = toml::from_str(&text)
        .map_err(|e| toml_diagnostic(path, &text, &e, codes::E_CONFIG_SCHEMA))?;
    let problems = profile.problems();
    if !problems.is_empty() {
        return Err(schema_problems(path, problems));
    }
    resolve_paths(&mut profile, root);
    Ok(Base { profile, table })
}

/// Picks the overlay file of a target: the first of `PUZZLE_PROFILE`, the
/// target's `profile`, `[defaults] profile`, `config/profiles/<id>.toml`.
/// `None` means no overlay (also when the choice is the shared profile itself).
fn overlay_for(
    root: &Path,
    base_path: &Path,
    env: &Env,
    default_profile: Option<&str>,
    def: &TargetDef,
) -> Result<Option<PathBuf>, Diagnostics> {
    let explicit: Option<PathBuf> = env
        .profile
        .clone()
        .or_else(|| def.profile.as_ref().map(PathBuf::from))
        .or_else(|| default_profile.map(PathBuf::from));

    let path = if let Some(written) = explicit {
        let path = normalize_lexically(&root.join(&written));
        check_inside_config(root, &path, &written)?;
        if !path.is_file() {
            return Err(Diagnostic::new(
                codes::E_CONFIG_NOT_FOUND,
                format!("profile {} not found (target `{}`)", path.display(), def.id),
            )
            .into());
        }
        path
    } else {
        let path = root
            .join("config/profiles")
            .join(format!("{}.toml", def.id));
        if !path.is_file() {
            return Ok(None);
        }
        path
    };
    Ok((path != base_path).then_some(path))
}

fn check_inside_config(root: &Path, path: &Path, written: &Path) -> Result<(), Diagnostics> {
    let config = root.join("config");
    let mut inside = path.starts_with(&config);
    if inside && let (Ok(real_config), Ok(real_path)) = (config.canonicalize(), path.canonicalize())
    {
        inside = real_path.starts_with(real_config);
    }
    if inside {
        return Ok(());
    }
    Err(Diagnostic::new(
        codes::E_CONFIG_SCHEMA,
        format!(
            "profile path must be inside the workspace config/ directory: {}",
            written.display()
        ),
    )
    .with_hint("put overlays in config/profiles/<target-id>.toml")
    .into())
}

/// Replaces the keys the overlay writes, section by section.
fn apply_overlay(base: &Base, path: &Path, root: &Path) -> Result<Profile, Diagnostics> {
    let text = read(path, codes::E_CONFIG_NOT_FOUND, || {
        format!("profile {} not found", path.display())
    })?;
    let overlay = parse_table(path, &text)?;
    toml::from_str::<OverlayShape>(&text).map_err(|e| {
        let mut d = toml_diagnostic(path, &text, &e, codes::E_CONFIG_SCHEMA);
        let first = d.iter().next().cloned();
        if let Some(first) = first
            && first.message.contains("unknown field")
        {
            let hint = format!(
                "an overlay may contain only these sections: {} ([theme] may hold only the component styles alert, code, table, heading, caption, quote and list)",
                OVERLAY_SECTIONS.map(|s| format!("[{s}]")).join(", ")
            );
            d = Diagnostics::from(first.with_hint(hint));
        }
        d
    })?;

    let mut merged = base.table.clone();
    for (section, value) in overlay {
        let toml::Value::Table(keys) = value else {
            continue;
        };
        match merged
            .entry(section)
            .or_insert_with(|| toml::Value::Table(toml::Table::new()))
        {
            toml::Value::Table(target) => merge_keys(target, keys),
            _ => unreachable!("the shared profile was validated to have table sections"),
        }
    }

    let mut profile: Profile =
        toml::Value::Table(merged)
            .try_into()
            .map_err(|e: toml::de::Error| {
                Diagnostics::from(Diagnostic::new(
                    codes::E_CONFIG_SCHEMA,
                    format!("{}: {}", path.display(), e.message().trim()),
                ))
            })?;
    let problems = profile.problems();
    if !problems.is_empty() {
        return Err(schema_problems(path, problems));
    }
    resolve_paths(&mut profile, root);
    Ok(profile)
}

/// Writes `from` into `into` key by key; a table written on both sides is merged the same way,
/// so an overlay's `[theme.code] style` leaves the profile's `[theme.code] line-numbers` alone.
fn merge_keys(into: &mut toml::Table, from: toml::Table) {
    for (key, value) in from {
        match (into.get_mut(&key), value) {
            (Some(toml::Value::Table(existing)), toml::Value::Table(incoming)) => {
                merge_keys(existing, incoming);
            }
            (_, value) => {
                into.insert(key, value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    use crate::profile::{BreakMode, Toc};

    const TARGETS: &str = "[[targets]]\nid = \"a\"\nroot = \"a\"\n";
    const PROFILE: &str = "version = \"2\"\n[document]\nwatermark = \"Base\"\ncompany = \"Base Co\"\n[toc]\ndepth = 2\n";

    struct Fixture {
        dir: tempfile::TempDir,
    }

    impl Fixture {
        fn new(targets: &str, profile: &str) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let f = Fixture { dir };
            f.write("build-targets.toml", targets);
            f.write("config/build-profile.toml", profile);
            f
        }

        fn write(&self, rel: &str, text: &str) {
            let path = self.dir.path().join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        fn target(&self, root: &str) {
            self.write(&format!("{root}/src/index.md"), "# T\n");
        }

        fn load(&self, env: &Env) -> Result<Workspace, Diagnostics> {
            load(self.dir.path(), env)
        }
    }

    fn codes_of(err: &Diagnostics) -> Vec<&'static str> {
        err.iter().map(|d| d.code).collect()
    }

    fn ok(f: &Fixture, env: &Env) -> Workspace {
        match f.load(env) {
            Ok(w) => w,
            Err(d) => panic!("{d:?}"),
        }
    }

    #[test]
    fn loads_targets_and_paths() {
        let f = Fixture::new(TARGETS, PROFILE);
        f.target("a");
        let w = ok(&f, &Env::default());
        let t = &w.targets[0];
        assert_eq!(t.id, "a");
        assert_eq!(t.root, w.root.join("a"));
        assert_eq!(t.entry, w.root.join("a/src/index.md"));
        assert_eq!(t.pdf, w.root.join("dist/a/a.pdf"));
        assert_eq!(t.html, w.root.join("dist/a/a.html"));
        assert_eq!(t.profile.document.watermark.as_deref(), Some("Base"));
        assert_eq!(t.profile.fonts.dirs, [w.root.join("config/assets/fonts")]);
        assert_eq!(w.format.patterns, ["a/src/**/*.md"]);
        assert_eq!(w.lint.patterns, ["a/src/**/*.md"]);
    }

    #[test]
    fn explicit_output_sets_pdf_and_html_paths() {
        let f = Fixture::new(
            "[[targets]]\nid = \"a\"\nroot = \"a\"\noutput = \"out/spec.pdf\"\n",
            PROFILE,
        );
        f.target("a");
        let w = ok(&f, &Env::default());
        assert_eq!(w.targets[0].pdf, w.root.join("out/spec.pdf"));
        assert_eq!(w.targets[0].html, w.root.join("out/spec.html"));
    }

    #[test]
    fn missing_workspace_and_profile() {
        let dir = tempfile::tempdir().unwrap();
        let err = load(dir.path(), &Env::default()).unwrap_err();
        assert_eq!(codes_of(&err), [codes::E_WORKSPACE_NOT_FOUND]);

        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("build-targets.toml"), TARGETS).unwrap();
        let err = load(dir.path(), &Env::default()).unwrap_err();
        assert_eq!(codes_of(&err), [codes::E_CONFIG_NOT_FOUND]);
    }

    #[test]
    fn the_workspace_is_not_searched_upwards() {
        let f = Fixture::new(TARGETS, PROFILE);
        f.target("a");
        fs::create_dir_all(f.dir.path().join("sub")).unwrap();
        let err = load(&f.dir.path().join("sub"), &Env::default()).unwrap_err();
        assert_eq!(codes_of(&err), [codes::E_WORKSPACE_NOT_FOUND]);
    }

    #[test]
    fn target_without_index_is_a_root_error() {
        let f = Fixture::new(TARGETS, PROFILE);
        let err = f.load(&Env::default()).unwrap_err();
        assert_eq!(codes_of(&err), [codes::E_TARGET_ROOT]);
        // Disabled targets are not checked.
        let f = Fixture::new(
            "[[targets]]\nid = \"a\"\nroot = \"a\"\nenabled = false\n",
            PROFILE,
        );
        assert!(ok(&f, &Env::default()).targets.is_empty());
    }

    #[test]
    fn profile_version_1_is_rejected_with_a_hint() {
        let f = Fixture::new(TARGETS, "version = \"1\"\n[runtime]\nwatchPort = 8000\n");
        f.target("a");
        let err = f.load(&Env::default()).unwrap_err();
        let d = err.iter().next().unwrap();
        assert_eq!(d.code, codes::E_CONFIG_VERSION);
        assert!(d.hint.as_deref().unwrap().contains("puzzle migrate"));
    }

    #[test]
    fn profile_version_must_be_present_and_known() {
        for (text, code) in [
            ("[toc]\ndepth = 2\n", codes::E_CONFIG_SCHEMA),
            ("version = \"3\"\n", codes::E_CONFIG_VERSION),
            ("version = 2\n", codes::E_CONFIG_VERSION),
        ] {
            let f = Fixture::new(TARGETS, text);
            f.target("a");
            let err = f.load(&Env::default()).unwrap_err();
            assert_eq!(codes_of(&err), [code], "{text}");
        }
    }

    #[test]
    fn profile_errors_have_the_right_codes() {
        let cases = [
            ("version = \"2\"\n[document\n", codes::E_CONFIG_PARSE),
            ("version = \"2\"\nbogus = 1\n", codes::E_CONFIG_SCHEMA),
            (
                "version = \"2\"\n[toc]\ndepth = 9\n",
                codes::E_CONFIG_SCHEMA,
            ),
            (
                "version = \"2\"\n[pdf]\nstandard = \"x\"\n",
                codes::E_CONFIG_SCHEMA,
            ),
        ];
        for (text, code) in cases {
            let f = Fixture::new(TARGETS, text);
            f.target("a");
            let err = f.load(&Env::default()).unwrap_err();
            assert_eq!(codes_of(&err), [code], "{text}");
        }
    }

    #[test]
    fn parse_error_has_file_and_position() {
        let f = Fixture::new(TARGETS, "version = \"2\"\n\n[document\n");
        f.target("a");
        let err = f.load(&Env::default()).unwrap_err();
        let span = err.iter().next().unwrap().span.clone().unwrap();
        assert!(span.file.ends_with("config/build-profile.toml"));
        assert_eq!(span.line, 3);
    }

    #[test]
    fn overlay_replaces_key_by_key() {
        let f = Fixture::new(TARGETS, PROFILE);
        f.target("a");
        f.write(
            "config/profiles/a.toml",
            "[document]\nwatermark = \"\"\nauthor = \"Overlay\"\n[tables]\nbreak = \"keep\"\n",
        );
        let w = ok(&f, &Env::default());
        let p = &w.targets[0].profile;
        // Replaced, including the empty string that switches the watermark off.
        assert_eq!(p.document.watermark.as_deref(), Some(""));
        assert_eq!(p.document.author.as_deref(), Some("Overlay"));
        // Untouched keys of the same section keep the shared value.
        assert_eq!(p.document.company.as_deref(), Some("Base Co"));
        assert_eq!(p.tables.break_mode, BreakMode::Keep);
        assert_eq!(
            p.toc,
            Toc {
                enabled: true,
                depth: 2
            }
        );
    }

    #[test]
    fn overlay_order_env_then_target_then_defaults_then_conventional() {
        let targets = "[defaults]\nprofile = \"config/defaults.toml\"\n\
            [[targets]]\nid = \"a\"\nroot = \"a\"\nprofile = \"config/target.toml\"\n\
            [[targets]]\nid = \"b\"\nroot = \"b\"\n\
            [[targets]]\nid = \"c\"\nroot = \"c\"\nprofile = \"config/target.toml\"\n";
        let f = Fixture::new(targets, PROFILE);
        for r in ["a", "b", "c"] {
            f.target(r);
        }
        f.write("config/env.toml", "[document]\nauthor = \"env\"\n");
        f.write("config/target.toml", "[document]\nauthor = \"target\"\n");
        f.write(
            "config/defaults.toml",
            "[document]\nauthor = \"defaults\"\n",
        );
        f.write(
            "config/profiles/b.toml",
            "[document]\nauthor = \"conventional\"\n",
        );

        let author =
            |w: &Workspace, i: usize| w.targets[i].profile.document.author.clone().unwrap();

        let w = ok(&f, &Env::default());
        // The conventional file loses to [defaults] profile (an explicit setting).
        assert_eq!(
            [author(&w, 0), author(&w, 1), author(&w, 2)],
            ["target", "defaults", "target"]
        );

        let env = Env {
            profile: Some(PathBuf::from("config/env.toml")),
            ..Env::default()
        };
        let w = ok(&f, &env);
        assert_eq!(
            [author(&w, 0), author(&w, 1), author(&w, 2)],
            ["env", "env", "env"]
        );
    }

    #[test]
    fn drawio_comes_from_the_environment_then_dotenv_then_the_profile() {
        let profile = format!("{PROFILE}[tools]\ndrawio = [\"profile\", \"--flag\"]\n");
        let f = Fixture::new(TARGETS, &profile);
        f.target("a");
        assert_eq!(ok(&f, &Env::default()).tools.drawio, ["profile", "--flag"]);

        f.write(".env", "PUZZLE_DRAWIO=C:\\Program Files\\draw.io.exe\n");
        assert_eq!(
            ok(&f, &Env::default()).tools.drawio,
            ["C:\\Program Files\\draw.io.exe"]
        );

        let env = Env {
            drawio: Some("environment".to_owned()),
            ..Env::default()
        };
        assert_eq!(ok(&f, &env).tools.drawio, ["environment"]);

        f.write(".env", "PUZZLE_DRAWIO=\n");
        assert_eq!(ok(&f, &Env::default()).tools.drawio, ["profile", "--flag"]);
    }

    #[test]
    fn conventional_overlay_is_used_without_explicit_settings() {
        let f = Fixture::new(TARGETS, PROFILE);
        f.target("a");
        f.write(
            "config/profiles/a.toml",
            "[document]\nauthor = \"conventional\"\n",
        );
        let w = ok(&f, &Env::default());
        assert_eq!(
            w.targets[0].profile.document.author.as_deref(),
            Some("conventional")
        );
    }

    #[test]
    fn explicit_profile_must_exist_and_stay_inside_config() {
        let f = Fixture::new(
            "[[targets]]\nid = \"a\"\nroot = \"a\"\nprofile = \"config/missing.toml\"\n",
            PROFILE,
        );
        f.target("a");
        let err = f.load(&Env::default()).unwrap_err();
        assert_eq!(codes_of(&err), [codes::E_CONFIG_NOT_FOUND]);

        for written in ["outside.toml", "config/../outside.toml", "../x.toml"] {
            let f = Fixture::new(
                &format!("[[targets]]\nid = \"a\"\nroot = \"a\"\nprofile = \"{written}\"\n"),
                PROFILE,
            );
            f.target("a");
            f.write("outside.toml", "[toc]\ndepth = 1\n");
            let err = f.load(&Env::default()).unwrap_err();
            assert_eq!(codes_of(&err), [codes::E_CONFIG_SCHEMA], "{written}");
        }

        let f = Fixture::new(TARGETS, PROFILE);
        f.target("a");
        f.write("outside.toml", "[toc]\ndepth = 1\n");
        let env = Env {
            profile: Some(PathBuf::from("outside.toml")),
            ..Env::default()
        };
        assert_eq!(
            codes_of(&f.load(&env).unwrap_err()),
            [codes::E_CONFIG_SCHEMA]
        );
        let env = Env {
            profile: Some(PathBuf::from("config/nope.toml")),
            ..Env::default()
        };
        assert_eq!(
            codes_of(&f.load(&env).unwrap_err()),
            [codes::E_CONFIG_NOT_FOUND]
        );
    }

    #[test]
    fn pointing_at_the_shared_profile_means_no_overlay() {
        let f = Fixture::new(
            "[[targets]]\nid = \"a\"\nroot = \"a\"\nprofile = \"config/build-profile.toml\"\n",
            PROFILE,
        );
        f.target("a");
        let w = ok(&f, &Env::default());
        assert_eq!(
            w.targets[0].profile.document.watermark.as_deref(),
            Some("Base")
        );
    }

    #[test]
    fn overlay_may_only_contain_overlay_sections() {
        for text in [
            "[theme]\nid = \"@puzzle/blueprint\"\n",
            "[fonts]\nbody = [\"X\"]\n",
            "[lint]\nenabled = false\n",
            "version = \"2\"\n",
            "stray = 1\n",
        ] {
            let f = Fixture::new(TARGETS, PROFILE);
            f.target("a");
            f.write("config/profiles/a.toml", text);
            let err = f.load(&Env::default()).unwrap_err();
            assert_eq!(codes_of(&err), [codes::E_CONFIG_SCHEMA], "{text}");
            assert!(err.iter().next().unwrap().hint.is_some(), "{text}");
        }
    }

    #[test]
    fn overlay_values_are_checked_and_unknown_keys_rejected() {
        for text in [
            "[toc]\ndepth = 0\n",
            "[document]\nconfidential-color = \"red\"\n",
            "[document]\nnope = 1\n",
            "[pdf]\nstandard = \"a-9z\"\n",
            "[toc]\ndepth = 2\n[toc\n",
        ] {
            let f = Fixture::new(TARGETS, PROFILE);
            f.target("a");
            f.write("config/profiles/a.toml", text);
            let err = f.load(&Env::default()).unwrap_err();
            assert!(err.has_errors(), "{text}");
            assert!(
                err.iter()
                    .all(|d| d.code == codes::E_CONFIG_SCHEMA || d.code == codes::E_CONFIG_PARSE),
                "{text}"
            );
        }
    }

    #[test]
    fn one_bad_overlay_does_not_hide_other_targets_errors() {
        let targets =
            "[[targets]]\nid = \"a\"\nroot = \"a\"\n[[targets]]\nid = \"b\"\nroot = \"b\"\n";
        let f = Fixture::new(targets, PROFILE);
        f.target("a");
        f.write("config/profiles/a.toml", "[toc]\ndepth = 0\n");
        let err = f.load(&Env::default()).unwrap_err();
        assert_eq!(
            codes_of(&err),
            [codes::E_CONFIG_SCHEMA, codes::E_TARGET_ROOT]
        );
    }

    #[test]
    fn duplicate_ids_and_outputs_fail_the_load() {
        let f = Fixture::new(
            "[[targets]]\nid = \"a\"\nroot = \"a\"\n[[targets]]\nid = \"a\"\nroot = \"b\"\n",
            PROFILE,
        );
        assert_eq!(
            codes_of(&f.load(&Env::default()).unwrap_err()),
            [codes::E_TARGET_CONFLICT]
        );
        let f = Fixture::new(
            "[[targets]]\nid = \"a\"\nroot = \"a\"\noutput = \"x.pdf\"\n[[targets]]\nid = \"b\"\nroot = \"b\"\noutput = \"x.pdf\"\n",
            PROFILE,
        );
        assert_eq!(
            codes_of(&f.load(&Env::default()).unwrap_err()),
            [codes::E_TARGET_CONFLICT]
        );
    }

    #[test]
    fn workspace_level_paths_are_absolute() {
        let f = Fixture::new(
            TARGETS,
            "version = \"2\"\n[lint]\nprh = [\"config/prh.yml\"]\ndictionary = \"config/dic\"\npresets = [\"ja-spacing\"]\n[html]\nstylesheets = [\"config/x.css\"]\n",
        );
        f.target("a");
        let w = ok(&f, &Env::default());
        assert_eq!(w.lint.prh, [w.root.join("config/prh.yml")]);
        assert_eq!(w.lint.dictionary, Some(w.root.join("config/dic")));
        assert_eq!(
            w.targets[0].profile.html.stylesheets,
            [w.root.join("config/x.css")]
        );
        assert_eq!(w.preview.port, 8000);
    }

    #[test]
    fn explicit_patterns_replace_the_default() {
        let f = Fixture::new(
            TARGETS,
            "version = \"2\"\n[format]\npatterns = [\"x/*.md\"]\n[lint]\nenabled = false\n",
        );
        f.target("a");
        let w = ok(&f, &Env::default());
        assert_eq!(w.format.patterns, ["x/*.md"]);
        assert_eq!(w.lint.patterns, ["a/src/**/*.md"]);
        assert!(!w.lint.enabled);
    }

    #[test]
    fn dot_root_gives_a_plain_src_pattern() {
        let f = Fixture::new("[[targets]]\nid = \"a\"\nroot = \".\"\n", PROFILE);
        f.write("src/index.md", "# T\n");
        let w = ok(&f, &Env::default());
        assert_eq!(w.format.patterns, ["src/**/*.md"]);
        assert_eq!(w.targets[0].root, w.root);
    }
}
