//! Transform 4: `pdf-table` directives and table classes.

use std::sync::LazyLock;

use puzzle_diag::codes;
use regex::Regex;
use weavon_ast::walk::query_inlines;
use weavon_ast::{Block, Cell, ColWidth, Inline, Row, Table};
use weavon_core::shared::stringify_blocks;

use super::{Ctx, classes, table_width};
use crate::document::{Break, Format};
use crate::emit::{self, raw_block};

static DIRECTIVE: LazyLock<Regex> =
    LazyLock::new(|| crate::static_regex(r"(?is)^<!--\s*pdf-table\s*:\s*([^>]+?)\s*-->$"));

/// What a `<!-- pdf-table: ... -->` comment asks for.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the flags are independent switches parsed one-to-one from the source; a state enum would not model them"
)]
pub(super) struct Directive {
    compact: bool,
    allow_break: bool,
    keep_together: bool,
    landscape: bool,
}

impl Directive {
    /// Combines two directives above one table: a name written in either applies.
    pub(super) fn merge(self, other: Directive) -> Directive {
        Directive {
            compact: self.compact || other.compact,
            allow_break: self.allow_break || other.allow_break,
            keep_together: self.keep_together || other.keep_together,
            landscape: self.landscape || other.landscape,
        }
    }
}

/// What the shape of a table says.
struct Shape {
    wide: bool,
    long: bool,
}

fn has_line_break(cell: &Cell) -> bool {
    let mut found = false;
    query_inlines(&cell.content, |i| {
        found |= match i {
            Inline::LineBreak => true,
            Inline::RawInline(raw) => raw.1.trim_start().to_ascii_lowercase().starts_with("<br"),
            _ => false,
        };
    });
    found
}

impl Ctx<'_> {
    /// Reads a directive comment. `None` when the text is not one.
    pub(super) fn table_directive(&mut self, text: &str) -> Option<Directive> {
        let c = DIRECTIVE.captures(text)?;
        // Disabled: the comment is ignored, so its names are not even validated.
        if !self.opts.tables.directives {
            return Some(Directive::default());
        }
        let mut d = Directive::default();
        for name in c[1].split(',').map(str::trim).filter(|n| !n.is_empty()) {
            match name {
                "compact" => d.compact = true,
                "allow-break" => d.allow_break = true,
                "keep-together" => d.keep_together = true,
                "landscape" => d.landscape = true,
                other => self.report(
                    codes::E_DOC_PARSE,
                    format!("unsupported pdf-table directive: {other}"),
                    // The whole comment, not `pdf-table`: the locator takes its first line, so a
                    // stacked run reports the line that names the bad directive.
                    Some(text),
                ),
            }
        }
        Some(d)
    }

    fn shape(&self, t: &Table) -> Shape {
        let t_opts = &self.opts.tables;
        let header = t
            .head
            .rows
            .last()
            .or_else(|| t.bodies.first().and_then(|b| b.body.first()));
        let columns = header.map_or(t.col_specs.len(), |r| r.cells.len());

        let mut longest = 0;
        let mut multiline = 0;
        for body in &t.bodies {
            for cell in body.body.iter().flat_map(|r| &r.cells) {
                let text = stringify_blocks(&cell.content);
                let chars = text
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .chars()
                    .count();
                longest = longest.max(chars);
                if has_line_break(cell) {
                    multiline += 1;
                }
            }
        }
        Shape {
            wide: columns >= t_opts.wide_columns as usize,
            long: longest >= t_opts.long_cell as usize
                || multiline >= t_opts.multiline_cell as usize,
        }
    }

    /// Classifies a table, transforms its cells and wraps it for the output format.
    pub(super) fn table(&mut self, mut t: Table, directive: Option<Directive>) -> Vec<Block> {
        let d = directive.unwrap_or_default();
        let shape = self.shape(&t);
        // 3.1.1 adds both classes and its CSS lets `table-keep-together` win, so a
        // `keep-together` beats an `allow-break`; `allow-break` only overrides the default.
        let keep =
            d.keep_together || (self.opts.tables.default_break == Break::Keep && !d.allow_break);
        let compact = d.compact || shape.wide;

        self.table_cells(&mut t.head.rows);
        for body in &mut t.bodies {
            self.table_cells(&mut body.head);
            self.table_cells(&mut body.body);
        }
        self.table_cells(&mut t.foot.rows);

        match self.fmt {
            Format::Typst => {
                self.fit_columns(&mut t, compact, d.landscape);
                t.attr.classes.push("typst:no-figure".into());
                let inner = self.write_fragment(vec![Block::Table(Box::new(t))]);
                vec![raw_block(
                    Format::Typst,
                    emit::typst::table_block(compact, keep, d.landscape, &inner),
                )]
            }
            Format::Html => {
                let mut names = Vec::new();
                if shape.wide {
                    names.push("table-wide");
                }
                if shape.long {
                    names.push("table-long");
                }
                names.push(if keep {
                    "table-keep-together"
                } else {
                    "table-allow-break"
                });
                if d.compact {
                    names.push("table-compact");
                }
                if d.landscape {
                    names.push("table-landscape");
                }
                t.attr.classes.extend(names.iter().map(|n| (*n).into()));
                let mut wrapper = vec!["table-wrapper"];
                wrapper.extend(names);
                vec![Block::div(
                    classes(&wrapper),
                    vec![Block::Table(Box::new(t))],
                )]
            }
        }
    }

    fn table_cells(&mut self, rows: &mut [Row]) {
        for cell in rows.iter_mut().flat_map(|r| &mut r.cells) {
            let content = std::mem::take(&mut cell.content);
            cell.content = self.blocks(content, false);
        }
    }

    /// Sizes the columns like CSS automatic table layout (see `table_width`).
    /// Every table gets the width of the text area, so the rule under it matches.
    fn fit_columns(&self, t: &mut Table, compact: bool, landscape: bool) {
        let columns = t.col_specs.len();
        let mut body: Vec<&[Row]> = Vec::new();
        for b in &t.bodies {
            body.push(&b.head);
            body.push(&b.body);
        }
        body.push(&t.foot.rows);
        let style = table_width::Style::new(compact);
        let measured = table_width::analyze(&t.head.rows, &body, columns, style);
        let page = &self.opts.page;
        let width_mm = if landscape {
            page.landscape_width_mm
        } else {
            page.body_width_mm
        };
        if let Some(fractions) = table_width::allocate(&measured, table_width::mm_to_pt(width_mm)) {
            for (spec, fraction) in t.col_specs.iter_mut().zip(fractions) {
                spec.width = ColWidth::ColWidth(fraction);
            }
        }
    }
}
