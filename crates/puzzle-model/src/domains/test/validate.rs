//! The semantic rules of `puzzle-test/v1` over all test files of a model,
//! and the resolved data export needs.
//!
//! Entry points:
//! - [`validate`]: input = every `puzzle-test/v1` file of the model in load
//!   order (path, typed file; already past syntax and JSON Schema) and the
//!   document outlines ([`Docs`]). Output = [`Validation`]: findings, the
//!   deferred `E_MODEL_TEST_COVERAGE` findings, and per suite the row ids
//!   (after matrix expansion) with each row's resolved `basis`, the resolved
//!   `reference` of environments and procedures, the coverage rows and the
//!   documents referenced. The rows' contents are the elements' attrs, made
//!   when the file is loaded.
//! - [`check_links`]: the `requirements` and `case` rules of every source
//!   item, once per item (items without an id, repeated ids, matrix rows
//!   and retired items included).
//!
//! Stages, in order (findings are collected within a stage):
//! 1. shape rules the JSON Schema cannot express (`suite` required, suite
//!    definition keys only in the defining file, `id-pattern` compiles).
//!    Stop if any.
//! 2. one definition per suite; duplicate ids in `profiles` (and in
//!    `categories`, `areas`, `methods`, `classes`). Stop if any.
//! 3. `documents` and `scope[].doc` targets.
//! 4. environment `extends` (unknown, cycles); `reference` of environments
//!    and procedures.
//! 5. item references (area, category, method, class, environment,
//!    procedure), ids (missing, pattern, duplicate base, duplicate expanded),
//!    `after`.
//! 6. `basis`.
//! 7. matrix ([`matrix::check`]).
//! 8. coverage entries, then coverage ([`coverage::compute`]); uncovered
//!    sections go to [`Validation::coverage_errors`], which the caller adds
//!    only when the whole model load has no other error.
//! 9. quality ([`quality::check`]).
//!
//! Text hygiene and the requirement/case links of items are not here: the
//! common loader checks every string, the graph checks the links cases and
//! other elements carry, and [`check_links`] checks every source item's
//! `requirements` and `case`.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

use puzzle_diag::codes::{
    E_MODEL_BASIS_AMBIGUOUS, E_MODEL_BASIS_DOC, E_MODEL_BASIS_FORMAT, E_MODEL_BASIS_NOT_FOUND,
    E_MODEL_ID_DUPLICATE, E_MODEL_ID_FORMAT, E_MODEL_LINK_KIND, E_MODEL_LINK_UNKNOWN,
    E_MODEL_REF_UNKNOWN, E_MODEL_SCHEMA, E_MODEL_TEST_COVERAGE, E_MODEL_TEST_ENV_CYCLE,
    E_MODEL_TEST_ID_MISSING, E_MODEL_TEST_SUITE,
};
use regex::Regex;

use super::basis::{self, DocLookup, Docs, Match, Outline, Prepared};
use super::coverage::{self, Cover, Covers, Direct, Scope};
use super::matrix;
use super::quality::{self, At, QualityItem, Table};
use super::types::{
    DEFAULT_ID_PATTERN, Environment, Finding, Item, Precondition, Quality, TestFile,
};

/// A resolved `<target>#<heading>`: the target id and the index of the
/// heading in that target's outline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HeadingAt {
    pub doc: String,
    pub heading: usize,
}

/// One row: an item, or one combination of a matrix item.
#[derive(Debug, Clone)]
pub(crate) struct Row {
    /// The row id (`PWR-001`, `PWR-001-A-lo`); empty when the item has none.
    pub id: String,
    /// The `basis` entries that resolved, in written order.
    pub basis: Vec<HeadingAt>,
}

/// An environment or procedure and its resolved `reference`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Referenced {
    pub file: usize,
    /// Index in the file's `environments` or `procedures`.
    pub index: usize,
    pub reference: Option<HeadingAt>,
}

/// What [`validate`] knows about one suite.
#[derive(Debug, Clone, Default)]
pub(crate) struct Suite {
    pub id: String,
    /// The defining file (the one with `title`), the first when there are
    /// several.
    pub definition: Option<usize>,
    /// Every file of the suite, load order.
    pub files: Vec<usize>,
    /// Rows in load order; retired rows included.
    pub rows: Vec<Row>,
    pub environments: Vec<Referenced>,
    pub procedures: Vec<Referenced>,
    /// Coverage rows in scope order ([`coverage::Row`]).
    pub coverage: Vec<coverage::Row>,
    /// Targets named by a resolved `basis`, `reference`, `coverage[].basis`
    /// or an available `scope[].doc`, in first-reference order.
    pub documents: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Validation {
    pub findings: Vec<Finding>,
    /// `E_MODEL_TEST_COVERAGE`; add these only when the model load has no
    /// other error.
    pub coverage_errors: Vec<Finding>,
    /// Suites in order of first appearance.
    pub suites: Vec<Suite>,
}

/// The `id-pattern` of `area` as an anchored expression.
fn anchored(pattern: &str, area: &str) -> String {
    format!("^(?:{})$", pattern.replace("{area}", &regex::escape(area)))
}

enum DocState<'d> {
    Unknown,
    Unreadable {
        reason: String,
        reported: bool,
    },
    Ready {
        outline: &'d dyn Outline,
        prepared: Prepared,
    },
}

/// Outline lookups, cached per target for the whole model.
struct Documents<'f, 'd> {
    docs: &'d dyn Docs,
    cache: HashMap<&'f str, DocState<'d>>,
}

