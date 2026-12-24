//! `assemble`: expands `[include]` lines and rewrites image paths.

use std::borrow::Borrow;
use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

use puzzle_diag::{Diagnostic, Diagnostics, Span, codes};
use regex::Regex;

use crate::scan::{Fences, LineKind, fence_parts, opening_info};

/// Where to read a target from.
#[derive(Debug, Clone, Copy)]
pub struct Source<'a> {
    /// `<target_root>/src/index.md`.
    pub entry: &'a Path,
    pub target_root: &'a Path,
    /// The base of `/workspace/` image paths.
    pub workspace_root: &'a Path,
    /// Replaces each `model` fence outside other fences by Markdown. With `None`, a
    /// `model` fence is ordinary code.
    pub expand: Option<&'a dyn Expand>,
}

/// Turns the body of a `model` fence into Markdown.
pub trait Expand: std::fmt::Debug + Sync {
    /// `body` is what is inside the fence, without the opening and closing lines. A
    /// diagnostic's line, when it has a span, is a line of `body` (1-based).
    fn expand(&self, body: &str) -> Result<Expansion, Diagnostics>;

    /// Files the expansion read, reported even when [`Expand::expand`] fails. They are
    /// inputs of the target.
    fn inputs(&self) -> Vec<PathBuf> {
        Vec::new()
    }
}

/// The Markdown that replaces a `model` fence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expansion {
    pub markdown: String,
    /// Files the Markdown was made from; they are inputs of the target.
    pub inputs: Vec<PathBuf>,
    /// The lines of `markdown` that show an element of the design model.
    pub elements: Vec<ElementLine>,
}

/// A line of generated Markdown (a table row, the opening line of a diagram)
/// and the element of the design model it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementLine {
    /// 1-based line of [`Expansion::markdown`].
    pub line: usize,
    pub id: String,
    /// `<file>:<line>` of the element, the file relative to the workspace.
    pub source: String,
}

/// A directory of files the build draws again for each document, such as the
/// `WaveDrom` SVGs, which take the colours of the document's colour theme.
#[derive(Debug, Clone, Copy)]
pub struct Redraw<'a> {
    /// The directory (under the target root) that holds the files named in the
    /// Markdown. Each image in it must exist there, as for any image.
    pub dir: &'a Path,
    /// Where the drawn copies are: an image `<dir>/<rest>` is written as
    /// `/gen/<to>/<rest>`, which is `<diagrams>/<to>/<rest>` of the build.
    pub to: &'a str,
}

/// The assembled Markdown of one target.
#[derive(Debug, Clone)]
pub struct Assembled {
    /// Line endings are `\n`; the front matter is kept.
    pub text: String,
    /// Files read: the entry, includes and images, in first-use order, without duplicates.
    pub inputs: Vec<PathBuf>,
    pub(crate) map: LineMap,
}

#[cfg(test)]
impl Assembled {
    /// An assembled text that came from one file named `index.md`.
    pub(crate) fn from_text(text: &str) -> Self {
        let lines = text.split('\n').count();
        Assembled {
            text: text.to_string(),
            inputs: Vec::new(),
            map: LineMap {
                files: vec![PathBuf::from("index.md")],
                lines: (1..=lines as u32)
                    .map(|line| Origin {
                        file: 0,
                        line,
                        element: None,
                    })
                    .collect(),
                ..LineMap::default()
            },
        }
    }
}

/// Where an assembled line came from. `file` and `element` are indexes into the
/// lists of the [`LineMap`].
#[derive(Debug, Clone, Copy)]
struct Origin {
    file: u32,
    line: u32,
    element: Option<u32>,
}

/// An element of the design model: its id and its `<file>:<line>`.
pub(crate) type ModelElement = (String, String);

/// For each assembled line, the file and the line it came from.
#[derive(Debug, Clone, Default)]
pub(crate) struct LineMap {
    /// Source ranges name files relative to this directory.
    workspace_root: PathBuf,
    files: Vec<PathBuf>,
    lines: Vec<Origin>,
    elements: Vec<ModelElement>,
}

impl LineMap {
    /// `line` and `column` are 1-based positions in the assembled text.
    pub(crate) fn span(&self, line: u32, column: u32) -> Option<Span> {
        let origin = self.origin(line)?;
        Some(Span {
            file: self.files[origin.file as usize].clone(),
            line: origin.line,
            column,
        })
    }

    fn origin(&self, line: u32) -> Option<Origin> {
        self.lines.get(line.checked_sub(1)? as usize).copied()
    }

    /// Where the assembled lines `first` to `last` came from, as
    /// `<file>:<first line>-<last line>` with the file relative to the workspace. Lines
    /// from another file than the first one do not count.
    pub(crate) fn source(&self, first: u32, last: u32) -> Option<String> {
        let start = self.origin(first)?;
        let end = (first..=last)
            .filter_map(|line| self.origin(line))
            .filter(|origin| origin.file == start.file)
            .map(|origin| origin.line)
            .max()?;
        let path = &self.files[start.file as usize];
        let shown = path.strip_prefix(&self.workspace_root).unwrap_or(path);
        Some(format!("{}:{}-{end}", slash(shown), start.line))
    }

    /// The element of the design model the assembled line shows.
    pub(crate) fn element(&self, line: u32) -> Option<&ModelElement> {
        self.elements.get(self.origin(line)?.element? as usize)
    }
}

