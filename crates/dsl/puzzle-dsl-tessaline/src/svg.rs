// Ported from sotola122/Tessaline src/renderer-svg.ts (MIT, Copyright sotola122)
//
//! The SVG table renderer. Text is measured with a fixed rule (full width
//! above U+2E80, 0.58 em below), never with a font, so the output depends on
//! the input alone.

use puzzle_dsl_core::{TessalineColors, escape_xml, js_number, to_fixed};

use crate::html_shared::{Chrome, retryable_label};
use crate::html_tables::retryable_of;
use crate::model::{
    KeyValueRow, NormalizedAddress, NormalizedErrorRow, NormalizedExample, NormalizedFieldTable,
    NormalizedGenericTable, NormalizedOperation, NormalizedResponseRow, NormalizedSpec,
};
use crate::options::RenderOptions;
use crate::tables::{overview_selected, select};
use crate::value::Value;

/// The library's font stack.
pub const LIBRARY_FONT: &str = "system-ui,-apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif";
/// The library's page width in px.
pub const LIBRARY_PAGE_WIDTH: f64 = 1200.0;

const MARGIN: f64 = 24.0;
const TITLE_SIZE: f64 = 22.0;
const SECTION_SIZE: f64 = 14.0;
const CELL_SIZE: f64 = 12.0;
const PAD_X: f64 = 10.0;
const PAD_Y: f64 = 8.0;
const LINE: f64 = 1.35;
const GAP: f64 = 18.0;

/// How a cell's text is cut into lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Wrap {
    /// The library's rule: as many characters per line as fit at half an em
    /// each, whatever their width. Wide (CJK) text overflows its cell.
    #[default]
    Capacity,
    /// Break where the measured width of the line would pass the cell.
    Measured,
}

/// The look of the SVG; the default is the library's.
#[derive(Debug, Clone, PartialEq)]
pub struct SvgStyle {
    /// Width of the drawing in px; tables use all of it but the margins.
    pub page_width: f64,
    pub wrap: Wrap,
    pub colors: TessalineColors,
    /// The CSS `font-family` value of every `<text>`.
    pub font_family: String,
}

impl Default for SvgStyle {
    fn default() -> Self {
        Self {
            page_width: LIBRARY_PAGE_WIDTH,
            wrap: Wrap::Capacity,
            colors: TessalineColors::default(),
            font_family: LIBRARY_FONT.to_owned(),
        }
    }
}

/// `InterfaceSvgResult`.
#[derive(Debug, Clone, PartialEq)]
pub struct SvgResult {
    pub svg: String,
    pub width: f64,
    pub height: f64,
}

struct TableModel {
    title: String,
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
}

/// The colours of the style as hex strings.
struct Ink {
    header_fill: String,
    row_alt: String,
    border: String,
    text: String,
    muted: String,
    background: String,
    header_text: String,
    font: String,
}

impl Ink {
    fn new(style: &SvgStyle) -> Self {
        let colors = &style.colors;
        Self {
            header_fill: colors.accent.to_hex(),
            row_alt: colors.row_alt.to_hex(),
            border: colors.border_strong.to_hex(),
            text: colors.text.to_hex(),
            muted: colors.muted.to_hex(),
            background: colors.bg.to_hex(),
            header_text: colors.header_text.to_hex(),
            font: escape_xml(&style.font_family),
        }
    }
}

/// `measure`.
fn measure(text: &str, font_size: f64) -> f64 {
    let width: f64 = text.chars().map(|c| char_width(c, font_size)).sum();
    width.max(font_size * 0.4)
}

fn char_width(c: char, font_size: f64) -> f64 {
    if u32::from(c) > 0x2e80 {
        font_size
    } else {
        font_size * 0.58
    }
}

/// `wrap`.
fn wrap(text: &str, width: f64, font_size: f64, mode: Wrap) -> Vec<String> {
    let source = if text.is_empty() { "—" } else { text };
    let mut lines = Vec::new();
    let capacity = ((width / (font_size * 0.5).max(1.0)).floor().max(1.0)) as usize;
    for paragraph in split_lines(source) {
        let points: Vec<char> = paragraph.chars().collect();
        if points.is_empty() {
            lines.push(String::new());
            continue;
        }
        match mode {
            Wrap::Capacity => {
                for chunk in points.chunks(capacity) {
                    lines.push(chunk.iter().collect());
                }
            }
            Wrap::Measured => {
                let mut line = String::new();
                let mut line_width = 0.0;
                for c in points {
                    let advance = char_width(c, font_size);
                    if !line.is_empty() && line_width + advance > width {
                        lines.push(std::mem::take(&mut line));
                        line_width = 0.0;
                    }
                    line.push(c);
                    line_width += advance;
                }
                lines.push(line);
            }
        }
    }
    if lines.is_empty() {
        lines.push("—".to_owned());
    }
    lines
}