impl<'f, 'd> Documents<'f, 'd> {
    fn state(&mut self, target: &'f str) -> &mut DocState<'d> {
        let docs = self.docs;
        self.cache
            .entry(target)
            .or_insert_with(|| match docs.lookup(target) {
                DocLookup::Unknown => DocState::Unknown,
                DocLookup::Unreadable(reason) => DocState::Unreadable {
                    reason,
                    reported: false,
                },
                DocLookup::Ready(outline) => DocState::Ready {
                    outline,
                    prepared: Prepared::new(outline),
                },
            })
    }

    fn outline(&mut self, target: &'f str) -> Option<&'d dyn Outline> {
        match self.state(target) {
            DocState::Ready { outline, .. } => Some(*outline),
            _ => None,
        }
    }

    /// Stage 3: a document id in `documents` or `scope[].doc`.
    fn check_doc(
        &mut self,
        target: &'f str,
        listed: bool,
        file: usize,
        pointer: String,
        findings: &mut Vec<Finding>,
    ) {
        match self.state(target) {
            DocState::Unknown => findings.push(Finding::error(
                E_MODEL_BASIS_DOC,
                file,
                pointer,
                format!("document target `{target}` is not defined"),
            )),
            _ if !listed => findings.push(Finding::error(
                E_MODEL_BASIS_DOC,
                file,
                pointer,
                format!("document target `{target}` is not listed in the suite's `documents`"),
            )),
            DocState::Unreadable { reason, reported } if !*reported => {
                *reported = true;
                findings.push(Finding::error(
                    E_MODEL_BASIS_DOC,
                    file,
                    pointer,
                    format!("the headings of document target `{target}` cannot be read: {reason}"),
                ));
            }
            _ => {}
        }
    }

    /// Resolves a `basis`, `reference` or `coverage[].basis` value at
    /// `pointer`; `documents` is the suite's `documents` list.
    fn resolve(
        &mut self,
        text: &'f str,
        documents: &[String],
        file: usize,
        pointer: String,
        findings: &mut Vec<Finding>,
    ) -> Option<(&'f str, usize)> {
        let Some(reference) = basis::parse(text) else {
            findings.push(Finding::error(
                E_MODEL_BASIS_FORMAT,
                file,
                pointer,
                format!("`{text}` is not of the form `<target>#<heading>`"),
            ));
            return None;
        };
        let target = reference.target;
        let listed = documents.iter().any(|d| d == target);
        match self.state(target) {
            DocState::Unknown => {
                findings.push(Finding::error(
                    E_MODEL_BASIS_DOC,
                    file,
                    pointer,
                    format!("document target `{target}` is not defined"),
                ));
                None
            }
            _ if !listed => {
                findings.push(Finding::error(
                    E_MODEL_BASIS_DOC,
                    file,
                    pointer,
                    format!("document target `{target}` is not listed in the suite's `documents`"),
                ));
                None
            }
            DocState::Unreadable { .. } => None,
            DocState::Ready { outline, prepared } => {
                match basis::find(prepared, &reference.chain) {
                    Match::Found(heading) => Some((target, heading)),
                    Match::NotFound => {
                        findings.push(Finding::error(
                            E_MODEL_BASIS_NOT_FOUND,
                            file,
                            pointer,
                            format!(
                                "heading `{}` is not found in `{target}` ({})",
                                reference.path,
                                outline.title()
                            ),
                        ));
                        None
                    }
                    Match::Ambiguous(candidates) => {
                        let chains: Vec<String> = candidates
                            .iter()
                            .map(|&index| basis::chain_label(*outline, index))
                            .collect();
                        findings.push(
                            Finding::error(
                                E_MODEL_BASIS_AMBIGUOUS,
                                file,
                                pointer,
                                format!(
                                    "heading `{}` matches {} headings in `{target}`: {}",
                                    reference.path,
                                    chains.len(),
                                    chains.join("; ")
                                ),
                            )
                            .with_hint(format!(
                                "write the full chain, for example `{target}#{}`",
                                chains[0]
                            )),
                        );
                        None
                    }
                }
            }
        }
    }
}

fn note(documents: &mut Vec<String>, target: &str) {
    if !documents.iter().any(|d| d == target) {
        documents.push(target.to_owned());
    }
}

/// Stage 1.
fn check_shape(files: &[(PathBuf, TestFile)]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for (index, (_, file)) in files.iter().enumerate() {
        if file.suite.is_none() && !file.is_cases_only() {
            findings.push(Finding::error(
                E_MODEL_SCHEMA,
                index,
                String::new(),
                "`suite` is required unless the file holds only `cases`",
            ));
        }
        if file.title.is_none() {
            for key in file.definition_keys() {
                findings.push(Finding::error(
                    E_MODEL_SCHEMA,
                    index,
                    format!("/{key}"),
                    format!(
                        "`{key}` belongs to the suite definition, the file of the suite that has `title`"
                    ),
                ));
            }
        }
        if let Some(pattern) = &file.id_pattern
            && let Err(error) = Regex::new(&anchored(pattern, "A"))
        {
            findings.push(Finding::error(
                E_MODEL_SCHEMA,
                index,
                "/id-pattern".to_owned(),
                format!("`id-pattern` is not a valid regular expression: {error}"),
            ));
        }
    }
    findings
}

/// Suites in order of first appearance with their files.
fn group_suites(files: &[(PathBuf, TestFile)]) -> Vec<(&str, Vec<usize>)> {
    let mut groups: Vec<(&str, Vec<usize>)> = Vec::new();
    for (index, (_, file)) in files.iter().enumerate() {
        let Some(suite) = file.suite.as_deref() else {
            continue;
        };
        match groups.iter_mut().find(|(id, _)| *id == suite) {
            Some((_, members)) => members.push(index),
            None => groups.push((suite, vec![index])),
        }
    }
    groups
}

/// Second and later uses of an id in a definition list.
fn duplicates<'a>(
    ids: impl Iterator<Item = &'a str>,
    key: &str,
    file: usize,
    findings: &mut Vec<Finding>,
) {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for (index, id) in ids.enumerate() {
        if let Some(&first) = seen.get(id) {
            findings.push(
                Finding::error(
                    E_MODEL_ID_DUPLICATE,
                    file,
                    format!("/{key}/{index}/id"),
                    format!("`{id}` is defined twice in `{key}`"),
                )
                .with_related(file, format!("/{key}/{first}/id")),
            );
        } else {
            seen.insert(id, index);
        }
    }
}

/// Stage 2 for one suite.
fn check_definition(
    files: &[(PathBuf, TestFile)],
    id: &str,
    members: &[usize],
    findings: &mut Vec<Finding>,
) -> Option<usize> {
    let definitions: Vec<usize> = members
        .iter()
        .copied()
        .filter(|&f| files[f].1.title.is_some())
        .collect();
    let Some(&definition) = definitions.first() else {
        findings.push(Finding::error(
            E_MODEL_TEST_SUITE,
            members[0],
            "/suite".to_owned(),
            format!("suite `{id}` has no definition; exactly one of its files needs `title`"),
        ));
        return None;
    };
    for &extra in &definitions[1..] {
        findings.push(
            Finding::error(
                E_MODEL_TEST_SUITE,
                extra,
                "/title".to_owned(),
                format!(
                    "suite `{id}` is already defined in {}",
                    files[definition].0.display()
                ),
            )
            .with_related(definition, "/title".to_owned()),
        );
    }
    let file = &files[definition].1;
    duplicates(
        file.profiles.iter().flatten().map(|p| p.id.as_str()),
        "profiles",
        definition,
        findings,
    );
    duplicates(
        file.categories.iter().flatten().map(|c| c.id.as_str()),
        "categories",
        definition,
        findings,
    );
    duplicates(
        file.areas.iter().flatten().map(|a| a.id.as_str()),
        "areas",
        definition,
        findings,
    );
    duplicates(
        file.methods.iter().flatten().map(|m| m.id.as_str()),
        "methods",
        definition,
        findings,
    );
    duplicates(
        file.classes.iter().flatten().map(|c| c.id.as_str()),
        "classes",
        definition,
        findings,
    );
    Some(definition)
}

/// All checks of the test domain over the model's test files (module docs).
pub(crate) fn validate(files: &[(PathBuf, TestFile)], docs: &dyn Docs) -> Validation {
    let groups = group_suites(files);
    let mut validation = Validation {
        findings: check_shape(files),
        coverage_errors: Vec::new(),
        suites: groups
            .iter()
            .map(|(id, members)| Suite {
                id: (*id).to_owned(),
                definition: members
                    .iter()
                    .copied()
                    .find(|&f| files[f].1.title.is_some()),
                files: members.clone(),
                ..Suite::default()
            })
            .collect(),
    };
    if !validation.findings.is_empty() {
        return validation;
    }
    for (id, members) in &groups {
        check_definition(files, id, members, &mut validation.findings);
    }
    if !validation.findings.is_empty() {
        return validation;
    }
    let mut documents = Documents {
        docs,
        cache: HashMap::new(),
    };
    for suite in &mut validation.suites {
        let Some(definition) = suite.definition else {
            continue;
        };
        check_suite(
            files,
            definition,
            &mut documents,
            &mut validation.findings,
            &mut validation.coverage_errors,
            suite,
        );
    }
    validation
}

/// One item before expansion, with its resolved keys.
struct Source<'f> {
    file: usize,
    index: usize,
    pointer: String,
    item: &'f Item,
    area: Option<&'f str>,
    category: Option<&'f str>,
    environment: Option<&'f str>,
    method: Option<&'f str>,
    /// The resolved area when it is an area of the suite.
    area_known: Option<&'f str>,
    duplicated: bool,
    basis: Vec<(&'f str, usize)>,
}

/// An item key resolved through `defaults`, with the position for errors.
fn pick<'f>(
    own: Option<&'f String>,
    default: Option<&'f String>,
    item: &str,
    key: &str,
) -> (Option<&'f str>, String) {
    match (own, default) {
        (Some(value), _) => (Some(value.as_str()), format!("{item}/{key}")),
        (None, Some(value)) => (Some(value.as_str()), format!("/defaults/{key}")),
        (None, None) => (None, item.to_owned()),
    }
}