static INCLUDE: LazyLock<Regex> =
    LazyLock::new(|| crate::static_regex(r#"(?i)^\s*\[include\]\(([^)\s]+)(?:\s+"[^"]*")?\)\s*$"#));
static MD_IMAGE: LazyLock<Regex> =
    LazyLock::new(|| crate::static_regex(r#"!\[[^\]]*\]\(([^)\s]+)(?:\s+"[^"]*")?\)"#));
static HTML_IMAGE: LazyLock<Regex> =
    LazyLock::new(|| crate::static_regex(r#"(?i)<img\b[^>]*?\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)')"#));

/// Resolves `.` and `..` without touching the file system.
pub(crate) fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn is_relative_target(target: &str) -> bool {
    let t = target.trim().to_ascii_lowercase();
    !t.is_empty()
        && !t.starts_with('#')
        && !t.starts_with('/')
        && !["http:", "https:", "data:", "file:", "mailto:"]
            .iter()
            .any(|p| t.starts_with(p))
}

fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

/// The indentation (spaces and tabs) at the start of `line`.
fn indentation(line: &str) -> &str {
    let rest = line.trim_start();
    &line[..line.len() - rest.len()]
}

/// The content of a block-quote line after its `>` markers, or `None` outside a quote.
fn block_quote_content(line: &str) -> Option<&str> {
    let mut s = line.trim_start();
    let mut quoted = false;
    while let Some(rest) = s.strip_prefix('>') {
        quoted = true;
        s = rest.trim_start();
    }
    quoted.then_some(s)
}

/// An `[include](…)` line of a Markdown text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncludeLine {
    /// 1-based line number.
    pub line: usize,
    /// The path as written, without the `<` `>` around it. It is relative to
    /// the directory of the file that holds the line.
    pub target: String,
}

/// The include lines of `text`, in order: the lines [`assemble`] expands, which
/// are the ones outside fenced code. A line break may be `\n` or `\r\n`.
pub fn include_lines(text: &str) -> Vec<IncludeLine> {
    let mut fences = Fences::default();
    let mut found = Vec::new();
    for (i, raw) in text.split('\n').enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if fences.step(line) != LineKind::Outside {
            continue;
        }
        if let Some(c) = INCLUDE.captures(line) {
            let target = c[1].trim();
            let target = target
                .strip_prefix('<')
                .and_then(|t| t.strip_suffix('>'))
                .unwrap_or(target);
            found.push(IncludeLine {
                line: i + 1,
                target: target.to_owned(),
            });
        }
    }
    found
}

pub fn assemble(source: &Source) -> Result<Assembled, Diagnostics> {
    run(source, None, true)
}

/// [`assemble`] with the images in one directory pointed at the build's own
/// copies of them (see [`Redraw`]).
pub fn assemble_redrawn(source: &Source, redraw: Option<Redraw>) -> Result<Assembled, Diagnostics> {
    run(source, redraw, true)
}

/// [`assemble`] for reading the text only (headings): image links are rewritten
/// but not required to exist, so generated drawings that are not built yet do
/// not stop it.
pub fn assemble_text(source: &Source) -> Result<Assembled, Diagnostics> {
    run(source, None, false)
}

fn run(
    source: &Source,
    redraw: Option<Redraw>,
    check_images: bool,
) -> Result<Assembled, Diagnostics> {
    let entry = normalize(source.entry);
    if !entry.is_file() {
        return Err(Diagnostic::new(
            codes::E_TARGET_ROOT,
            format!("entry file not found: {}", entry.display()),
        )
        .into());
    }
    let mut a = Assembler {
        target_root: normalize(source.target_root),
        workspace_root: normalize(source.workspace_root),
        redraw: redraw.map(|r| (normalize(r.dir), r.to.trim_matches('/').to_owned())),
        expander: source.expand,
        check_images,
        lines: Vec::new(),
        map: LineMap {
            workspace_root: normalize(source.workspace_root),
            ..LineMap::default()
        },
        inputs: Vec::new(),
        seen: HashSet::new(),
        diags: Diagnostics::new(),
    };
    a.expand(&entry, &mut IncludeStack::default(), None);
    if !a.diags.is_empty() {
        return Err(a.diags);
    }
    Ok(Assembled {
        text: a.lines.join("\n"),
        inputs: a.inputs,
        map: a.map,
    })
}

/// The files being expanded, outermost first. A file that is already on the stack and is
/// included again closes a cycle.
#[derive(Debug)]
struct IncludeStack<N> {
    nodes: Vec<N>,
}

impl<N> Default for IncludeStack<N> {
    fn default() -> Self {
        Self { nodes: Vec::new() }
    }
}

impl<N> IncludeStack<N> {
    /// Whether `node` is being expanded, i.e. including it again would be a cycle.
    fn contains<Q>(&self, node: &Q) -> bool
    where
        N: Borrow<Q>,
        Q: PartialEq + ?Sized,
    {
        self.nodes.iter().any(|n| n.borrow() == node)
    }

    fn iter(&self) -> std::slice::Iter<'_, N> {
        self.nodes.iter()
    }

    fn push(&mut self, node: N) {
        self.nodes.push(node);
    }

    fn pop(&mut self) {
        self.nodes.pop();
    }
}

struct Assembler<'a> {
    target_root: PathBuf,
    workspace_root: PathBuf,
    /// `Redraw` with the directory normalised and the destination without slashes.
    redraw: Option<(PathBuf, String)>,
    expander: Option<&'a dyn Expand>,
    /// Whether a missing image is an error (false for [`assemble_text`]).
    check_images: bool,
    lines: Vec<String>,
    map: LineMap,
    inputs: Vec<PathBuf>,
    seen: HashSet<PathBuf>,
    diags: Diagnostics,
}

/// The line a diagnostic points at.
#[derive(Clone, Copy)]
struct At<'a> {
    file: &'a Path,
    line: u32,
}

impl At<'_> {
    fn span(self, column: u32) -> Span {
        Span {
            file: self.file.to_path_buf(),
            line: self.line,
            column,
        }
    }
}

