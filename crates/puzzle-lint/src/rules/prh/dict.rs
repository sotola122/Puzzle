//! prh dictionaries: loading, `imports`, and applying the rules to a text.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use fancy_regex::Regex;
use serde_json::Value;

use crate::jsre;

/// One dictionary rule.
pub(crate) struct DictRule {
    pub expected: String,
    regex: Regex,
    /// `/source/flags` as JavaScript would print the compiled pattern; the
    /// text `imports[].ignoreRules[].pattern` is compared with.
    js_pattern: String,
    /// The group number of `regexpMustEmpty: $N`.
    must_empty: Option<usize>,
    pub prh: Option<String>,
}

/// A match of a rule: `matched` is replaced by the rule's expected text.
pub(crate) struct Diff {
    pub index: usize,
    pub tail: usize,
    pub new_text: String,
    pub prh: Option<String>,
}

pub(crate) struct Dictionary {
    pub version: i64,
    pub rules: Vec<DictRule>,
}

impl Dictionary {
    /// `Engine.merge`: rules whose `expected` already exists are dropped.
    pub(crate) fn merge(&mut self, other: Dictionary) -> Result<(), String> {
        if self.version != other.version {
            return Err("version mismatch!".into());
        }
        let known: Vec<String> = self.rules.iter().map(|r| r.expected.clone()).collect();
        self.rules.extend(
            other
                .rules
                .into_iter()
                .filter(|r| !known.contains(&r.expected)),
        );
        Ok(())
    }
}

/// Loads a dictionary file and, unless disabled, the files it imports.
pub(crate) fn load_file(path: &Path, disable_imports: bool) -> Result<Dictionary, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    load_str(path, &text, disable_imports).map_err(|e| format!("{}: {e}", path.display()))
}

/// Loads a dictionary from YAML text. `path` names the file the text came
/// from; `imports` are resolved from its directory.
pub(crate) fn load_str(
    path: &Path,
    yaml: &str,
    disable_imports: bool,
) -> Result<Dictionary, String> {
    let value: Value = serde_saphyr::from_str(yaml).map_err(|e| format!("invalid YAML: {e}"))?;
    let Some(root) = value.as_object() else {
        return Err("src is requried".into());
    };
    let version = match root.get("version") {
        Some(Value::Number(n)) => n.as_i64().filter(|v| *v != 0).unwrap_or(1),
        Some(Value::String(s)) => s
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|v| *v != 0)
            .unwrap_or(1),
        _ => 1,
    };
    let mut rules = Vec::new();
    for raw in root
        .get("rules")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        rules.push(parse_rule(raw)?);
    }
    let mut dictionary = Dictionary { version, rules };

    if !disable_imports {
        let specs = match root.get("imports") {
            Some(Value::String(s)) => vec![Value::String(s.clone())],
            Some(Value::Array(items)) => items.clone(),
            _ => Vec::new(),
        };
        let dir = path.parent().unwrap_or(Path::new(""));
        for spec in specs {
            let (import_path, disable, ignore) = match &spec {
                Value::String(p) => (p.clone(), false, Vec::new()),
                Value::Object(o) => (
                    o.get("path")
                        .and_then(Value::as_str)
                        .ok_or("import without path")?
                        .to_string(),
                    o.get("disableImports")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                    o.get("ignoreRules")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default(),
                ),
                _ => return Err("unexpected import".into()),
            };
            let mut imported = load_file(&dir.join(import_path), disable)?;
            let ignore: Vec<(Option<String>, Option<String>)> = ignore
                .iter()
                .map(|r| match r {
                    Value::String(s) => (Some(s.clone()), None),
                    other => (
                        other
                            .get("pattern")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        other.get("expected").and_then(scalar_text),
                    ),
                })
                .collect();
            imported.rules.retain(|rule| {
                ignore.iter().all(|(pattern, expected)| {
                    !(pattern.as_ref().is_some_and(|p| *p == rule.js_pattern)
                        || expected.as_ref().is_some_and(|e| *e == rule.expected))
                })
            });
            dictionary.merge(imported)?;
        }
    }
    Ok(dictionary)
}

