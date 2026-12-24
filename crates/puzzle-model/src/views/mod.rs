//! `model` fences: the view registry, argument handling and the table and
//! diagram writers every view shares.
//!
//! The body of a fence is a YAML mapping with a `view` key. The framework
//! parses it, finds the view, rejects keys the view's schema does not list
//! (`E_MODEL_VIEW`, on the key's line), then calls `View::render`.
//! Diagnostics carry a span whose `file` is empty and whose `line` counts from
//! the first body line (1); `puzzle-doc` moves them onto the document.

use std::borrow::Cow;

use puzzle_diag::{Diagnostic, Diagnostics, Span, codes};
use schemars::JsonSchema;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::model::{Element, Model};
use crate::yaml::{self, Pos};

pub(crate) mod events;
pub(crate) mod glossary;
pub(crate) mod hardware;
pub(crate) mod hazards;
pub(crate) mod memory;
pub(crate) mod parameters;
pub(crate) mod protocol;
pub(crate) mod requirements;
pub(crate) mod software;
pub(crate) mod table;
pub(crate) mod test;
pub(crate) mod trace;

/// The Markdown a view writes, and the elements its lines stand for. It
/// derefs to the text.
#[derive(Debug, Default)]
pub(crate) struct Out {
    text: String,
    /// A line of `text` (1-based) that is a table row or opens a diagram, and
    /// the id of its element, in line order.
    elements: Vec<(usize, String)>,
    /// The element the view is about: the one of a diagram, and of the rows
    /// that have no element of their own.
    owner: Option<String>,
}

impl std::ops::Deref for Out {
    type Target = String;
    fn deref(&self) -> &String {
        &self.text
    }
}

impl std::ops::DerefMut for Out {
    fn deref_mut(&mut self) -> &mut String {
        &mut self.text
    }
}

impl Out {
    /// Sets the element the view is about.
    pub(crate) fn about(&mut self, element: &Element) {
        self.owner = Some(element.id.clone());
    }

    /// The number of the line that is written next.
    fn next_line(&self) -> usize {
        self.text.matches('\n').count() + 1
    }

    fn mark(&mut self, line: usize, id: Option<&str>) {
        if let Some(id) = id.map(str::to_owned).or_else(|| self.owner.clone()) {
            self.elements.push((line, id));
        }
    }

    /// Adds the lines of `other` with their elements.
    pub(crate) fn append(&mut self, other: Out) {
        let before = self.next_line() - 1;
        self.text.push_str(&other.text);
        self.elements.extend(
            other
                .elements
                .into_iter()
                .map(|(line, id)| (line + before, id)),
        );
    }
}

/// A row of a table view.
pub(crate) trait Row {
    /// The id of the element the row shows, when it shows one.
    fn element(&self) -> Option<&str> {
        None
    }
}

impl Row for &Element {
    fn element(&self) -> Option<&str> {
        Some(&self.id)
    }
}

/// A computed row (`coverage-rows`).
impl Row for Value {}

pub(crate) trait View: Sync {
    /// The `view:` value.
    fn name(&self) -> &'static str;
    /// The JSON Schema of the fence body. Its `properties` are the keys the
    /// view accepts; any other key is `E_MODEL_VIEW`.
    fn schema(&self) -> Value;
    /// Appends the Markdown of the view to `out`: whole lines, each ending
    /// with `\n`, no leading or trailing blank line.
    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics>;
}

/// Every view, file by file. Each view file lists its views in its own
/// `VIEWS`.
fn all() -> impl Iterator<Item = &'static dyn View> {
    [
        requirements::VIEWS,
        test::VIEWS,
        hardware::VIEWS,
        software::VIEWS,
        memory::VIEWS,
        protocol::VIEWS,
        parameters::VIEWS,
        events::VIEWS,
        glossary::VIEWS,
        hazards::VIEWS,
        table::VIEWS,
        trace::VIEWS,
    ]
    .into_iter()
    .flatten()
    .copied()
}

fn find(name: &str) -> Option<&'static dyn View> {
    all().find(|view| view.name() == name)
}

