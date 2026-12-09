//! Column widths of a Typst table.
//!
//! `columns: N` makes Typst give every auto column an equal share once the
//! table is wider than the page, so a column of short codes is as wide as a
//! column of prose and the prose wraps every few characters. CSS automatic
//! table layout sizes columns from their content instead; this module does the
//! same. Each column gets the width of its longest unbreakable run (min) and of
//! its longest line (max), both estimated from a simple glyph model, and:
//!
//! - when the max widths of all columns fit, the spare width is shared in
//!   proportion to the max widths, so the table is as wide as the text area, as
//!   a CSS table with `width: 100%` is (the rule under the table is as wide as
//!   the text area, and a narrower table would not meet it);
//! - otherwise the width goes where it saves the most table height (see
//!   `allocate`).
//!
//! The min width is the longest run between two break opportunities, but a run
//! counts for at most `MIN_RUN_EM`. A run of Japanese could break after any
//! character; counting one character would squeeze a column to one character
//! per line, so a short word (up to that many em) is kept whole instead. A
//! longer token (a hash, a run of Japanese without punctuation) may still wrap
//! inside.
//!
//! The result is a fraction of the table width per column, which the Typst
//! writer prints as percentages. The cell insets and font sizes below mirror
//! the table styling of the theme template (`table-block` and `set table`).

use weavon_ast::{Block, Inline, Row};

/// Inline code in a table cell is this much of the size of the cell text (the
/// template; in body text it is 0.89).
const CODE_RATIO: f64 = 0.95;
/// Table text size, in pt.
const TEXT_SIZE: f64 = 9.0;
/// Table text size of a compact table, in pt.
const COMPACT_TEXT_SIZE: f64 = 8.0;
/// Header cells are bold; Inter Bold is 4 % wider than Regular (0.613 and 0.590 em for IDs).
const BOLD_FACTOR: f64 = 1.05;
/// A run of characters between two break opportunities counts for at most
/// this many em when finding the narrowest a column may be. The theme template
/// keeps katakana words of up to this many characters together.
const MIN_RUN_EM: f64 = 6.0;
/// The longest katakana word the template keeps together.
const KATAKANA_WORD: usize = 6;
/// Letters and digits in a row after which the template allows a break anywhere.
const LONG_RUN: usize = 20;
/// ASCII characters after which a line may break: the template puts a
/// zero-width space after them.
const BREAK_AFTER: [char; 5] = ['/', '_', '=', '.', '-'];
/// Millimetres to points.
const PT_PER_MM: f64 = 72.0 / 25.4;
/// The share of a line that wrapping text may fill. The glyph widths are
/// estimates; a little room left keeps the line count from being too low.
const FILL: f64 = 0.95;
/// The longest short token, in characters.
const SHORT_TOKEN: usize = 24;
/// An ID of at most this many characters is never wrapped (`QA-NET-0001`).
const ALWAYS_TOKEN: usize = 12;
/// How many em the other columns must keep for short tokens to stay whole.
const PROSE_MIN_EM: f64 = 10.0;
/// A column is prose when one of its lines is longer than this many em.
const PROSE_EM: f64 = 24.0;
/// A table whose estimated max widths take up more than `1 / FIT_MARGIN` of the
/// text width goes through the allocation for overflowing tables.
const FIT_MARGIN: f64 = 1.05;
/// The most steps the allocation takes.
const MAX_STEPS: usize = 400;
/// The most candidate widths tried for one column in one step.
const MAX_CANDIDATES: usize = 24;
/// Column widths are given in steps of this fraction of the table width.
const STEPS: i64 = 10_000;

/// The minimum and maximum width of a column or cell, in pt.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Extent {
    /// The narrowest it may be set.
    pub min: f64,
    /// Its widest line.
    pub max: f64,
    /// For a column: the width of its longest short token (`is_short_token`),
    /// which should stay on one line. 0 when it has none.
    pub keep: f64,
    /// The width at which the longest short token takes two lines.
    pub keep2: f64,
}

impl Extent {
    fn grow(&mut self, other: Extent) {
        self.min = self.min.max(other.min);
        self.max = self.max.max(other.max);
        self.keep = self.keep.max(other.keep);
        self.keep2 = self.keep2.max(other.keep2);
    }
}

/// A word, or a Japanese character, and the space after it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Atom {
    pub text: f64,
    pub space: f64,
}

/// A cell that spans one row and one column: its lines of text, each as the
/// atoms a line may break between.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Cell {
    pub column: usize,
    pub lines: Vec<Vec<Atom>>,
}

/// What the column widths are chosen from.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Table {
    /// Per column, including the cell insets.
    pub columns: Vec<Extent>,
    /// The insets of each column, left and right.
    pub padding: Vec<f64>,
    /// The cells of each row.
    pub rows: Vec<Vec<Cell>>,
    /// The size of the text, in pt.
    pub text: f64,
    /// The text width of the narrowest the prose columns may be made to keep
    /// short tokens whole, in pt.
    pub prose_min: f64,
    /// Per column, the widths (with insets) of its short tokens, longest first,
    /// without repeats.
    pub tokens: Vec<Vec<f64>>,
    /// Per column, the width of its longest token of at most `ALWAYS_TOKEN`
    /// characters: such an ID stays on one line however narrow the prose gets.
    pub always: Vec<f64>,
}

impl Cell {
    /// The number of lines the text takes in `width` pt, filling each line
    /// greedily as Typst does.
    fn height(&self, width: f64) -> usize {
        let room = (width * FILL).max(1.0);
        let mut total = 0;
        for line in &self.lines {
            let mut lines = 1;
            let mut used = 0.0;
            for atom in line {
                if used > 0.0 && used + atom.text > room {
                    lines += 1;
                    used = 0.0;
                }
                used += atom.text + atom.space;
            }
            total += lines;
        }
        total.max(1)
    }