/// Stages 3 to 9 for one suite with exactly one definition.
fn check_suite<'f>(
    files: &'f [(PathBuf, TestFile)],
    definition: usize,
    documents: &mut Documents<'f, '_>,
    findings: &mut Vec<Finding>,
    coverage_errors: &mut Vec<Finding>,
    suite: &mut Suite,
) {
    let members = suite.files.clone();
    let def = &files[definition].1;
    let listed: &[String] = def.documents.as_deref().unwrap_or(&[]);
    let suite_id = suite.id.clone();

    // 3. Document references.
    for (index, target) in listed.iter().enumerate() {
        documents.check_doc(
            target,
            true,
            definition,
            format!("/documents/{index}"),
            findings,
        );
    }
    for (index, entry) in def.scope.iter().flatten().enumerate() {
        documents.check_doc(
            &entry.doc,
            listed.contains(&entry.doc),
            definition,
            format!("/scope/{index}/doc"),
            findings,
        );
    }

    // 4. Environments and procedures.
    let environments: Vec<(usize, usize, &'f Environment)> = members
        .iter()
        .flat_map(move |&f| {
            files[f]
                .1
                .environments
                .iter()
                .flatten()
                .enumerate()
                .map(move |(i, e)| (f, i, e))
        })
        .collect();
    let mut environment_ids: HashMap<&str, usize> = HashMap::new();
    for (position, (_, _, environment)) in environments.iter().enumerate() {
        environment_ids
            .entry(environment.id.as_str())
            .or_insert(position);
    }
    for &(file, index, environment) in &environments {
        if let Some(parent) = &environment.extends
            && !environment_ids.contains_key(parent.as_str())
        {
            findings.push(Finding::error(
                E_MODEL_REF_UNKNOWN,
                file,
                format!("/environments/{index}/extends"),
                format!("environment `{parent}` is not defined in suite `{suite_id}`"),
            ));
        }
    }
    let mut cycles: Vec<BTreeSet<&str>> = Vec::new();
    for start in 0..environments.len() {
        let mut path: Vec<usize> = Vec::new();
        let mut current = start;
        loop {
            if let Some(at) = path.iter().position(|&p| p == current) {
                let set: BTreeSet<&str> = path[at..]
                    .iter()
                    .map(|&p| environments[p].2.id.as_str())
                    .collect();
                if let Some(&closing) = path.last()
                    && !cycles.contains(&set)
                {
                    let mut chain: Vec<&str> = path[at..]
                        .iter()
                        .map(|&p| environments[p].2.id.as_str())
                        .collect();
                    chain.push(environments[current].2.id.as_str());
                    let (file, index, _) = environments[closing];
                    findings.push(Finding::error(
                        E_MODEL_TEST_ENV_CYCLE,
                        file,
                        format!("/environments/{index}/extends"),
                        format!(
                            "environments extend each other in a cycle: {}",
                            chain.join(" -> ")
                        ),
                    ));
                    cycles.push(set);
                }
                break;
            }
            path.push(current);
            let Some(next) = environments[current]
                .2
                .extends
                .as_deref()
                .and_then(|parent| environment_ids.get(parent))
            else {
                break;
            };
            current = *next;
        }
    }
    for &(file, index, environment) in &environments {
        let reference = environment.reference.as_deref().and_then(|text| {
            documents.resolve(
                text,
                listed,
                file,
                format!("/environments/{index}/reference"),
                findings,
            )
        });
        if let Some((target, _)) = reference {
            note(&mut suite.documents, target);
        }
        suite.environments.push(Referenced {
            file,
            index,
            reference: reference.map(|(doc, heading)| HeadingAt {
                doc: doc.to_owned(),
                heading,
            }),
        });
    }
    let mut procedure_ids: HashSet<&str> = HashSet::new();
    for &file in &members {
        for (index, procedure) in files[file].1.procedures.iter().flatten().enumerate() {
            procedure_ids.insert(&procedure.id);
            let reference = procedure.reference.as_deref().and_then(|text| {
                documents.resolve(
                    text,
                    listed,
                    file,
                    format!("/procedures/{index}/reference"),
                    findings,
                )
            });
            if let Some((target, _)) = reference {
                note(&mut suite.documents, target);
            }
            suite.procedures.push(Referenced {
                file,
                index,
                reference: reference.map(|(doc, heading)| HeadingAt {
                    doc: doc.to_owned(),
                    heading,
                }),
            });
        }
    }

    // 5. Item references.
    let areas = def.areas.as_deref().unwrap_or(&[]);
    let area_ids: HashSet<&str> = areas.iter().map(|a| a.id.as_str()).collect();
    let category_ids: HashSet<&str> = def
        .categories
        .iter()
        .flatten()
        .map(|c| c.id.as_str())
        .collect();
    let method_ids: HashSet<&str> = def
        .methods
        .iter()
        .flatten()
        .map(|m| m.id.as_str())
        .collect();
    let class_ids: HashSet<&str> = def
        .classes
        .iter()
        .flatten()
        .map(|c| c.id.as_str())
        .collect();
    let mut sources: Vec<Source<'f>> = Vec::new();
    for &file in &members {
        let defaults = files[file].1.defaults.as_ref();
        for (index, item) in files[file].1.items.iter().flatten().enumerate() {
            let pointer = format!("/items/{index}");
            let (area, area_at) = pick(
                item.area.as_ref(),
                defaults.and_then(|d| d.area.as_ref()),
                &pointer,
                "area",
            );
            let (category, category_at) = pick(
                item.category.as_ref(),
                defaults.and_then(|d| d.category.as_ref()),
                &pointer,
                "category",
            );
            let (environment, environment_at) = pick(
                item.environment.as_ref(),
                defaults.and_then(|d| d.environment.as_ref()),
                &pointer,
                "environment",
            );
            let (method, method_at) = pick(
                item.method.as_ref(),
                defaults.and_then(|d| d.method.as_ref()),
                &pointer,
                "method",
            );
            for (key, value, at, known) in [
                ("area", area, area_at, &area_ids),
                ("category", category, category_at, &category_ids),
                ("method", method, method_at, &method_ids),
            ] {
                match value {
                    None => findings.push(Finding::error(
                        E_MODEL_REF_UNKNOWN,
                        file,
                        at,
                        format!("item has no `{key}`; set it on the item or in `defaults`"),
                    )),
                    Some(value) if !known.contains(value) => findings.push(Finding::error(
                        E_MODEL_REF_UNKNOWN,
                        file,
                        at,
                        format!("{key} `{value}` is not defined in suite `{suite_id}`"),
                    )),
                    Some(_) => {}
                }
            }
            if !class_ids.contains(item.class.as_str()) {
                findings.push(Finding::error(
                    E_MODEL_REF_UNKNOWN,
                    file,
                    format!("{pointer}/class"),
                    format!(
                        "class `{}` is not defined in suite `{suite_id}`",
                        item.class
                    ),
                ));
            }
            if let Some(value) = environment
                && !environment_ids.contains_key(value)
            {
                findings.push(Finding::error(
                    E_MODEL_REF_UNKNOWN,
                    file,
                    environment_at,
                    format!("environment `{value}` is not defined in suite `{suite_id}`"),
                ));
            }
            for (position, entry) in item.preconditions.iter().flatten().enumerate() {
                if let Precondition::Procedure(reference) = entry
                    && !procedure_ids.contains(reference.procedure.as_str())
                {
                    findings.push(Finding::error(
                        E_MODEL_REF_UNKNOWN,
                        file,
                        format!("{pointer}/preconditions/{position}/procedure"),
                        format!(
                            "procedure `{}` is not defined in suite `{suite_id}`",
                            reference.procedure
                        ),
                    ));
                }
            }
            sources.push(Source {
                file,
                index,
                pointer,
                item,
                area,
                category,
                environment,
                method,
                area_known: area.filter(|a| area_ids.contains(a)),
                duplicated: false,
                basis: Vec::new(),
            });
        }
    }

    // 5. Ids.
    let id_pattern = def.id_pattern.as_deref().unwrap_or(DEFAULT_ID_PATTERN);
    let mut patterns: HashMap<&str, Option<Regex>> = HashMap::new();
    let mut base_ids: HashMap<&'f str, (usize, usize)> = HashMap::new();
    for source in &mut sources {
        let item: &'f Item = source.item;
        let Some(id) = item.id.as_deref() else {
            findings.push(
                Finding::error(
                    E_MODEL_TEST_ID_MISSING,
                    source.file,
                    source.pointer.clone(),
                    "item has no `id`",
                )
                .with_hint("run `puzzle model ids` to assign the next free ids"),
            );
            continue;
        };
        if let Some(area) = source.area_known
            && let Some(pattern) = patterns
                .entry(area)
                .or_insert_with(|| Regex::new(&anchored(id_pattern, area)).ok())
            && !pattern.is_match(id)
        {
            findings.push(Finding::error(
                E_MODEL_ID_FORMAT,
                source.file,
                format!("{}/id", source.pointer),
                format!(
                    "id `{id}` does not match the id pattern of area `{area}` (for example `{area}-001`)"
                ),
            ));
        }
        if let Some(&(file, index)) = base_ids.get(id) {
            source.duplicated = true;
            findings.push(
                Finding::error(
                    E_MODEL_ID_DUPLICATE,
                    source.file,
                    format!("{}/id", source.pointer),
                    format!("item id `{id}` is already used in suite `{suite_id}`"),
                )
                .with_related(file, format!("/items/{index}/id")),
            );
        } else {
            base_ids.insert(id, (source.file, source.index));
        }
    }
    let expanded: Vec<Vec<(String, Item)>> = sources
        .iter()
        .map(|source| {
            let mut item = source.item.clone();
            item.area = source.area.map(str::to_owned);
            item.category = source.category.map(str::to_owned);
            item.environment = source.environment.map(str::to_owned);
            item.method = source.method.map(str::to_owned);
            matrix::expand(item)
        })
        .collect();
    let mut row_ids: HashMap<&str, (usize, usize)> = HashMap::new();
    for (source, rows) in sources.iter().zip(&expanded) {
        if source.item.id.is_none() || source.duplicated {
            continue;
        }
        for (row_id, _) in rows {
            if let Some(&(file, index)) = row_ids.get(row_id.as_str()) {
                let message = if source.item.matrix.is_some() {
                    format!("expanded id `{row_id}` is already used in suite `{suite_id}`")
                } else {
                    format!(
                        "id `{row_id}` is already used by an expanded matrix row in suite `{suite_id}`"
                    )
                };
                findings.push(
                    Finding::error(
                        E_MODEL_ID_DUPLICATE,
                        source.file,
                        format!("{}/id", source.pointer),
                        message,
                    )
                    .with_related(file, format!("/items/{index}/id")),
                );
            } else {
                row_ids.insert(row_id, (source.file, source.index));
            }
        }
    }
    let known: HashSet<&str> = base_ids
        .keys()
        .copied()
        .chain(
            expanded
                .iter()
                .flatten()
                .map(|(id, _)| id.as_str())
                .filter(|id| !id.is_empty()),
        )
        .chain(sources.iter().filter_map(|s| s.item.id.as_deref()))
        .collect();
    for source in &sources {
        if let Some(after) = &source.item.after
            && !known.contains(after.as_str())
        {
            findings.push(Finding::error(
                E_MODEL_REF_UNKNOWN,
                source.file,
                format!("{}/after", source.pointer),
                format!("item `{after}` named in `after` is not defined in suite `{suite_id}`"),
            ));
        }
    }

    // 6. Basis.
    for source in &mut sources {
        let item: &'f Item = source.item;
        for (position, text) in item.basis.iter().flatten().enumerate() {
            if let Some(resolved) = documents.resolve(
                text,
                listed,
                source.file,
                format!("{}/basis/{position}", source.pointer),
                findings,
            ) {
                note(&mut suite.documents, resolved.0);
                source.basis.push(resolved);
            }
        }
    }

    // 7. Matrix.
    for source in &sources {
        findings.extend(matrix::check(source.item, source.file, &source.pointer));
    }

    // 8. Coverage.
    let mut covers = Covers::new();
    for &file in &members {
        for (index, entry) in files[file].1.coverage.iter().flatten().enumerate() {
            if let Some(key) = documents.resolve(
                &entry.basis,
                listed,
                file,
                format!("/coverage/{index}/basis"),
                findings,
            ) {
                note(&mut suite.documents, key.0);
                covers.entry(key).or_insert(Cover {
                    status: entry.status,
                    items: entry.items.as_deref().unwrap_or(&[]),
                    reason: &entry.reason,
                });
            }
        }
    }
    let mut direct = Direct::new();
    for (source, rows) in sources.iter().zip(&expanded) {
        if source.item.retired.is_some() {
            continue;
        }
        for (row_id, _) in rows.iter().filter(|(id, _)| !id.is_empty()) {
            for key in &source.basis {
                let ids = direct.entry(*key).or_default();
                if !ids.contains(row_id) {
                    ids.push(row_id.clone());
                }
            }
        }
    }
    let mut scopes = Vec::new();
    for (index, entry) in def.scope.iter().flatten().enumerate() {
        if let Some(outline) = documents.outline(&entry.doc) {
            note(&mut suite.documents, &entry.doc);
            scopes.push(Scope {
                entry: index,
                doc: &entry.doc,
                outline,
                sections: &entry.sections,
            });
        }
    }
    suite.coverage = coverage::compute(&scopes, &direct, &covers);
    for row in &suite.coverage {
        if row.status != coverage::Status::Missing {
            continue;
        }
        let Some(scope) = scopes.iter().find(|s| s.doc == row.doc) else {
            continue;
        };
        coverage_errors.push(Finding::error(
            E_MODEL_TEST_COVERAGE,
            definition,
            format!("/scope/{}", row.entry),
            format!(
                "{} {} has neither an item nor a coverage entry",
                scope.outline.title(),
                basis::heading_label(scope.outline, row.heading)
            ),
        ));
    }

    // 9. Quality.
    let blocks: Vec<(usize, &Quality)> = members
        .iter()
        .filter_map(|&f| files[f].1.quality.as_ref().map(|q| (f, q)))
        .collect();
    let mut pointers: Vec<(usize, String)> = Vec::new();
    for &(file, block) in &blocks {
        for (kind, count) in [
            ("marks", block.marks.len()),
            ("axes", block.axes.len()),
            ("characteristics", block.characteristics.len()),
        ] {
            pointers.extend((0..count).map(|i| (file, format!("/quality/{kind}/{i}"))));
        }
    }
    let table = (!blocks.is_empty()).then(|| {
        let mut slots = pointers.iter();
        let mut table = Table {
            marks: Vec::new(),
            axes: Vec::new(),
            characteristics: Vec::new(),
            anchor: blocks
                .iter()
                .find(|(_, block)| !block.characteristics.is_empty())
                .map_or((blocks[0].0, "/quality"), |&(file, _)| {
                    (file, "/quality/characteristics")
                }),
        };
        for &(file, block) in &blocks {
            for value in &block.marks {
                if let Some((_, pointer)) = slots.next() {
                    table.marks.push(At {
                        file,
                        pointer,
                        value,
                    });
                }
            }
            for value in &block.axes {
                if let Some((_, pointer)) = slots.next() {
                    table.axes.push(At {
                        file,
                        pointer,
                        value,
                    });
                }
            }
            for value in &block.characteristics {
                if let Some((_, pointer)) = slots.next() {
                    table.characteristics.push(At {
                        file,
                        pointer,
                        value,
                    });
                }
            }
        }
        table
    });
    let items: Vec<QualityItem<'_>> = sources
        .iter()
        .map(|source| QualityItem {
            file: source.file,
            pointer: &source.pointer,
            area: source.area_known,
            retired: source.item.retired.is_some(),
            quality: source.item.quality.as_deref(),
        })
        .collect();
    findings.extend(quality::check(table.as_ref(), areas, &items));

    // Rows for export.
    for (source, rows) in sources.iter().zip(expanded) {
        let basis: Vec<HeadingAt> = source
            .basis
            .iter()
            .map(|&(doc, heading)| HeadingAt {
                doc: doc.to_owned(),
                heading,
            })
            .collect();
        for (id, _) in rows {
            suite.rows.push(Row {
                id,
                basis: basis.clone(),
            });
        }
    }
}

/// The `requirements` and `case` rules of every source item, once per item
/// (whether or not the item has an element): each `requirements` entry must
/// name a requirement element and `case` must name a `test.case`. A retired
/// item's `requirements` are still checked (it carries no `verifies` link).
/// `kind_of` answers an element id's kind.
pub(crate) fn check_links<'k>(
    files: &[(PathBuf, TestFile)],
    kind_of: &dyn Fn(&str) -> Option<&'k str>,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut check = |file: usize, pointer: String, target: &str, kind: &str| match kind_of(target) {
        None => findings.push(Finding::error(
            E_MODEL_LINK_UNKNOWN,
            file,
            pointer,
            format!("`{target}` is not an element of the model"),
        )),
        Some(found) if found != kind => findings.push(Finding::error(
            E_MODEL_LINK_KIND,
            file,
            pointer,
            format!("`{target}` is a `{found}`, not a `{kind}`"),
        )),
        Some(_) => {}
    };
    for (index, (_, file)) in files.iter().enumerate() {
        for (i, item) in file.items.iter().flatten().enumerate() {
            for (j, target) in item.requirements.iter().flatten().enumerate() {
                check(
                    index,
                    format!("/items/{i}/requirements/{j}"),
                    target,
                    "requirements.requirement",
                );
            }
            if let Some(case) = &item.case {
                check(index, format!("/items/{i}/case"), case, "test.case");
            }
        }
    }
    findings
}