/// `source.split(/\r?\n/)`.
fn split_lines(text: &str) -> impl Iterator<Item = &str> {
    text.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
}

/// `columnWidths`.
///
/// With [`Wrap::Measured`] a column is never squeezed below its header (plus
/// 10 percent for the bold face) while another column can still give way:
/// the other columns shrink first, in proportion to what they can spare.
fn column_widths(headers: &[String], rows: &[Vec<String>], available: f64, mode: Wrap) -> Vec<f64> {
    let mins: Vec<f64> = headers
        .iter()
        .enumerate()
        .map(|(index, header)| {
            let widest = rows.iter().fold(measure(header, CELL_SIZE), |widest, row| {
                widest.max(measure(
                    row.get(index).map_or("", String::as_str),
                    CELL_SIZE,
                ))
            });
            available.min(64.0_f64.max(widest + PAD_X * 2.0))
        })
        .collect();
    let total = mins.iter().fold(0.0, |sum, width| sum + width);
    if total <= available {
        let extra = available - total;
        let last = mins.len().saturating_sub(1);
        return mins
            .iter()
            .enumerate()
            .map(|(index, width)| if index == last { width + extra } else { *width })
            .collect();
    }
    if mode == Wrap::Measured {
        let floors: Vec<f64> = headers
            .iter()
            .zip(&mins)
            .map(|(header, min)| min.min(measure(header, CELL_SIZE) * 1.1 + PAD_X * 2.0))
            .collect();
        let spare: f64 = mins.iter().zip(&floors).map(|(m, f)| m - f).sum();
        let need = total - available;
        if need <= spare {
            let cut = need / spare;
            return mins
                .iter()
                .zip(&floors)
                .map(|(min, floor)| min - (min - floor) * cut)
                .collect();
        }
        let floor_total: f64 = floors.iter().sum();
        let scale = available / floor_total;
        return floors.iter().map(|width| width * scale).collect();
    }
    let scale = available / total;
    mins.iter().map(|width| width * scale).collect()
}

/// `tableModels`: the tables of one operation with their selector ids.
fn table_models(operation: &NormalizedOperation) -> Vec<(String, TableModel)> {
    let mut tables: Vec<(String, TableModel)> = Vec::new();
    if let Some(address) = &operation.address {
        tables.push(("address".into(), address_table(address)));
    }
    let key_values = [
        ("metadata", "Operation Metadata", &operation.meta_rows),
        ("bindings", "Bindings", &operation.binding_rows),
        ("delivery", "Delivery", &operation.delivery_rows),
        ("retry", "Retry", &operation.retry_rows),
    ];
    for (id, title, rows) in key_values {
        if !rows.is_empty() {
            tables.push((id.into(), key_value_table(title, rows)));
        }
    }
    for table in &operation.generic_tables {
        tables.push((table.id.clone(), generic_table(table)));
    }
    for table in operation
        .parameter_tables
        .iter()
        .chain(&operation.message_tables)
    {
        tables.push((table.id.clone(), field_table(table)));
    }
    if !operation.response_rows.is_empty() {
        tables.push(("responses".into(), response_table(&operation.response_rows)));
    }
    if !operation.error_rows.is_empty() {
        tables.push(("errors".into(), error_table(&operation.error_rows)));
    }
    if !operation.examples.is_empty() {
        tables.push(("examples".into(), example_table(&operation.examples)));
    }
    tables
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

fn dash(value: Option<&str>) -> String {
    value.unwrap_or("—").to_owned()
}

fn address_table(address: &NormalizedAddress) -> TableModel {
    TableModel {
        title: "Address".to_owned(),
        headers: strings(&["Label", "Kind", "Method", "Value"]),
        rows: vec![vec![
            address.label.clone(),
            address.kind.clone(),
            dash(address.method.as_deref()),
            address.value.clone(),
        ]],
    }
}

fn key_value_table(title: &str, rows: &[KeyValueRow]) -> TableModel {
    TableModel {
        title: title.to_owned(),
        headers: strings(&["Key", "Value"]),
        rows: rows
            .iter()
            .map(|row| vec![row.key.clone(), row.value.clone()])
            .collect(),
    }
}

fn generic_table(table: &NormalizedGenericTable) -> TableModel {
    TableModel {
        title: table.title.clone(),
        headers: table.columns.iter().map(|c| c.label.to_owned()).collect(),
        rows: table
            .rows
            .iter()
            .map(|row| {
                table
                    .columns
                    .iter()
                    .map(|column| row.get(column.key).cloned().unwrap_or_default())
                    .collect()
            })
            .collect(),
    }
}

fn field_table(table: &NormalizedFieldTable) -> TableModel {
    TableModel {
        title: table.title.clone(),
        headers: strings(&["Field", "Type", "Required", "Description", "Example"]),
        rows: table
            .rows
            .iter()
            .map(|row| {
                vec![
                    row.path.clone(),
                    row.type_name.clone(),
                    if row.required { "Required" } else { "Optional" }.to_owned(),
                    dash(row.description.as_deref()),
                    dash(row.example.as_deref()),
                ]
            })
            .collect(),
    }
}

fn response_table(rows: &[NormalizedResponseRow]) -> TableModel {
    TableModel {
        title: "Responses".to_owned(),
        headers: strings(&["Status", "Schema", "Content Type", "Description"]),
        rows: rows
            .iter()
            .map(|row| {
                vec![
                    row.status.clone(),
                    dash(row.schema.as_deref()),
                    dash(row.content_type.as_deref()),
                    dash(row.description.as_deref()),
                ]
            })
            .collect(),
    }
}

fn error_table(rows: &[NormalizedErrorRow]) -> TableModel {
    TableModel {
        title: "Errors".to_owned(),
        headers: strings(&["Code", "Status", "Retryable", "Description"]),
        rows: rows
            .iter()
            .map(|row| {
                vec![
                    row.code.clone(),
                    dash(row.status.as_deref()),
                    retryable_label(retryable_of(row)).to_owned(),
                    row.description.clone(),
                ]
            })
            .collect(),
    }
}

fn example_table(examples: &[NormalizedExample]) -> TableModel {
    TableModel {
        title: "Examples".to_owned(),
        headers: strings(&["Title", "Role", "Value"]),
        rows: examples
            .iter()
            .map(|example| {
                vec![
                    example.title.clone(),
                    dash(example.role.as_deref()),
                    example.value.clone(),
                ]
            })
            .collect(),
    }
}

struct TextStyle<'a> {
    size: f64,
    fill: &'a str,
    weight: u32,
}

