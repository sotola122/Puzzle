//! `puzzle model ids`: give every test item without `id` the next free
//! `<area>-NNN`, by inserting one line into the file text.
//!
//! Entry point: [`assign`]. Input: every `puzzle-test/v1` file of the model
//! in load order as [`IdsFile`] (its text and the parsed root value; files
//! that failed to parse are left out by the caller, which reports them), and
//! the `--suite` filter. Output: [`IdsOutcome`] with the new text of every
//! changed file, the inserted ids as `(file, 1-based line in the new text,
//! id)` in processing order, and `E_MODEL_TEST_ID_FLOW` findings for items
//! that are not block mappings of a block sequence (left untouched).
//!
//! Numbering: per (suite, area), the largest `<area>-<digits>` among all
//! items of the involved suites (retired and matrix base ids included), plus
//! one, padded to three digits. The area of an item is its own `area`, else
//! its file's `defaults.area`; items without either are skipped silently.
//!
//! Insertion (the rest of the file stays byte-identical, line endings kept):
//! - first key on the dash line (`  - group: x`): that line becomes
//!   `  - id: PWR-004` followed by `    group: x`;
//! - first key on a later line (bare `-` or `- # note`): `id: PWR-004` is
//!   inserted right before that key line, at its indentation.

use std::collections::HashMap;

use puzzle_diag::codes::E_MODEL_TEST_ID_FLOW;
use serde_json::Value;

use super::types::Finding;

/// One test file: its text and its parsed root.
#[derive(Debug, Clone, Copy)]
pub(crate) struct IdsFile<'a> {
    pub text: &'a str,
    pub root: &'a Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AssignedId {
    pub file: usize,
    /// 1-based line of the new `id:` line in the rewritten text.
    pub line: u32,
    pub id: String,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct IdsOutcome {
    /// `(file index, new text)` for every file that changed.
    pub rewritten: Vec<(usize, String)>,
    pub assigned: Vec<AssignedId>,
    pub findings: Vec<Finding>,
}

fn non_empty(value: Option<&Value>) -> Option<&str> {
    value.and_then(Value::as_str).filter(|s| !s.is_empty())
}

impl<'a> IdsFile<'a> {
    fn suite(&self) -> Option<&'a str> {
        non_empty(self.root.get("suite"))
    }

    fn items(&self) -> &'a [Value] {
        self.root
            .get("items")
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice)
    }

    /// The item's own `area`, else the file's `defaults.area`.
    fn area_of(&self, item: &'a Value) -> Option<&'a str> {
        non_empty(item.get("area"))
            .or_else(|| non_empty(self.root.get("defaults").and_then(|d| d.get("area"))))
    }
}

/// The number in `id` when it is `<area>-<digits>`.
fn number_of(id: &str, area: &str) -> Option<u64> {
    let digits = id.strip_prefix(area)?.strip_prefix('-')?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    // A number too long for u64 cannot be the maximum anyone continues from.
    digits.parse().ok()
}

/// Where a block-mapping item's first key sits in the text, as found by
/// [`locate`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// The first key is on the dash line `line` (0-based); `key_column` is
    /// the byte column where the key starts.
    OnDash { line: usize, key_column: usize },
    /// The first key is alone on line `line` at indentation `indent`.
    Below { line: usize, indent: usize },
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn is_blank_or_comment(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.is_empty() || trimmed.starts_with('#')
}

/// Splits `text` into lines without their terminators.
fn lines(text: &str) -> Vec<&str> {
    text.split_inclusive('\n')
        .map(|line| {
            line.strip_suffix('\n')
                .map_or(line, |l| l.strip_suffix('\r').unwrap_or(l))
        })
        .collect()
}