fn scalar_text(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// `escapeSpecialChars` of prh: the text as a JavaScript regular expression
/// source.
fn js_escape(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if "¥*+.?{}()[]^$-|/".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// `spreadAlphaNum`: each letter or digit of `expected` also matches its
/// full-width form (and the other case, for letters).
#[allow(
    clippy::expect_used,
    reason = "invariant: FULL has one character for every character of HALF"
)]
fn spread_alnum(expected: &str) -> String {
    const HALF: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    const FULL: &str = "ａｂｃｄｅｆｇｈｉｊｋｌｍｎｏｐｑｒｓｔｕｖｗｘｙｚＡＢＣＤＥＦＧＨＩＪＫＬＭＮＯＰＱＲＳＴＵＶＷＸＹＺ０１２３４５６７８９";
    let pos = |c: char| HALF.chars().position(|h| h == c);
    let full = |i: usize| FULL.chars().nth(i).expect("same length");
    let mut out = String::new();
    for c in expected.chars() {
        let upper = c.to_uppercase().next().unwrap_or(c);
        let lower = c.to_lowercase().next().unwrap_or(c);
        match (pos(upper), pos(lower)) {
            (None, None) => out.push(c),
            (Some(a), Some(b)) if a == b => {
                let _ = write!(out, "[{c}{}]", full(a));
            }
            (Some(a), Some(b)) => {
                let _ = write!(out, "[{upper}{lower}{}{}]", full(a), full(b));
            }
            _ => out.push(c),
        }
    }
    out
}

/// A pattern element before compilation: JavaScript source and `i` flag.
struct Element {
    source: String,
    ignore_case: bool,
}

fn element(pattern: &str, word_boundary: bool) -> Result<Element, String> {
    if pattern.is_empty() {
        return Err("pattern can't be empty".into());
    }
    let (mut source, ignore_case) = match jsre::parse_literal(pattern, "gimy") {
        Some((source, flags)) => (source, flags.contains('i')),
        None => (js_escape(pattern), false),
    };
    if word_boundary {
        source = format!("\\b{source}\\b");
    }
    Ok(Element {
        source,
        ignore_case,
    })
}

fn parse_rule(raw: &Value) -> Result<DictRule, String> {
    let obj = raw.as_object().ok_or("src is requried")?;
    let expected = match obj.get("expected") {
        None | Some(Value::Null) => return Err("expected is required".into()),
        Some(v) => scalar_text(v).ok_or("expected must be a string")?,
    };
    let word_boundary = obj
        .get("options")
        .and_then(|o| o.get("wordBoundary"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let pattern = obj
        .get("pattern")
        .filter(|v| !v.is_null())
        .or_else(|| obj.get("patterns").filter(|v| !v.is_null()));
    let (source, ignore_case) = match pattern {
        None => {
            let mut source = spread_alnum(&expected);
            if word_boundary {
                source = format!("\\b{source}\\b");
            }
            (source, false)
        }
        Some(Value::Array(items)) => {
            let mut elements = Vec::new();
            for item in items {
                let text = scalar_text(item).ok_or("unexpected pattern")?;
                elements.push(element(&text, word_boundary)?);
            }
            if let Some(first) = elements.first()
                && elements.iter().any(|e| e.ignore_case != first.ignore_case)
            {
                return Err(format!(
                    "{expected}: combining different flags in the pattern list"
                ));
            }
            let ignore_case = elements.first().is_some_and(|e| e.ignore_case);
            let joined: Vec<&str> = elements.iter().map(|e| e.source.as_str()).collect();
            (format!("(?:{})", joined.join("|")), ignore_case)
        }
        Some(other) => {
            let text = scalar_text(other).ok_or("unexpected pattern")?;
            let e = element(&text, word_boundary)?;
            (e.source, e.ignore_case)
        }
    };
    let regex = jsre::compile(&source, ignore_case).map_err(|e| format!("{expected}: {e}"))?;
    let must_empty = match obj.get("regexpMustEmpty").and_then(Value::as_str) {
        None => None,
        Some(text) => {
            let n = text
                .strip_prefix('$')
                .and_then(|n| n.parse::<usize>().ok())
                .ok_or_else(|| format!("{expected} target failed. please use $1 format."))?;
            Some(n)
        }
    };
    let rule = DictRule {
        js_pattern: format!("/{source}/{}mu", if ignore_case { "gi" } else { "g" }),
        expected,
        regex,
        must_empty,
        prh: obj.get("prh").and_then(Value::as_str).map(str::to_string),
    };
    if let Some(specs) = obj.get("specs").and_then(Value::as_array) {
        for spec in specs {
            let from = spec
                .get("from")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty());
            let to = spec
                .get("to")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty());
            let (Some(from), Some(to)) = (from, to) else {
                return Err(format!("{}: spec needs `from` and `to`", rule.expected));
            };
            let result = apply(from, &normalize(rule.apply(from)));
            if result != to {
                return Err(format!(
                    "{} spec failed. \"{from}\", expected \"{to}\", but got \"{result}\"",
                    rule.expected
                ));
            }
        }
    }
    Ok(rule)
}

