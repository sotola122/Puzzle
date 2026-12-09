//! List markers and ordered-list numbers.

use std::collections::BTreeMap;

use crate::ListMarker;
use crate::edit::Edit;
use crate::scan::Scan;

/// Edits that turn the `-` markers dprint wrote into `+`. The other two markers
/// are dprint's own job.
pub(crate) fn plus_markers(scan: &Scan, marker: ListMarker, edits: &mut Vec<Edit>) {
    if marker != ListMarker::Plus {
        return;
    }
    let bytes = scan.text.as_bytes();
    for list in scan.lists().into_iter().filter(|l| !l.ordered) {
        for item in &list.children {
            let Some(pos) = item.position() else { continue };
            if bytes.get(pos.start.offset) == Some(&b'-') {
                edits.push(Edit::replace(pos.start.offset, pos.start.offset + 1, "+"));
            }
        }
    }
}

/// Edits that number each ordered list `start`, `start + 1`, ...
///
/// A number with a different width changes the column where the item's content
/// starts, so the other lines of the item move with it. Lists inside block
/// quotes are left as dprint wrote them.
pub(crate) fn ordered_numbers(scan: &Scan, edits: &mut Vec<Edit>) {
    let text = scan.text;
    let mut shifts: BTreeMap<usize, i64> = BTreeMap::new();
    for list in scan.lists().into_iter().filter(|l| l.ordered) {
        let mut plan = Vec::new();
        let mut start = None;
        let mut usable = true;
        for (index, item) in list.children.iter().enumerate() {
            let Some(pos) = item.position() else {
                usable = false;
                break;
            };
            let offset = pos.start.offset;
            let line_start = scan.line_start(pos.start.line);
            let digits = text[offset..]
                .bytes()
                .take_while(u8::is_ascii_digit)
                .count();
            let value = text[offset..offset + digits].parse::<u64>().ok();
            let (Some(value), true) = (
                value,
                text[line_start..offset]
                    .chars()
                    .all(|c| c == ' ' || c == '\t'),
            ) else {
                usable = false;
                break;
            };
            let first = *start.get_or_insert(value);
            let Some(number) = first.checked_add(index as u64) else {
                usable = false;
                break;
            };
            plan.push((offset, digits, number, pos.start.line, pos.end.line));
        }
        if !usable {
            continue;
        }
        for (offset, digits, number, first_line, last_line) in plan {
            let new = number.to_string();
            if new == text[offset..offset + digits] {
                continue;
            }
            let delta = new.len() as i64 - digits as i64;
            edits.push(Edit::replace(offset, offset + digits, new));
            if delta != 0 {
                for line in first_line + 1..=last_line {
                    *shifts.entry(line).or_default() += delta;
                }
            }
        }
    }
    for (line, shift) in shifts {
        if shift == 0 || line > scan.line_count() {
            continue;
        }
        let (start, end) = scan.line_range(line);
        let content = &text[start..end];
        if content.trim().is_empty() {
            continue;
        }
        if shift > 0 {
            edits.push(Edit::replace(start, start, " ".repeat(shift as usize)));
        } else {
            let leading = content.bytes().take_while(|&b| b == b' ').count();
            let remove = leading.min(shift.unsigned_abs() as usize);
            if remove > 0 {
                edits.push(Edit::replace(start, start + remove, ""));
            }
        }
    }
}