/// `oneOf` every view's schema, told apart by the `view` const.
pub(crate) fn schema() -> Value {
    crate::schema::one_of("Puzzle model fence (model view)", all().map(View::schema))
}

fn body_span(pos: Pos) -> Span {
    Span {
        file: std::path::PathBuf::new(),
        line: pos.line,
        column: pos.column,
    }
}

/// What a `model` fence becomes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Expanded {
    pub markdown: String,
    /// The lines of `markdown` (1-based) that show an element of the model, a
    /// table row or the opening line of a diagram, each with the element's id.
    pub elements: Vec<(usize, String)>,
}

/// The Markdown of one `model` fence body.
pub(crate) fn expand(model: &Model, body: &str) -> Result<Expanded, Diagnostics> {
    if !model.present {
        return Err(error(
            codes::E_MODEL_NOT_FOUND,
            "a `model` fence needs model/index.yaml in the workspace",
        ));
    }
    let parsed = yaml::parse(body).map_err(|e| {
        let diagnostic = Diagnostic::new(codes::E_MODEL_VIEW, e.message);
        Diagnostics::from(match e.pos {
            Some(pos) => diagnostic.with_span(body_span(pos)),
            None => diagnostic,
        })
    })?;
    let Value::Object(map) = &parsed.value else {
        return Err(error(
            codes::E_MODEL_VIEW,
            "a `model` fence must be a YAML mapping",
        ));
    };
    let Some(name) = map.get("view").and_then(Value::as_str) else {
        return Err(error(
            codes::E_MODEL_VIEW,
            "a `model` fence needs `view: <name>`",
        ));
    };
    let Some(view) = find(name) else {
        let mut names: Vec<&str> = all().map(View::name).collect();
        names.sort_unstable();
        return Err(Diagnostic::new(
            codes::E_MODEL_VIEW_UNKNOWN,
            format!("unknown view `{name}`; views: {}", names.join(", ")),
        )
        .with_span(body_span(parsed.positions.nearest("/view")))
        .into());
    };
    let schema = view.schema();
    if let Some(known) = schema.get("properties").and_then(Value::as_object) {
        let mut names: Vec<&str> = known.keys().map(String::as_str).collect();
        names.sort_unstable();
        let unknown: Diagnostics = parsed
            .positions
            .keys_in_order("")
            .iter()
            .filter(|key| !known.contains_key(key.as_str()))
            .map(|key| {
                let pos = parsed
                    .positions
                    .key(&yaml::child("", key))
                    .unwrap_or(Pos::START);
                Diagnostic::new(
                    codes::E_MODEL_VIEW,
                    format!(
                        "unknown key `{key}` for view `{name}`; keys: {}",
                        names.join(", ")
                    ),
                )
                .with_span(body_span(pos))
            })
            .collect();
        if !unknown.is_empty() {
            return Err(unknown);
        }
    }
    let mut out = Out::default();
    view.render(model, &parsed.value, &mut out)?;
    Ok(Expanded {
        markdown: out.text,
        elements: out.elements,
    })
}

/// One diagnostic without a position (placed on the fence's opening line).
pub(crate) fn error(code: &'static str, message: impl Into<String>) -> Diagnostics {
    Diagnostic::new(code, message).into()
}

/// The fence body as the view's argument type. Type errors are `E_MODEL_VIEW`.
pub(crate) fn args<T: DeserializeOwned>(args: &Value) -> Result<T, Diagnostics> {
    T::deserialize(args)
        .map_err(|e| error(codes::E_MODEL_VIEW, format!("invalid view arguments: {e}")))
}

/// A string or a list of strings (or of another scalar type).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
pub(crate) enum OneOrMany<T> {
    One(T),
    Many(Vec<T>),
}

impl<T: PartialEq> OneOrMany<T> {
    pub(crate) fn contains(&self, value: &T) -> bool {
        match self {
            OneOrMany::One(one) => one == value,
            OneOrMany::Many(many) => many.contains(value),
        }
    }
}