impl Assembler<'_> {
    fn display(&self, path: &Path) -> String {
        let rel = path
            .strip_prefix(&self.target_root)
            .or_else(|_| path.strip_prefix(&self.workspace_root))
            .unwrap_or(path);
        rel.components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/")
    }

    fn add_input(&mut self, path: PathBuf) {
        if self.seen.insert(path.clone()) {
            self.inputs.push(path);
        }
    }

    fn push(&mut self, text: String, file: u32, line: u32) {
        self.lines.push(text);
        self.map.lines.push(Origin {
            file,
            line,
            element: None,
        });
    }

    fn fail(&mut self, code: &'static str, message: String, at: Option<At>) {
        let mut d = Diagnostic::new(code, message);
        if let Some(at) = at {
            d = d.with_span(at.span(1));
        }
        self.diags.push(d);
    }

    fn expand(&mut self, path: &Path, stack: &mut IncludeStack<PathBuf>, from: Option<At>) {
        if stack.contains(path) {
            let chain: Vec<String> = stack
                .iter()
                .map(PathBuf::as_path)
                .chain([path])
                .map(|p| self.display(p))
                .collect();
            self.fail(
                codes::E_DOC_INCLUDE_CYCLE,
                format!("circular include: {}", chain.join(" -> ")),
                from,
            );
            return;
        }
        let bytes = match fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                self.fail(
                    codes::E_DOC_INCLUDE_NOT_FOUND,
                    format!("include not found: {} ({e})", self.display(path)),
                    from,
                );
                return;
            }
        };
        let Ok(text) = String::from_utf8(bytes) else {
            self.fail(
                codes::E_DOC_PARSE,
                format!("file is not valid UTF-8: {}", path.display()),
                None,
            );
            return;
        };
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);

        let file = self.map.files.len() as u32;
        self.map.files.push(path.to_path_buf());
        self.add_input(path.to_path_buf());
        stack.push(path.to_path_buf());
        let dir = path.parent().unwrap_or(Path::new("")).to_path_buf();

        let mut fences = Fences::default();
        let lines: Vec<&str> = text
            .split('\n')
            .map(|raw| raw.strip_suffix('\r').unwrap_or(raw))
            .collect();
        let mut in_fence = false;
        let mut quoted: Option<(char, usize)> = None;
        let mut next = 0;
        while next < lines.len() {
            let line = lines[next];
            let lno = next as u32 + 1;
            next += 1;
            let at = At {
                file: path,
                line: lno,
            };
            let kind = fences.step(line);
            let opens = kind == LineKind::Delimiter && !in_fence;
            in_fence = match kind {
                LineKind::Outside => false,
                LineKind::Delimiter => !in_fence,
                LineKind::Inside { .. } => true,
            };
            if opens
                && let Some(expander) = self.expander
                && opening_info(line).and_then(|info| info.split_whitespace().next())
                    == Some("model")
            {
                let indent = indentation(line);
                let mut body: Vec<&str> = Vec::new();
                let mut closed = false;
                while next < lines.len() {
                    let inner = lines[next];
                    next += 1;
                    if fences.step(inner) == LineKind::Delimiter {
                        closed = true;
                        break;
                    }
                    body.push(inner);
                }
                in_fence = false;
                if closed {
                    self.model_fence(expander, &body.join("\n"), at, file, indent);
                } else {
                    self.fail(
                        codes::E_MODEL_VIEW,
                        "model fence is not closed".to_string(),
                        Some(at),
                    );
                }
                continue;
            }
            if self.expander.is_some() && matches!(kind, LineKind::Outside) {
                self.block_quote_line(line, at, &mut quoted);
            }
            match kind {
                LineKind::Delimiter | LineKind::Inside { html: false } => {
                    self.push(line.to_string(), file, lno);
                }
                LineKind::Inside { html: true } => {
                    let out = self.rewrite_images(line, &dir, at, true);
                    self.push(out, file, lno);
                }
                LineKind::Outside => {
                    if let Some(c) = INCLUDE.captures(line) {
                        let target = c[1].trim();
                        let target = target
                            .strip_prefix('<')
                            .and_then(|t| t.strip_suffix('>'))
                            .unwrap_or(target);
                        self.include(&dir.join(target), stack, at, file);
                    } else {
                        let out = self.rewrite_images(line, &dir, at, false);
                        self.push(out, file, lno);
                    }
                }
            }
        }
        stack.pop();
    }

    /// Replaces a `model` fence by one blank line, the generated Markdown without blank
    /// lines at its ends, one blank line. Every generated line maps to the opening line of
    /// the fence, and the Markdown is not scanned again for includes or images. The
    /// generated lines are indented as the opening fence was.
    fn model_fence(&mut self, expander: &dyn Expand, body: &str, at: At, file: u32, indent: &str) {
        match expander.expand(body) {
            Ok(expansion) => {
                self.push(String::new(), file, at.line);
                let generated: Vec<&str> = expansion
                    .markdown
                    .split('\n')
                    .map(|l| l.strip_suffix('\r').unwrap_or(l))
                    .collect();
                let first = generated.iter().position(|l| !is_blank(l));
                let last = generated.iter().rposition(|l| !is_blank(l));
                if let (Some(first), Some(last)) = (first, last) {
                    let mut elements = expansion.elements.into_iter().peekable();
                    for (index, l) in generated.iter().enumerate().take(last + 1).skip(first) {
                        let out = if l.is_empty() {
                            String::new()
                        } else {
                            format!("{indent}{l}")
                        };
                        self.push(out, file, at.line);
                        while elements.next_if(|e| e.line < index + 1).is_some() {}
                        if let Some(element) = elements.next_if(|e| e.line == index + 1)
                            && let Some(origin) = self.map.lines.last_mut()
                        {
                            origin.element = Some(self.map.elements.len() as u32);
                            self.map.elements.push((element.id, element.source));
                        }
                    }
                }
                self.push(String::new(), file, at.line);
                for input in expansion.inputs {
                    self.add_input(input);
                }
            }
            Err(diags) => {
                for mut d in diags {
                    // A line of the diagnostic is a line of the body, which starts on
                    // the line after the opening one.
                    d.span = Some(Span {
                        file: at.file.to_path_buf(),
                        line: at.line + d.span.as_ref().map_or(0, |s| s.line),
                        column: d.span.as_ref().map_or(1, |s| s.column),
                    });
                    self.diags.push(d);
                }
            }
        }
        for input in expander.inputs() {
            self.add_input(input);
        }
    }

    /// Reports a `model` fence inside a block quote on `line`. Fences in block quotes are
    /// tracked so that only the opening fence is reported.
    fn block_quote_line(&mut self, line: &str, at: At, quoted: &mut Option<(char, usize)>) {
        let Some(content) = block_quote_content(line) else {
            *quoted = None;
            return;
        };
        let fence = fence_parts(content);
        if let Some((open_marker, open_len)) = *quoted {
            if let Some((marker, len, rest)) = fence
                && marker == open_marker
                && len >= open_len
                && rest.is_empty()
            {
                *quoted = None;
            }
            return;
        }
        if let Some((marker, len, rest)) = fence {
            if rest.split_whitespace().next() == Some("model") {
                self.fail(
                    codes::E_MODEL_VIEW,
                    "model fences are not supported inside block quotes".to_string(),
                    Some(at),
                );
            }
            *quoted = Some((marker, len));
        }
    }

    /// Replaces an include line by one blank line, the trimmed content, one blank line.
    fn include(&mut self, target: &Path, stack: &mut IncludeStack<PathBuf>, at: At, file: u32) {
        self.push(String::new(), file, at.line);
        let start = self.lines.len();
        self.expand(&normalize(target), stack, Some(at));
        let mut lead = start;
        while lead < self.lines.len() && is_blank(&self.lines[lead]) {
            lead += 1;
        }
        self.lines.drain(start..lead);
        self.map.lines.drain(start..lead);
        while self.lines.len() > start && is_blank(&self.lines[self.lines.len() - 1]) {
            self.lines.pop();
            self.map.lines.pop();
        }
        self.push(String::new(), file, at.line);
    }

    fn rewrite_images(&mut self, line: &str, dir: &Path, at: At, html_only: bool) -> String {
        if !line.contains("![") && !line.contains('<') {
            return line.to_string();
        }
        let mut found: Vec<(usize, usize)> = Vec::new();
        if !html_only {
            found.extend(
                MD_IMAGE
                    .captures_iter(line)
                    .filter_map(|c| c.get(1))
                    .map(|m| (m.start(), m.end())),
            );
        }
        found.extend(
            HTML_IMAGE
                .captures_iter(line)
                .filter_map(|c| c.get(1).or(c.get(2)))
                .map(|m| (m.start(), m.end())),
        );
        found.sort_unstable();

        let mut out = String::with_capacity(line.len());
        let mut last = 0;
        for (start, end) in found {
            if start < last {
                continue;
            }
            out.push_str(&line[last..start]);
            let target = &line[start..end];
            if is_relative_target(target) {
                let column = line[..start].chars().count() as u32 + 1;
                out.push_str(&self.image_target(dir, target.trim(), at, column));
            } else {
                out.push_str(target);
            }
            last = end;
        }
        out.push_str(&line[last..]);
        out
    }

    fn image_target(&mut self, dir: &Path, target: &str, at: At, column: u32) -> String {
        let abs = normalize(&dir.join(target));
        let redrawn = self.redraw.as_ref().and_then(|(dir, to)| {
            abs.strip_prefix(dir)
                .ok()
                .map(|rel| format!("/gen/{to}/{}", slash(rel)))
        });
        let rewritten = if let Some(redrawn) = redrawn {
            redrawn
        } else if let Ok(rel) = abs.strip_prefix(&self.target_root) {
            format!("/target/{}", slash(rel))
        } else if let Ok(rel) = abs.strip_prefix(&self.workspace_root) {
            format!("/workspace/{}", slash(rel))
        } else {
            self.diags.push(
                Diagnostic::new(
                    codes::E_DOC_IMAGE_NOT_FOUND,
                    format!("image is outside the workspace: {target}"),
                )
                .with_span(at.span(column)),
            );
            return target.to_string();
        };
        if abs.is_file() {
            self.add_input(abs);
        } else if self.check_images {
            self.diags.push(
                Diagnostic::new(
                    codes::E_DOC_IMAGE_NOT_FOUND,
                    format!("image not found: {target}"),
                )
                .with_span(at.span(column)),
            );
        }
        rewritten
    }
}