    /// The width of the longest line on one line.
    fn widest(&self) -> f64 {
        self.lines
            .iter()
            .map(|line| {
                line.iter().map(|a| a.text + a.space).sum::<f64>()
                    - line.last().map_or(0.0, |a| a.space)
            })
            .fold(0.0, f64::max)
    }
}

/// Fractions of the table width, one per column, summing to 1. `None` when
/// there is nothing to measure (no text, or no width).
///
/// When the max widths fit, each column gets its max width plus a share of the
/// spare width proportional to the max width.
///
/// Otherwise every column starts at its min width. The remaining width goes to the
/// column where it saves the most lines per point, one step at a time: a step
/// is the width one cell needs to take one line less, and it saves a line in a
/// row only when no other cell in the row is as tall. When no step saves a
/// line, what is left is shared like CSS does, in proportion to `max - width`.
pub(super) fn allocate(table: &Table, available_pt: f64) -> Option<Vec<f64>> {
    let columns = &table.columns;
    let total_max: f64 = columns.iter().map(|c| c.max).sum();
    if available_pt <= 0.0 || total_max <= 0.0 {
        return None;
    }
    // The widths are estimates: a table that is close to the width of the text area
    // may not fit once Typst sets it, so only a table with some room is widened.
    if total_max * FIT_MARGIN <= available_pt {
        let fractions: Vec<f64> = columns.iter().map(|c| c.max / total_max).collect();
        return Some(round_to_steps(&fractions));
    }
    let mut widths = starting_widths(table, available_pt);
    let total_min: f64 = widths.iter().sum();
    if total_min >= available_pt {
        // Even the narrowest layout overflows: keep the proportions of the minimums.
        let widths: Vec<f64> = widths.iter().map(|w| w / total_min).collect();
        return Some(round_to_steps(&widths));
    }
    let mut spare = available_pt - total_min;
    for _ in 0..MAX_STEPS {
        let Some((column, width)) = best_step(table, &widths, spare) else {
            break;
        };
        spare -= width - widths[column];
        widths[column] = width;
    }
    // What is left, in proportion to what each column still lacks to its max.
    let lacking: Vec<f64> = columns
        .iter()
        .zip(&widths)
        .map(|(c, w)| (c.max - w).max(0.0))
        .collect();
    let total_lacking: f64 = lacking.iter().sum();
    if total_lacking > 0.0 {
        for (w, l) in widths.iter_mut().zip(&lacking) {
            *w += spare * l / total_lacking;
        }
    }
    let total: f64 = widths.iter().sum();
    let fractions: Vec<f64> = widths.iter().map(|w| w / total).collect();
    Some(round_to_steps(&fractions))
}

/// The width every column starts from: its min, raised to the width of its
/// longest short token so that IDs, codes and `GW/SN` stay on one line. The
/// tokens are cut to two lines, the longest first, while the other columns
/// would be left less than `Table::prose_min` each. A column is narrowed only as far
/// as the next longest token, so that tokens of ordinary length stay whole and only the
/// longest ones wrap.
fn starting_widths(table: &Table, available_pt: f64) -> Vec<f64> {
    let columns = &table.columns;
    let mut widths: Vec<f64> = columns
        .iter()
        .map(|c| c.min.max(c.keep.min(c.max)))
        .collect();
    loop {
        let total: f64 = widths.iter().sum();
        // The prose columns: those with a line of more than `PROSE_EM` em.
        let prose: Vec<usize> = (0..columns.len())
            .filter(|&i| columns[i].max - table.padding[i] > PROSE_EM * table.text)
            .collect();
        #[allow(clippy::cast_precision_loss, reason = "a count of columns")]
        let share = (available_pt - total) / prose.len().max(1) as f64;
        let roomy = prose.is_empty()
            || prose
                .iter()
                .all(|&i| widths[i] + share >= table.padding[i] + table.prose_min);
        if roomy {
            return widths;
        }
        // Let the longest tokens take two lines, never more.
        let floor = |i: usize| {
            let always = table.always.get(i).copied().unwrap_or(0.0);
            columns[i].keep2.max(columns[i].min).max(always)
        };
        let longest = (0..columns.len())
            .filter(|&i| widths[i] > floor(i) + 0.5)
            .max_by(|&a, &b| widths[a].total_cmp(&widths[b]));
        match longest {
            Some(i) => {
                let next = table
                    .tokens
                    .get(i)
                    .and_then(|t| t.iter().copied().find(|&w| w < widths[i] - 0.5))
                    .unwrap_or(0.0);
                widths[i] = next.max(floor(i));
            }
            None => return widths,
        }
    }
}

/// The cheapest-per-point step that saves lines: the column and its new width.
fn best_step(table: &Table, widths: &[f64], spare: f64) -> Option<(usize, f64)> {
    // The tallest and the second tallest cell of each row, with the column of the tallest.
    let heights: Vec<Vec<usize>> = table
        .rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|cell| cell.height(widths[cell.column] - table.padding[cell.column]))
                .collect()
        })
        .collect();
    let tops: Vec<(usize, usize, usize)> = table
        .rows
        .iter()
        .zip(&heights)
        .map(|(row, h)| {
            let mut top = (1, usize::MAX, 1);
            for (cell, &lines) in row.iter().zip(h) {
                if lines > top.0 {
                    top = (lines, cell.column, top.0);
                } else if lines > top.2 {
                    top.2 = lines;
                }
            }
            top
        })
        .collect();

    let mut best: Option<(f64, usize, f64)> = None;
    for column in 0..widths.len() {
        let padding = table.padding[column];
        let mut candidates: Vec<f64> = Vec::new();
        for ((row, h), top) in table.rows.iter().zip(&heights).zip(&tops) {
            for (cell, &lines) in row.iter().zip(h) {
                // Only the tallest cell of a row can make the row shorter.
                if cell.column != column || lines < top.0 || lines == 1 {
                    continue;
                }
                for target in [lines - 1, 1] {
                    candidates.push(width_for(cell, target) + padding);
                }
            }
        }
        candidates.sort_by(f64::total_cmp);
        candidates.dedup_by(|a, b| (*a - *b).abs() < 0.25);
        for &candidate in candidates.iter().take(MAX_CANDIDATES) {
            let cost = candidate - widths[column];
            if cost <= 0.0 || cost > spare {
                continue;
            }
            let mut saved = 0;
            for (row, top) in table.rows.iter().zip(&tops) {
                for cell in row.iter().filter(|cell| cell.column == column) {
                    let others = if top.1 == column { top.2 } else { top.0 };
                    let new = others.max(cell.height(candidate - padding));
                    saved += top.0.saturating_sub(new);
                }
            }
            #[allow(clippy::cast_precision_loss, reason = "a count of lines")]
            let rate = saved as f64 / cost;
            if saved > 0 && best.is_none_or(|(r, _, _)| rate > r) {
                best = Some((rate, column, candidate));
            }
        }
    }
    best.map(|(_, column, width)| (column, width))
}