#[cfg(test)]
mod tests {
    use puzzle_diag::codes::{E_MODEL_TEST_MATRIX, E_MODEL_TEST_QUALITY, W_MODEL_TEST_QUALITY_GAP};

    use super::super::basis::fixture::{TestDocs, TestOutline};
    use super::*;

    const DEFINITION: &str = "format: puzzle-test/v1
suite: sys
title: Sensor Gateway system test
product: Sensor Gateway
purpose: Confirm the specification.
documents: [spec]
scope:
  - doc: spec
    sections: ['3.']
categories: [{id: func, tab: Function, description: Functional tests}]
areas: [{id: PWR, label: Power}, {id: NET, label: Network}]
methods: [{id: manual, label: Manual}]
classes: [{id: normal}, {id: abnormal}]
";

    const BODY: &[&str] = &[
        "group: g",
        "title: t",
        "class: normal",
        "summary: s",
        "steps: [a]",
        "expected: [b]",
    ];

    /// An items file of suite `sys` (with `extra` top-level lines first);
    /// each item gets the `BODY` keys it does not set itself.
    fn items(extra: &str, items: &[&[&str]]) -> String {
        let mut text = format!("format: puzzle-test/v1\nsuite: sys\n{extra}items:\n");
        for item in items {
            let own = |line: &&str| {
                let key = line.split(':').next().unwrap_or_default();
                item.iter().any(|l| l.split(':').next() == Some(key))
            };
            let lines: Vec<&str> = item
                .iter()
                .copied()
                .chain(BODY.iter().copied().filter(|l| !own(l)))
                .collect();
            for (index, line) in lines.iter().enumerate() {
                text.push_str(if index == 0 { "  - " } else { "    " });
                text.push_str(line);
                text.push('\n');
            }
        }
        text
    }