/// An entry of `columns:`: a column name, or a name with a title and a
/// separator for multi-valued cells.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
pub(crate) enum ColumnSpec {
    Name(String),
    Detailed(ColumnDetail),
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ColumnDetail {
    /// The column name.
    pub(crate) field: String,
    /// The header; the view's default title when omitted.
    #[serde(default)]
    pub(crate) title: Option<String>,
    /// Between the values of a multi-valued cell; `、` when omitted.
    #[serde(default)]
    pub(crate) separator: Option<String>,
}

impl ColumnSpec {
    #[allow(dead_code, reason = "extension point for the view slices")]
    pub(crate) fn field(&self) -> &str {
        match self {
            ColumnSpec::Name(name) => name,
            ColumnSpec::Detailed(detail) => &detail.field,
        }
    }
}

/// Between the values of a multi-valued cell unless the column says otherwise.
pub(crate) const DEFAULT_SEPARATOR: &str = "、";

/// The content of one table cell before escaping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Cell {
    Empty,
    /// One value; escaped when written.
    Text(String),
    /// Several values joined with the column's separator; each is escaped.
    List(Vec<String>),
    /// Markdown written as is (the caller escaped what needs escaping).
    Raw(String),
}

impl Cell {
    pub(crate) fn text(value: Option<&str>) -> Cell {
        match value {
            Some(text) if !text.trim().is_empty() => Cell::Text(text.to_owned()),
            _ => Cell::Empty,
        }
    }

    /// A JSON value: scalars as text, arrays as lists, mappings as
    /// `key: value` pairs joined with `; `.
    pub(crate) fn of(value: Option<&Value>) -> Cell {
        match value {
            None | Some(Value::Null) => Cell::Empty,
            Some(Value::Array(items)) => Cell::List(items.iter().filter_map(scalar_text).collect()),
            Some(other) => Cell::text(scalar_text(other).as_deref()),
        }
    }

    /// The attribute `key` of an element.
    pub(crate) fn attr(element: &Element, key: &str) -> Cell {
        Cell::of(element.attrs.get(key))
    }

    fn render(&self, separator: &str) -> String {
        let out = match self {
            Cell::Empty => String::new(),
            Cell::Text(text) => escape(text),
            Cell::List(items) => {
                let separator = escape(separator);
                items
                    .iter()
                    .filter(|item| !item.trim().is_empty())
                    .map(|item| escape(item))
                    .collect::<Vec<_>>()
                    .join(&separator)
            }
            Cell::Raw(text) => text.clone(),
        };
        if out.trim().is_empty() {
            "-".to_owned()
        } else {
            out
        }
    }
}

/// The text of a JSON value in a cell; `None` for null.
pub(crate) fn scalar_text(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        Value::Bool(flag) => Some(flag.to_string()),
        Value::Number(number) => Some(number.to_string()),
        Value::Array(items) => Some(
            items
                .iter()
                .filter_map(scalar_text)
                .collect::<Vec<_>>()
                .join(", "),
        ),
        Value::Object(map) => Some(
            map.iter()
                .filter_map(|(key, value)| scalar_text(value).map(|text| format!("{key}: {text}")))
                .collect::<Vec<_>>()
                .join("; "),
        ),
    }
}

/// Cell text for a GFM table: `|` as `\|`, line breaks as `<br>`.
pub(crate) fn escape(text: &str) -> String {
    let text = text.trim_end_matches(['\n', '\r']);
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '|' => out.push_str("\\|"),
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push_str("<br>");
            }
            '\n' => out.push_str("<br>"),
            c => out.push(c),
        }
    }
    out
}

/// One column a view offers: its name in `columns:`, its default header and
/// how a row becomes a cell.
pub(crate) struct Column<'a, R> {
    pub(crate) name: Cow<'a, str>,
    pub(crate) title: Cow<'a, str>,
    pub(crate) cell: Box<dyn Fn(&R) -> Cell + 'a>,
}

impl<R> std::fmt::Debug for Column<'_, R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Column")
            .field("name", &self.name)
            .field("title", &self.title)
            .finish_non_exhaustive()
    }
}

