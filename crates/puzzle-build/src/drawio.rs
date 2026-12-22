//! draw.io export: `<root>/assets/resources/drawio/*.drawio` to
//! `<root>/assets/generated/drawio/*.svg` through the `[tools] drawio`
//! command, with a content-addressed cache.
//!
//! Naming: page 1 of `name.drawio` is `name.svg`; page N of a file with
//! several pages is `name-N.svg`. The export is the draw.io desktop CLI
//! (`--export --format svg`, the call the predecessor made), run headless:
//! on Unix without a display it goes through `xvfb-run -a`, and as root it
//! gets `--no-sandbox`. The SVG is post-processed by [`crate::svg`].
//!
//! The arguments are the ones draw.io 26 and 32 share: no theme flag (the
//! light colours are taken from the SVG afterwards) and no page flag (a file
//! with several pages is cut into one file per page first). Nothing asks
//! draw.io for its version.
//!
//! Only one draw.io runs at a time in a process: the desktop app allows one
//! instance per user profile and a second one quits at once.

use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use puzzle_diag::{Diagnostic, Diagnostics, codes};
use sha2::{Digest, Sha256};

use crate::fsio::{write_atomic, write_error, write_if_changed};
use crate::svg;

/// A draw.io export that takes longer than this is killed (the predecessor's
/// limit).
const TIMEOUT: Duration = Duration::from_secs(120);

/// Changes whenever what an export produces changes without the file or the
/// tool command changing (the flags below, the post-processing), so that old
/// cache entries are not found.
const EXPORT_REVISION: &str = "drawio-export-4";

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// How the tool is started on this machine.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Launch {
    /// Put before the configured command (`xvfb-run -a`).
    prefix: Vec<OsString>,
    /// Add `--no-sandbox`: Electron refuses to start as root without it.
    no_sandbox: bool,
}

impl Launch {
    /// Starts the configured command as it is.
    #[cfg(test)]
    pub(crate) fn direct() -> Self {
        Self::default()
    }

    /// Decides from the environment, for the configured command `tool`:
    /// a virtual display when there is no display and `xvfb-run` exists
    /// (unless the command already goes through it), `--no-sandbox` as root
    /// (unless the command has it). Windows runs the command as it is.
    pub(crate) fn detect(tool: &[String]) -> Self {
        #[cfg(unix)]
        {
            let has_display = ["DISPLAY", "WAYLAND_DISPLAY"]
                .iter()
                .any(|name| std::env::var_os(name).is_some_and(|v| !v.is_empty()));
            let wrapped = tool
                .first()
                .is_some_and(|t| Path::new(t).file_stem().is_some_and(|s| s == "xvfb-run"));
            let prefix = if !has_display && !wrapped && on_path("xvfb-run") {
                vec![OsString::from("xvfb-run"), OsString::from("-a")]
            } else {
                Vec::new()
            };
            let no_sandbox = rustix::process::geteuid().is_root()
                && !tool.iter().any(|argument| argument == "--no-sandbox");
            Self { prefix, no_sandbox }
        }
        #[cfg(not(unix))]
        {
            let _ = tool;
            Self::default()
        }
    }
}

#[cfg(unix)]
fn on_path(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(program).is_file()))
}

/// What to export and with what.
pub(crate) struct Job<'a> {
    /// `[tools] drawio`: the executable and the arguments before the export
    /// flags.
    pub tool: &'a [String],
    pub launch: &'a Launch,
    /// `.puzzle/cache/drawio`.
    pub cache: &'a Path,
    /// `<root>/assets/resources/drawio`.
    pub sources: &'a Path,
    /// `<root>/assets/generated/drawio`.
    pub generated: &'a Path,
}

/// What an export run found out.
#[derive(Debug, Default)]
pub(crate) struct Output {
    /// The `.drawio` files, for a `watch`.
    pub inputs: Vec<PathBuf>,
    pub diagnostics: Diagnostics,
}