/// `emitText`.
fn emit_text(ink: &Ink, x: f64, y: f64, body: &str, style: &TextStyle<'_>) -> String {
    format!(
        "<text x=\"{}\" y=\"{}\" font-size=\"{}\" font-weight=\"{}\" fill=\"{}\" font-family=\"{}\">{}</text>",
        js_number(x),
        js_number(y),
        js_number(style.size),
        style.weight,
        style.fill,
        ink.font,
        escape_xml(body)
    )
}

struct Drawn {
    svg: String,
    height: f64,
}

/// `emitTable`. The title text is drawn in [`Chrome::Full`] only.
fn emit_table(
    table: &TableModel,
    x: f64,
    y: f64,
    width: f64,
    style: &SvgStyle,
    ink: &Ink,
    chrome: Chrome,
) -> Drawn {
    let inner = width;
    let widths = column_widths(&table.headers, &table.rows, inner, style.wrap);
    let header_lines: Vec<Vec<String>> = table
        .headers
        .iter()
        .enumerate()
        .map(|(index, header)| wrap(header, widths[index] - PAD_X * 2.0, CELL_SIZE, style.wrap))
        .collect();
    let tallest = |lines: &mut dyn Iterator<Item = usize>| lines.fold(1, usize::max) as f64;
    let header_height =
        tallest(&mut header_lines.iter().map(Vec::len)) * CELL_SIZE * LINE + PAD_Y * 2.0;
    let body: Vec<Vec<Vec<String>>> = table
        .rows
        .iter()
        .map(|row| {
            row.iter()
                .enumerate()
                .map(|(index, cell)| wrap(cell, widths[index] - PAD_X * 2.0, CELL_SIZE, style.wrap))
                .collect()
        })
        .collect();
    let row_heights: Vec<f64> = body
        .iter()
        .map(|row| tallest(&mut row.iter().map(Vec::len)) * CELL_SIZE * LINE + PAD_Y * 2.0)
        .collect();

    let title_height = if chrome.is_full() {
        SECTION_SIZE * LINE + 8.0
    } else {
        0.0
    };
    let mut cursor = y + title_height;
    let mut parts: Vec<String> = Vec::new();
    if chrome.is_full() {
        parts.push(emit_text(
            ink,
            x,
            y + SECTION_SIZE,
            &table.title,
            &TextStyle {
                size: SECTION_SIZE,
                fill: &ink.header_fill,
                weight: 700,
            },
        ));
    }
    parts.push(format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>",
        js_number(x),
        js_number(cursor),
        js_number(inner),
        js_number(header_height),
        ink.header_fill
    ));
    let mut col_x = x;
    for (index, header) in table.headers.iter().enumerate() {
        let mut text_y = cursor + PAD_Y + CELL_SIZE;
        let lines = header_lines
            .get(index)
            .cloned()
            .unwrap_or_else(|| vec![header.clone()]);
        for line in &lines {
            parts.push(emit_text(
                ink,
                col_x + PAD_X,
                text_y,
                line,
                &TextStyle {
                    size: CELL_SIZE,
                    fill: &ink.header_text,
                    weight: 700,
                },
            ));
            text_y += CELL_SIZE * LINE;
        }
        col_x += widths[index];
    }
    cursor += header_height;
    for (row_index, row) in body.iter().enumerate() {
        let height = row_heights[row_index];
        let fill = if row_index % 2 == 1 {
            &ink.row_alt
        } else {
            &ink.background
        };
        parts.push(format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>",
            js_number(x),
            js_number(cursor),
            js_number(inner),
            js_number(height),
            fill,
            ink.border
        ));
        col_x = x;
        for (index, lines) in row.iter().enumerate() {
            let mut text_y = cursor + PAD_Y + CELL_SIZE;
            for line in lines {
                parts.push(emit_text(
                    ink,
                    col_x + PAD_X,
                    text_y,
                    line,
                    &TextStyle {
                        size: CELL_SIZE,
                        fill: &ink.text,
                        weight: 400,
                    },
                ));
                text_y += CELL_SIZE * LINE;
            }
            col_x += widths[index];
        }
        cursor += height;
    }
    Drawn {
        svg: parts.join("\n"),
        height: cursor - y + 4.0,
    }
}