/// A column with a fixed name and default title.
pub(crate) fn column<'a, R>(
    name: &'static str,
    title: &'static str,
    cell: impl Fn(&R) -> Cell + 'a,
) -> Column<'a, R> {
    Column {
        name: Cow::Borrowed(name),
        title: Cow::Borrowed(title),
        cell: Box::new(cell),
    }
}

/// Writes a table of `rows` with the columns `specs` names (or `defaults`
/// when `specs` is `None`), picked from `columns`. An unknown column name is
/// `E_MODEL_VIEW` listing the names; no rows is `E_MODEL_VIEW_EMPTY`.
/// `directives` (the `table:` argument) become a `<!-- pdf-table: ... -->`
/// line before the table.
pub(crate) fn table<R: Row>(
    out: &mut Out,
    columns: &[Column<'_, R>],
    specs: Option<&[ColumnSpec]>,
    defaults: &[&str],
    rows: &[R],
    directives: &[String],
) -> Result<(), Diagnostics> {
    let chosen: Vec<(&str, Option<&str>, Option<&str>)> = match specs {
        Some(specs) => specs
            .iter()
            .map(|spec| match spec {
                ColumnSpec::Name(name) => (name.as_str(), None, None),
                ColumnSpec::Detailed(detail) => (
                    detail.field.as_str(),
                    detail.title.as_deref(),
                    detail.separator.as_deref(),
                ),
            })
            .collect(),
        None => defaults.iter().map(|name| (*name, None, None)).collect(),
    };
    let mut picked = Vec::with_capacity(chosen.len());
    let mut unknown = Diagnostics::new();
    for (name, title, separator) in chosen {
        match columns.iter().find(|column| column.name == name) {
            Some(column) => picked.push((column, title, separator.unwrap_or(DEFAULT_SEPARATOR))),
            None => unknown.push(Diagnostic::new(
                codes::E_MODEL_VIEW,
                format!(
                    "unknown column `{name}`; columns: {}",
                    columns
                        .iter()
                        .map(|c| c.name.as_ref())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            )),
        }
    }
    if !unknown.is_empty() {
        return Err(unknown);
    }
    if picked.is_empty() {
        return Err(error(codes::E_MODEL_VIEW, "`columns` is empty"));
    }
    nonempty(rows)?;
    let headers: Vec<String> = picked
        .iter()
        .map(|(column, title, _)| title.map_or_else(|| column.title.to_string(), str::to_owned))
        .collect();
    let body: Vec<Vec<String>> = rows
        .iter()
        .map(|row| {
            picked
                .iter()
                .map(|(column, _, separator)| (column.cell)(row).render(separator))
                .collect()
        })
        .collect();
    let ids: Vec<Option<&str>> = rows.iter().map(Row::element).collect();
    write_table(out, &headers, &body, &ids, directives);
    Ok(())
}

/// Writes a GFM pipe table. `headers` are escaped here; `rows` are cells
/// already rendered (escaped, empty as `-`), and `ids` the element of each row.
pub(crate) fn write_table(
    out: &mut Out,
    headers: &[String],
    rows: &[Vec<String>],
    ids: &[Option<&str>],
    directives: &[String],
) {
    if !directives.is_empty() {
        out.push_str("<!-- pdf-table: ");
        out.push_str(&directives.join(", "));
        out.push_str(" -->\n");
    }
    write_row(
        out,
        headers.iter().map(|h| {
            let text = escape(h);
            if text.trim().is_empty() {
                Cow::Borrowed("-")
            } else {
                Cow::Owned(text)
            }
        }),
    );
    write_row(out, headers.iter().map(|_| Cow::Borrowed("---")));
    let first = out.next_line();
    for (index, (row, id)) in rows.iter().zip(ids).enumerate() {
        out.mark(first + index, *id);
        write_row(out, row.iter().map(|cell| Cow::Borrowed(cell.as_str())));
    }
}

fn write_row<'a>(out: &mut String, cells: impl Iterator<Item = Cow<'a, str>>) {
    out.push('|');
    for cell in cells {
        out.push(' ');
        out.push_str(&cell);
        out.push_str(" |");
    }
    out.push('\n');
}

/// Renders one cell the way `table` does (for views that build rows by hand).
#[allow(dead_code, reason = "extension point for the view slices")]
pub(crate) fn render_cell(cell: &Cell, separator: &str) -> String {
    cell.render(separator)
}

/// `E_MODEL_VIEW_EMPTY` when there are no rows.
pub(crate) fn nonempty<R>(rows: &[R]) -> Result<(), Diagnostics> {
    if rows.is_empty() {
        Err(error(codes::E_MODEL_VIEW_EMPTY, "the view selects no rows"))
    } else {
        Ok(())
    }
}

/// `E_MODEL_VIEW_TARGET` unless `variant` is `None` or declared.
pub(crate) fn check_variant(model: &Model, variant: Option<&str>) -> Result<(), Diagnostics> {
    match variant {
        Some(id) if model.variant(id).is_none() => Err(error(
            codes::E_MODEL_VIEW_TARGET,
            format!("unknown variant `{id}`"),
        )),
        _ => Ok(()),
    }
}

/// Whether `element` applies to `variant`: no variant asked, no variants on
/// the element, or the element lists it.
pub(crate) fn in_variant(element: &Element, variant: Option<&str>) -> bool {
    match (variant, &element.variants) {
        (None, _) | (_, None) => true,
        (Some(id), Some(list)) => list.iter().any(|v| v == id),
    }
}

/// The element `id`, which must be of `kind` (any kind when `kind` is
/// empty); else `E_MODEL_VIEW_TARGET`.
pub(crate) fn target<'m>(
    model: &'m Model,
    id: &str,
    kind: &str,
) -> Result<&'m Element, Diagnostics> {
    match model.element(id) {
        Some(element) if kind.is_empty() || element.kind == kind => Ok(element),
        Some(element) => Err(error(
            codes::E_MODEL_VIEW_TARGET,
            format!("`{id}` is a {}, not a {kind}", element.kind),
        )),
        None => Err(error(
            codes::E_MODEL_VIEW_TARGET,
            format!("no element `{id}`"),
        )),
    }
}