    fn outline() -> TestOutline {
        TestOutline::new(
            "Spec",
            &[
                (2, "3.", "Boot"),                // 0
                (3, "3.1.", "Power-on sequence"), // 1
                (3, "3.2.", "Self test"),         // 2
                (2, "4.", "Recovery"),            // 3
                (3, "4.1.", "Power-on sequence"), // 4
            ],
        )
    }

    fn docs() -> TestDocs {
        TestDocs::default().with("spec", outline())
    }

    fn load(texts: &[&str]) -> Vec<(PathBuf, TestFile)> {
        texts
            .iter()
            .enumerate()
            .map(|(index, text)| {
                (
                    PathBuf::from(format!("model/test/{index}.yml")),
                    super::super::types::tests::parse(text).unwrap(),
                )
            })
            .collect()
    }

    fn run_with(texts: &[&str], docs: &TestDocs) -> Validation {
        validate(&load(texts), docs)
    }

    fn run(texts: &[&str]) -> Validation {
        run_with(texts, &docs())
    }

    fn found(validation: &Validation) -> Vec<(&'static str, usize, &str)> {
        validation
            .findings
            .iter()
            .map(|f| (f.code, f.file, f.pointer.as_str()))
            .collect()
    }

    /// Two items covering every section of `3.`.
    fn clean_items() -> String {
        items(
            "defaults: {category: func, method: manual}\n",
            &[
                &[
                    "id: PWR-001",
                    "area: PWR",
                    "basis: ['spec#Boot > Power-on sequence']",
                ],
                &["id: NET-001", "area: NET", "basis: ['spec#Self test']"],
            ],
        )
    }