/// The text width at which `cell` takes `target` lines (or fewer).
fn width_for(cell: &Cell, target: usize) -> f64 {
    let (mut low, mut high) = (1.0, cell.widest() / FILL + 1.0);
    for _ in 0..24 {
        let middle = f64::midpoint(low, high);
        if cell.height(middle) <= target {
            high = middle;
        } else {
            low = middle;
        }
    }
    high
}

/// Rounds fractions to `1 / STEPS` so that the sum is exactly 1: each fraction is
/// floored, then the missing units go one at a time to the columns with the largest
/// remainder. No column goes below 0.
fn round_to_steps(fractions: &[f64]) -> Vec<f64> {
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "fractions are in 0..=1, the product is at most STEPS"
    )]
    let scaled: Vec<f64> = fractions.iter().map(|f| f * STEPS as f64).collect();
    #[allow(
        clippy::cast_possible_truncation,
        reason = "fractions are in 0..=1, the product is at most STEPS"
    )]
    let mut steps: Vec<i64> = scaled.iter().map(|s| s.floor() as i64).collect();
    // Largest remainder first; ties keep the column order.
    let mut order: Vec<usize> = (0..steps.len()).collect();
    #[allow(clippy::cast_precision_loss, reason = "steps are at most STEPS")]
    order.sort_by(|&a, &b| {
        let (ra, rb) = (scaled[a] - steps[a] as f64, scaled[b] - steps[b] as f64);
        rb.total_cmp(&ra)
    });
    let mut residual = STEPS - steps.iter().sum::<i64>();
    while residual > 0 && !order.is_empty() {
        for &column in order
            .iter()
            .take(usize::try_from(residual).unwrap_or(usize::MAX))
        {
            steps[column] += 1;
            residual -= 1;
        }
    }
    // Only reachable when the fractions sum to more than 1: take from the smallest remainder.
    while residual < 0 && steps.iter().any(|s| *s > 0) {
        for &column in order.iter().rev() {
            if residual < 0 && steps[column] > 0 {
                steps[column] -= 1;
                residual += 1;
            }
        }
    }
    #[allow(
        clippy::cast_precision_loss,
        reason = "steps are at most STEPS, far below 2^52"
    )]
    steps.iter().map(|s| *s as f64 / STEPS as f64).collect()
}

/// The width of the table area, in pt, for a body width in mm.
pub(super) fn mm_to_pt(mm: f64) -> f64 {
    mm * PT_PER_MM
}

/// Text and inset sizes of a table.
#[derive(Debug, Clone, Copy)]
pub(super) struct Style {
    text: f64,
    left_first: f64,
    left: f64,
    right: f64,
}

impl Style {
    pub(super) fn new(compact: bool) -> Style {
        if compact {
            Style {
                text: COMPACT_TEXT_SIZE,
                left_first: 2.0,
                left: 4.0,
                right: 4.0,
            }
        } else {
            Style {
                text: TEXT_SIZE,
                left_first: 2.0,
                left: 6.0,
                right: 6.0,
            }
        }
    }

    fn padding(self, column: usize) -> f64 {
        (if column == 0 {
            self.left_first
        } else {
            self.left
        }) + self.right
    }
}

/// Measures a table. `head` rows are bold. `columns` is the number of columns.
pub(super) fn analyze(head: &[Row], body: &[&[Row]], columns: usize, style: Style) -> Table {
    let mut table = Table {
        columns: vec![Extent::default(); columns],
        padding: (0..columns).map(|c| style.padding(c)).collect(),
        rows: Vec::new(),
        text: style.text,
        prose_min: PROSE_MIN_EM * style.text,
        tokens: vec![Vec::new(); columns],
        always: vec![0.0; columns],
    };
    let mut busy = vec![0_usize; columns];
    let rows = head
        .iter()
        .map(|r| (r, BOLD_FACTOR))
        .chain(body.iter().flat_map(|rows| rows.iter()).map(|r| (r, 1.0)));
    for (row, factor) in rows {
        let mut column = 0;
        let mut taken = vec![0_usize; columns];
        let mut cells = Vec::new();
        for cell in &row.cells {
            while column < columns && busy[column] > 0 {
                column += 1;
            }
            if column >= columns {
                break;
            }
            let span = usize::try_from(cell.col_span.max(1)).map_or(1, |s| s.min(columns - column));
            let rows_spanned = usize::try_from(cell.row_span.max(1)).unwrap_or(1);
            let text = measure_blocks(&cell.content, style.text);
            let padding: f64 = (column..column + span).map(|c| style.padding(c)).sum();
            #[allow(clippy::cast_precision_loss, reason = "a span is a handful of columns")]
            let share = span as f64;
            // A spanning cell asks each column for an equal part of its width.
            let need = Extent {
                min: (text.extent.min * factor + padding) / share,
                max: (text.extent.max * factor + padding) / share,
                keep: if span == 1 && is_short_token(&text.lines) {
                    text.extent.max * factor + padding
                } else {
                    0.0
                },
                keep2: 0.0,
            };
            for slot in &mut table.columns[column..column + span] {
                slot.grow(need);
            }
            if span == 1 && rows_spanned == 1 {
                let cell = Cell {
                    column,
                    lines: text
                        .lines
                        .iter()
                        .map(|line| {
                            atoms(line)
                                .into_iter()
                                .map(|a| Atom {
                                    text: a.text * factor,
                                    space: a.space * factor,
                                })
                                .collect()
                        })
                        .collect(),
                };
                if need.keep > 0.0 {
                    table.tokens[column].push(need.keep);
                    if text.lines[0].len() <= ALWAYS_TOKEN {
                        table.always[column] = table.always[column].max(need.keep);
                    }
                    let two = width_for(&cell, 2) + padding;
                    table.columns[column].keep2 =
                        table.columns[column].keep2.max(two.min(need.keep));
                }
                cells.push(cell);
            }
            for t in &mut taken[column..column + span] {
                *t = (*t).max(rows_spanned - 1);
            }
            column += span;
        }
        for (b, t) in busy.iter_mut().zip(taken) {
            *b = b.saturating_sub(1).max(t);
        }
        table.rows.push(cells);
    }
    for tokens in &mut table.tokens {
        tokens.sort_by(|a, b| b.total_cmp(a));
        tokens.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    }
    table
}

