//! Applying fixes the way textlint's source-code-fixer does.

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Fix {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

/// Applies the fixes that do not overlap and returns the new text and the
/// indexes (into `fixes`) of the ones applied.
///
/// Fixes are taken from the end of the text backwards. A fix whose end lies
/// after the start of the previously applied one is skipped, so two fixes on
/// the same range apply once.
pub(crate) fn apply(text: &str, fixes: &[Fix]) -> (String, Vec<usize>) {
    let mut order: Vec<usize> = (0..fixes.len()).collect();
    order.sort_by(|&a, &b| {
        fixes[b]
            .end
            .cmp(&fixes[a].end)
            .then(fixes[b].start.cmp(&fixes[a].start))
    });
    let mut out = text.to_string();
    let mut last = text.len();
    let mut applied = Vec::new();
    for i in order {
        let fix = &fixes[i];
        if fix.end <= last {
            out.replace_range(fix.start..fix.end, &fix.text);
            last = fix.start;
            applied.push(i);
        }
    }
    applied.sort_unstable();
    (out, applied)
}
