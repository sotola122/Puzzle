//! The quality table of a suite: axes × areas, one mark per cell, filled by
//! the items that name the axis in `quality`.
//!
//! Entry point: [`check`]. Input: the suite's concatenated `quality` blocks
//! ([`Table`], `None` when no file of the suite has `quality`), its areas in
//! order, and one [`QualityItem`] per source item (a matrix item's rows share
//! area, retirement and `quality`, so they count as one). Output: findings
//! (`E_MODEL_TEST_QUALITY` errors and `W_MODEL_TEST_QUALITY_GAP` warnings).
//!
//! A mark with `none: true` is the "not considered" kind; a cell without an
//! entry has the first such mark (or, with none defined, behaves as not
//! considered). A considered cell without items is a gap warning; an item that
//! fills a not-considered cell is an error.

use std::collections::HashMap;

use puzzle_diag::codes::{E_MODEL_TEST_QUALITY, W_MODEL_TEST_QUALITY_GAP};

use super::types::{Area, Axis, Characteristic, Finding, Mark, escape_token};

/// An entry of a concatenated list with its place: file index and JSON
/// Pointer of the entry (`/quality/axes/2`).
#[derive(Debug)]
pub(crate) struct At<'a, T> {
    pub file: usize,
    pub pointer: &'a str,
    pub value: &'a T,
}

impl<T> Clone for At<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for At<'_, T> {}

/// The `quality` blocks of a suite, concatenated in load order.
#[derive(Debug, Clone)]
pub(crate) struct Table<'a> {
    pub marks: Vec<At<'a, Mark>>,
    pub axes: Vec<At<'a, Axis>>,
    pub characteristics: Vec<At<'a, Characteristic>>,
    /// Where a missing-axis error goes: the first `quality/characteristics`
    /// key, else the first `quality` key.
    pub anchor: (usize, &'a str),
}

/// One source item of the suite.
#[derive(Debug, Clone, Copy)]
pub(crate) struct QualityItem<'a> {
    pub file: usize,
    /// The item mapping (`/items/4`).
    pub pointer: &'a str,
    /// The resolved area when it is an area of the suite.
    pub area: Option<&'a str>,
    pub retired: bool,
    pub quality: Option<&'a [String]>,
}

/// The characteristic accepted for an axis and its valid cells (area id →
/// mark).
type Accepted<'a> = Option<(At<'a, Characteristic>, HashMap<&'a str, &'a Mark>)>;