/// Exports every `.drawio` file of `job.sources`; a missing directory is no
/// work. A file that fails is reported and the others go on; a tool that
/// cannot be started stops the run after one report.
pub(crate) fn export_all(job: &Job) -> Output {
    let mut output = Output::default();
    let files = match source_files(job.sources, "drawio") {
        Ok(files) => files,
        Err(error) => {
            output.diagnostics.push(Diagnostic::new(
                codes::E_TOOL_DRAWIO,
                format!("cannot read {}: {error}", job.sources.display()),
            ));
            return output;
        }
    };
    let mut names: Vec<(PathBuf, String)> = Vec::new();
    for file in files {
        output.inputs.push(file.clone());
        match export_file(job, &file, &mut names) {
            Ok(()) => {}
            Err(Failure::Fatal(d)) => {
                output.diagnostics.push(d);
                break;
            }
            Err(Failure::File(d)) => output.diagnostics.push(d),
        }
    }
    output
}

/// The regular files `*.<extension>` directly in `dir`, by name. The
/// extension is compared as written, like the predecessor did.
pub(crate) fn source_files(dir: &Path, extension: &str) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut files = Vec::new();
    for entry in entries {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == extension) && path.is_file() {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

enum Failure {
    /// This file failed; the next may work.
    File(Diagnostic),
    /// The tool cannot run at all.
    Fatal(Diagnostic),
}

fn export_file(job: &Job, file: &Path, names: &mut Vec<(PathBuf, String)>) -> Result<(), Failure> {
    let content = fs::read(file).map_err(|e| {
        Failure::File(Diagnostic::new(
            codes::E_TOOL_DRAWIO,
            format!("cannot read {}: {e}", file.display()),
        ))
    })?;
    let stem = file
        .file_stem()
        .map_or_default(|s| s.to_string_lossy().into_owned());
    let text = String::from_utf8_lossy(&content);
    let split = svg::split_pages(&text);
    let pages = split.as_ref().map_or(1, Vec::len);
    for page in 1..=pages {
        let name = if page == 1 {
            format!("{stem}.svg")
        } else {
            format!("{stem}-{page}.svg")
        };
        if let Some((other, _)) = names.iter().find(|(_, n)| *n == name) {
            return Err(Failure::File(Diagnostic::new(
                codes::E_TOOL_DRAWIO,
                format!(
                    "{} and {} both export to {name}",
                    other.display(),
                    file.display()
                ),
            )));
        }
        names.push((file.to_path_buf(), name.clone()));

        let key = cache_key(job.tool, &content, page);
        let svg = match cached(job.cache, &key) {
            Some(svg) => svg,
            None => export_page(
                job,
                file,
                &key,
                split.as_ref().map(|all| all[page - 1].as_str()),
            )?,
        };
        let target = job.generated.join(&name);
        write_if_changed(&target, svg.as_bytes())
            .map_err(|e| Failure::File(write_error(codes::E_TOOL_DRAWIO, &target, &e)))?;
    }
    Ok(())
}

/// A hash of everything an export depends on: the configured command (the
/// draw.io version is not part of it: finding it out starts draw.io), the
/// export revision, the page and the file.
fn cache_key(tool: &[String], content: &[u8], page: usize) -> String {
    let mut hasher = Sha256::new();
    hasher.update(EXPORT_REVISION.as_bytes());
    for argument in tool {
        hasher.update([0]);
        hasher.update(argument.as_bytes());
    }
    hasher.update([0, 0]);
    hasher.update(page.to_le_bytes());
    hasher.update(content);
    hasher.finalize().iter().fold(String::new(), |mut hex, b| {
        let _ = write!(hex, "{b:02x}");
        hex
    })
}

fn cached(cache: &Path, key: &str) -> Option<String> {
    fs::read_to_string(cache.join(format!("{key}.svg"))).ok()
}

/// Exports `file`, or `page` (the text of a one-page `.drawio` file cut out of
/// it) when it has several pages.
fn export_page(job: &Job, file: &Path, key: &str, page: Option<&str>) -> Result<String, Failure> {
    let fail = |message: String| {
        Failure::File(Diagnostic::new(codes::E_TOOL_DRAWIO, message).with_hint(
            "the draw.io desktop application must be installed; PUZZLE_DRAWIO in .env names its executable",
        ))
    };

    // One draw.io at a time; a run that waited may find the file exported by
    // the one before it.
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(svg) = cached(job.cache, key) {
        return Ok(svg);
    }

    fs::create_dir_all(job.cache)
        .map_err(|e| Failure::File(write_error(codes::E_TOOL_DRAWIO, job.cache, &e)))?;
    let raw = job.cache.join(format!(".{key}.export.svg"));
    let _ = fs::remove_file(&raw);
    let page_file = job.cache.join(format!(".{key}.page.drawio"));
    let input = match page {
        Some(text) => {
            fs::write(&page_file, text)
                .map_err(|e| Failure::File(write_error(codes::E_TOOL_DRAWIO, &page_file, &e)))?;
            page_file.as_path()
        }
        None => file,
    };
    let argv = command(job.tool, job.launch, input, &raw);
    let ran = run(&argv, TIMEOUT);
    let exported = ran.and_then(|ran| {
        fs::read_to_string(&raw).map_err(|e| {
            RunError::Failed(format!(
                "draw.io wrote no SVG for {} ({}{}): {e}",
                file.display(),
                ran.status,
                ran.log
            ))
        })
    });
    let _ = fs::remove_file(&raw);
    let _ = fs::remove_file(&page_file);

    let exported = match exported {
        Ok(text) => text,
        Err(RunError::NotStarted(e)) => {
            return Err(Failure::Fatal(
                Diagnostic::new(
                    codes::E_TOOL_DRAWIO,
                    format!("cannot run draw.io (`{}`): {e}", job.tool.join(" ")),
                )
                .with_hint(
                    "install the draw.io desktop application, or set PUZZLE_DRAWIO in .env to its executable",
                ),
            ));
        }
        Err(RunError::TimedOut) => {
            return Err(fail(format!(
                "draw.io did not finish {} within {} s",
                file.display(),
                TIMEOUT.as_secs()
            )));
        }
        Err(RunError::Failed(message)) => {
            return Err(fail(format!(
                "draw.io failed on {}: {message}",
                file.display()
            )));
        }
    };

    let svg = svg::use_fallback_labels(&svg::light_colors(&exported));
    write_atomic(&job.cache.join(format!("{key}.svg")), svg.as_bytes())
        .map_err(|e| Failure::File(write_error(codes::E_TOOL_DRAWIO, job.cache, &e)))?;
    Ok(svg)
}

/// The full command line of one export. Images are embedded so that no file
/// or URL is left to resolve; fonts are not, so that no web font is fetched.
fn command(tool: &[String], launch: &Launch, input: &Path, output: &Path) -> Vec<OsString> {
    let mut argv: Vec<OsString> = launch.prefix.clone();
    argv.extend(tool.iter().map(OsString::from));
    if launch.no_sandbox {
        argv.push("--no-sandbox".into());
    }
    for flag in [
        "--export",
        "--format",
        "svg",
        "--embed-svg-images",
        "--embed-svg-fonts",
        "false",
        "--output",
    ] {
        argv.push(flag.into());
    }
    argv.push(output.into());
    argv.push(input.into());
    argv
}

enum RunError {
    /// The program could not be started (missing, not executable).
    NotStarted(io::Error),
    TimedOut,
    /// It ran and failed (or wrote no file); the message has its exit status
    /// and the tail of its output.
    Failed(String),
}

/// How a draw.io run that exited with status 0 ended.
struct Ran {
    /// `exit status: 0`.
    status: String,
    /// The tail of the tool's output as `: line; line`, or empty.
    log: String,
}

fn run(argv: &[OsString], timeout: Duration) -> Result<Ran, RunError> {
    let Some((program, arguments)) = argv.split_first() else {
        return Err(RunError::Failed("no command".to_owned()));
    };
    let mut child = Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(RunError::NotStarted)?;
    let readers = [
        child.stdout.take().map(drain),
        child.stderr.take().map(drain),
    ];

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                // Not joined: a grandchild (draw.io under `xvfb-run`) may
                // hold the pipe open after its parent is gone.
                let _ = child.kill();
                let _ = child.wait();
                return Err(RunError::TimedOut);
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(RunError::Failed(e.to_string()));
            }
        }
    };
    // The error output first: it is where draw.io says what is wrong.
    let [out, err] = readers;
    let mut text = joined(err);
    text.push('\n');
    text.push_str(&joined(out));
    let ran = Ran {
        status: status.to_string(),
        log: tail(&text),
    };
    if status.success() {
        Ok(ran)
    } else {
        Err(RunError::Failed(format!("{}{}", ran.status, ran.log)))
    }
}