/// The titles of the variants an element applies to (every declared variant
/// when it names none).
pub(crate) fn variant_titles(model: &Model, element: &Element) -> Vec<String> {
    match &element.variants {
        Some(ids) => ids
            .iter()
            .map(|id| {
                model
                    .variant(id)
                    .map_or_else(|| id.clone(), |v| v.title.clone())
            })
            .collect(),
        None => model.variants().iter().map(|v| v.title.clone()).collect(),
    }
}

/// The ids of the elements that link to `element` with `rel`.
pub(crate) fn linked_from(model: &Model, element: &Element, rel: crate::Rel) -> Vec<String> {
    model
        .incoming(&element.id)
        .filter(|(r, _)| *r == rel)
        .map(|(_, from)| from.id.clone())
        .collect()
}

/// The fence languages the diagram views write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Diagram {
    /// `flowchart` and `stateDiagram-v2`. Mermaid diagrams have no caption,
    /// so a title is not written.
    Mermaid,
    Memorymap,
    Registermap,
    Packet,
}

impl Diagram {
    fn lang(self) -> &'static str {
        match self {
            Diagram::Mermaid => "mermaid",
            Diagram::Memorymap => "memorymap",
            Diagram::Registermap => "registermap",
            Diagram::Packet => "packet",
        }
    }
}

/// Writes a diagram fence. `title` becomes the `title:` line of `packet`,
/// `registermap` and `memorymap` (docs/diagrams.md); it is dropped for
/// `mermaid`, which has no caption. `body` is the rest of the description.
pub(crate) fn fence(out: &mut Out, diagram: Diagram, title: Option<&str>, body: &str) {
    let line = out.next_line();
    out.mark(line, None);
    out.push_str("```");
    out.push_str(diagram.lang());
    out.push('\n');
    if let Some(title) = title
        && diagram != Diagram::Mermaid
    {
        out.push_str("title: ");
        out.push_str(&title.replace(['\n', '\r'], " "));
        out.push('\n');
    }
    out.push_str(body);
    if !body.is_empty() && !body.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("```\n");
}

