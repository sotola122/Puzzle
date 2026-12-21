//! Coverage of the numbered sections a suite declares in `scope`.
//!
//! Entry point: [`compute`]. Input: the scope entries with their outlines,
//! the items that name each heading in `basis` ([`Direct`]), and the
//! resolved `coverage` entries ([`Covers`]). Output: one [`Row`] per scope
//! heading in scope order (entry, then section, then document order); a row
//! whose status is [`Status::Missing`] is an uncovered section
//! (`E_MODEL_TEST_COVERAGE`, reported by the caller only when the load has
//! no other error).
//!
//! A heading's status, in priority order: items name it (`item`); a coverage
//! entry on it or its nearest ancestor with one (that entry's status); every
//! in-scope numbered child is covered (`item` if any child is, else the first
//! child's status and reason); otherwise missing.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::basis::Outline;
use super::types::CoverageStatus;

/// A heading of one document: `(target id, heading index)`.
pub(crate) type HeadingKey<'a> = (&'a str, usize);

/// Row ids of non-retired rows whose resolved `basis` names the heading, in
/// row order, each once.
pub(crate) type Direct<'a> = HashMap<HeadingKey<'a>, Vec<String>>;

/// The first resolved `coverage` entry of each heading.
pub(crate) type Covers<'a> = HashMap<HeadingKey<'a>, Cover<'a>>;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Cover<'a> {
    pub status: CoverageStatus,
    pub items: &'a [String],
    pub reason: &'a str,
}

/// One `scope` entry whose document is available.
pub(crate) struct Scope<'a> {
    /// Index of the entry in the suite's `scope` (the error position).
    pub entry: usize,
    pub doc: &'a str,
    pub outline: &'a dyn Outline,
    pub sections: &'a [String],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    Item,
    Excluded,
    Elsewhere,
    Missing,
}

impl Status {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Item => "item",
            Self::Excluded => "excluded",
            Self::Elsewhere => "elsewhere",
            Self::Missing => "missing",
        }
    }
}