fn joined(reader: Option<std::thread::JoinHandle<String>>) -> String {
    reader.map_or_else(String::new, |r| r.join().unwrap_or_default())
}

/// Reads a pipe to its end on a thread.
fn drain(mut pipe: impl Read + Send + 'static) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = pipe.read_to_end(&mut text);
        String::from_utf8_lossy(&text).into_owned()
    })
}

/// The last lines of the tool's output, as ": line; line". Chromium's own log
/// lines (`[1234:0100/000000.1:ERROR:gl_display.cc(767)] …`, a dozen of them
/// on a machine without a GPU) are left out unless they are all there is.
fn tail(output: &str) -> String {
    let lines: Vec<&str> = output
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let own: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| !is_chromium_log(l))
        .collect();
    let lines = if own.is_empty() { lines } else { own };
    let last = &lines[lines.len().saturating_sub(3)..];
    if last.is_empty() {
        String::new()
    } else {
        format!(": {}", last.join("; "))
    }
}

/// `[pid:mmdd/hhmmss.micros:LEVEL:file.cc(line)] message`.
fn is_chromium_log(line: &str) -> bool {
    let Some(prefix) = line.strip_prefix('[').and_then(|l| l.split_once(']')) else {
        return false;
    };
    let mut parts = prefix.0.split(':');
    let pid = parts.next().unwrap_or_default();
    let when = parts.next().unwrap_or_default();
    let level = parts.next().unwrap_or_default();
    !pid.is_empty()
        && pid.bytes().all(|b| b.is_ascii_digit())
        && when.contains('/')
        && matches!(level, "ERROR" | "WARNING" | "INFO" | "FATAL")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn the_command_line_is_the_export_call_with_the_launch_around_it() {
        let launch = Launch {
            prefix: vec!["xvfb-run".into(), "-a".into()],
            no_sandbox: true,
        };
        let argv = command(
            &s(&["drawio", "--disable-update"]),
            &launch,
            Path::new("/in/a.drawio"),
            Path::new("/out/a.svg"),
        );
        let argv: Vec<_> = argv
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            argv,
            [
                "xvfb-run",
                "-a",
                "drawio",
                "--disable-update",
                "--no-sandbox",
                "--export",
                "--format",
                "svg",
                "--embed-svg-images",
                "--embed-svg-fonts",
                "false",
                "--output",
                "/out/a.svg",
                "/in/a.drawio",
            ]
        );
    }

    #[test]
    fn no_flag_depends_on_the_draw_io_version() {
        // `--theme` is unknown to draw.io 26 (it takes the next word for an
        // input file); `--page-index` counts from 0 there and from 1 since
        // 27.0.2.
        let argv = command(
            &s(&["drawio"]),
            &Launch::direct(),
            Path::new("a.drawio"),
            Path::new("a.svg"),
        );
        for flag in ["--theme", "--svg-theme", "--page-index", "--all-pages"] {
            assert!(!argv.iter().any(|a| a == flag), "{flag}");
        }
    }

    #[test]
    fn the_cache_key_follows_content_tool_and_page() {
        let base = cache_key(&s(&["drawio"]), b"x", 1);
        assert_eq!(base, cache_key(&s(&["drawio"]), b"x", 1));
        assert_ne!(base, cache_key(&s(&["drawio"]), b"y", 1));
        assert_ne!(base, cache_key(&s(&["drawio", "--x"]), b"x", 1));
        assert_ne!(base, cache_key(&s(&["drawio"]), b"x", 2));
        // "ab" + "c" and "a" + "bc" are different commands.
        assert_ne!(
            cache_key(&s(&["ab", "c"]), b"", 1),
            cache_key(&s(&["a", "bc"]), b"", 1)
        );
    }

    #[test]
    fn source_files_are_the_drawio_files_by_name_and_a_missing_directory_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["b.drawio", "a.drawio", "c.txt", "d.DRAWIO"] {
            fs::write(dir.path().join(name), "x").unwrap();
        }
        fs::create_dir(dir.path().join("e.drawio")).unwrap();
        let names: Vec<_> = source_files(dir.path(), "drawio")
            .unwrap()
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["a.drawio", "b.drawio"]);
        assert_eq!(
            source_files(&dir.path().join("none"), "drawio").unwrap(),
            [] as [std::path::PathBuf; 0]
        );
    }

    #[test]
    fn error_output_is_shortened_to_its_last_lines() {
        assert_eq!(tail(""), "");
        assert_eq!(tail("a\n\nb\n"), ": a; b");
        assert_eq!(tail("1\n2\n3\n4\n"), ": 2; 3; 4");
    }

    #[test]
    fn chromium_log_lines_do_not_hide_what_draw_io_said() {
        let output = "Error: input file/directory not found\n\
                      [541465:0100/000000.610816:ERROR:gl_display.cc(767)] eglInitialize failed\n\
                      [541465:0100/000000.610824:WARNING:gl_display.cc(802)] all failed\n";
        assert_eq!(tail(output), ": Error: input file/directory not found");
        // Alone, they are better than nothing.
        assert_eq!(
            tail("[1:0100/0.1:ERROR:x.cc(1)] boom\n"),
            ": [1:0100/0.1:ERROR:x.cc(1)] boom"
        );
        assert!(!is_chromium_log("[note] something"));
        assert!(!is_chromium_log("[12:34:ERROR:x]"));
    }

    #[cfg(unix)]
    mod with_a_fake_tool {
        use super::*;
        use std::os::unix::fs::PermissionsExt;

        const LABELLED: &str = concat!(
            r#"<svg><switch><foreignObject><div>A</div></foreignObject><image x="0"/></switch>"#,
            r#"<switch><g requiredFeatures="x"/><a xlink:href="https://www.drawio.com/doc/faq/svg-export-text-problems">"#,
            r#"<text>Text is not SVG - cannot display</text></a></switch></svg>"#
        );

        /// A script that appends a line to `log` for every call (its
        /// arguments, then the text of the input file after a `>`) and writes
        /// `svg` to the `--output` path.
        fn fake_tool(dir: &Path, svg: &str) -> (PathBuf, PathBuf) {
            let log = dir.join("calls.log");
            let script = dir.join("fake-drawio");
            fs::write(
                &script,
                format!(
                    "#!/bin/sh\nargs=\"$*\"\nwhile [ $# -gt 0 ]; do\n  \
                     if [ \"$1\" = \"--output\" ]; then out=\"$2\"; fi\n  last=\"$1\"\n  shift\ndone\n\
                     echo \"$args > $(cat \"$last\")\" >> '{log}'\n\
                     cat > \"$out\" <<'SVG'\n{svg}\nSVG\n",
                    log = log.display(),
                ),
            )
            .unwrap();
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
            (script, log)
        }

        struct Fixture {
            dir: tempfile::TempDir,
            tool: Vec<String>,
            log: PathBuf,
        }

        impl Fixture {
            fn new(svg: &str) -> Self {
                let dir = tempfile::tempdir().unwrap();
                let (script, log) = fake_tool(dir.path(), svg);
                fs::create_dir_all(dir.path().join("src")).unwrap();
                Fixture {
                    tool: vec![script.to_string_lossy().into_owned()],
                    log,
                    dir,
                }
            }

            fn write(&self, name: &str, content: &str) {
                fs::write(self.dir.path().join("src").join(name), content).unwrap();
            }

            fn run(&self) -> Output {
                let launch = Launch::direct();
                export_all(&Job {
                    tool: &self.tool,
                    launch: &launch,
                    cache: &self.dir.path().join("cache"),
                    sources: &self.dir.path().join("src"),
                    generated: &self.dir.path().join("out"),
                })
            }

            fn calls(&self) -> usize {
                fs::read_to_string(&self.log).map_or(0, |t| t.lines().count())
            }

            fn out(&self, name: &str) -> String {
                fs::read_to_string(self.dir.path().join("out").join(name)).unwrap()
            }
        }

        #[test]
        fn files_are_exported_post_processed_and_then_served_from_the_cache() {
            let f = Fixture::new(LABELLED);
            f.write("one.drawio", "<mxfile><diagram/></mxfile>");
            f.write("two.drawio", "<mxfile><diagram id=\"b\"/></mxfile>");

            let first = f.run();
            assert!(first.diagnostics.is_empty(), "{:?}", first.diagnostics);
            assert_eq!(first.inputs.len(), 2);
            assert_eq!(f.calls(), 2);
            assert_eq!(f.out("one.svg"), f.out("two.svg"));
            let svg = f.out("one.svg");
            assert!(!svg.contains("foreignObject"));
            assert!(!svg.contains("Text is not SVG"));
            assert!(svg.contains("<image"));

            // Same files, same tool: no draw.io run.
            let second = f.run();
            assert!(second.diagnostics.is_empty());
            assert_eq!(f.calls(), 2);
            assert_eq!(f.out("one.svg"), svg);

            // A changed file is exported again; the other still hits.
            f.write("two.drawio", "<mxfile><diagram id=\"c\"/></mxfile>");
            f.run();
            assert_eq!(f.calls(), 3);
        }

        #[test]
        fn a_cache_entry_serves_the_file_after_the_generated_svg_is_deleted() {
            let f = Fixture::new(LABELLED);
            f.write("one.drawio", "<mxfile><diagram/></mxfile>");
            f.run();
            fs::remove_dir_all(f.dir.path().join("out")).unwrap();
            f.run();
            assert_eq!(f.calls(), 1);
            assert!(f.out("one.svg").contains("<image"));
        }

        #[test]
        fn another_tool_command_does_not_hit_the_cache() {
            let mut f = Fixture::new(LABELLED);
            f.write("one.drawio", "<mxfile><diagram/></mxfile>");
            f.run();
            f.tool.push("--disable-update".to_owned());
            f.run();
            assert_eq!(f.calls(), 2);
        }

        #[test]
        fn pages_are_exported_from_one_file_each_and_named_by_number() {
            let f = Fixture::new(LABELLED);
            f.write(
                "multi.drawio",
                "<mxfile host=\"x\"><diagram id=\"a\"/><diagram id=\"b\"></diagram></mxfile>",
            );
            let out = f.run();
            assert!(out.diagnostics.is_empty());
            assert_eq!(f.calls(), 2);
            let calls = fs::read_to_string(&f.log).unwrap();
            let mut lines = calls.lines();
            // Each call gets a file that holds its page only, and no page flag.
            let first = lines.next().unwrap();
            let second = lines.next().unwrap();
            assert!(
                first.ends_with("> <mxfile host=\"x\"><diagram id=\"a\"/></mxfile>"),
                "{first}"
            );
            assert!(
                second.ends_with("> <mxfile host=\"x\"><diagram id=\"b\"></diagram></mxfile>"),
                "{second}"
            );
            assert!(!first.contains("--page-index") && !second.contains("--page-index"));
            assert!(f.dir.path().join("out/multi.svg").is_file());
            assert!(f.dir.path().join("out/multi-2.svg").is_file());
            // The page files are not left behind.
            let leftovers: Vec<_> = fs::read_dir(f.dir.path().join("cache"))
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|n| n.starts_with('.'))
                .collect();
            assert!(leftovers.is_empty(), "{leftovers:?}");
        }

        #[test]
        fn a_single_page_file_is_exported_as_it_is() {
            let f = Fixture::new(LABELLED);
            f.write("one.drawio", "<mxfile><diagram id=\"a\"/></mxfile>");
            f.run();
            let calls = fs::read_to_string(&f.log).unwrap();
            assert!(calls.contains("src/one.drawio"), "{calls}");
        }

        #[test]
        fn light_colours_are_taken_from_whatever_version_wrote_them() {
            let adaptive = concat!(
                r#"<svg><rect style="fill: light-dark(rgb(1, 2, 3), rgb(9, 9, 9));"/>"#,
                r#"<switch><foreignObject><div style="color: var(--ge-adaptive-fg, #000000)">A</div></foreignObject>"#,
                r#"<text fill="light-dark(#000000, #ffffff)">A</text></switch></svg>"#
            );
            let f = Fixture::new(adaptive);
            f.write("a.drawio", "<mxfile><diagram/></mxfile>");
            assert!(f.run().diagnostics.is_empty());
            let svg = f.out("a.svg");
            assert!(
                !svg.contains("light-dark") && !svg.contains("var(--"),
                "{svg}"
            );
            assert!(svg.contains("fill: rgb(1, 2, 3);"));
            assert!(svg.contains(r##"fill="#000000""##));
            assert!(!svg.contains("foreignObject"));
        }

        #[test]
        fn two_files_exporting_to_one_name_are_an_error() {
            let f = Fixture::new(LABELLED);
            f.write(
                "a.drawio",
                "<mxfile><diagram id=\"a\"/><diagram id=\"b\"/></mxfile>",
            );
            f.write("a-2.drawio", "<mxfile><diagram id=\"c\"/></mxfile>");
            let out = f.run();
            let d = out.diagnostics.iter().next().unwrap();
            assert_eq!(d.code, codes::E_TOOL_DRAWIO);
            assert!(d.message.contains("a-2.svg"), "{}", d.message);
        }

        #[test]
        fn a_missing_tool_is_one_error_and_writes_nothing() {
            let mut f = Fixture::new(LABELLED);
            f.tool = vec!["/nonexistent/drawio".to_owned()];
            f.write("a.drawio", "<mxfile><diagram/></mxfile>");
            f.write("b.drawio", "<mxfile><diagram/></mxfile>");
            let out = f.run();
            assert_eq!(out.diagnostics.len(), 1);
            let d = out.diagnostics.iter().next().unwrap();
            assert_eq!(d.code, codes::E_TOOL_DRAWIO);
            assert!(d.message.contains("cannot run draw.io"));
            assert!(!f.dir.path().join("out").exists());
        }

        #[test]
        fn a_failing_tool_is_reported_per_file_with_its_error_output() {
            let mut f = Fixture::new(LABELLED);
            let script = f.dir.path().join("failing");
            fs::write(
                &script,
                "#!/bin/sh\necho 'no display' >&2\necho 'on stdout'\nexit 3\n",
            )
            .unwrap();
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
            f.tool = vec![script.to_string_lossy().into_owned()];
            f.write("a.drawio", "<mxfile><diagram/></mxfile>");
            f.write("b.drawio", "<mxfile><diagram/></mxfile>");
            let out = f.run();
            assert_eq!(out.diagnostics.len(), 2);
            let d = out.diagnostics.iter().next().unwrap();
            assert_eq!(d.code, codes::E_TOOL_DRAWIO);
            assert!(d.message.contains("exit status: 3"), "{}", d.message);
            assert!(d.message.contains("no display"), "{}", d.message);
            assert!(d.message.contains("on stdout"), "{}", d.message);
            assert!(!f.dir.path().join("out").exists());
        }

        #[test]
        fn a_tool_that_writes_no_file_is_an_error() {
            let mut f = Fixture::new(LABELLED);
            let script = f.dir.path().join("silent");
            // draw.io 26 given an option it does not know: it complains on
            // standard error between Chromium's log lines and exits 0.
            fs::write(
                &script,
                "#!/bin/sh\necho '[7:0100/0.1:ERROR:gl.cc(1)] no gpu' >&2\n\
                 echo 'Error: input file/directory not found' >&2\nexit 0\n",
            )
            .unwrap();
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
            f.tool = vec![script.to_string_lossy().into_owned()];
            f.write("a.drawio", "<mxfile><diagram/></mxfile>");
            let out = f.run();
            let d = out.diagnostics.iter().next().unwrap();
            assert_eq!(d.code, codes::E_TOOL_DRAWIO);
            assert!(d.message.contains("wrote no SVG"), "{}", d.message);
            assert!(d.message.contains("exit status: 0"), "{}", d.message);
            assert!(
                d.message.contains("Error: input file/directory not found"),
                "{}",
                d.message
            );
            assert!(!d.message.contains("no gpu"), "{}", d.message);
        }

        #[test]
        fn a_slow_tool_is_killed() {
            let dir = tempfile::tempdir().unwrap();
            let script = dir.path().join("slow");
            fs::write(&script, "#!/bin/sh\nsleep 30\n").unwrap();
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
            let started = Instant::now();
            let result = run(&[script.into_os_string()], Duration::from_millis(100));
            assert!(matches!(result, Err(RunError::TimedOut)));
            assert!(started.elapsed() < Duration::from_secs(10));
        }
    }
}