/// Text for a Mermaid label inside `"..."`: quotes as `&quot;`, line breaks
/// as `<br>`.
pub(crate) fn mermaid_text(text: &str) -> String {
    text.replace('"', "&quot;")
        .replace("\r\n", "<br>")
        .replace('\n', "<br>")
}

/// The body of a view that a later change implements: `E_MODEL_VIEW`.
#[allow(dead_code, reason = "used by the view stubs until their slices land")]
pub(crate) fn not_implemented(name: &str) -> Result<(), Diagnostics> {
    Err(error(
        codes::E_MODEL_VIEW,
        format!("view `{name}` is not implemented"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Ws, first_code, view};

    fn model() -> Model {
        Ws::new(&["requirements.yaml"])
            .file(
                "model/requirements.yaml",
                "format: puzzle-requirements/v1\nrequirements:\n  - {id: REQ-PWR-001, text: A}\n",
            )
            .model()
    }

    #[test]
    fn escape_pipes_and_line_breaks() {
        assert_eq!(escape("a|b\nc\r\nd\n"), "a\\|b<br>c<br>d");
    }

    #[test]
    fn empty_cells_are_a_dash() {
        assert_eq!(Cell::Empty.render("、"), "-");
        assert_eq!(Cell::List(vec![String::new()]).render("、"), "-");
        assert_eq!(
            Cell::List(vec!["a".into(), "b|c".into()]).render("、"),
            "a、b\\|c"
        );
    }

    #[test]
    fn separator_pipes_are_escaped() {
        assert_eq!(
            Cell::List(vec!["a".into(), "b".into()]).render("|"),
            "a\\|b"
        );
        assert_eq!(
            Cell::List(vec!["a".into(), "b".into()]).render(" | "),
            "a \\| b"
        );
    }

    #[test]
    fn mermaid_quotes_use_the_renderer_entity() {
        assert_eq!(mermaid_text("\"a\"\nb"), "&quot;a&quot;<br>b");
    }

    #[test]
    fn unknown_view_lists_every_view() {
        let errors = view(&model(), "view: nope\n").unwrap_err();
        let diagnostic = errors.iter().next().unwrap();
        assert_eq!(diagnostic.code, codes::E_MODEL_VIEW_UNKNOWN);
        assert!(diagnostic.message.contains("requirements"));
        assert!(diagnostic.message.contains("io-map"));
    }

    #[test]
    fn unknown_key_is_placed_on_its_body_line() {
        let errors = view(&model(), "view: requirements\ncolour: red\n").unwrap_err();
        let diagnostic = errors.iter().next().unwrap();
        assert_eq!(diagnostic.code, codes::E_MODEL_VIEW);
        assert_eq!(diagnostic.span.as_ref().unwrap().line, 2);
    }

    #[test]
    fn missing_view_key_and_absent_model() {
        assert_eq!(
            first_code(view(&model(), "group: PWR\n")),
            codes::E_MODEL_VIEW
        );
        assert_eq!(
            first_code(view(&Model::default(), "view: requirements\n")),
            codes::E_MODEL_NOT_FOUND
        );
    }

    #[test]
    fn stub_views_say_they_are_not_implemented() {
        let errors = view(&model(), "view: io-map\n");
        assert_eq!(first_code(errors), codes::E_MODEL_VIEW);
    }

    #[test]
    fn mermaid_gets_no_title_and_packet_does() {
        let mut out = Out::default();
        fence(
            &mut out,
            Diagram::Mermaid,
            Some("Ignored"),
            "flowchart LR\n  A --> B",
        );
        fence(
            &mut out,
            Diagram::Packet,
            Some("Frame"),
            "cols: 2\nB1-2: Len @data role=len\n",
        );
        assert_eq!(
            *out,
            "```mermaid\nflowchart LR\n  A --> B\n```\n```packet\ntitle: Frame\ncols: 2\nB1-2: Len @data role=len\n```\n"
        );
    }
}