fn slash(path: &Path) -> String {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

// These tests build a workspace on disk with `tempfile`; Miri's isolation rejects the
// filesystem calls, so they run only natively.
#[cfg(test)]
#[cfg(not(miri))]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    struct Ws {
        _dir: TempDir,
        root: PathBuf,
    }

    impl Ws {
        fn new(files: &[(&str, &str)]) -> Ws {
            let dir = TempDir::new().unwrap();
            let root = dir.path().to_path_buf();
            for (name, body) in files {
                let p = root.join(name);
                fs::create_dir_all(p.parent().unwrap()).unwrap();
                fs::write(p, body).unwrap();
            }
            Ws { _dir: dir, root }
        }

        /// `docs` is the target root and the temporary directory the workspace root.
        fn run(&self) -> Result<Assembled, Diagnostics> {
            self.run_with(None)
        }

        fn run_with(&self, expand: Option<&dyn Expand>) -> Result<Assembled, Diagnostics> {
            let target = self.root.join("docs");
            let entry = target.join("src/index.md");
            assemble(&Source {
                entry: &entry,
                target_root: &target,
                workspace_root: &self.root,
                expand,
            })
        }
    }

    /// Echoes the body, or fails when the body names a failure.
    #[derive(Debug)]
    struct Echo;

    impl Expand for Echo {
        fn expand(&self, body: &str) -> Result<Expansion, Diagnostics> {
            let span = |line| Span {
                file: PathBuf::from("generator"),
                line,
                column: 3,
            };
            match body.trim() {
                "no-span" => Err(Diagnostic::new(codes::E_MODEL_VIEW, "no position").into()),
                "line-2" => Err(Diagnostic::new(codes::E_MODEL_VIEW, "second line")
                    .with_span(span(2))
                    .into()),
                _ => Ok(Expansion {
                    markdown: format!("\n\nGEN[{body}]\nGEN-2\n\n"),
                    inputs: vec![PathBuf::from("/model/index.yaml")],
                    elements: vec![ElementLine {
                        line: 4,
                        id: "E".to_owned(),
                        source: "model/m.yaml:7".to_owned(),
                    }],
                }),
            }
        }
    }

    fn codes_of(d: &Diagnostics) -> Vec<&'static str> {
        d.iter().map(|d| d.code).collect()
    }

    #[test]
    fn expands_nested_includes_with_blank_lines() {
        let ws = Ws::new(&[
            ("docs/src/index.md", "# T\n\n[include](./a.md)\nend\n"),
            (
                "docs/src/a.md",
                "\n\nA1\n[Include](sub/b.md \"title\")\nA2\n\n",
            ),
            ("docs/src/sub/b.md", "B\n"),
        ]);
        let a = ws.run().unwrap();
        assert_eq!(a.text, "# T\n\n\nA1\n\nB\n\nA2\n\nend\n");
        assert_eq!(a.inputs.len(), 3);
        assert!(a.inputs[0].ends_with("docs/src/index.md"));
        assert!(a.inputs[1].ends_with("docs/src/a.md"));
        assert!(a.inputs[2].ends_with("docs/src/sub/b.md"));
    }

    #[test]
    fn source_ranges_and_elements_follow_the_lines() {
        let ws = Ws::new(&[
            ("docs/src/index.md", "# T\n[include](a.md)\nend\n"),
            ("docs/src/a.md", "p\n\n```model\nq\n```\nlast\n"),
        ]);
        let a = ws.run_with(Some(&Echo)).unwrap();
        let lines: Vec<&str> = a.text.split('\n').collect();
        let at = |text: &str| lines.iter().position(|l| *l == text).unwrap() as u32 + 1;
        assert_eq!(a.map.source(1, 1).as_deref(), Some("docs/src/index.md:1-1"));
        assert_eq!(
            a.map.source(at("p"), at("last")).as_deref(),
            Some("docs/src/a.md:1-6")
        );
        // The lines of another file do not count.
        assert_eq!(
            a.map.source(at("last"), at("end")).as_deref(),
            Some("docs/src/a.md:6-6")
        );
        assert_eq!(
            a.map.element(at("GEN-2")),
            Some(&("E".to_owned(), "model/m.yaml:7".to_owned()))
        );
        assert_eq!(a.map.element(at("GEN[q]")), None);
    }

    #[test]
    fn angle_bracket_path_and_title() {
        let ws = Ws::new(&[
            ("docs/src/index.md", "  [include](<./a.md> \"x\")  \n"),
            ("docs/src/a.md", "A"),
        ]);
        assert_eq!(ws.run().unwrap().text, "\nA\n\n");
    }

    #[test]
    fn include_lines_are_the_ones_assemble_expands() {
        let text = "# T\r\n  [Include](<./a.md> \"x\")  \r\n```md\r\n[include](./no.md)\r\n```\r\n[include](c.md) tail\r\n[include](sub/d.md)";
        let found = include_lines(text);
        assert_eq!(
            found,
            [
                IncludeLine {
                    line: 2,
                    target: "./a.md".to_owned()
                },
                IncludeLine {
                    line: 7,
                    target: "sub/d.md".to_owned()
                },
            ]
        );
    }

    #[test]
    fn include_in_fence_is_kept_and_images_are_not_rewritten() {
        let ws = Ws::new(&[(
            "docs/src/index.md",
            "```md\n[include](./nope.md)\n![x](assets/nope.png)\n```\n~~~~\n[include](./nope.md)\n~~~\n[include](./nope.md)\n~~~~\n",
        )]);
        let a = ws.run().unwrap();
        assert!(
            a.text
                .contains("[include](./nope.md)\n![x](assets/nope.png)")
        );
        assert_eq!(a.text.matches("[include](./nope.md)").count(), 3);
    }

    #[test]
    fn missing_include_is_reported_with_position() {
        let ws = Ws::new(&[("docs/src/index.md", "a\n[include](./gone.md)\n")]);
        let err = ws.run().unwrap_err();
        assert_eq!(codes_of(&err), [codes::E_DOC_INCLUDE_NOT_FOUND]);
        let span = err.iter().next().unwrap().span.clone().unwrap();
        assert_eq!((span.line, span.column), (2, 1));
        assert!(span.file.ends_with("docs/src/index.md"));
    }

    #[test]
    fn include_cycle_names_the_route() {
        let ws = Ws::new(&[
            ("docs/src/index.md", "[include](a.md)\n"),
            ("docs/src/a.md", "[include](b.md)\n"),
            ("docs/src/b.md", "x\n\n[include](a.md)\n"),
        ]);
        let err = ws.run().unwrap_err();
        let d = err.iter().next().unwrap();
        assert_eq!(d.code, codes::E_DOC_INCLUDE_CYCLE);
        assert!(
            d.message.ends_with("src/a.md -> src/b.md -> src/a.md"),
            "{}",
            d.message
        );
        let span = d.span.clone().unwrap();
        assert!(span.file.ends_with("b.md"));
        assert_eq!(span.line, 3);
    }

    #[test]
    fn missing_entry() {
        let ws = Ws::new(&[]);
        assert_eq!(codes_of(&ws.run().unwrap_err()), [codes::E_TARGET_ROOT]);
    }

    #[test]
    fn collects_every_error() {
        let ws = Ws::new(&[(
            "docs/src/index.md",
            "[include](a.md)\n[include](b.md)\n![x](gone.png)\n",
        )]);
        assert_eq!(ws.run().unwrap_err().len(), 3);
    }

    #[test]
    fn rewrites_image_paths_from_the_including_file() {
        let ws = Ws::new(&[
            (
                "docs/src/index.md",
                "![a](../assets/a.svg) text ![b](https://x/y.png) ![c](/abs.png) ![d](#x) <img width=\"3\" src='../assets/a.svg'>\n[include](sec/s.md)\n",
            ),
            (
                "docs/src/sec/s.md",
                "![e](../../assets/a.svg \"t\")\n![w](../../../shared/w.svg)\n",
            ),
            ("docs/assets/a.svg", "<svg/>"),
            ("shared/w.svg", "<svg/>"),
        ]);
        let a = ws.run().unwrap();
        let lines: Vec<&str> = a.text.lines().collect();
        assert_eq!(
            lines[0],
            "![a](/target/assets/a.svg) text ![b](https://x/y.png) ![c](/abs.png) ![d](#x) <img width=\"3\" src='/target/assets/a.svg'>"
        );
        assert_eq!(lines[2], "![e](/target/assets/a.svg \"t\")");
        assert_eq!(lines[3], "![w](/workspace/shared/w.svg)");
        // images are inputs once
        let svgs = a.inputs.iter().filter(|p| p.ends_with("a.svg")).count();
        assert_eq!(svgs, 1);
    }

    #[test]
    fn redrawn_images_point_at_the_build_copy_and_must_still_exist() {
        let ws = Ws::new(&[
            (
                "docs/src/index.md",
                "![w](../assets/generated/wavedrom/clk.svg) <img src='../assets/generated/wavedrom/clk-2.svg'>\n![d](../assets/generated/drawio/n.svg)\n```\n![w](../assets/generated/wavedrom/clk.svg)\n```\n",
            ),
            ("docs/assets/generated/wavedrom/clk.svg", "<svg/>"),
            ("docs/assets/generated/wavedrom/clk-2.svg", "<svg/>"),
            ("docs/assets/generated/drawio/n.svg", "<svg/>"),
        ]);
        let target = ws.root.join("docs");
        let dir = target.join("assets/generated/wavedrom");
        let entry = target.join("src/index.md");
        let source = Source {
            entry: &entry,
            target_root: &target,
            workspace_root: &ws.root,
            expand: None,
        };
        let redraw = Redraw {
            dir: &dir,
            to: "wavedrom",
        };
        let a = assemble_redrawn(&source, Some(redraw)).unwrap();
        let lines: Vec<&str> = a.text.lines().collect();
        assert_eq!(
            lines[0],
            "![w](/gen/wavedrom/clk.svg) <img src='/gen/wavedrom/clk-2.svg'>"
        );
        // Only that directory is redirected; a fence keeps its text.
        assert_eq!(lines[1], "![d](/target/assets/generated/drawio/n.svg)");
        assert_eq!(lines[3], "![w](../assets/generated/wavedrom/clk.svg)");

        // The image is still checked where the Markdown names it.
        fs::remove_file(dir.join("clk.svg")).unwrap();
        let err = assemble_redrawn(&source, Some(redraw)).unwrap_err();
        assert_eq!(codes_of(&err), [codes::E_DOC_IMAGE_NOT_FOUND]);
    }

    #[test]
    fn image_errors() {
        let ws = Ws::new(&[(
            "docs/src/index.md",
            "x ![a](gone.svg)\n![o](../../../outside/x.svg)\n",
        )]);
        let err = ws.run().unwrap_err();
        let v: Vec<_> = err.iter().collect();
        assert_eq!(v.len(), 2);
        assert!(v.iter().all(|d| d.code == codes::E_DOC_IMAGE_NOT_FOUND));
        assert_eq!(v[0].span.as_ref().unwrap().column, 8);
        assert!(v[0].message.starts_with("image not found"));
        assert!(v[1].message.starts_with("image is outside the workspace"));
    }

    #[test]
    fn text_only_assembly_does_not_need_the_images() {
        let ws = Ws::new(&[("docs/src/index.md", "# T\n\n![a](gone.svg)\n")]);
        let target = ws.root.join("docs");
        let entry = target.join("src/index.md");
        let a = assemble_text(&Source {
            entry: &entry,
            target_root: &target,
            workspace_root: &ws.root,
            expand: None,
        })
        .unwrap();
        assert_eq!(a.text, "# T\n\n![a](/target/src/gone.svg)\n");
    }

    #[test]
    fn html_fence_rewrites_only_img_src() {
        let ws = Ws::new(&[
            (
                "docs/src/index.md",
                "```html\n<img src=\"../assets/a.svg\">\n![m](../assets/a.svg)\n```\n",
            ),
            ("docs/assets/a.svg", "<svg/>"),
        ]);
        let a = ws.run().unwrap();
        assert_eq!(
            a.text,
            "```html\n<img src=\"/target/assets/a.svg\">\n![m](../assets/a.svg)\n```\n"
        );
    }

    #[test]
    fn crlf_and_bom() {
        let ws = Ws::new(&[
            ("docs/src/index.md", "\u{feff}a\r\n[include](b.md)\r\nz\r\n"),
            ("docs/src/b.md", "\u{feff}b\r\n"),
        ]);
        assert_eq!(ws.run().unwrap().text, "a\n\nb\n\nz\n");
    }

    #[test]
    fn invalid_utf8_is_a_parse_error() {
        let ws = Ws::new(&[]);
        let p = ws.root.join("docs/src/index.md");
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, [0xff, 0xfe, 0x41]).unwrap();
        assert_eq!(codes_of(&ws.run().unwrap_err()), [codes::E_DOC_PARSE]);
    }

    #[test]
    fn line_map_points_into_included_files() {
        let ws = Ws::new(&[
            ("docs/src/index.md", "# T\n[include](a.md)\ntail\n"),
            ("docs/src/a.md", "A1\nA2\n"),
        ]);
        let a = ws.run().unwrap();
        // 1 "# T", 2 blank (include line), 3 A1, 4 A2, 5 blank (include line), 6 tail
        assert_eq!(a.text.lines().nth(2), Some("A1"));
        let s = a.map.span(3, 4).unwrap();
        assert!(s.file.ends_with("a.md"));
        assert_eq!((s.line, s.column), (1, 4));
        let s = a.map.span(2, 1).unwrap();
        assert!(s.file.ends_with("index.md"));
        assert_eq!(s.line, 2);
        assert_eq!(a.map.span(6, 1).unwrap().line, 3);
        assert!(a.map.span(0, 1).is_none());
        assert!(a.map.span(99, 1).is_none());
    }

    #[test]
    fn model_fence_is_replaced_by_generated_lines_between_blank_lines() {
        let ws = Ws::new(&[(
            "docs/src/index.md",
            "# T\n```model\nview: a\nx: 1\n```\nend\n```model\nview: b\n```\n",
        )]);
        let a = ws.run_with(Some(&Echo)).unwrap();
        assert_eq!(
            a.text,
            "# T\n\nGEN[view: a\nx: 1]\nGEN-2\n\nend\n\nGEN[view: b]\nGEN-2\n\n"
        );
        // The blank lines and the generated lines all point at the opening line.
        let lines: Vec<u32> = (1..=a.text.split('\n').count() as u32)
            .map(|l| a.map.span(l, 1).unwrap().line)
            .collect();
        assert_eq!(lines, [1, 2, 2, 2, 2, 2, 6, 7, 7, 7, 7, 10]);
        // The inputs of the expansion are added once, after the entry.
        assert_eq!(a.inputs.len(), 2);
        assert!(a.inputs[0].ends_with("docs/src/index.md"));
        assert_eq!(a.inputs[1], PathBuf::from("/model/index.yaml"));
    }

    #[test]
    fn model_fence_without_expander_is_code() {
        let text = "```model\nview: a\n```\n";
        let ws = Ws::new(&[("docs/src/index.md", text)]);
        assert_eq!(ws.run().unwrap().text, text);
    }

    #[test]
    fn only_a_model_fence_outside_other_fences_is_expanded() {
        let text =
            "~~~~\n```model\nview: a\n```\n~~~~\n```modeling\nx\n```\n```mermaid\nmodel\n```\n";
        let ws = Ws::new(&[("docs/src/index.md", text)]);
        assert_eq!(ws.run_with(Some(&Echo)).unwrap().text, text);
    }

    #[test]
    fn model_fence_info_may_carry_more_words() {
        let ws = Ws::new(&[("docs/src/index.md", "~~~ model extra\nq\n~~~\n")]);
        let a = ws.run_with(Some(&Echo)).unwrap();
        assert_eq!(a.text, "\nGEN[q]\nGEN-2\n\n");
    }

    #[test]
    fn unclosed_model_fence_is_an_error_at_the_opening_line() {
        let ws = Ws::new(&[("docs/src/index.md", "a\n```model\nview: a\n")]);
        let err = ws.run_with(Some(&Echo)).unwrap_err();
        assert_eq!(codes_of(&err), [codes::E_MODEL_VIEW]);
        let d = err.iter().next().unwrap();
        assert_eq!(d.message, "model fence is not closed");
        assert_eq!(d.span.as_ref().unwrap().line, 2);
        assert!(d.span.as_ref().unwrap().file.ends_with("docs/src/index.md"));
    }

    #[test]
    fn expander_diagnostics_are_placed_in_the_markdown_source() {
        let ws = Ws::new(&[
            ("docs/src/index.md", "x\n[include](a.md)\n"),
            (
                "docs/src/a.md",
                "y\n\n```model\nno-span\n```\n\n```model\nline-2\n```\n",
            ),
        ]);
        let err = ws.run_with(Some(&Echo)).unwrap_err();
        let at: Vec<(String, u32, u32)> = err
            .iter()
            .map(|d| {
                let s = d.span.as_ref().unwrap();
                (
                    s.file.file_name().unwrap().to_string_lossy().into_owned(),
                    s.line,
                    s.column,
                )
            })
            .collect();
        // Without a position: the opening line (3). With line 2 of the body: the
        // opening line (7) plus 2, and the column of the diagnostic.
        assert_eq!(at, [("a.md".to_owned(), 3, 1), ("a.md".to_owned(), 9, 3)]);
    }

    #[test]
    fn model_fence_in_an_included_file_and_generated_text_is_not_rescanned() {
        #[derive(Debug)]
        struct Include;
        impl Expand for Include {
            fn expand(&self, _: &str) -> Result<Expansion, Diagnostics> {
                Ok(Expansion {
                    markdown: "[include](nope.md)\n![x](nope.png)".to_owned(),
                    inputs: Vec::new(),
                    elements: Vec::new(),
                })
            }
        }
        let ws = Ws::new(&[
            ("docs/src/index.md", "[include](a.md)\n"),
            ("docs/src/a.md", "p\n```model\nq\n```\n"),
        ]);
        let a = ws.run_with(Some(&Include)).unwrap();
        assert_eq!(a.text, "\np\n\n[include](nope.md)\n![x](nope.png)\n\n");
        let s = a.map.span(4, 1).unwrap();
        assert!(s.file.ends_with("docs/src/a.md"));
        assert_eq!(s.line, 2);
    }

    #[test]
    fn model_fence_in_a_list_item_keeps_the_indentation() {
        let ws = Ws::new(&[(
            "docs/src/index.md",
            "- item\n\n  ```model\n  view: a\n  ```\n- next\n",
        )]);
        let a = ws.run_with(Some(&Echo)).unwrap();
        assert_eq!(a.text, "- item\n\n\n  GEN[  view: a]\n  GEN-2\n\n- next\n");
    }

    #[test]
    fn model_fence_inside_a_block_quote_is_an_error_at_that_line() {
        let ws = Ws::new(&[("docs/src/index.md", "a\n\n> ```model\n> view: a\n> ```\n")]);
        let err = ws.run_with(Some(&Echo)).unwrap_err();
        assert_eq!(codes_of(&err), [codes::E_MODEL_VIEW]);
        let d = err.iter().next().unwrap();
        assert_eq!(
            d.message,
            "model fences are not supported inside block quotes"
        );
        assert_eq!(d.span.as_ref().unwrap().line, 3);
        assert!(d.span.as_ref().unwrap().file.ends_with("docs/src/index.md"));
    }

    #[test]
    fn a_model_line_inside_a_quoted_code_fence_is_not_an_error() {
        let text = "> ```bash\n> ```model\n> ```\n";
        let ws = Ws::new(&[("docs/src/index.md", text)]);
        let a = ws.run_with(Some(&Echo)).unwrap();
        assert_eq!(a.text, text);
    }

    #[test]
    fn expander_inputs_are_added_on_success_and_failure() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        #[derive(Debug)]
        struct Reporting {
            fail: bool,
            calls: AtomicUsize,
        }
        impl Expand for Reporting {
            fn expand(&self, _: &str) -> Result<Expansion, Diagnostics> {
                if self.fail {
                    Err(Diagnostic::new(codes::E_MODEL_VIEW, "bad").into())
                } else {
                    Ok(Expansion {
                        markdown: "X".to_owned(),
                        inputs: Vec::new(),
                        elements: Vec::new(),
                    })
                }
            }
            fn inputs(&self) -> Vec<PathBuf> {
                self.calls.fetch_add(1, Ordering::SeqCst);
                vec![PathBuf::from("/model/index.yaml")]
            }
        }

        let ws = Ws::new(&[("docs/src/index.md", "```model\nx\n```\n")]);
        let ok = Reporting {
            fail: false,
            calls: AtomicUsize::new(0),
        };
        let a = ws.run_with(Some(&ok)).unwrap();
        assert_eq!(a.inputs.len(), 2);
        assert_eq!(a.inputs[1], PathBuf::from("/model/index.yaml"));
        assert_eq!(ok.calls.load(Ordering::SeqCst), 1);

        let bad = Reporting {
            fail: true,
            calls: AtomicUsize::new(0),
        };
        let err = ws.run_with(Some(&bad)).unwrap_err();
        assert_eq!(codes_of(&err), [codes::E_MODEL_VIEW]);
        assert_eq!(bad.calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn non_include_lines_are_untouched() {
        let ws = Ws::new(&[(
            "docs/src/index.md",
            "text [include](a.md) inline\n[include] (a.md)\n",
        )]);
        assert_eq!(
            ws.run().unwrap().text,
            "text [include](a.md) inline\n[include] (a.md)\n"
        );
    }
}