    #[test]
    fn a_clean_suite_has_rows_in_file_order_and_coverage() {
        let validation = run(&[DEFINITION, &clean_items()]);
        assert!(validation.findings.is_empty(), "{:?}", validation.findings);
        assert!(validation.coverage_errors.is_empty());
        let suite = &validation.suites[0];
        assert_eq!(suite.id, "sys");
        assert_eq!(suite.definition, Some(0));
        let ids: Vec<&str> = suite.rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["PWR-001", "NET-001"]);
        assert_eq!(
            suite.rows[0].basis,
            [HeadingAt {
                doc: "spec".into(),
                heading: 1
            }]
        );
        let coverage: Vec<(usize, coverage::Status)> = suite
            .coverage
            .iter()
            .map(|r| (r.heading, r.status))
            .collect();
        assert_eq!(
            coverage,
            [
                (0, coverage::Status::Item),
                (1, coverage::Status::Item),
                (2, coverage::Status::Item)
            ]
        );
        assert_eq!(suite.documents, ["spec"]);
    }

    #[test]
    fn defaults_apply_per_file_and_own_values_win() {
        let text = items(
            "defaults: {area: PWR, category: func, method: manual}\n",
            &[
                &["id: PWR-001", "basis: ['spec#Boot > Power-on sequence']"],
                &["id: NET-001", "area: NET", "basis: ['spec#Self test']"],
                &["id: PWR-002", "area: XYZ"],
            ],
        );
        let validation = run(&[DEFINITION, &text]);
        assert_eq!(
            found(&validation),
            [(E_MODEL_REF_UNKNOWN, 1, "/items/2/area")]
        );
    }

    #[test]
    fn unknown_default_is_reported_at_defaults() {
        let text = items(
            "defaults: {area: XYZ, category: func, method: manual}\n",
            &[&["id: PWR-001", "basis: ['spec#Boot']"]],
        );
        let validation = run(&[DEFINITION, &text]);
        assert_eq!(
            found(&validation),
            [(E_MODEL_REF_UNKNOWN, 1, "/defaults/area")]
        );
    }

    #[test]
    fn item_reference_errors() {
        let text = items(
            "defaults: {category: func, method: manual}\n",
            &[
                &["id: PWR-001", "basis: ['spec#Boot']"],
                &[
                    "id: PWR-002",
                    "area: PWR",
                    "class: odd",
                    "basis: ['spec#Boot']",
                ],
                &[
                    "id: PWR-003",
                    "area: PWR",
                    "environment: bench",
                    "basis: ['spec#Boot']",
                ],
                &[
                    "id: PWR-004",
                    "area: PWR",
                    "category: perf",
                    "method: robot",
                    "preconditions: [{procedure: P-NOPE}]",
                    "basis: ['spec#Boot']",
                ],
            ],
        );
        let validation = run(&[DEFINITION, &text]);
        assert_eq!(
            found(&validation),
            [
                (E_MODEL_REF_UNKNOWN, 1, "/items/0"),
                (E_MODEL_REF_UNKNOWN, 1, "/items/1/class"),
                (E_MODEL_REF_UNKNOWN, 1, "/items/2/environment"),
                (E_MODEL_REF_UNKNOWN, 1, "/items/3/category"),
                (E_MODEL_REF_UNKNOWN, 1, "/items/3/method"),
                (E_MODEL_REF_UNKNOWN, 1, "/items/3/preconditions/0/procedure"),
            ]
        );
    }

    #[test]
    fn suite_without_definition() {
        let validation = run(&[&clean_items()]);
        assert_eq!(found(&validation), [(E_MODEL_TEST_SUITE, 0, "/suite")]);
    }

    #[test]
    fn suite_defined_twice_stops_later_stages() {
        let text = items("", &[&["area: NOPE"]]);
        let validation = run(&[DEFINITION, DEFINITION, &text]);
        assert_eq!(found(&validation), [(E_MODEL_TEST_SUITE, 1, "/title")]);
        assert_eq!(validation.findings[0].related, Some((0, "/title".into())));
    }

    #[test]
    fn duplicate_profile_id() {
        let definition = format!(
            "{DEFINITION}profiles:\n  - {{id: v1, label: One, exclusions: []}}\n  - {{id: v1, label: Again, exclusions: []}}\n"
        );
        let validation = run(&[&definition, &clean_items()]);
        assert_eq!(
            found(&validation),
            [(E_MODEL_ID_DUPLICATE, 0, "/profiles/1/id")]
        );
    }

    #[test]
    fn shape_errors_stop_everything() {
        let no_suite = "format: puzzle-test/v1\nenvironments: [{id: bench, title: Bench}]\n";
        let stray_key = "format: puzzle-test/v1\nsuite: sys\nproduct: Elsewhere\n";
        let bad_pattern = DEFINITION.replace("documents:", "id-pattern: '{area}-(\\d'\ndocuments:");
        let validation = run(&[&bad_pattern, no_suite, stray_key]);
        assert_eq!(
            found(&validation),
            [
                (E_MODEL_SCHEMA, 0, "/id-pattern"),
                (E_MODEL_SCHEMA, 1, ""),
                (E_MODEL_SCHEMA, 2, "/product"),
            ]
        );
    }

    #[test]
    fn a_cases_only_file_needs_no_suite() {
        let cases = "format: puzzle-test/v1\ncases:\n  - id: TC-PWR-001\n";
        let validation = run(&[DEFINITION, &clean_items(), cases]);
        assert!(validation.findings.is_empty());
    }

    #[test]
    fn document_references() {
        let definition = DEFINITION
            .replace("documents: [spec]", "documents: [spec, manual, broken]")
            .replace(
                "  - doc: spec\n",
                "  - doc: spec\n    sections: ['9.']\n  - doc: other\n",
            );
        let docs = docs().unreadable("broken", "include not found");
        let validation = run_with(&[&definition, &clean_items()], &docs);
        assert_eq!(
            found(&validation),
            [
                (E_MODEL_BASIS_DOC, 0, "/documents/1"),
                (E_MODEL_BASIS_DOC, 0, "/documents/2"),
                (E_MODEL_BASIS_DOC, 0, "/scope/1/doc"),
            ]
        );
        assert!(validation.findings[1].message.contains("include not found"));
    }

    #[test]
    fn basis_errors() {
        let text = items(
            "defaults: {area: PWR, category: func, method: manual}\n",
            &[&[
                "id: PWR-001",
                "basis: ['spec Boot', '#Boot', 'spec#A >  > B', 'nope#Boot', 'spec#Missing', 'spec#Power-on sequence', 'spec#Boot']",
            ]],
        );
        let definition = DEFINITION.replace("documents: [spec]", "documents: [spec]\n");
        let other = TestDocs::default()
            .with("spec", outline())
            .with("nope", outline());
        let validation = run_with(&[&definition, &text], &other);
        assert_eq!(
            found(&validation),
            [
                (E_MODEL_BASIS_FORMAT, 1, "/items/0/basis/0"),
                (E_MODEL_BASIS_FORMAT, 1, "/items/0/basis/1"),
                (E_MODEL_BASIS_FORMAT, 1, "/items/0/basis/2"),
                (E_MODEL_BASIS_DOC, 1, "/items/0/basis/3"),
                (E_MODEL_BASIS_NOT_FOUND, 1, "/items/0/basis/4"),
                (E_MODEL_BASIS_AMBIGUOUS, 1, "/items/0/basis/5"),
            ]
        );
        assert!(validation.findings[3].message.contains("not listed"));
        let ambiguous = &validation.findings[5];
        assert!(ambiguous.message.contains("Boot > Power-on sequence"));
        assert!(ambiguous.message.contains("Recovery > Power-on sequence"));
        assert!(ambiguous.hint.is_some());
        let undefined = run(&[DEFINITION, &text]);
        assert!(
            undefined
                .findings
                .iter()
                .any(|f| f.pointer == "/items/0/basis/3" && f.message.contains("not defined"))
        );
    }

    #[test]
    fn environments_extends_and_references() {
        let text = "format: puzzle-test/v1\nsuite: sys\nenvironments:\n  - {id: a, title: A, extends: b}\n  - {id: b, title: B, extends: a}\n  - {id: c, title: C, extends: c}\n  - {id: d, title: D, extends: nowhere}\n  - {id: e, title: E, reference: 'spec#Self test'}\nprocedures:\n  - {id: P-RESET, title: Reset, steps: [x], reference: 'spec#Nowhere'}\n";
        let validation = run(&[DEFINITION, &clean_items(), text]);
        assert_eq!(
            found(&validation),
            [
                (E_MODEL_REF_UNKNOWN, 2, "/environments/3/extends"),
                (E_MODEL_TEST_ENV_CYCLE, 2, "/environments/1/extends"),
                (E_MODEL_TEST_ENV_CYCLE, 2, "/environments/2/extends"),
                (E_MODEL_BASIS_NOT_FOUND, 2, "/procedures/0/reference"),
            ]
        );
        assert!(validation.findings[1].message.contains("a -> b -> a"));
        assert!(validation.findings[2].message.contains("c -> c"));
        let suite = &validation.suites[0];
        assert_eq!(
            suite.environments[4].reference,
            Some(HeadingAt {
                doc: "spec".into(),
                heading: 2
            })
        );
        assert_eq!(suite.procedures[0].reference, None);
    }

    #[test]
    fn id_rules() {
        let text = items(
            "defaults: {area: PWR, category: func, method: manual}\n",
            &[
                &["basis: ['spec#Boot']"],
                &["id: PWR-01", "basis: ['spec#Boot']"],
                &["id: pwr-001", "basis: ['spec#Boot']"],
                &["id: PWR-001", "basis: ['spec#Boot']"],
                &["id: PWR-001", "basis: ['spec#Boot']"],
            ],
        );
        let validation = run(&[DEFINITION, &text]);
        assert_eq!(
            found(&validation),
            [
                (E_MODEL_TEST_ID_MISSING, 1, "/items/0"),
                (E_MODEL_ID_FORMAT, 1, "/items/1/id"),
                (E_MODEL_ID_FORMAT, 1, "/items/2/id"),
                (E_MODEL_ID_DUPLICATE, 1, "/items/4/id"),
            ]
        );
        assert!(
            validation.findings[0]
                .hint
                .as_deref()
                .unwrap()
                .contains("puzzle model ids")
        );
        assert_eq!(
            validation.findings[3].related,
            Some((1, "/items/3/id".into()))
        );
    }

    #[test]
    fn expanded_id_collides_with_a_later_explicit_id() {
        let definition = DEFINITION.replace(
            "documents:",
            "id-pattern: '{area}-\\d{3}(-[A-Z0-9]+)?'\ndocuments:",
        );
        let text = items(
            "defaults: {area: PWR, category: func, method: manual}\n",
            &[
                &[
                    "id: PWR-001",
                    "title: '{v}'",
                    "matrix: {v: [A, B]}",
                    "basis: ['spec#Boot']",
                ],
                &["id: PWR-001-B", "basis: ['spec#Boot']"],
            ],
        );
        let validation = run(&[&definition, &text]);
        assert_eq!(
            found(&validation),
            [(E_MODEL_ID_DUPLICATE, 1, "/items/1/id")]
        );
        let ids: Vec<&str> = validation.suites[0]
            .rows
            .iter()
            .map(|r| r.id.as_str())
            .collect();
        assert_eq!(ids, ["PWR-001-A", "PWR-001-B", "PWR-001-B"]);
    }

    #[test]
    fn after_accepts_base_and_expanded_ids() {
        let text = items(
            "defaults: {area: PWR, category: func, method: manual}\n",
            &[
                &[
                    "id: PWR-001",
                    "title: '{v}'",
                    "matrix: {v: [A, B]}",
                    "basis: ['spec#Boot']",
                ],
                &["id: PWR-002", "after: PWR-001", "basis: ['spec#Boot']"],
                &["id: PWR-003", "after: PWR-001-B", "basis: ['spec#Boot']"],
                &["id: PWR-004", "after: PWR-009", "basis: ['spec#Boot']"],
            ],
        );
        let validation = run(&[DEFINITION, &text]);
        assert_eq!(
            found(&validation),
            [(E_MODEL_REF_UNKNOWN, 1, "/items/3/after")]
        );
    }

    #[test]
    fn matrix_rules_run_per_item() {
        let text = items(
            "defaults: {area: PWR, category: func, method: manual}\n",
            &[&[
                "id: PWR-001",
                "title: '{v}'",
                "matrix: {v: [A, a-b]}",
                "basis: ['spec#Boot']",
            ]],
        );
        let validation = run(&[DEFINITION, &text]);
        assert_eq!(
            found(&validation),
            [(E_MODEL_TEST_MATRIX, 1, "/items/0/matrix/v/1")]
        );
    }

    #[test]
    fn uncovered_sections_are_deferred() {
        let text = items(
            "defaults: {category: func, method: manual}\ncoverage:\n  - {basis: 'spec#Missing', status: excluded, reason: n/a}\n",
            &[&[
                "id: PWR-001",
                "area: PWR",
                "basis: ['spec#Boot > Power-on sequence']",
            ]],
        );
        let validation = run(&[DEFINITION, &text]);
        assert_eq!(
            found(&validation),
            [(E_MODEL_BASIS_NOT_FOUND, 1, "/coverage/0/basis")]
        );
        let missing: Vec<(&str, usize, &str)> = validation
            .coverage_errors
            .iter()
            .map(|f| (f.code, f.file, f.pointer.as_str()))
            .collect();
        assert_eq!(
            missing,
            [
                (E_MODEL_TEST_COVERAGE, 0, "/scope/0"),
                (E_MODEL_TEST_COVERAGE, 0, "/scope/0"),
            ]
        );
        assert_eq!(
            validation.coverage_errors[0].message,
            "Spec 3. Boot has neither an item nor a coverage entry"
        );
        assert!(
            validation.coverage_errors[1]
                .message
                .contains("3.2. Self test")
        );
    }

    #[test]
    fn coverage_entry_covers_a_section() {
        let text = items(
            "defaults: {category: func, method: manual}\ncoverage:\n  - {basis: 'spec#Self test', status: elsewhere, reason: Lab test, items: [LAB-001]}\n",
            &[&[
                "id: PWR-001",
                "area: PWR",
                "basis: ['spec#Boot > Power-on sequence']",
            ]],
        );
        let validation = run(&[DEFINITION, &text]);
        assert!(validation.findings.is_empty());
        assert!(validation.coverage_errors.is_empty());
        let row = &validation.suites[0].coverage[2];
        assert_eq!(row.status, coverage::Status::Elsewhere);
        assert_eq!(row.items, ["LAB-001"]);
    }

    #[test]
    fn retired_items_do_not_cover() {
        let text = items(
            "defaults: {category: func, method: manual}\n",
            &[
                &[
                    "id: PWR-001",
                    "area: PWR",
                    "basis: ['spec#Boot > Power-on sequence']",
                ],
                &[
                    "id: NET-001",
                    "area: NET",
                    "retired: replaced",
                    "basis: ['spec#Self test']",
                ],
            ],
        );
        let validation = run(&[DEFINITION, &text]);
        assert!(validation.findings.is_empty());
        assert_eq!(validation.coverage_errors.len(), 2);
        assert_eq!(validation.suites[0].rows.len(), 2);
    }

    #[test]
    fn quality_rules_are_applied() {
        let quality = "format: puzzle-test/v1\nsuite: sys\nquality:\n  marks: [{id: new, meaning: New}, {id: na, meaning: Not needed, none: true}]\n  axes: [{id: Q1, group: Function, title: Correctness}]\n  characteristics: [{id: Q1, check: Values, marks: {PWR: new}}]\n";
        let validation = run(&[DEFINITION, &clean_items(), quality]);
        assert_eq!(
            found(&validation),
            [
                (E_MODEL_TEST_QUALITY, 1, "/items/0"),
                (E_MODEL_TEST_QUALITY, 1, "/items/1"),
                (
                    W_MODEL_TEST_QUALITY_GAP,
                    2,
                    "/quality/characteristics/0/marks/PWR"
                ),
            ]
        );
    }

    #[test]
    fn check_links_validates_every_source_item_once() {
        let text = items(
            "defaults: {area: PWR, category: func, method: manual}\ncases:\n  - {id: TC-PWR-001, requirements: [REQ-NONE]}\n",
            &[
                &[
                    "id: PWR-001",
                    "requirements: [REQ-NONE]",
                    "case: REQ-PWR-001",
                ],
                &[
                    "id: PWR-002",
                    "requirements: [REQ-PWR-001, TC-PWR-001, REQ-NONE]",
                    "case: TC-NONE",
                    "retired: Replaced",
                ],
                &["requirements: [REQ-PWR-001, REQ-NONE]", "case: TC-PWR-001"],
            ],
        );
        let files = load(&[&text]);
        let kind_of = |id: &str| match id {
            "REQ-PWR-001" | "REQ-PWR-009" => Some("requirements.requirement"),
            "TC-PWR-001" => Some("test.case"),
            _ => None,
        };
        let findings = check_links(&files, &kind_of);
        let found: Vec<(&str, &str)> = findings
            .iter()
            .map(|f| (f.code, f.pointer.as_str()))
            .collect();
        // Every item's requirements and case are checked here, including
        // retired and id-less items; no element link is checked again.
        assert_eq!(
            found,
            [
                (E_MODEL_LINK_UNKNOWN, "/items/0/requirements/0"),
                (E_MODEL_LINK_KIND, "/items/0/case"),
                (E_MODEL_LINK_KIND, "/items/1/requirements/1"),
                (E_MODEL_LINK_UNKNOWN, "/items/1/requirements/2"),
                (E_MODEL_LINK_UNKNOWN, "/items/1/case"),
                (E_MODEL_LINK_UNKNOWN, "/items/2/requirements/1"),
            ]
        );
    }
}
