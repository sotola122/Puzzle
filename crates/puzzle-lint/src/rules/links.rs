//! `link-heading`, `link-file` and `link-url`: links that lead nowhere.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use percent_encoding::percent_decode_str;
use regex::Regex;

use super::{Ctx, Rule, Violation};
use crate::config::{BrokenHeading, DeadUrl};
use crate::doc::{Doc, Kind, Node};
use crate::static_regex;
use crate::text::LineIndex;

/// A URL with a scheme (`https:`, `mailto:`).
static SCHEME: LazyLock<Regex> = LazyLock::new(|| static_regex(r"^[A-Za-z][A-Za-z0-9+.-]*:"));

/// The links and link definitions of a document with their URLs.
fn targets<'a>(doc: &'a Doc) -> impl Iterator<Item = (&'a Node, &'a str)> {
    doc.nodes
        .iter()
        .filter(|n| matches!(n.kind, Kind::Link | Kind::Definition))
        .filter_map(|n| n.url.as_deref().map(|url| (n, url)))
}

fn without_fragment(url: &str) -> &str {
    url.split('#').next().unwrap_or(url)
}

/// Links to headings the document does not have. The answer comes from the
/// caller, because it depends on the whole document, not on one file.
pub(crate) struct LinkHeading {
    name: String,
    broken: BTreeMap<PathBuf, Vec<BrokenHeading>>,
}

impl LinkHeading {
    pub(crate) fn new(name: String, broken: &BTreeMap<PathBuf, Vec<BrokenHeading>>) -> Self {
        Self {
            name,
            broken: broken.clone(),
        }
    }
}

impl Rule for LinkHeading {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        false
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let Some(broken) = self.broken.get(ctx.path) else {
            return;
        };
        let violation = |index, heading: &BrokenHeading| {
            let mut message = format!("link target `#{}` does not exist", heading.id);
            if let Some(suggestion) = &heading.suggestion {
                message.push_str("; did you mean `#");
                message.push_str(suggestion);
                message.push_str("`?");
            }
            Violation {
                index,
                message,
                fix: None,
            }
        };
        let lines = LineIndex::new(ctx.doc.src);
        let mut found = HashSet::new();
        for node in ctx.doc.nodes.iter().filter(|n| n.kind == Kind::Link) {
            let id = node.url.as_deref().and_then(|url| url.strip_prefix('#'));
            if let Some(heading) = broken.iter().find(|b| Some(b.id.as_str()) == id) {
                let (line, _) = lines.position(ctx.doc.src, node.start);
                found.insert((heading.id.as_str(), line));
                out.push(violation(node.start, heading));
            }
        }
        // Links this tree has no `Link` for, such as `[text][ref]`.
        for heading in broken {
            if !found.contains(&(heading.id.as_str(), heading.line)) {
                let index = lines.offset(ctx.doc.src, heading.line, heading.column);
                out.push(violation(index, heading));
            }
        }
    }
}

/// Links to files that are not there.
pub(crate) struct LinkFile {
    name: String,
}

impl LinkFile {
    pub(crate) fn new(name: String) -> Self {
        Self { name }
    }
}

/// Whether `node` is a line `[include](path)`, which the assembly checks.
fn is_include_line(doc: &Doc, node: &Node) -> bool {
    let raw = doc.slice(node);
    let start = doc.src[..node.start].rfind('\n').map_or(0, |n| n + 1);
    let line = doc.src[start..].lines().next().unwrap_or_default();
    line.trim() == raw
        && raw
            .get(..10)
            .is_some_and(|head| head.eq_ignore_ascii_case("[include]("))
}

impl Rule for LinkFile {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        false
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        let Some(dir) = ctx.path.parent() else {
            return;
        };
        for (node, url) in targets(ctx.doc) {
            if url.starts_with(['#', '/']) || SCHEME.is_match(url) {
                continue;
            }
            let written = url.split(['#', '?']).next().unwrap_or(url);
            if written.is_empty() || is_include_line(ctx.doc, node) {
                continue;
            }
            let file = percent_decode_str(written).decode_utf8_lossy();
            let file = Path::new(file.as_ref());
            // `%2Fetc` is not a path from the root, which `join` would make it.
            if file.has_root() || !dir.join(file).exists() {
                out.push(Violation {
                    index: node.start,
                    message: format!("link target `{written}` does not exist"),
                    fix: None,
                });
            }
        }
    }
}

/// Links to URLs that did not answer. The caller asks them.
pub(crate) struct LinkUrl {
    name: String,
    dead: BTreeMap<String, DeadUrl>,
}

impl LinkUrl {
    pub(crate) fn new(name: String, dead: BTreeMap<String, DeadUrl>) -> Self {
        Self { name, dead }
    }
}

impl Rule for LinkUrl {
    fn name(&self) -> &str {
        &self.name
    }

    fn fixable(&self) -> bool {
        false
    }

    fn check(&self, ctx: &Ctx, out: &mut Vec<Violation>) {
        for (node, url) in targets(ctx.doc) {
            let url = without_fragment(url);
            if let Some(dead) = self.dead.get(url) {
                out.push(Violation {
                    index: node.start,
                    message: format!("{url} did not answer: {}", dead.reason),
                    fix: None,
                });
            }
        }
    }
}

/// The `http` and `https` URLs the files link to, without fragments. Files
/// that cannot be read are left to [`crate::lint`] to report.
pub fn external_urls(files: &[PathBuf]) -> BTreeSet<String> {
    let mut urls = BTreeSet::new();
    for text in files.iter().filter_map(|f| std::fs::read_to_string(f).ok()) {
        for (_, url) in targets(&Doc::parse(&text)) {
            if url.starts_with("http://") || url.starts_with("https://") {
                urls.insert(without_fragment(url).to_string());
            }
        }
    }
    urls
}