impl From<CoverageStatus> for Status {
    fn from(status: CoverageStatus) -> Self {
        match status {
            CoverageStatus::Excluded => Self::Excluded,
            CoverageStatus::Elsewhere => Self::Elsewhere,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    pub doc: String,
    pub heading: usize,
    /// The `scope` entry that put the heading in scope.
    pub entry: usize,
    pub status: Status,
    pub items: Vec<String>,
    pub reason: String,
}

#[derive(Debug, Clone)]
struct Outcome {
    status: Status,
    items: Vec<String>,
    reason: String,
}

impl Outcome {
    fn missing() -> Self {
        Self {
            status: Status::Missing,
            items: Vec::new(),
            reason: String::new(),
        }
    }
}

enum Memo {
    Visiting,
    Done(Rc<Outcome>),
}

struct Doc<'a> {
    outline: &'a dyn Outline,
    /// In-scope numbered children of each heading, document order.
    children: Vec<Vec<usize>>,
}

struct Walk<'a, 'm> {
    docs: HashMap<&'a str, Doc<'a>>,
    direct: &'m Direct<'a>,
    covers: &'m Covers<'a>,
    memo: HashMap<HeadingKey<'a>, Memo>,
}

impl<'a> Walk<'a, '_> {
    fn governing(&self, doc: &'a str, heading: usize) -> Option<&Cover<'a>> {
        let outline = self.docs[doc].outline;
        let mut current = Some(heading);
        while let Some(index) = current {
            if let Some(cover) = self.covers.get(&(doc, index)) {
                return Some(cover);
            }
            current = outline.heading(index).parent;
        }
        None
    }

    fn status(&mut self, doc: &'a str, heading: usize) -> Rc<Outcome> {
        let key = (doc, heading);
        if let Some(Memo::Done(outcome)) = self.memo.get(&key) {
            return Rc::clone(outcome);
        }
        if matches!(self.memo.get(&key), Some(Memo::Visiting)) {
            return Rc::new(Outcome::missing());
        }
        self.memo.insert(key, Memo::Visiting);
        let outcome = Rc::new(self.compute(doc, heading));
        self.memo.insert(key, Memo::Done(Rc::clone(&outcome)));
        outcome
    }

    fn compute(&mut self, doc: &'a str, heading: usize) -> Outcome {
        if let Some(items) = self.direct.get(&(doc, heading)).filter(|i| !i.is_empty()) {
            return Outcome {
                status: Status::Item,
                items: items.clone(),
                reason: String::new(),
            };
        }
        if let Some(cover) = self.governing(doc, heading) {
            return Outcome {
                status: cover.status.into(),
                items: cover.items.to_vec(),
                reason: cover.reason.to_owned(),
            };
        }
        let children = self.docs[doc].children[heading].clone();
        if children.is_empty() {
            return Outcome::missing();
        }
        let mut outcomes = Vec::with_capacity(children.len());
        for child in children {
            let outcome = self.status(doc, child);
            if outcome.status == Status::Missing {
                return Outcome::missing();
            }
            outcomes.push(outcome);
        }
        let mut items = Vec::new();
        let mut seen: HashSet<&str> = HashSet::new();
        for outcome in &outcomes {
            for id in &outcome.items {
                if seen.insert(id.as_str()) {
                    items.push(id.clone());
                }
            }
        }
        if outcomes.iter().any(|o| o.status == Status::Item) {
            Outcome {
                status: Status::Item,
                items,
                reason: String::new(),
            }
        } else {
            Outcome {
                status: outcomes[0].status,
                items,
                reason: outcomes[0].reason.clone(),
            }
        }
    }
}

/// The nearest numbered ancestor of every heading.
fn numbered_parents(outline: &dyn Outline) -> Vec<Option<usize>> {
    (0..outline.count())
        .map(|index| {
            let mut current = outline.heading(index).parent;
            while let Some(parent) = current {
                if !outline.heading(parent).number.is_empty() {
                    return Some(parent);
                }
                current = outline.heading(parent).parent;
            }
            None
        })
        .collect()
}

/// The coverage rows of a suite (module docs).
pub(crate) fn compute<'a>(
    scopes: &[Scope<'a>],
    direct: &Direct<'a>,
    covers: &Covers<'a>,
) -> Vec<Row> {
    // Scope headings in order, first occurrence wins.
    let mut in_scope: Vec<(HeadingKey<'a>, usize)> = Vec::new();
    let mut seen: std::collections::HashSet<HeadingKey<'a>> = std::collections::HashSet::new();
    let mut outlines: HashMap<&'a str, &'a dyn Outline> = HashMap::new();
    for scope in scopes {
        outlines.entry(scope.doc).or_insert(scope.outline);
        for section in scope.sections {
            let section = section.trim();
            for index in 0..scope.outline.count() {
                let number = scope.outline.heading(index).number;
                if !number.is_empty()
                    && number.starts_with(section)
                    && seen.insert((scope.doc, index))
                {
                    in_scope.push(((scope.doc, index), scope.entry));
                }
            }
        }
    }
    let mut docs: HashMap<&'a str, Doc<'a>> = HashMap::new();
    for (doc, outline) in outlines {
        let parents = numbered_parents(outline);
        let mut children = vec![Vec::new(); outline.count()];
        for (index, parent) in parents.iter().enumerate() {
            if let Some(parent) = parent
                && seen.contains(&(doc, index))
            {
                children[*parent].push(index);
            }
        }
        docs.insert(doc, Doc { outline, children });
    }
    let mut walk = Walk {
        docs,
        direct,
        covers,
        memo: HashMap::new(),
    };
    in_scope
        .into_iter()
        .map(|((doc, heading), entry)| {
            let outcome = walk.status(doc, heading);
            Row {
                doc: doc.to_owned(),
                heading,
                entry,
                status: outcome.status,
                items: outcome.items.clone(),
                reason: outcome.reason.clone(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::basis::fixture::TestOutline;
    use super::*;

    fn tree() -> TestOutline {
        TestOutline::new(
            "Spec",
            &[
                (2, "2.", "Overview"),       // 0
                (2, "3.", "Functions"),      // 1
                (3, "3.1.", "Power"),        // 2
                (4, "3.1.1.", "Rails"),      // 3
                (4, "3.1.2.", "Sequencing"), // 4
                (3, "3.2.", "Network"),      // 5
                (4, "", "Notes"),            // 6 unnumbered
                (5, "3.2.1.", "Link"),       // 7 numbered child of 3.2. through 6
                (3, "3.3.", "Storage"),      // 8
                (4, "3.3.1.", "Wear"),       // 9
                (3, "3.10.", "Misc"),        // 10
            ],
        )
    }

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    fn statuses(rows: &[Row]) -> Vec<(usize, Status)> {
        rows.iter().map(|r| (r.heading, r.status)).collect()
    }

    #[test]
    fn scope_prefix_and_order() {
        let outline = tree();
        let sections = ids(&["3.1.", "3."]);
        let scopes = [Scope {
            entry: 0,
            doc: "spec",
            outline: &outline,
            sections: &sections,
        }];
        let rows = compute(&scopes, &Direct::new(), &Covers::new());
        let order: Vec<usize> = rows.iter().map(|r| r.heading).collect();
        // 3.1. first, then the rest of 3. in document order; unnumbered 6 never.
        assert_eq!(order, [2, 3, 4, 1, 5, 7, 8, 9, 10]);
        assert!(rows.iter().all(|r| r.status == Status::Missing));
    }

    #[test]
    fn aggregation_over_children() {
        let outline = tree();
        let sections = ids(&["3."]);
        let scopes = [Scope {
            entry: 0,
            doc: "spec",
            outline: &outline,
            sections: &sections,
        }];
        let mut direct = Direct::new();
        direct.insert(("spec", 3), ids(&["PWR-001", "PWR-002"]));
        direct.insert(("spec", 7), ids(&["NET-001"]));
        direct.insert(("spec", 10), ids(&["PWR-002"]));
        let wear = ids(&["NET-009"]);
        let mut covers = Covers::new();
        covers.insert(
            ("spec", 4),
            Cover {
                status: CoverageStatus::Excluded,
                items: &[],
                reason: "Not testable",
            },
        );
        // An entry on 3.3. covers its descendants.
        covers.insert(
            ("spec", 8),
            Cover {
                status: CoverageStatus::Elsewhere,
                items: &wear,
                reason: "System test",
            },
        );
        let rows = compute(&scopes, &direct, &covers);
        let by_heading = |h: usize| rows.iter().find(|r| r.heading == h).unwrap();
        assert_eq!(by_heading(3).status, Status::Item);
        assert_eq!(by_heading(4).status, Status::Excluded);
        assert_eq!(by_heading(4).reason, "Not testable");
        // 3.1. has an item child: item, union of children's items.
        assert_eq!(by_heading(2).status, Status::Item);
        assert_eq!(by_heading(2).items, ids(&["PWR-001", "PWR-002"]));
        // 3.2. reaches 3.2.1. through an unnumbered heading.
        assert_eq!(by_heading(5).status, Status::Item);
        assert_eq!(by_heading(9).status, Status::Elsewhere);
        assert_eq!(by_heading(9).items, wear);
        assert_eq!(by_heading(1).status, Status::Item);
        assert_eq!(
            by_heading(1).items,
            ids(&["PWR-001", "PWR-002", "NET-001", "NET-009"])
        );
    }

    #[test]
    fn a_parent_without_item_children_takes_the_first_childs_status() {
        let outline = tree();
        let sections = ids(&["3.1."]);
        let scopes = [Scope {
            entry: 0,
            doc: "spec",
            outline: &outline,
            sections: &sections,
        }];
        let mut covers = Covers::new();
        covers.insert(
            ("spec", 3),
            Cover {
                status: CoverageStatus::Elsewhere,
                items: &[],
                reason: "Board test",
            },
        );
        covers.insert(
            ("spec", 4),
            Cover {
                status: CoverageStatus::Excluded,
                items: &[],
                reason: "Fixed by hardware",
            },
        );
        let rows = compute(&scopes, &Direct::new(), &covers);
        assert_eq!(rows[0].heading, 2);
        assert_eq!(rows[0].status, Status::Elsewhere);
        assert_eq!(rows[0].reason, "Board test");
    }

    #[test]
    fn one_uncovered_leaf_reports_it_and_the_ancestors_relying_on_it() {
        let outline = tree();
        let sections = ids(&["3."]);
        let scopes = [Scope {
            entry: 0,
            doc: "spec",
            outline: &outline,
            sections: &sections,
        }];
        let mut direct = Direct::new();
        direct.insert(("spec", 3), ids(&["PWR-001"]));
        direct.insert(("spec", 5), ids(&["NET-001"]));
        direct.insert(("spec", 7), ids(&["NET-001"]));
        direct.insert(("spec", 9), ids(&["PWR-003"]));
        direct.insert(("spec", 10), ids(&["PWR-004"]));
        // 3.1.2. (4) has nothing.
        let rows = compute(&scopes, &direct, &Covers::new());
        let missing: Vec<usize> = rows
            .iter()
            .filter(|r| r.status == Status::Missing)
            .map(|r| r.heading)
            .collect();
        // Scope order: 3., 3.1., 3.1.2.; 3.1.1., 3.2. and 3.3. stay covered.
        assert_eq!(missing, [1, 2, 4]);
    }

    #[test]
    fn two_scope_entries_on_one_document_keep_the_first() {
        let outline = tree();
        let first = ids(&["3.1."]);
        let second = ids(&["3."]);
        let scopes = [
            Scope {
                entry: 0,
                doc: "spec",
                outline: &outline,
                sections: &first,
            },
            Scope {
                entry: 1,
                doc: "spec",
                outline: &outline,
                sections: &second,
            },
        ];
        let rows = compute(&scopes, &Direct::new(), &Covers::new());
        assert_eq!(rows[0].entry, 0);
        assert_eq!(rows.iter().filter(|r| r.heading == 2).count(), 1);
        assert_eq!(rows.iter().find(|r| r.heading == 1).unwrap().entry, 1);
        assert_eq!(statuses(&rows).len(), 9);
    }
}
