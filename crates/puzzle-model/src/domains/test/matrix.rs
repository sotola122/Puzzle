//! `matrix` items: placeholder scanning, validation and expansion into rows.
//!
//! Entry points:
//! - [`check`]: the `E_MODEL_TEST_MATRIX` rules of one item (value syntax,
//!   placeholders without a key, keys never used). Runs on every item, with or
//!   without a matrix: a `{name}` in an item without a matrix is an error.
//! - [`expand`]: the rows of an item, `(row id, item)` in combination order
//!   (cartesian product in key order, first key slowest). An item without a
//!   matrix is its own single row and is moved, not copied.
//!
//! A placeholder is `{name}` where `name` has no `{`, `}` or whitespace. Only
//! `group`, `title`, `summary`, `counterpart`, `remark` and the entries of
//! `steps`, `expected` and the text entries of `preconditions` are scanned and
//! substituted.

use std::borrow::Cow;

use puzzle_diag::codes::E_MODEL_TEST_MATRIX;

use super::types::{Finding, Item, Precondition, escape_token};

/// The `{name}` placeholders of `text`, left to right, non-overlapping, as
/// `(byte range of the braces, name)`.
fn placeholders(text: &str) -> impl Iterator<Item = (std::ops::Range<usize>, &str)> {
    let bytes = text.as_bytes();
    let mut at = 0;
    std::iter::from_fn(move || {
        while let Some(offset) = text[at..].find('{') {
            let open = at + offset;
            let name_start = open + 1;
            let name_len = text[name_start..]
                .find(|c: char| c == '{' || c == '}' || c.is_whitespace())
                .unwrap_or(text.len() - name_start);
            let close = name_start + name_len;
            if name_len > 0 && bytes.get(close) == Some(&b'}') {
                at = close + 1;
                return Some((open..close + 1, &text[name_start..close]));
            }
            at = name_start;
        }
        None
    })
}

/// The scanned fields of an item as `(pointer below the item, text)`.
fn scanned(item: &Item) -> Vec<(String, &str)> {
    let mut fields = vec![
        ("/group".to_owned(), item.group.as_str()),
        ("/title".to_owned(), item.title.as_str()),
        ("/summary".to_owned(), item.summary.as_str()),
    ];
    if let Some(text) = &item.counterpart {
        fields.push(("/counterpart".to_owned(), text));
    }
    if let Some(text) = &item.remark {
        fields.push(("/remark".to_owned(), text));
    }
    for (index, text) in item.steps.iter().enumerate() {
        fields.push((format!("/steps/{index}"), text));
    }
    for (index, text) in item.expected.iter().enumerate() {
        fields.push((format!("/expected/{index}"), text));
    }
    for (index, entry) in item.preconditions.iter().flatten().enumerate() {
        if let Precondition::Text(text) = entry {
            fields.push((format!("/preconditions/{index}"), text));
        }
    }
    fields
}

fn is_value(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// The matrix findings of `item`, which sits at `pointer` (`/items/3`) in
/// file `file`.
pub(crate) fn check(item: &Item, file: usize, pointer: &str) -> Vec<Finding> {
    let mut findings = Vec::new();
    let empty = indexmap::IndexMap::new();
    let matrix = item.matrix.as_ref().unwrap_or(&empty);
    for (key, values) in matrix {
        for (index, value) in values.iter().enumerate() {
            if !is_value(value) {
                findings.push(Finding::error(
                    E_MODEL_TEST_MATRIX,
                    file,
                    format!("{pointer}/matrix/{}/{index}", escape_token(key)),
                    format!(
                        "matrix value `{value}` of `{key}` must be ASCII letters and digits only"
                    ),
                ));
            }
        }
    }
    let mut used = vec![false; matrix.len()];
    for (field, text) in scanned(item) {
        let mut reported: Vec<&str> = Vec::new();
        for (_, name) in placeholders(text) {
            if let Some(index) = matrix.get_index_of(name) {
                used[index] = true;
            } else if !reported.contains(&name) {
                reported.push(name);
                findings.push(Finding::error(
                    E_MODEL_TEST_MATRIX,
                    file,
                    format!("{pointer}{field}"),
                    format!("placeholder `{{{name}}}` has no matrix key `{name}`"),
                ));
            }
        }
    }
    for (key, used) in matrix.keys().zip(used) {
        if !used {
            findings.push(Finding::error(
                E_MODEL_TEST_MATRIX,
                file,
                format!("{pointer}/matrix/{}", escape_token(key)),
                format!("matrix key `{key}` is never used as a placeholder"),
            ));
        }
    }
    findings
}

/// Replaces every placeholder whose name is a key of `values` (`(key,
/// value)` in key order); other placeholders stay as written.
fn substitute<'t>(text: &'t str, values: &[(&str, &str)]) -> Cow<'t, str> {
    let mut out: Option<String> = None;
    let mut copied = 0;
    for (range, name) in placeholders(text) {
        if let Some((_, value)) = values.iter().find(|(key, _)| *key == name) {
            let buffer = out.get_or_insert_with(|| String::with_capacity(text.len()));
            buffer.push_str(&text[copied..range.start]);
            buffer.push_str(value);
            copied = range.end;
        }
    }
    match out {
        None => Cow::Borrowed(text),
        Some(mut buffer) => {
            buffer.push_str(&text[copied..]);
            Cow::Owned(buffer)
        }
    }
}