/// The widths of the text of a cell.
struct Measured {
    /// The longest unbreakable run and the longest line.
    extent: Extent,
    /// Every line with text.
    lines: Vec<Vec<(char, f64)>>,
}

fn measure_blocks(blocks: &[Block], size: f64) -> Measured {
    let mut text = Lines::new(size);
    text.blocks(blocks);
    let mut measured = Measured {
        extent: Extent::default(),
        lines: Vec::new(),
    };
    for line in &text.lines {
        let e = measure_line(line, MIN_RUN_EM * size);
        if e.max > 0.0 {
            measured.lines.push(line.clone());
        }
        measured.extent.grow(e);
    }
    measured
}

/// The text of a cell as lines of `(character, width in pt)`.
struct Lines {
    lines: Vec<Vec<(char, f64)>>,
    size: f64,
}

impl Lines {
    fn new(size: f64) -> Lines {
        Lines {
            lines: vec![Vec::new()],
            size,
        }
    }

    fn break_line(&mut self) {
        if self.lines.last().is_some_and(|l| !l.is_empty()) {
            self.lines.push(Vec::new());
        }
    }

    fn text(&mut self, text: &str, code: bool) {
        let size = if code {
            self.size * CODE_RATIO
        } else {
            self.size
        };
        for c in text.chars() {
            if c == '\n' {
                self.break_line();
            } else if let Some(line) = self.lines.last_mut() {
                line.push((c, glyph_width(c, size, code)));
            }
        }
    }

    fn blocks(&mut self, blocks: &[Block]) {
        for block in blocks {
            match block {
                Block::Plain(i) | Block::Para(i) => {
                    self.inlines(i);
                    self.break_line();
                }
                Block::LineBlock(lines) => {
                    for line in lines {
                        self.inlines(line);
                        self.break_line();
                    }
                }
                Block::CodeBlock(b) => {
                    self.text(&b.1, true);
                    self.break_line();
                }
                Block::BlockQuote(b) => self.blocks(b),
                Block::OrderedList(b) => {
                    for item in &b.1 {
                        self.blocks(item);
                    }
                }
                Block::BulletList(items) => {
                    for item in items {
                        self.blocks(item);
                    }
                }
                Block::DefinitionList(items) => {
                    for (term, definitions) in items {
                        self.inlines(term);
                        self.break_line();
                        for d in definitions {
                            self.blocks(d);
                        }
                    }
                }
                Block::Header(b) => {
                    self.inlines(&b.2);
                    self.break_line();
                }
                Block::Figure(b) => self.blocks(&b.2),
                Block::Div(b) => self.blocks(&b.1),
                Block::RawBlock(_) | Block::HorizontalRule | Block::Table(_) => {}
            }
        }
    }

    fn inlines(&mut self, inlines: &[Inline]) {
        for inline in inlines {
            match inline {
                Inline::Str(t) | Inline::Math(_, t) => self.text(t, false),
                Inline::Code(b) => self.text(&b.1, true),
                Inline::Space | Inline::SoftBreak => self.text(" ", false),
                Inline::LineBreak => self.break_line(),
                Inline::RawInline(b) => {
                    if b.1.trim_start().to_ascii_lowercase().starts_with("<br") {
                        self.break_line();
                    }
                }
                Inline::Emph(i)
                | Inline::Underline(i)
                | Inline::Strong(i)
                | Inline::Strikeout(i)
                | Inline::Superscript(i)
                | Inline::Subscript(i)
                | Inline::SmallCaps(i)
                | Inline::Quoted(_, i) => self.inlines(i),
                Inline::Cite(b) => self.inlines(&b.1),
                Inline::Link(b) => self.inlines(&b.1),
                Inline::Span(b) => self.inlines(&b.1),
                Inline::Image(_) | Inline::Note(_) => {}
            }
        }
    }
}

/// Full-width and wide characters: one em.
fn is_wide(c: char) -> bool {
    matches!(u32::from(c),
        0x1100..=0x115F
        | 0x2E80..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE6F
        | 0xFF01..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x1_F300..=0x1_FAFF
        | 0x2_0000..=0x3_FFFD)
}