/// The entries of the top-level `items:` block sequence, in order; `None`
/// for an entry that is not a block mapping (a flow mapping). `None` overall
/// when `items` is not a block sequence at the top level (a flow sequence,
/// JSON, or a layout this scan does not know).
fn locate(lines: &[&str]) -> Option<Vec<Option<Place>>> {
    let key = lines.iter().position(|line| {
        line.strip_prefix("items")
            .is_some_and(|rest| rest.trim_start_matches(' ').starts_with(':'))
    })?;
    let after_colon = lines[key]
        .split_once(':')
        .map_or("", |(_, rest)| rest)
        .trim();
    if !(after_colon.is_empty() || after_colon.starts_with('#')) {
        return None;
    }
    let mut entries = Vec::new();
    let mut sequence_indent = None;
    let mut index = key + 1;
    while index < lines.len() {
        let line = lines[index];
        if is_blank_or_comment(line) {
            index += 1;
            continue;
        }
        let indent = indent_of(line);
        let rest = &line[indent..];
        let is_dash = rest == "-" || rest.starts_with("- ") || rest.starts_with("-\t");
        match sequence_indent {
            None if is_dash => sequence_indent = Some(indent),
            None => return None,
            Some(seq) if indent < seq || (indent == seq && !is_dash) => break,
            Some(seq) if indent > seq => {
                index += 1;
                continue;
            }
            Some(_) => {}
        }
        let after = rest[1..].trim_start_matches([' ', '\t']);
        if after.is_empty() || after.starts_with('#') {
            // The first key is on the next line that is not blank or a comment.
            let mut next = index + 1;
            while next < lines.len() && is_blank_or_comment(lines[next]) {
                next += 1;
            }
            let entry = match lines.get(next) {
                Some(key_line)
                    if indent_of(key_line) > indent
                        && !key_line.trim_start().starts_with(['{', '[', '-']) =>
                {
                    Some(Place::Below {
                        line: next,
                        indent: indent_of(key_line),
                    })
                }
                _ => None,
            };
            entries.push(entry);
        } else if after.starts_with(['{', '[', '-']) {
            entries.push(None);
        } else {
            entries.push(Some(Place::OnDash {
                line: index,
                key_column: line.len() - after.len(),
            }));
        }
        index += 1;
    }
    Some(entries)
}

