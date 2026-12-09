// Ported from Wireglyph (not publicly available) src/layout/dipsw.ts (MIT, Copyright (c) sotola122)
//
//! Layout of a DIP switch table: a grid of cells on the 1200 unit wide page.
//!
//! The header has one column per switch, in two tiers (the switch label and
//! the bit number), and a Setting, a Value and, when some row has a note, a
//! Note column that span both tiers. Each setting is one row with a cell per
//! switch.

use crate::codes;
use crate::diagnostics::WireglyphError;
use crate::layout::breaks::fit_text;
use crate::layout::text::{measure_text_width, packet_text_block_height};
use crate::layout::theme::ResolvedPacketTheme;
use crate::layout::tokens::{MARGIN_X, WIDTH};
use crate::parser::dipsw::{DipswCellState, DipswParseResult};
use puzzle_dsl_core::js_round;

/// Blank margin above the table and under the last row.
pub const MARGIN_Y: f64 = 20.0;
pub const PAD_X: f64 = 10.0;
pub const PAD_Y: f64 = 7.0;
/// Line advance as a multiple of the cell's font size.
pub const LINE_HEIGHT: f64 = 1.3;
/// Slack for the content box of a cell sized from `measure + 2 * PAD_X`:
/// subtracting the padding back can land a few ULPs under the measurement,
/// and the fit would then split text that was measured to fit on one line.
const FIT_SLACK: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DipswCellKind {
    ColumnHeader,
    SwitchLabel,
    Bit,
    Label,
    State,
    Value,
    Note,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DipswCellLayout {
    pub kind: DipswCellKind,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Empty when the cell draws no text.
    pub lines: Vec<String>,
    pub font_size: f64,
    pub state: Option<DipswCellState>,
    pub switch_label: Option<String>,
    pub pattern: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DipswLayout {
    pub cells: Vec<DipswCellLayout>,
    pub height: f64,
}

/// The text a cell shows for a switch state.
pub fn state_text(state: DipswCellState) -> &'static str {
    match state {
        DipswCellState::On => "ON",
        DipswCellState::Off => "OFF",
        DipswCellState::Any => "\u{2014}",
    }
}

fn round2(value: f64) -> f64 {
    js_round(value * 100.0) / 100.0
}

/// A cell before its tier or row height is known; `needed` is the height its
/// text asks for.
struct Pending {
    cell: DipswCellLayout,
    needed: f64,
}

#[derive(Default)]
struct Extra {
    state: Option<DipswCellState>,
    switch_label: Option<String>,
    pattern: Option<String>,
}

/// `layoutDipsw`.
pub fn layout_dipsw(
    parsed: &DipswParseResult,
    theme: &ResolvedPacketTheme,
) -> Result<DipswLayout, WireglyphError> {
    let f = theme.fonts.detail_body;
    let one_line = packet_text_block_height(&[String::new()], f, f * LINE_HEIGHT) + 2.0 * PAD_Y;
    let width = parsed.width;
    let columns = &parsed.columns;
    let x0 = MARGIN_X;
    let inner = WIDTH - 2.0 * MARGIN_X;
    let right = x0 + inner;

    let rows = &parsed.rows;
    let has_notes = rows.iter().any(|row| row.note.is_some());
    let widest = |texts: &mut dyn Iterator<Item = f64>| texts.fold(0.0, f64::max);
    let min_switch_w = widest(
        &mut std::iter::once(measure_text_width("OFF", f))
            .chain(
                parsed
                    .switch_labels
                    .iter()
                    .map(|label| measure_text_width(label, f)),
            )
            .chain(std::iter::once(measure_text_width(
                &format!("b{}", width - 1),
                f,
            ))),
    ) + 2.0 * PAD_X;
    let value_w = widest(
        &mut std::iter::once(measure_text_width(&columns[1], f))
            .chain(rows.iter().map(|row| measure_text_width(&row.pattern, f))),
    ) + 2.0 * PAD_X;
    let columns_count = f64::from(width);
    // Round only the preferred width: rounding `min_switch_w` down would put
    // the widest switch label a fraction of a unit over its cell and split it.
    let switch_w = min_switch_w.max(round2(
        96.0_f64.min((inner - value_w - if has_notes { 520.0 } else { 300.0 }) / columns_count),
    ));
    let remaining = inner - columns_count * switch_w - value_w;
    if remaining < 6.0 * f * if has_notes { 2.0 } else { 1.0 } {
        return Err(WireglyphError::coded(
            codes::WG_E_DIPSW_TOO_WIDE,
            "switch columns leave no room for labels; reduce width or font size",
            None,
        ));
    }
    let label_w = if has_notes {
        round2(remaining * 0.45)
    } else {
        remaining
    };
    let switch_x = |column: u32| x0 + label_w + f64::from(column) * switch_w;
    let value_x = switch_x(width);
    // The value column is sized to its widest pattern. With no note column it
    // also takes whatever is left, so it ends exactly at `right`; deriving that
    // width from `right - value_x` can land a few ULPs short of `value_w`, which
    // would split a pattern that was measured to fit, so never go below the
    // measured width.
    let value_cell_w = if has_notes {
        value_w
    } else {
        value_w.max(right - value_x)
    };
    let note_x = value_x + value_cell_w;
    let note_w = right - note_x;

    let cell = |kind: DipswCellKind,
                x: f64,
                cell_width: f64,
                body: Option<&str>,
                extra: Extra|
     -> Result<Pending, WireglyphError> {
        let (lines, font_size, needed) = match body {
            None => (Vec::new(), f, one_line),
            Some(body) => {
                let fit = fit_text(
                    body,
                    cell_width - 2.0 * PAD_X + FIT_SLACK,
                    f,
                    theme.min_font_floor,
                )?;
                let needed = packet_text_block_height(
                    &fit.lines,
                    fit.font_size,
                    fit.font_size * LINE_HEIGHT,
                ) + 2.0 * PAD_Y;
                (fit.lines, fit.font_size, needed)
            }
        };
        Ok(Pending {
            cell: DipswCellLayout {
                kind,
                x,
                y: 0.0,
                width: cell_width,
                height: 0.0,
                lines,
                font_size,
                state: extra.state,
                switch_label: extra.switch_label,
                pattern: extra.pattern,
            },
            needed,
        })
    };
    let tier_height = |pending: &[Pending]| pending.iter().fold(one_line, |h, p| h.max(p.needed));
    let place = |pending: Vec<Pending>, y: f64, height: f64| -> Vec<DipswCellLayout> {
        pending
            .into_iter()
            .map(|p| DipswCellLayout {
                y,
                height,
                ..p.cell
            })
            .collect()
    };

    // The SVG is the table alone: it starts at the top margin and ends one
    // bottom margin under the last row.
    let mut cells: Vec<DipswCellLayout> = Vec::new();
    let header_top = MARGIN_Y;

    // Header tiers over the switch columns: switch labels, bit numbers.
    let mut tiers: Vec<Vec<Pending>> = vec![Vec::new(), Vec::new()];
    for (i, label) in (0..width).zip(&parsed.switch_labels) {
        tiers[0].push(cell(
            DipswCellKind::SwitchLabel,
            switch_x(i),
            switch_w,
            Some(label),
            Extra::default(),
        )?);
        tiers[1].push(cell(
            DipswCellKind::Bit,
            switch_x(i),
            switch_w,
            Some(&format!("b{}", width - 1 - i)),
            Extra::default(),
        )?);
    }
    let mut headers = vec![
        cell(
            DipswCellKind::ColumnHeader,
            x0,
            label_w,
            Some(&columns[0]),
            Extra::default(),
        )?,
        cell(
            DipswCellKind::ColumnHeader,
            value_x,
            value_cell_w,
            Some(&columns[1]),
            Extra::default(),
        )?,
    ];
    if has_notes {
        headers.push(cell(
            DipswCellKind::ColumnHeader,
            note_x,
            note_w,
            Some(&columns[2]),
            Extra::default(),
        )?);
    }
    let mut heights: Vec<f64> = tiers.iter().map(|tier| tier_height(tier)).collect();
    // Column headers span every tier; a taller header stretches the last tier.
    let spanned: f64 = heights.iter().sum();
    let header_h = spanned.max(tier_height(&headers));
    if let Some(last) = heights.last_mut() {
        *last += header_h - spanned;
    }
    let mut y = header_top;
    for (tier, height) in tiers.into_iter().zip(heights) {
        cells.extend(place(tier, y, height));
        y += height;
    }
    cells.extend(place(headers, header_top, header_h));

    for row in &parsed.rows {
        let mut pending = vec![cell(
            DipswCellKind::Label,
            x0,
            label_w,
            Some(&row.label),
            Extra {
                pattern: Some(row.pattern.clone()),
                ..Extra::default()
            },
        )?];
        for (i, (state, switch_label)) in
            (0..width).zip(row.cells.iter().zip(&parsed.switch_labels))
        {
            pending.push(cell(
                DipswCellKind::State,
                switch_x(i),
                switch_w,
                Some(state_text(*state)),
                Extra {
                    state: Some(*state),
                    switch_label: Some(switch_label.clone()),
                    ..Extra::default()
                },
            )?);
        }
        pending.push(cell(
            DipswCellKind::Value,
            value_x,
            value_cell_w,
            Some(&row.pattern),
            Extra::default(),
        )?);
        if has_notes {
            pending.push(cell(
                DipswCellKind::Note,
                note_x,
                note_w,
                row.note.as_deref(),
                Extra::default(),
            )?);
        }
        let height = tier_height(&pending);
        cells.extend(place(pending, y, height));
        y += height;
    }

    Ok(DipswLayout {
        cells,
        height: y + MARGIN_Y,
    })
}