/// The quality findings of one suite (module docs). `axes` of `table` are
/// also the vocabulary for the unknown-axis check, which runs even without a
/// table.
pub(crate) fn check(
    table: Option<&Table<'_>>,
    areas: &[Area],
    items: &[QualityItem<'_>],
) -> Vec<Finding> {
    let mut findings = Vec::new();
    let axes: &[At<'_, Axis>] = match table {
        Some(table) => &table.axes,
        None => &[],
    };
    let axis_index = |id: &str| axes.iter().position(|a| a.value.id == id);

    // Unknown axis on items, retired included; once per source item.
    for item in items {
        for (index, axis) in item.quality.iter().copied().flatten().enumerate() {
            if axis_index(axis).is_none() {
                findings.push(Finding::error(
                    E_MODEL_TEST_QUALITY,
                    item.file,
                    format!("{}/quality/{index}", item.pointer),
                    format!("`{axis}` is not a quality axis of the suite"),
                ));
            }
        }
    }
    let Some(table) = table else {
        return findings;
    };

    // Vocabulary duplicates (an addition to the reference rules).
    for (index, axis) in table.axes.iter().enumerate() {
        if let Some(first) = table.axes[..index]
            .iter()
            .find(|a| a.value.id == axis.value.id)
        {
            findings.push(
                Finding::error(
                    E_MODEL_TEST_QUALITY,
                    axis.file,
                    format!("{}/id", axis.pointer),
                    format!("quality axis `{}` is defined twice", axis.value.id),
                )
                .with_related(first.file, format!("{}/id", first.pointer)),
            );
        }
    }
    for (index, mark) in table.marks.iter().enumerate() {
        if let Some(first) = table.marks[..index]
            .iter()
            .find(|m| m.value.id == mark.value.id)
        {
            findings.push(
                Finding::error(
                    E_MODEL_TEST_QUALITY,
                    mark.file,
                    format!("{}/id", mark.pointer),
                    format!("quality mark `{}` is defined twice", mark.value.id),
                )
                .with_related(first.file, format!("{}/id", first.pointer)),
            );
        }
    }
    let mark_of = |id: &str| table.marks.iter().find(|m| m.value.id == id);
    let default_mark = table.marks.iter().find(|m| m.value.none);
    let allowed: Vec<&str> = table.marks.iter().map(|m| m.value.id.as_str()).collect();
    let area_known = |id: &str| areas.iter().any(|a| a.id == id);

    // Definitions: accepted characteristic per axis, with its valid marks.
    let mut accepted: Vec<Accepted<'_>> = vec![None; axes.len()];
    for characteristic in &table.characteristics {
        let value = characteristic.value;
        let id_pointer = format!("{}/id", characteristic.pointer);
        let Some(axis) = axis_index(&value.id) else {
            findings.push(Finding::error(
                E_MODEL_TEST_QUALITY,
                characteristic.file,
                id_pointer,
                format!("`{}` is not a quality axis of the suite", value.id),
            ));
            continue;
        };
        if let Some((first, _)) = &accepted[axis] {
            findings.push(
                Finding::error(
                    E_MODEL_TEST_QUALITY,
                    characteristic.file,
                    id_pointer,
                    format!("characteristic `{}` is defined twice", value.id),
                )
                .with_related(first.file, format!("{}/id", first.pointer)),
            );
            continue;
        }
        if value.check.trim().is_empty() {
            findings.push(Finding::error(
                E_MODEL_TEST_QUALITY,
                characteristic.file,
                format!("{}/check", characteristic.pointer),
                format!("characteristic `{}` has an empty `check`", value.id),
            ));
        }
        let mut cells = HashMap::new();
        for (area, mark) in value.marks.iter().flatten() {
            let pointer = format!("{}/marks/{}", characteristic.pointer, escape_token(area));
            if !area_known(area) {
                findings.push(Finding::error(
                    E_MODEL_TEST_QUALITY,
                    characteristic.file,
                    pointer,
                    format!(
                        "`{area}` in the marks of `{}` is not an area of the suite",
                        value.id
                    ),
                ));
            } else if let Some(mark) = mark_of(mark) {
                cells.insert(area.as_str(), mark.value);
            } else {
                findings.push(Finding::error(
                    E_MODEL_TEST_QUALITY,
                    characteristic.file,
                    pointer,
                    format!(
                        "mark `{mark}` of `{}` for `{area}` is not defined; use one of {}",
                        value.id,
                        allowed.join(", ")
                    ),
                ));
            }
        }
        accepted[axis] = Some((*characteristic, cells));
    }
    let missing: Vec<&str> = axes
        .iter()
        .zip(&accepted)
        .enumerate()
        .filter_map(|(index, (axis, accepted))| {
            (accepted.is_none()
                && !axes[..index]
                    .iter()
                    .any(|earlier| earlier.value.id == axis.value.id))
            .then_some(axis.value.id.as_str())
        })
        .collect();
    if !missing.is_empty() {
        findings.push(Finding::error(
            E_MODEL_TEST_QUALITY,
            table.anchor.0,
            table.anchor.1.to_owned(),
            format!(
                "{} quality axes have no characteristic: {}",
                missing.len(),
                missing.join(", ")
            ),
        ));
    }

    // Items.
    for item in items {
        if !item.retired && item.quality.is_none() {
            findings.push(Finding::error(
                E_MODEL_TEST_QUALITY,
                item.file,
                item.pointer.to_owned(),
                "item has no `quality`; list the quality axes it checks",
            ));
        }
    }
    for (axis, accepted) in axes.iter().zip(&accepted) {
        let Some((characteristic, cells)) = accepted else {
            continue;
        };
        for area in areas {
            let explicit = cells.get(area.id.as_str()).copied();
            let mark = explicit.or(default_mark.map(|m| m.value));
            let considered = mark.is_some_and(|m| !m.none);
            // Hits: non-retired items of this area that name this axis.
            let hits = items.iter().filter(|item| {
                !item.retired
                    && item.area == Some(area.id.as_str())
                    && item.quality.is_some_and(|q| q.contains(&axis.value.id))
            });
            if considered {
                if hits.clone().next().is_none() {
                    let mark = mark.map_or("", |m| m.id.as_str());
                    findings.push(Finding::warning(
                        W_MODEL_TEST_QUALITY_GAP,
                        characteristic.file,
                        format!(
                            "{}/marks/{}",
                            characteristic.pointer,
                            escape_token(&area.id)
                        ),
                        format!(
                            "area {}, axis {} is marked {mark} but no item carries it",
                            area.label, axis.value.title
                        ),
                    ));
                }
            } else {
                let shown = mark.map_or_else(|| "(none)".to_owned(), |m| m.id.clone());
                for item in hits {
                    let position = item
                        .quality
                        .and_then(|q| q.iter().position(|a| *a == axis.value.id))
                        .unwrap_or_default();
                    findings.push(Finding::error(
                        E_MODEL_TEST_QUALITY,
                        item.file,
                        format!("{}/quality/{position}", item.pointer),
                        format!(
                            "axis {} is marked {shown} for area {}; change the mark or remove the axis from the item",
                            axis.value.id, area.label
                        ),
                    ));
                }
            }
        }
    }
    findings
}

#[cfg(test)]
mod tests {
    use indexmap::IndexMap;

    use super::*;

    struct Data {
        marks: Vec<Mark>,
        axes: Vec<Axis>,
        characteristics: Vec<Characteristic>,
        pointers: Vec<String>,
    }

    /// (axis id, check, [(area, mark)]).
    type Row<'a> = (&'a str, &'a str, &'a [(&'a str, &'a str)]);

    fn data(characteristics: &[Row<'_>]) -> Data {
        let mark = |id: &str, none: bool| Mark {
            id: id.into(),
            meaning: String::new(),
            none,
        };
        let axis = |id: &str| Axis {
            id: id.into(),
            group: "Function".into(),
            title: format!("Axis {id}"),
        };
        Data {
            marks: vec![mark("new", false), mark("old", false), mark("na", true)],
            axes: vec![axis("Q1"), axis("Q2")],
            characteristics: characteristics
                .iter()
                .map(|(id, check, marks)| Characteristic {
                    id: (*id).into(),
                    check: (*check).into(),
                    marks: Some(
                        marks
                            .iter()
                            .map(|(a, m)| ((*a).to_owned(), (*m).to_owned()))
                            .collect::<IndexMap<_, _>>(),
                    ),
                    variants: None,
                    links: None,
                })
                .collect(),
            pointers: (0..8)
                .map(|i| format!("/quality/characteristics/{i}"))
                .chain((0..8).map(|i| format!("/quality/axes/{i}")))
                .chain((0..8).map(|i| format!("/quality/marks/{i}")))
                .collect(),
        }
    }

    fn table(data: &Data) -> Table<'_> {
        Table {
            marks: data
                .marks
                .iter()
                .enumerate()
                .map(|(i, value)| At {
                    file: 0,
                    pointer: &data.pointers[16 + i],
                    value,
                })
                .collect(),
            axes: data
                .axes
                .iter()
                .enumerate()
                .map(|(i, value)| At {
                    file: 0,
                    pointer: &data.pointers[8 + i],
                    value,
                })
                .collect(),
            characteristics: data
                .characteristics
                .iter()
                .enumerate()
                .map(|(i, value)| At {
                    file: 0,
                    pointer: &data.pointers[i],
                    value,
                })
                .collect(),
            anchor: (0, "/quality/characteristics"),
        }
    }

    fn areas() -> Vec<Area> {
        ["PWR", "NET"]
            .iter()
            .map(|id| Area {
                id: (*id).into(),
                label: format!("{id} label"),
            })
            .collect()
    }

    fn item<'a>(pointer: &'a str, area: &'a str, quality: Option<&'a [String]>) -> QualityItem<'a> {
        QualityItem {
            file: 1,
            pointer,
            area: Some(area),
            retired: false,
            quality,
        }
    }

    fn codes(findings: &[Finding]) -> Vec<(&'static str, &str)> {
        findings
            .iter()
            .map(|f| (f.code, f.pointer.as_str()))
            .collect()
    }

    #[test]
    fn unknown_axis_without_a_table() {
        let q = vec!["Q1".to_owned()];
        let findings = check(None, &areas(), &[item("/items/0", "PWR", Some(&q))]);
        assert_eq!(
            codes(&findings),
            [(E_MODEL_TEST_QUALITY, "/items/0/quality/0")]
        );
    }

    #[test]
    fn a_complete_table_is_clean() {
        let data = data(&[
            ("Q1", "Rails", &[("PWR", "new")]),
            ("Q2", "Links", &[("NET", "old")]),
        ]);
        let q1 = vec!["Q1".to_owned()];
        let q2 = vec!["Q2".to_owned()];
        let items = [
            item("/items/0", "PWR", Some(&q1)),
            item("/items/1", "NET", Some(&q2)),
        ];
        assert!(check(Some(&table(&data)), &areas(), &items).is_empty());
    }

    #[test]
    fn definition_errors() {
        let data = data(&[
            ("Q1", " ", &[("XYZ", "new"), ("PWR", "bad")]),
            ("Q1", "Again", &[]),
            ("Q9", "Unknown", &[]),
        ]);
        let findings = check(Some(&table(&data)), &areas(), &[]);
        assert_eq!(
            codes(&findings),
            [
                (E_MODEL_TEST_QUALITY, "/quality/characteristics/0/check"),
                (E_MODEL_TEST_QUALITY, "/quality/characteristics/0/marks/XYZ"),
                (E_MODEL_TEST_QUALITY, "/quality/characteristics/0/marks/PWR"),
                (E_MODEL_TEST_QUALITY, "/quality/characteristics/1/id"),
                (E_MODEL_TEST_QUALITY, "/quality/characteristics/2/id"),
                (E_MODEL_TEST_QUALITY, "/quality/characteristics"),
            ]
        );
        assert!(findings[2].message.contains("new, old, na"));
        assert!(findings[5].message.starts_with("1 quality axes"));
        assert!(findings[5].message.contains("Q2"));
    }

    #[test]
    fn missing_quality_only_on_live_items() {
        let data = data(&[("Q1", "Rails", &[]), ("Q2", "Links", &[])]);
        let mut retired = item("/items/1", "PWR", None);
        retired.retired = true;
        let findings = check(
            Some(&table(&data)),
            &areas(),
            &[item("/items/0", "PWR", None), retired],
        );
        assert_eq!(codes(&findings), [(E_MODEL_TEST_QUALITY, "/items/0")]);
    }

    #[test]
    fn considered_cell_without_items_is_a_warning() {
        let data = data(&[("Q1", "Rails", &[("PWR", "new")]), ("Q2", "Links", &[])]);
        let q1 = vec!["Q1".to_owned()];
        let mut retired = item("/items/0", "PWR", Some(&q1));
        retired.retired = true;
        // A retired item and another area's item do not fill the cell; the
        // NET item fills a not-considered cell, which is an error.
        let items = [retired, item("/items/1", "NET", Some(&q1))];
        let findings = check(Some(&table(&data)), &areas(), &items);
        assert_eq!(
            codes(&findings),
            [
                (
                    W_MODEL_TEST_QUALITY_GAP,
                    "/quality/characteristics/0/marks/PWR"
                ),
                (E_MODEL_TEST_QUALITY, "/items/1/quality/0"),
            ]
        );
        assert!(findings[0].warning);
        assert!(findings[0].message.contains("PWR label"));
    }

    #[test]
    fn a_duplicate_axis_is_not_also_reported_as_missing() {
        let mut data = data(&[("Q1", "Rails", &[])]);
        data.axes = vec![
            Axis {
                id: "Q1".into(),
                group: "Function".into(),
                title: "Axis Q1".into(),
            },
            Axis {
                id: "Q1".into(),
                group: "Function".into(),
                title: "Again".into(),
            },
        ];
        let findings = check(Some(&table(&data)), &areas(), &[]);
        assert_eq!(
            codes(&findings),
            [(E_MODEL_TEST_QUALITY, "/quality/axes/1/id")]
        );
    }

    #[test]
    fn explicit_none_mark_rejects_the_item_once() {
        let data = data(&[
            ("Q1", "Rails", &[("PWR", "na")]),
            ("Q2", "Links", &[("PWR", "old")]),
        ]);
        let q = vec!["Q2".to_owned(), "Q1".to_owned()];
        // One source item stands for all rows of a matrix item.
        let findings = check(
            Some(&table(&data)),
            &areas(),
            &[item("/items/3", "PWR", Some(&q))],
        );
        assert_eq!(
            codes(&findings),
            [(E_MODEL_TEST_QUALITY, "/items/3/quality/1")]
        );
    }
}