/// Assigns ids (module docs). `suite` restricts the work to one suite.
pub(crate) fn assign<'a>(files: &[IdsFile<'a>], suite: Option<&str>) -> IdsOutcome {
    let involved = |file: &IdsFile<'a>| match (file.suite(), suite) {
        (Some(own), Some(wanted)) => own == wanted,
        (Some(_), None) => true,
        (None, _) => false,
    };

    // Prepass: the largest number per (suite, area).
    let mut counters: HashMap<(&'a str, &'a str), u64> = HashMap::new();
    for file in files.iter().filter(|f| involved(f)) {
        let Some(suite) = file.suite() else { continue };
        for item in file.items() {
            let (Some(area), Some(id)) =
                (file.area_of(item), item.get("id").and_then(Value::as_str))
            else {
                continue;
            };
            if let Some(number) = number_of(id, area) {
                let counter = counters.entry((suite, area)).or_default();
                *counter = (*counter).max(number);
            }
        }
    }

    let mut outcome = IdsOutcome::default();
    for (file_index, file) in files.iter().enumerate() {
        if !involved(file) {
            continue;
        }
        let Some(suite) = file.suite() else { continue };
        let items = file.items();
        if items.is_empty() {
            continue;
        }
        let text_lines = lines(file.text);
        let entries = locate(&text_lines).filter(|entries| entries.len() == items.len());
        // (0-based line in the original text, new lines, whether the new
        // lines replace that line or go before it) per change, ascending.
        let mut edits: Vec<(usize, Vec<String>, bool)> = Vec::new();
        for (item_index, item) in items.iter().enumerate() {
            if item.get("id").is_some() {
                continue;
            }
            let Some(area) = file.area_of(item) else {
                continue;
            };
            let place = entries.as_ref().and_then(|e| e[item_index]);
            let Some(place) = place.filter(|_| item.is_object()) else {
                outcome.findings.push(
                    Finding::error(
                        E_MODEL_TEST_ID_FLOW,
                        file_index,
                        format!("/items/{item_index}"),
                        "item is not a block mapping; `puzzle model ids` leaves it alone",
                    )
                    .with_hint("write the item as a block mapping, or add its `id` by hand"),
                );
                continue;
            };
            let counter = counters.entry((suite, area)).or_default();
            *counter += 1;
            let id = format!("{area}-{:03}", *counter);
            match place {
                Place::OnDash { line, key_column } => {
                    let original = text_lines[line];
                    let dash = indent_of(original);
                    let mut first = original[..key_column].to_owned();
                    first.push_str("id: ");
                    first.push_str(&id);
                    let mut second = original[..dash].to_owned();
                    second.push(' ');
                    second.push_str(&original[dash + 1..]);
                    edits.push((line, vec![first, second], true));
                }
                Place::Below { line, indent } => {
                    edits.push((line, vec![format!("{}id: {id}", " ".repeat(indent))], false));
                }
            }
            outcome.assigned.push(AssignedId {
                file: file_index,
                line: 0,
                id,
            });
        }
        if edits.is_empty() {
            continue;
        }
        let newline = if file.text.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let assigned_from = outcome.assigned.len() - edits.len();
        let mut out = String::with_capacity(file.text.len() + edits.len() * 16);
        let mut edits = edits.into_iter().zip(assigned_from..).peekable();
        let mut inserted = 0u32;
        for (line_index, chunk) in file.text.split_inclusive('\n').enumerate() {
            if let Some(((_, replacement, replaces), assigned)) =
                edits.next_if(|((line, _, _), _)| *line == line_index)
            {
                outcome.assigned[assigned].line = line_index as u32 + 1 + inserted;
                let terminator = if chunk.ends_with('\n') {
                    &chunk[text_lines[line_index].len()..]
                } else {
                    newline
                };
                for new_line in &replacement[..replacement.len() - 1] {
                    out.push_str(new_line);
                    out.push_str(terminator);
                }
                let last = &replacement[replacement.len() - 1];
                if replaces {
                    out.push_str(last);
                    out.push_str(&chunk[text_lines[line_index].len()..]);
                } else {
                    out.push_str(last);
                    out.push_str(terminator);
                    out.push_str(chunk);
                }
                inserted += 1;
            } else {
                out.push_str(chunk);
            }
        }
        outcome.rewritten.push((file_index, out));
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Value {
        crate::yaml::parse(text).unwrap().value
    }

    fn run(texts: &[&str], suite: Option<&str>) -> IdsOutcome {
        let roots: Vec<Value> = texts.iter().map(|t| parse(t)).collect();
        let files: Vec<IdsFile<'_>> = texts
            .iter()
            .zip(&roots)
            .map(|(text, root)| IdsFile { text, root })
            .collect();
        assign(&files, suite)
    }

    const BODY: &str =
        "    title: t\n    class: normal\n    summary: s\n    steps: [a]\n    expected: [b]\n";

    #[test]
    fn first_key_on_the_dash_line() {
        let text = format!(
            "format: puzzle-test/v1\nsuite: sys\nitems:\n  - id: PWR-003\n    area: PWR\n    group: g\n{BODY}  - group: Boot   # note\n    area: PWR\n{BODY}"
        );
        let outcome = run(&[&text], None);
        let expected = text.replace(
            "  - group: Boot   # note\n",
            "  - id: PWR-004\n    group: Boot   # note\n",
        );
        assert_eq!(outcome.rewritten, [(0, expected)]);
        assert_eq!(
            outcome.assigned,
            [AssignedId {
                file: 0,
                line: 12,
                id: "PWR-004".into()
            }]
        );
    }

    #[test]
    fn first_key_after_a_bare_dash_and_a_comment() {
        let text = format!(
            "format: puzzle-test/v1\nsuite: sys\ndefaults: {{area: NET}}\nitems:\n-\n  # the link test\n  group: g\n{}",
            BODY.replace("    ", "  ")
        );
        let outcome = run(&[&text], None);
        let expected = text.replace("  group: g\n", "  id: NET-001\n  group: g\n");
        assert_eq!(outcome.rewritten[0].1, expected);
        assert_eq!(outcome.assigned[0].line, 7);
    }

    #[test]
    fn counting_includes_retired_and_matrix_base_ids_across_files() {
        let first = format!(
            "format: puzzle-test/v1\nsuite: sys\nitems:\n  - id: PWR-007\n    area: PWR\n    retired: gone\n    group: g\n{BODY}  - id: PWR-009\n    area: PWR\n    matrix: {{k: [a]}}\n    group: '{{k}}'\n{BODY}  - id: PWR-0099x\n    area: PWR\n    group: g\n{BODY}"
        );
        let second = format!(
            "format: puzzle-test/v1\nsuite: sys\nitems:\n  - area: PWR\n    group: g\n{BODY}"
        );
        let outcome = run(&[&first, &second], None);
        assert_eq!(outcome.assigned.len(), 1);
        assert_eq!(outcome.assigned[0].id, "PWR-010");
        assert_eq!(outcome.assigned[0].file, 1);
    }

    #[test]
    fn two_insertions_in_one_file_shift_the_second_line() {
        let text = format!(
            "format: puzzle-test/v1\nsuite: sys\nitems:\n  - area: PWR\n    group: a\n{BODY}  - area: PWR\n    group: b\n{BODY}"
        );
        let outcome = run(&[&text], None);
        let lines: Vec<(u32, &str)> = outcome
            .assigned
            .iter()
            .map(|a| (a.line, a.id.as_str()))
            .collect();
        assert_eq!(lines, [(4, "PWR-001"), (12, "PWR-002")]);
        let new_lines: Vec<&str> = outcome.rewritten[0].1.lines().collect();
        assert_eq!(new_lines[3], "  - id: PWR-001");
        assert_eq!(new_lines[4], "    area: PWR");
        assert_eq!(new_lines[11], "  - id: PWR-002");
    }

    #[test]
    fn flow_items_are_refused_and_consume_no_number() {
        let text = format!(
            "format: puzzle-test/v1\nsuite: sys\nitems:\n  - {{area: PWR, group: g, title: t, class: c, summary: s, steps: [a], expected: [b]}}\n  - area: PWR\n    group: g\n{BODY}"
        );
        let outcome = run(&[&text], None);
        assert_eq!(outcome.findings.len(), 1);
        assert_eq!(outcome.findings[0].code, E_MODEL_TEST_ID_FLOW);
        assert_eq!(outcome.findings[0].pointer, "/items/0");
        assert_eq!(outcome.assigned[0].id, "PWR-001");
        assert_eq!(outcome.assigned[0].line, 5);
    }

    #[test]
    fn suite_filter_and_four_digit_numbers() {
        let sys = format!(
            "format: puzzle-test/v1\nsuite: sys\nitems:\n  - id: PWR-999\n    area: PWR\n    group: g\n{BODY}  - area: PWR\n    group: g\n{BODY}"
        );
        let other = format!(
            "format: puzzle-test/v1\nsuite: lab\nitems:\n  - area: PWR\n    group: g\n{BODY}"
        );
        let outcome = run(&[&sys, &other], Some("sys"));
        assert_eq!(outcome.assigned.len(), 1);
        assert_eq!(outcome.assigned[0].id, "PWR-1000");
        assert_eq!(outcome.rewritten.len(), 1);
        let all = run(&[&sys, &other], None);
        assert_eq!(all.assigned[1].id, "PWR-001", "counters are per suite");
    }

    #[test]
    fn crlf_is_kept() {
        let text = "format: puzzle-test/v1\r\nsuite: sys\r\nitems:\r\n  - area: PWR\r\n    group: g\r\n    title: t\r\n    class: c\r\n    summary: s\r\n    steps: [a]\r\n    expected: [b]\r\n";
        let outcome = run(&[text], None);
        let expected = text.replace("  - area: PWR\r\n", "  - id: PWR-001\r\n    area: PWR\r\n");
        assert_eq!(outcome.rewritten[0].1, expected);
    }

    #[test]
    fn items_without_area_are_skipped() {
        let text = format!("format: puzzle-test/v1\nsuite: sys\nitems:\n  - group: g\n{BODY}");
        let outcome = run(&[&text], None);
        assert!(outcome.assigned.is_empty());
        assert!(outcome.rewritten.is_empty());
        assert!(outcome.findings.is_empty());
    }
}