fn substitute_in_place(text: &mut String, values: &[(&str, &str)]) {
    if let Cow::Owned(replaced) = substitute(text, values) {
        *text = replaced;
    }
}

/// The rows of `item`: `(row id, row)`. The row id is `<id>-<v1>-<v2>...`
/// (values in key order), or empty when the item has no id. Each row is the
/// item with its placeholders substituted, `id` set to the row id and
/// `matrix` removed; every other key is unchanged. Without a matrix the item
/// itself is the only row (row id = its id).
pub(crate) fn expand(mut item: Item) -> Vec<(String, Item)> {
    let Some(matrix) = item.matrix.take() else {
        let id = item.id.clone().unwrap_or_default();
        return vec![(id, item)];
    };
    let keys: Vec<&str> = matrix.keys().map(String::as_str).collect();
    let lists: Vec<&[String]> = matrix.values().map(Vec::as_slice).collect();
    if matrix.values().any(Vec::is_empty) {
        return Vec::new();
    }
    let total: usize = matrix.values().map(Vec::len).product();
    let mut rows = Vec::with_capacity(total);
    // Odometer over the value indices; the last key turns fastest.
    let mut digits = vec![0usize; lists.len()];
    for _ in 0..total {
        let values: Vec<(&str, &str)> = keys
            .iter()
            .zip(&lists)
            .zip(&digits)
            .map(|((key, list), &digit)| (*key, list[digit].as_str()))
            .collect();
        let id = match &item.id {
            Some(base) => {
                let mut id = base.clone();
                for (_, value) in &values {
                    id.push('-');
                    id.push_str(value);
                }
                id
            }
            None => String::new(),
        };
        let mut row = item.clone();
        substitute_in_place(&mut row.group, &values);
        substitute_in_place(&mut row.title, &values);
        substitute_in_place(&mut row.summary, &values);
        for text in row.counterpart.iter_mut().chain(row.remark.iter_mut()) {
            substitute_in_place(text, &values);
        }
        for text in row.steps.iter_mut().chain(row.expected.iter_mut()) {
            substitute_in_place(text, &values);
        }
        for entry in row.preconditions.iter_mut().flatten() {
            if let Precondition::Text(text) = entry {
                substitute_in_place(text, &values);
            }
        }
        if item.id.is_some() {
            row.id = Some(id.clone());
        }
        rows.push((id, row));
        for position in (0..digits.len()).rev() {
            digits[position] += 1;
            if digits[position] < lists[position].len() {
                break;
            }
            digits[position] = 0;
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads an item the way the loader does: strict YAML, written order.
    fn item(yaml: &str) -> Item {
        let parsed = crate::yaml::parse(yaml).unwrap();
        let mut item: Item = serde_json::from_value(parsed.value).unwrap();
        item.restore_order(&parsed.positions, "");
        item
    }

    const BASE: &str = "id: PWR-001\ngroup: 'Rail {rail}'\ntitle: '{rail} at {level}'\nclass: normal\nsummary: Checks {level}.\nsteps: ['Set {rail} to {level}', Measure]\nexpected: [Within limits]\nbasis: ['spec#{rail}']\n";

    #[test]
    fn placeholder_syntax() {
        let names: Vec<&str> = placeholders("{a} {} {b c} {{x} {y}}")
            .map(|(_, name)| name)
            .collect();
        assert_eq!(names, ["a", "x", "y"]);
        assert_eq!(placeholders("{ x }").count(), 0);
    }

    #[test]
    fn two_by_three_rows_first_key_slowest() {
        let item = item(&format!(
            "{BASE}matrix:\n  rail: [A, B]\n  level: [lo, mid, hi]\n"
        ));
        let rows = expand(item);
        let ids: Vec<&str> = rows.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "PWR-001-A-lo",
                "PWR-001-A-mid",
                "PWR-001-A-hi",
                "PWR-001-B-lo",
                "PWR-001-B-mid",
                "PWR-001-B-hi"
            ]
        );
        let (_, row) = &rows[4];
        assert_eq!(row.title, "B at mid");
        assert_eq!(row.group, "Rail B");
        assert_eq!(row.steps, ["Set B to mid", "Measure"]);
        assert_eq!(row.id.as_deref(), Some("PWR-001-B-mid"));
        assert!(row.matrix.is_none());
        // `basis` is not substituted.
        assert_eq!(row.basis.as_deref().unwrap(), ["spec#{rail}"]);
    }

    #[test]
    fn an_item_without_matrix_is_one_row() {
        let rows = expand(item(
            "id: NET-002\ngroup: g\ntitle: t\nclass: normal\nsummary: s\nsteps: [a]\nexpected: [b]\n",
        ));
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].0, "NET-002");
    }

    #[test]
    fn rows_of_an_item_without_id_have_empty_ids() {
        let rows = expand(item(
            "group: g\ntitle: '{k}'\nclass: normal\nsummary: s\nsteps: [a]\nexpected: [b]\nmatrix: {k: [x, y]}\n",
        ));
        assert_eq!(rows.len(), 2);
        assert!(
            rows.iter()
                .all(|(id, row)| id.is_empty() && row.id.is_none())
        );
    }

    #[test]
    fn a_valid_matrix_has_no_findings() {
        let item = item(&format!(
            "{BASE}matrix:\n  rail: [A, B]\n  level: [lo, hi]\n"
        ));
        assert!(check(&item, 0, "/items/0").is_empty());
    }

    #[test]
    fn bad_value_is_reported_at_the_value() {
        let item = item(&format!("{BASE}matrix:\n  rail: [A, a-b]\n  level: [lo]\n"));
        let findings = check(&item, 1, "/items/2");
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].code, E_MODEL_TEST_MATRIX);
        assert_eq!(findings[0].file, 1);
        assert_eq!(findings[0].pointer, "/items/2/matrix/rail/1");
    }

    #[test]
    fn unknown_placeholder_is_reported_at_the_field() {
        let item = item(&format!("{BASE}matrix:\n  rail: [A]\n"));
        let pointers: Vec<String> = check(&item, 0, "/items/0")
            .into_iter()
            .map(|f| f.pointer)
            .collect();
        // `{level}` in title, summary and the first step, once per field.
        assert_eq!(
            pointers,
            ["/items/0/title", "/items/0/summary", "/items/0/steps/0"]
        );
    }

    #[test]
    fn unused_key_is_reported_at_the_key() {
        let item = item(&format!(
            "{BASE}matrix:\n  rail: [A]\n  level: [lo]\n  speed: [x]\n"
        ));
        let findings = check(&item, 0, "/items/0");
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].pointer, "/items/0/matrix/speed");
        assert!(findings[0].message.contains("never used"));
    }

    #[test]
    fn a_placeholder_in_an_item_without_matrix_is_an_error() {
        let item = item(
            "group: g\ntitle: t\nclass: normal\nsummary: s\nsteps: ['Send {x}', 'Read { x }']\nexpected: [b]\n",
        );
        let findings = check(&item, 0, "/items/0");
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].pointer, "/items/0/steps/0");
    }

    #[test]
    fn procedure_preconditions_are_not_scanned() {
        let item = item(
            "group: g\ntitle: t\nclass: normal\nsummary: s\npreconditions: ['{k} ready', {procedure: P-RESET}]\nsteps: ['{k}']\nexpected: [b]\nmatrix: {k: ['1']}\n",
        );
        assert!(check(&item, 0, "/items/0").is_empty());
        let rows = expand(item);
        assert_eq!(
            rows[0].1.preconditions.as_deref().unwrap()[0],
            Precondition::Text("1 ready".into())
        );
    }
}