impl DictRule {
    /// `Rule.applyRule`: every match whose replacement differs from it.
    pub(crate) fn apply(&self, content: &str) -> Vec<Diff> {
        let mut diffs = Vec::new();
        for caps in self.regex.captures_iter(content).flatten() {
            let whole = crate::fancy_group(&caps, 0);
            if let Some(n) = self.must_empty
                && caps.get(n).is_some_and(|g| !g.as_str().is_empty())
            {
                continue;
            }
            if self.expected == whole.as_str() {
                continue;
            }
            diffs.push(Diff {
                index: whole.start(),
                tail: whole.end(),
                new_text: expand(&self.expected, &caps),
                prh: self.prh.clone(),
            });
        }
        diffs
    }
}

/// `$1`..`$99` in the expected text become the capture groups; `$0` and
/// numbers past the last group stay.
#[allow(clippy::expect_used, reason = "invariant: digits")]
fn expand(expected: &str, caps: &fancy_regex::Captures) -> String {
    let re = crate::static_regex("\\$([0-9]{1,2})");
    re.replace_all(expected, |m: &regex::Captures| {
        let n: usize = m[1].parse().expect("digits");
        if n == 0 || caps.len() - 1 < n {
            m[0].to_string()
        } else {
            caps.get(n)
                .map_or(String::new(), |g| g.as_str().to_string())
        }
    })
    .into_owned()
}

/// `ChangeSet._prepare`: sort, then drop the shorter of two diffs that start
/// together, then drop diffs that start inside the one before them (in the
/// list after the first pass).
pub(crate) fn normalize(mut diffs: Vec<Diff>) -> Vec<Diff> {
    diffs.sort_by(|a, b| a.index.cmp(&b.index).then(a.tail.cmp(&b.tail)));
    let mut after_first: Vec<Diff> = Vec::with_capacity(diffs.len());
    let mut rest = diffs.into_iter().peekable();
    while let Some(diff) = rest.next() {
        let shadowed = rest
            .peek()
            .is_some_and(|next| diff.index == next.index && diff.tail < next.tail);
        if !shadowed {
            after_first.push(diff);
        }
    }
    let tails: Vec<usize> = after_first.iter().map(|d| d.tail).collect();
    after_first
        .into_iter()
        .enumerate()
        .filter(|(i, d)| *i == 0 || d.index >= tails[i - 1])
        .map(|(_, d)| d)
        .collect()
}

/// `ChangeSet.applyChangeSets`.
pub(crate) fn apply(content: &str, diffs: &[Diff]) -> String {
    let mut out = String::new();
    let mut last = 0;
    for d in diffs {
        if d.index < last {
            continue;
        }
        out.push_str(&content[last..d.index]);
        out.push_str(&d.new_text);
        last = d.tail;
    }
    out.push_str(&content[last..]);
    out
}

/// The files of a dictionary list, merged in order.
pub(crate) fn load_all(paths: &[PathBuf]) -> Result<Option<Dictionary>, String> {
    let mut merged: Option<Dictionary> = None;
    for path in paths {
        let next = load_file(path, false)?;
        match merged.as_mut() {
            None => merged = Some(next),
            Some(m) => m.merge(next)?,
        }
    }
    Ok(merged)
}