/// The advance of the printable ASCII characters (U+0020 to U+007E) of Inter
/// Regular, in thousandths of an em, read from `themes/_shared/fonts/Inter/Inter-Regular.ttf`
/// with `ttf-parser`. Uppercase letters (0.65 em on average) and digits (0.59 em)
/// are wider than lowercase letters (0.54 em), so IDs such as `QA-NET-001` are
/// 0.59 em per character, not the 0.54 em of lowercase prose.
const INTER_ASCII: [u16; 95] = [
    281, 288, 466, 633, 642, 982, 644, 300, 365, 365, 501, 662, 288, 460, 288, 360, 631, 407, 610,
    618, 646, 593, 620, 566, 619, 620, 288, 302, 662, 662, 662, 511, 966, 690, 654, 730, 722, 601,
    590, 746, 743, 269, 571, 672, 565, 903, 753, 765, 639, 765, 644, 642, 646, 744, 690, 985, 682,
    679, 629, 365, 360, 365, 471, 456, 323, 562, 612, 571, 612, 583, 370, 613, 591, 242, 242, 549,
    242, 876, 591, 600, 612, 612, 376, 528, 327, 591, 562, 818, 546, 562, 552, 426, 333, 426, 662,
];
/// The advance of the monospaced face (Intel One Mono), in em.
const MONO_EM: f64 = 0.614;

/// The width of a character at `size`: CJK and full-width characters are 1 em,
/// half-width katakana 0.5 em, ASCII the advance of Inter (or of the monospaced
/// face for `code`), arrows and symbols 1 em, everything else 0.6 em.
fn glyph_width(c: char, size: f64, code: bool) -> f64 {
    let em = if is_wide(c) {
        1.0
    } else if ('\u{FF61}'..='\u{FF9F}').contains(&c) {
        0.5
    } else if code {
        MONO_EM
    } else if matches!(u32::from(c), 0x2190..=0x21FF | 0x25A0..=0x26FF) {
        // Arrows, geometric shapes and symbols are about 1 em wide in Inter and in the CJK
        // fallback alike (`→` 0.95 em, `↔` 1.34 em, `●` 0.91 em, `★` 1.05 em).
        1.0
    } else if c.is_whitespace() {
        0.28
    } else if let Some(&units) = (c as usize)
        .checked_sub(0x20)
        .and_then(|i| INTER_ASCII.get(i))
    {
        f64::from(units) / 1000.0
    } else {
        0.6
    };
    em * size
}

/// Full-width punctuation after which a line may break (and a run ends).
fn closes_run(c: char) -> bool {
    matches!(
        c,
        '、' | '。' | '，' | '．' | '！' | '？' | '：' | '；' | '）' | '」' | '』' | '】' | '〕'
    )
}

/// Full-width brackets before which a line may break (and a run ends).
fn opens_run(c: char) -> bool {
    matches!(c, '（' | '「' | '『' | '【' | '〔')
}

/// A short token is an ID or a code: one line of at most `SHORT_TOKEN`
/// characters, all ASCII, without a space (`QA-MESH-ROUTE-001`, `GW/SN`).
fn is_short_token(lines: &[Vec<(char, f64)>]) -> bool {
    matches!(lines, [line] if line.len() <= SHORT_TOKEN
        && line.iter().all(|(c, _)| c.is_ascii() && !c.is_whitespace()))
}

fn is_katakana(c: char) -> bool {
    matches!(c, '\u{30A1}'..='\u{30FA}' | '\u{30FC}')
}

/// Splits a line of text into the atoms Typst may break between, as the
/// template leaves them: after spaces, after `BREAK_AFTER` characters, between
/// Japanese characters (but not inside a katakana word of up to
/// `KATAKANA_WORD` characters, nor before closing punctuation, nor after an
/// opening bracket), between Japanese and other text, and inside a run of
/// `LONG_RUN` or more letters and digits.
fn atoms(line: &[(char, f64)]) -> Vec<Atom> {
    let mut atoms: Vec<Atom> = Vec::new();
    // The current atom may take more characters.
    let mut open = false;
    let (mut last_wide, mut glue) = (false, false);
    let mut katakana = 0_usize;
    // The length of the run of ASCII letters and digits each character is in.
    let mut runs = vec![0_usize; line.len()];
    let mut from = 0;
    for i in 0..=line.len() {
        if i == line.len() || !line[i].0.is_ascii_alphanumeric() {
            runs[from..i].fill(i - from);
            from = i + 1;
        }
    }
    for (&(c, w), run) in line.iter().zip(runs) {
        if c.is_whitespace() {
            if let Some(last) = atoms.last_mut() {
                last.space += w;
            }
            (open, glue, katakana) = (false, false, 0);
            continue;
        }
        let wide = is_wide(c);
        let join = open
            && if wide != last_wide {
                false
            } else if wide {
                glue || closes_run(c) || (is_katakana(c) && (1..KATAKANA_WORD).contains(&katakana))
            } else {
                run < LONG_RUN || !c.is_ascii_alphanumeric()
            };
        match atoms.last_mut() {
            Some(last) if join => last.text += w,
            _ => atoms.push(Atom {
                text: w,
                space: 0.0,
            }),
        }
        glue = opens_run(c);
        katakana = if is_katakana(c) {
            if join { katakana + 1 } else { 1 }
        } else {
            0
        };
        last_wide = wide;
        open = !BREAK_AFTER.contains(&c);
    }
    atoms
}