#[cfg(kani)]
mod proofs {
    use super::IncludeStack;

    /// Files in the model: 0 is the entry. `graph[a][b]` means that `a` includes `b`.
    const FILES: usize = 4;
    type Graph = [[bool; FILES]; FILES];

    /// The recursion of `Assembler::expand` on a file graph: a file on the include stack
    /// is a cycle and is not entered again, any other file is entered with itself pushed, its
    /// includes are expanded in order, and it is popped. Reading the file and copying lines
    /// are left out; `IncludeStack` is the real one.
    fn expand(graph: &Graph, file: usize, stack: &mut IncludeStack<usize>, cycles: &mut u32) {
        if stack.contains(&file) {
            *cycles += 1;
            return;
        }
        stack.push(file);
        assert!(stack.iter().count() <= FILES);
        for next in 0..FILES {
            if graph[file][next] {
                expand(graph, next, stack, cycles);
            }
        }
        stack.pop();
    }

    /// Whether some file reachable from the entry reaches itself, by transitive closure.
    fn has_reachable_cycle(graph: &Graph) -> bool {
        let mut reach = *graph;
        for via in 0..FILES {
            for from in 0..FILES {
                for to in 0..FILES {
                    if reach[from][via] && reach[via][to] {
                        reach[from][to] = true;
                    }
                }
            }
        }
        (0..FILES).any(|f| (f == 0 || reach[0][f]) && reach[f][f])
    }

    /// For every include graph of up to four files (self-includes and diamonds included):
    /// the expansion terminates, leaves the stack as it found it, and meets a cycle exactly
    /// when a cycle is reachable from the entry.
    #[kani::proof]
    #[kani::unwind(6)]
    fn include_expansion_terminates_and_finds_a_cycle_iff_there_is_one() {
        let graph: Graph = kani::any();
        let mut stack = IncludeStack::default();
        let mut cycles = 0;
        expand(&graph, 0, &mut stack, &mut cycles);
        assert!(stack.iter().count() == 0);
        assert!((cycles > 0) == has_reachable_cycle(&graph));
    }
}