/// `renderSpecSvg`.
pub fn render_spec_svg(spec: &NormalizedSpec, options: &RenderOptions) -> SvgResult {
    let style = &options.svg;
    let ink = Ink::new(style);
    let chrome = options.chrome;
    let inner_width = style.page_width - MARGIN * 2.0;
    let mut parts: Vec<String> = Vec::new();
    let mut y = MARGIN;
    let info_text = |key: &str| spec.info.get(key).map_or_default(Value::js_string);

    if chrome.is_full() {
        parts.push(emit_text(
            &ink,
            MARGIN,
            y + TITLE_SIZE,
            &info_text("title"),
            &TextStyle {
                size: TITLE_SIZE,
                fill: &ink.text,
                weight: 700,
            },
        ));
        y += TITLE_SIZE + 10.0;
        parts.push(emit_text(
            &ink,
            MARGIN,
            y + 14.0,
            &format!("{} · {}", info_text("id"), info_text("version")),
            &TextStyle {
                size: 13.0,
                fill: &ink.muted,
                weight: 400,
            },
        ));
        y += 28.0;
        if let Some(description) = spec
            .info
            .get("description")
            .filter(|d| d.truthy())
            .map(Value::js_string)
        {
            for line in wrap(&description, inner_width, 13.0, style.wrap) {
                parts.push(emit_text(
                    &ink,
                    MARGIN,
                    y + 13.0,
                    &line,
                    &TextStyle {
                        size: 13.0,
                        fill: &ink.muted,
                        weight: 400,
                    },
                ));
                y += 13.0 * LINE;
            }
            y += 8.0;
        }
    }

    let selectors = options.tables.as_deref();
    if overview_selected(selectors) {
        let overview = TableModel {
            title: "Operation Overview".to_owned(),
            headers: strings(&["Operation", "Transport", "Pattern", "Address"]),
            rows: spec
                .operations
                .iter()
                .map(|operation| {
                    vec![
                        format!("{} ({})", operation.title, operation.id),
                        operation.transport.clone(),
                        operation.pattern.clone(),
                        operation
                            .address
                            .as_ref()
                            .map_or_else(|| "—".to_owned(), |a| a.value.clone()),
                    ]
                })
                .collect(),
        };
        let drawn = emit_table(&overview, MARGIN, y, inner_width, style, &ink, chrome);
        parts.push(drawn.svg);
        y += drawn.height + GAP;
    }

    for operation in &spec.operations {
        if options
            .operation
            .as_deref()
            .is_some_and(|wanted| !wanted.is_empty() && wanted != operation.id)
        {
            continue;
        }
        parts.push(emit_text(
            &ink,
            MARGIN,
            y + 16.0,
            &operation.title,
            &TextStyle {
                size: 16.0,
                fill: &ink.header_fill,
                weight: 700,
            },
        ));
        y += 26.0;
        parts.push(emit_text(
            &ink,
            MARGIN,
            y + 13.0,
            &format!(
                "{} · {} · {}",
                operation.transport, operation.interface_type, operation.pattern
            ),
            &TextStyle {
                size: 12.0,
                fill: &ink.muted,
                weight: 400,
            },
        ));
        y += 22.0;
        for table in select(table_models(operation), selectors) {
            let drawn = emit_table(&table, MARGIN, y, inner_width, style, &ink, chrome);
            parts.push(drawn.svg);
            y += drawn.height + GAP;
        }
    }

    // The library never draws less than 120 px; Puzzle's figure is as tall as its tables.
    let height = if chrome.is_full() {
        (y + MARGIN).max(120.0)
    } else {
        y + MARGIN
    };
    let page = js_number(style.page_width);
    let shown_height = to_fixed(height, 2);
    let mut lines = vec![
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {page} {shown_height}\" width=\"{page}\" height=\"{shown_height}\" role=\"img\" aria-label=\"{}\" class=\"tessaline-svg\">",
            escape_xml(&info_text("title"))
        ),
        format!(
            "<rect width=\"{page}\" height=\"{shown_height}\" fill=\"{}\"/>",
            ink.background
        ),
    ];
    lines.extend(parts);
    lines.push("</svg>".to_owned());
    SvgResult {
        svg: lines.join("\n"),
        width: style.page_width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity_wrapping_counts_characters() {
        // 60 px of cell at 12 px: floor(60 / 6) = 10 characters per line.
        assert_eq!(
            wrap("abcdefghijklmno", 60.0, 12.0, Wrap::Capacity),
            ["abcdefghij", "klmno"]
        );
        assert_eq!(wrap("", 60.0, 12.0, Wrap::Capacity), ["—"]);
        assert_eq!(wrap("a\r\n\nb", 60.0, 12.0, Wrap::Capacity), ["a", "", "b"]);
        assert_eq!(wrap("abc", -5.0, 12.0, Wrap::Capacity), ["a", "b", "c"]);
    }

    #[test]
    fn measured_wrapping_keeps_wide_text_inside_the_cell() {
        // Ten wide characters need 120 px; a 60 px cell holds five of them.
        let lines = wrap("あいうえおかきくけこ", 60.0, 12.0, Wrap::Measured);
        assert_eq!(lines, ["あいうえお", "かきくけこ"]);
        // Narrow text breaks after floor(60 / 6.96) = 8 characters.
        assert_eq!(
            wrap("abcdefghij", 60.0, 12.0, Wrap::Measured),
            ["abcdefgh", "ij"]
        );
        // A character wider than the cell still gets a line of its own.
        assert_eq!(wrap("あい", 5.0, 12.0, Wrap::Measured), ["あ", "い"]);
    }

    #[test]
    fn measure_has_a_floor_and_two_widths() {
        assert_eq!(measure("", 12.0), 12.0 * 0.4);
        assert_eq!(measure("あ", 12.0), 12.0);
        assert_eq!(measure("ab", 10.0), 10.0 * 0.58 * 2.0);
    }

    #[test]
    fn columns_fill_the_width_or_shrink_to_it() {
        let headers = vec!["A".to_owned(), "B".to_owned()];
        let rows = vec![vec!["x".to_owned(), "y".to_owned()]];
        let wide = column_widths(&headers, &rows, 500.0, Wrap::Capacity);
        assert_eq!(wide[0], 64.0);
        assert_eq!(wide[1], 436.0);
        let long = vec![vec!["x".repeat(100), "y".repeat(100)]];
        let narrow = column_widths(&headers, &long, 200.0, Wrap::Capacity);
        assert!((narrow.iter().sum::<f64>() - 200.0).abs() < 1e-9);
        // The library scales every column alike; the measured mode spares the headers.
        let headers = vec!["Field".to_owned(), "Description".to_owned()];
        let rows = vec![vec!["id".to_owned(), "x".repeat(300)]];
        let scaled = column_widths(&headers, &rows, 300.0, Wrap::Capacity);
        let kept = column_widths(&headers, &rows, 300.0, Wrap::Measured);
        assert!(kept[0] > scaled[0]);
        assert!(kept[0] >= measure("Field", CELL_SIZE) + PAD_X * 2.0);
        assert!((kept.iter().sum::<f64>() - 300.0).abs() < 1e-9);
    }
}