/// The narrowest the text may be set (`min`: its longest run, each run at most
/// `run_cap`) and its width on one line (`max`). Runs are separated by spaces,
/// the ASCII characters in `BREAK_AFTER`, full-width punctuation and the change
/// between Japanese and other text; other ASCII punctuation belongs to the run
/// around it.
fn measure_line(line: &[(char, f64)], run_cap: f64) -> Extent {
    let start = line.iter().position(|(c, _)| !c.is_whitespace());
    let end = line.iter().rposition(|(c, _)| !c.is_whitespace());
    let (Some(start), Some(end)) = (start, end) else {
        return Extent::default();
    };

    let mut extent = Extent::default();
    let mut run = 0.0;
    let mut wide_run = false;
    let end_run = |extent: &mut Extent, run: &mut f64| {
        extent.min = extent.min.max(run.min(run_cap));
        *run = 0.0;
    };
    for &(c, w) in &line[start..=end] {
        extent.max += w;
        if c.is_whitespace() {
            end_run(&mut extent, &mut run);
            continue;
        }
        if (!c.is_ascii_punctuation() && is_wide(c) != wide_run) || opens_run(c) {
            end_run(&mut extent, &mut run);
            wide_run = is_wide(c);
        }
        run += w;
        if closes_run(c) || BREAK_AFTER.contains(&c) {
            end_run(&mut extent, &mut run);
        }
    }
    end_run(&mut extent, &mut run);
    extent
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table of columns `(min, max)` with the given rows of `(column, line widths)`; no insets.
    fn table(columns: &[(f64, f64)], rows: &[&[(usize, &[f64])]]) -> Table {
        Table {
            columns: columns
                .iter()
                .map(|&(min, max)| Extent {
                    min,
                    max,
                    keep: 0.0,
                    keep2: 0.0,
                })
                .collect(),
            padding: vec![0.0; columns.len()],
            text: 10.0,
            prose_min: 0.0,
            tokens: vec![Vec::new(); columns.len()],
            always: vec![0.0; columns.len()],
            rows: rows
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|&(column, lines)| Cell {
                            column,
                            lines: lines.iter().map(|&width| text(width)).collect(),
                        })
                        .collect()
                })
                .collect(),
        }
    }

    /// A line of text `width` pt wide made of atoms of 5 pt, as a stand-in for
    /// words that may break anywhere.
    fn text(width: f64) -> Vec<Atom> {
        let mut atoms = Vec::new();
        let mut rest = width;
        while rest > 0.0 {
            atoms.push(Atom {
                text: rest.min(5.0),
                space: 0.0,
            });
            rest -= 5.0;
        }
        atoms
    }

    /// `n` identical rows.
    fn repeat<'a>(n: usize, row: &'a [(usize, &'a [f64])]) -> Vec<&'a [(usize, &'a [f64])]> {
        vec![row; n]
    }

    fn widths(fractions: &[f64], available: f64) -> Vec<f64> {
        fractions.iter().map(|f| f * available).collect()
    }

    /// 10 pt text: ASCII 6 pt, space 3 pt, wide 10 pt; a run counts for at most 60 pt.
    fn line(text: &str) -> Extent {
        let mut lines = Lines::new(10.0);
        lines.text(text, false);
        measure_line(&lines.lines[0], MIN_RUN_EM * 10.0)
    }

    #[test]
    fn a_table_that_fits_is_widened_in_proportion_to_its_max_widths() {
        let t = table(&[(10.0, 100.0), (20.0, 300.0)], &[]);
        for available in [440.0, 1000.0] {
            let f = allocate(&t, available).expect("always allocated");
            assert!(
                (f[0] - 0.25).abs() < 1e-3 && (f[1] - 0.75).abs() < 1e-3,
                "{f:?}"
            );
        }
        assert!(allocate(&t, 399.0).is_some());
    }

    #[test]
    fn a_table_within_five_percent_of_the_width_is_allocated_for_overflow() {
        // 400 pt of text in 410 pt: it would fit, but not by the margin; the widths
        // stay at least the min and keep their sum.
        let t = table(&[(10.0, 100.0), (20.0, 300.0)], &[]);
        let f = allocate(&t, 410.0).expect("allocated");
        assert!((f.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        assert!(f[1] * 410.0 >= 300.0 - 1.0, "{f:?}");
    }

    #[test]
    fn a_table_without_text_is_not_allocated() {
        assert_eq!(
            allocate(&table(&[(0.0, 0.0), (0.0, 0.0)], &[]), 400.0),
            None
        );
        assert_eq!(allocate(&table(&[], &[]), 400.0), None);
    }

    #[test]
    fn without_cells_the_spare_width_is_shared_in_proportion_to_max_minus_width() {
        // min 20 + 40, spare 140: the first column lacks 80, the second 160.
        let t = table(&[(20.0, 100.0), (40.0, 200.0)], &[]);
        let f = allocate(&t, 200.0).expect("overflows");
        let first = (20.0 + 140.0 * 80.0 / 240.0) / 200.0;
        assert!((f[0] - first).abs() < 1e-3, "{f:?}");
        assert!((f.iter().sum::<f64>() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn a_column_of_short_codes_stays_narrow_and_prose_gets_the_width() {
        // ID, prose, prose, priority on 400 pt; the prose is a few hundred pt per row.
        let row: &[(usize, &[f64])] = &[(0, &[60.0]), (1, &[500.0]), (2, &[700.0]), (3, &[16.0])];
        let t = table(
            &[(20.0, 60.0), (30.0, 500.0), (30.0, 700.0), (16.0, 16.0)],
            &repeat(30, row),
        );
        let w = widths(&allocate(&t, 400.0).expect("overflows"), 400.0);
        assert!((w[3] - 16.0).abs() < 0.1, "{w:?}");
        assert!(w[0] < 60.0 && w[0] >= 20.0, "{w:?}");
        assert!(w[1] > 3.0 * w[0] && w[2] > w[1], "{w:?}");
    }

    #[test]
    fn a_short_column_is_widened_while_it_makes_short_rows_taller() {
        // Half of the rows have short prose: an ID that wraps into three lines
        // makes each of them three lines tall, so the ID keeps its whole width.
        let short: &[(usize, &[f64])] = &[(0, &[66.0]), (1, &[100.0])];
        let long: &[(usize, &[f64])] = &[(0, &[66.0]), (1, &[300.0])];
        let mut rows = repeat(10, short);
        rows.extend(repeat(10, long));
        let t = table(&[(24.0, 66.0), (30.0, 300.0)], &rows);
        let w = widths(&allocate(&t, 250.0).expect("overflows"), 250.0);
        assert!(w[0] >= 66.0 / FILL - 0.5, "{w:?}");
    }

    #[test]
    fn a_tall_row_costs_nothing_to_wrap_a_short_cell() {
        // Every row is tall because of the prose, so a narrow ID costs no height
        // and the width goes to the prose.
        let row: &[(usize, &[f64])] = &[(0, &[66.0]), (1, &[900.0])];
        let t = table(&[(24.0, 66.0), (30.0, 900.0)], &repeat(20, row));
        let w = widths(&allocate(&t, 330.0).expect("overflows"), 330.0);
        assert!(w[0] < 40.0 && w[1] > 280.0, "{w:?}");
    }

    /// A table whose first column holds IDs of `keep` pt and whose prose column is tall.
    fn id_table(keep: f64, prose_min: f64) -> Table {
        let row: &[(usize, &[f64])] = &[(0, &[keep]), (1, &[900.0])];
        let mut t = table(&[(24.0, 90.0), (30.0, 900.0)], &repeat(20, row));
        t.columns[0].keep = keep;
        t.prose_min = prose_min;
        t
    }

    #[test]
    fn a_short_token_stays_whole_even_when_every_row_is_tall() {
        // Without `keep` the ID wraps (see `a_tall_row_costs_nothing_to_wrap_a_short_cell`).
        let w = widths(
            &allocate(&id_table(80.0, 100.0), 330.0).expect("overflows"),
            330.0,
        );
        assert!(w[0] >= 80.0 - 0.1, "{w:?}");
        assert!(w[1] > 200.0, "{w:?}");
    }

    #[test]
    fn short_tokens_are_given_up_when_the_prose_would_get_too_little() {
        // 330 pt: the token takes 280 pt, the prose column would be left with 50 pt.
        let w = widths(
            &allocate(&id_table(280.0, 100.0), 330.0).expect("overflows"),
            330.0,
        );
        assert!(w[0] < 100.0 && w[1] > 200.0, "{w:?}");
    }

    #[test]
    fn a_short_token_is_cut_to_two_lines_never_more() {
        // The prose cannot get its 100 pt even with the token on two lines.
        let mut t = id_table(280.0, 100.0);
        t.columns[0].max = 300.0;
        t.columns[0].keep2 = 150.0;
        t.columns[1].min = 140.0;
        let w = widths(&allocate(&t, 330.0).expect("overflows"), 330.0);
        assert!(w[0] >= 150.0 - 0.1, "{w:?}");
    }

    #[test]
    fn only_the_longest_tokens_wrap_when_the_prose_needs_room() {
        // IDs of 60 pt, a few of 150 pt that wrap to two lines at 50 pt. The prose
        // needs 150 pt of 330: the column gives up the long ones, not the 60 pt ones.
        let row: &[(usize, &[f64])] = &[(0, &[60.0]), (1, &[900.0])];
        let mut t = table(&[(24.0, 150.0), (30.0, 900.0)], &repeat(20, row));
        t.columns[0].keep = 150.0;
        t.columns[0].keep2 = 50.0;
        t.tokens[0] = vec![150.0, 60.0];
        t.prose_min = 200.0;
        let w = widths(&allocate(&t, 330.0).expect("overflows"), 330.0);
        assert!(w[0] >= 60.0 - 0.1 && w[0] < 100.0, "{w:?}");
    }

    #[test]
    fn an_id_of_twelve_characters_or_fewer_is_never_wrapped() {
        // The prose cannot get its 200 pt unless the 150 pt IDs are given up, but
        // the 60 pt ones (12 characters or fewer) stay whole.
        let row: &[(usize, &[f64])] = &[(0, &[60.0]), (1, &[900.0])];
        let mut t = table(&[(24.0, 150.0), (30.0, 900.0)], &repeat(20, row));
        t.columns[0].keep = 150.0;
        t.columns[0].keep2 = 40.0;
        t.tokens[0] = vec![150.0, 60.0];
        t.always[0] = 60.0;
        t.prose_min = 300.0;
        let w = widths(&allocate(&t, 330.0).expect("overflows"), 330.0);
        assert!(w[0] >= 60.0 - 0.1, "{w:?}");
    }

    #[test]
    fn short_tokens_are_judged_by_text_and_length() {
        let lines = |text: &str| {
            let mut l = Lines::new(10.0);
            l.text(text, false);
            l.lines
        };
        assert!(is_short_token(&lines("QA-MESH-ROUTE-001")));
        assert!(is_short_token(&lines("GW/SN")));
        assert!(!is_short_token(&lines("two words")));
        assert!(!is_short_token(&lines("日本語")));
        assert!(!is_short_token(&lines(&"a".repeat(25))));
        assert!(!is_short_token(&lines("a\nb")));
    }

    #[test]
    fn no_column_is_narrower_than_its_min() {
        let row: &[(usize, &[f64])] = &[(0, &[400.0]), (1, &[400.0]), (2, &[600.0])];
        let t = table(
            &[(50.0, 400.0), (20.0, 400.0), (35.0, 600.0)],
            &repeat(5, row),
        );
        let w = widths(&allocate(&t, 300.0).expect("overflows"), 300.0);
        for (width, column) in w.iter().zip(&t.columns) {
            assert!(*width >= column.min - 0.05, "{w:?}");
        }
    }

    #[test]
    fn when_the_minimums_overflow_the_proportions_of_the_minimums_are_kept() {
        let t = table(&[(300.0, 500.0), (100.0, 500.0)], &[]);
        let f = allocate(&t, 200.0).expect("overflows");
        assert!(
            (f[0] - 0.75).abs() < 1e-3 && (f[1] - 0.25).abs() < 1e-3,
            "{f:?}"
        );
    }

    #[test]
    fn rounding_keeps_the_sum_exactly_one() {
        let t = table(&[(1.0, 100.0); 3], &[]);
        let f = allocate(&t, 150.0).expect("overflows");
        let steps: i64 = f.iter().map(|x| (x * 10_000.0).round() as i64).sum();
        assert_eq!(steps, 10_000);
    }

    /// The width of `text` at 10 pt, from the glyph model.
    fn adv(text: &str) -> f64 {
        text.chars().map(|c| glyph_width(c, 10.0, false)).sum()
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn min_is_the_longest_run_between_break_opportunities() {
        let e = line("ab cde");
        assert!(close(e.min, adv("cde")) && close(e.max, adv("ab cde")));
        // A break may follow `/ _ = . -`.
        assert!(close(line("ab/cd_ef-g").min, adv("cd_")));
        assert!(close(line("QA-MESH-001").min, adv("MESH-")));
        // Other ASCII punctuation stays inside the run.
        assert!(close(line("(ab,cd)").min, adv("(ab,cd)")));
        // A run of Japanese ends at full-width punctuation or other text.
        assert_eq!(line("日本語").min, 30.0);
        assert_eq!(line("日本語、日本").min, 40.0);
        assert_eq!(line("日本語").max, 30.0);
        assert!(close(line("の12345と").min, adv("12345")));
        assert!(close(line("の12345と").max, 20.0 + adv("12345")));
        // A Japanese word either side of a `/` is split there.
        assert!(close(line("単体/ターゲット").min, 50.0));
    }

    #[test]
    fn a_long_run_counts_for_at_most_the_cap() {
        assert!(close(line(&"a".repeat(10)).min, adv(&"a".repeat(10))));
        assert!(close(line(&"a".repeat(12)).min, 60.0));
        assert_eq!(line(&"あ".repeat(20)).min, 60.0);
        assert_eq!(line(&"あ".repeat(20)).max, 200.0);
    }

    #[test]
    fn glyph_widths_follow_inter() {
        // `QA-NET-001` is 6.04 em in Inter Regular (measured with ttf-parser).
        assert!((adv("QA-NET-001") / 10.0 - 6.044).abs() < 0.005);
        // Uppercase and digits are wider than lowercase.
        assert!(adv("ABCDEFGHIJ") > 1.2 * adv("abcdefghij"));
        assert!((glyph_width('a', 10.0, true) - 6.14).abs() < 1e-9);
        // `Node → Gateway`: the arrow is not the 0.6 em of an unknown character.
        assert!(close(glyph_width('→', 10.0, false), 10.0));
    }

    /// The atoms of `text` at 10 pt, as `text/space` in pt.
    fn atoms_of(text: &str) -> Vec<(f64, f64)> {
        let mut lines = Lines::new(10.0);
        lines.text(text, false);
        atoms(&lines.lines[0])
            .iter()
            .map(|a| (a.text, a.space))
            .collect()
    }

    fn atom_widths(text: &str) -> Vec<f64> {
        atoms_of(text).iter().map(|a| a.0).collect()
    }

    #[test]
    fn atoms_break_where_typst_may_break() {
        // Spaces, and after `/ _ = . -`.
        let spaced = atoms_of("ab cd");
        assert_eq!(spaced.len(), 2);
        assert!(close(spaced[0].0, adv("ab")) && close(spaced[0].1, adv(" ")));
        assert_eq!(atom_widths("QA-MESH-001").len(), 3);
        // Between Japanese characters, not inside a katakana word.
        assert_eq!(atom_widths("単体"), [10.0, 10.0]);
        assert_eq!(atom_widths("ターゲット"), [50.0]);
        assert_eq!(atom_widths("ターゲットサーバ"), [60.0, 20.0]);
        // Not before closing punctuation, not after an opening bracket.
        assert_eq!(atom_widths("あ、い"), [20.0, 10.0]);
        assert_eq!(atom_widths("あ（い"), [10.0, 20.0]);
        // Between Japanese and other text, and inside a long run of letters and digits.
        assert_eq!(atom_widths("の12と").len(), 3);
        assert_eq!(atom_widths(&"a".repeat(19)).len(), 1);
        assert_eq!(atom_widths(&"a".repeat(22)).len(), 22);
    }

    #[test]
    fn a_cell_wraps_greedily_by_atoms() {
        let cell = |text: &str| {
            let mut lines = Lines::new(10.0);
            lines.text(text, false);
            Cell {
                column: 0,
                lines: vec![atoms(&lines.lines[0])],
            }
        };
        // `REQ-` and `LINK-` do not fit in a line together at 60 pt, and `LINK-001` does not at 32 pt.
        let id = cell("REQ-LINK-001");
        assert_eq!(id.height(100.0), 1);
        assert_eq!(id.height(60.0), 2);
        assert_eq!(id.height(32.0), 3);
        // The width at which it takes two lines.
        let w = width_for(&id, 2);
        assert!((id.height(w) == 2) && id.height(w - 1.0) == 3, "{w}");
    }

    #[test]
    fn surrounding_spaces_do_not_count() {
        assert!(close(line("  ab  ").max, adv("ab")));
    }

    #[test]
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "small counts and fractions"
    )]
    fn rounding_spreads_the_residual_without_a_negative_column() {
        // 155 equal fractions round to 65 units each; the sum is 75 over STEPS.
        let n = 155;
        let fractions = vec![1.0 / n as f64; n];
        let rounded = round_to_steps(&fractions);
        assert!(rounded.iter().all(|f| *f >= 0.0), "{rounded:?}");
        let units: Vec<i64> = rounded
            .iter()
            .map(|f| (f * STEPS as f64).round() as i64)
            .collect();
        assert_eq!(units.iter().sum::<i64>(), STEPS);
        // One unit apart at most: the residual is spread, not put on one column.
        let (low, high) = (units.iter().min().unwrap(), units.iter().max().unwrap());
        assert!(high - low <= 1, "{units:?}");
    }
}
