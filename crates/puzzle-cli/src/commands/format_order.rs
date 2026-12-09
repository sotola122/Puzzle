//! Section numbers in document order.
//!
//! The build numbers the sections of a document across the files that its
//! entry file includes, so `puzzle format` must too: it walks each target's entry
//! file and its `[include]` files in the order of the assembled document,
//! carrying the counters from one file into the next.
//!
//! A file is numbered by the target whose root holds it, or, when no target's
//! root holds it, by the first target whose document includes it. A file that
//! several places include keeps the numbers of its first place. A file that no
//! document includes is numbered on its own, by its target's `[numbering]`.
//!
//! A file's numbers depend on the counters it starts from, but what it does to
//! them does not (see `SectionEffect`), so a file that several places include
//! is numbered once and later places only advance the counters. The walk keeps
//! its own stack of files, and gives up on includes nested too deep.
//!
//! `--section-numbers remove` takes the same walk. A chapter H1 of an included
//! file loses its number there as it does in the document, and only the
//! document's own title is left alone; per file, every file's first H1 would
//! look like a title.
//!
//! When a document cannot be walked, none of the files it reaches is written,
//! whichever target holds them, including the ones the walk stopped before
//! reaching.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use puzzle_config::{Numbering, Target, Workspace};
use puzzle_diag::{Diagnostic, Span, codes};
use puzzle_doc::IncludeLine;
use puzzle_fmt::{
    CounterOverflow, FormatConfig, NumberMode, SectionCounters, SectionEffect, SectionPass,
};

use super::format::{config_for, number_mode};
use crate::args::SectionNumbersArg;
use crate::files::{read_text, target_of};

/// What the walks decided.
#[derive(Default)]
pub struct Plan {
    numbered: HashMap<PathBuf, String>,
    /// Files that must not be written: the documents they belong to cannot be
    /// walked, so any numbers would disagree with the build's.
    pub excluded: HashSet<PathBuf>,
    /// Why a document could not be walked.
    pub errors: Vec<Diagnostic>,
}

impl Plan {
    /// The formatted and numbered text of `path`, when a walk produced it.
    pub fn take(&mut self, path: &Path) -> Option<String> {
        self.numbered.remove(path)
    }
}

/// A file read and formatted without numbering.
struct Loaded {
    text: String,
    /// False when the text could not be formatted. Its headings still count,
    /// but the file is not written.
    formatted: bool,
}

type Cache = HashMap<PathBuf, Rc<Loaded>>;

/// Walks the documents of `targets` and numbers the files among `files` they
/// reach. `flag` is `--section-numbers`.
pub fn plan(
    workspace: &Workspace,
    targets: &[&Target],
    files: &[PathBuf],
    flag: Option<SectionNumbersArg>,
) -> Plan {
    let names: HashMap<PathBuf, PathBuf> = files
        .iter()
        .filter_map(|f| fs::canonicalize(f).ok().map(|c| (c, f.clone())))
        .collect();
    let mut cache = Cache::new();
    let mut plan = Plan::default();

    for target in targets {
        let numbering = target.profile.numbering;
        let mode = number_mode(flag, numbering.enabled);
        if mode == NumberMode::Keep {
            continue;
        }
        let mut walk = Walk {
            names: &names,
            cache: &mut cache,
            stage: config_for(workspace, Numbering::default()),
            config: config_for(workspace, numbering),
            mode,
            on_stack: HashSet::new(),
            effects: HashMap::new(),
            seen: HashSet::new(),
            numbered: Vec::new(),
            errors: Vec::new(),
            halted: false,
        };
        walk.run(&target.entry);
        // The walk stops at its first fatal error, so the files after it have
        // not been visited; a scan of the includes finds them all.
        let reachable = if walk.errors.is_empty() {
            HashSet::new()
        } else {
            walk.reachable(&target.entry)
        };
        let Walk {
            seen,
            numbered,
            errors,
            ..
        } = walk;

        let owned = |file: &Path| match target_of(workspace, file) {
            Some(owner) => owner.id == target.id,
            None => true,
        };
        if errors.is_empty() {
            for (path, text) in numbered {
                let Some(file) = names.get(&path) else {
                    continue;
                };
                if owned(file) && !plan.numbered.contains_key(file) {
                    plan.numbered.insert(file.clone(), text);
                }
            }
        } else {
            plan.errors.extend(errors);
            // A file that a failed document reaches is not written, whichever
            // target holds it: the target that holds it may be fine, but the
            // file is numbered by the document that failed too, and its
            // numbers would disagree with that document's build.
            let reached = reachable.iter().chain(&seen).filter_map(|p| names.get(p));
            let held = files
                .iter()
                .filter(|f| target_of(workspace, f).is_some_and(|owner| owner.id == target.id));
            plan.excluded.extend(reached.chain(held).cloned());
        }
    }
    plan
}

/// How deep includes may nest before the walk gives up, as a document that
/// nests that deep is more likely a mistake than a book.
const MAX_INCLUDE_DEPTH: usize = 64;

/// A file being numbered, with what its pass needs to carry on.
struct Frame {
    path: PathBuf,
    loaded: Rc<Loaded>,
    includes: Vec<IncludeLine>,
    pass: SectionPass,
    /// The counters the file started from.
    entry: SectionCounters,
    /// Whether this is the first place the file stands, so that its numbered
    /// text is the one written.
    first: bool,
    /// How many files deep the includes under this file go, itself counted.
    height: usize,
}

/// What numbering a file does, and how deep its includes nest. A file included
/// again from the same title state advances the counters by the effect, and
/// has to fit the depth limit with the height, as walking it again would.
#[derive(Clone, Copy)]
struct Known {
    effect: SectionEffect,
    height: usize,
}

struct Walk<'a> {
    /// The files `format` may write, by canonical path.
    names: &'a HashMap<PathBuf, PathBuf>,
    cache: &'a mut Cache,
    /// Formatting without section numbers.
    stage: FormatConfig,
    /// The target's `[numbering]`.
    config: FormatConfig,
    mode: NumberMode,
    /// The files being numbered, which a file may not include again.
    on_stack: HashSet<PathBuf>,
    /// What numbering a file does to the counters, by the file and whether the
    /// document title was passed when it started. A file included again
    /// advances the counters by its effect instead of being numbered again.
    effects: HashMap<(PathBuf, bool), Known>,
    /// Every file reached.
    seen: HashSet<PathBuf>,
    /// The numbered text of each file at its first place.
    numbered: Vec<(PathBuf, String)>,
    errors: Vec<Diagnostic>,
    /// The walk found an error that makes going on pointless.
    halted: bool,
}

impl Walk<'_> {
    fn run(&mut self, entry: &Path) {
        match fs::canonicalize(entry) {
            Ok(entry) if entry.is_file() => self.walk(&entry),
            _ => self.errors.push(Diagnostic::new(
                codes::E_TARGET_ROOT,
                format!("entry file not found: {}", entry.display()),
            )),
        }
    }

    fn load(&mut self, path: &Path) -> Result<Rc<Loaded>, Diagnostic> {
        if let Some(loaded) = self.cache.get(path) {
            return Ok(Rc::clone(loaded));
        }
        let raw = read_text(path)?;
        let loaded = Rc::new(
            match puzzle_fmt::try_format(&raw, &self.stage, NumberMode::Keep) {
                Ok(text) => Loaded {
                    text,
                    formatted: true,
                },
                Err(_) => Loaded {
                    text: raw.replace("\r\n", "\n"),
                    formatted: false,
                },
            },
        );
        self.cache.insert(path.to_path_buf(), Rc::clone(&loaded));
        Ok(loaded)
    }

    /// Numbers the document that starts at the file `root` (canonical), each
    /// include where it stands. The files being numbered are on an explicit
    /// stack, so that a long chain of includes cannot overflow the native one.
    fn walk(&mut self, root: &Path) {
        let mut counters = SectionCounters::default();
        let mut frames: Vec<Frame> = Vec::new();
        self.enter(root, &mut counters, &mut frames, None);
        while !self.halted {
            let Some(frame) = frames.last_mut() else {
                break;
            };
            match frame.pass.advance(&frame.loaded.text, &mut counters) {
                Ok(Some(i)) => {
                    let from = frame.path.clone();
                    let at = frame.includes[i].clone();
                    self.include(&from, &at, &mut counters, &mut frames);
                }
                Ok(None) => {
                    if let Some(frame) = frames.pop() {
                        let height = frame.height;
                        let effect = self.leave(frame, &counters);
                        raise(&mut frames, height, &effect);
                    }
                }
                Err(cause) => {
                    let path = frame.path.clone();
                    self.overflow(&path, cause, None);
                }
            }
        }
    }

    /// Every file that the document starting at `entry` includes, at any depth,
    /// found by reading the include lines alone. Files that cannot be read and
    /// includes that do not resolve are skipped; the walk reports them.
    fn reachable(&mut self, entry: &Path) -> HashSet<PathBuf> {
        let mut found = HashSet::new();
        let Ok(entry) = fs::canonicalize(entry) else {
            return found;
        };
        let mut pending = vec![entry];
        while let Some(path) = pending.pop() {
            if !path.is_file() || !found.insert(path.clone()) {
                continue;
            }
            let Ok(loaded) = self.load(&path) else {
                continue;
            };
            for at in puzzle_doc::include_lines(&loaded.text) {
                if let Ok(next) = fs::canonicalize(include_path(&path, &at)) {
                    pending.push(next);
                }
            }
        }
        found
    }

    /// Fails the document: a section number would pass what a counter holds.
    fn overflow(&mut self, path: &Path, cause: CounterOverflow, span: Option<Span>) {
        let mut d = Diagnostic::new(
            codes::E_DOC_PARSE,
            format!(
                "cannot number the sections at {}: {cause}",
                self.display(path).display()
            ),
        );
        if let Some(span) = span {
            d = d.with_span(span);
        }
        self.errors.push(d);
        self.halted = true;
    }

    /// Starts numbering the file `path` (canonical) from `counters`. A file
    /// that has been numbered from the same title state only advances the
    /// counters.
    fn enter(
        &mut self,
        path: &Path,
        counters: &mut SectionCounters,
        frames: &mut Vec<Frame>,
        span: Option<Span>,
    ) {
        let key = (path.to_path_buf(), counters.title_passed());
        let known = self.effects.get(&key).copied();
        // The file stands `frames.len()` files deep, and its includes go as
        // deep below it as they did when it was numbered.
        let height = known.map_or(1, |k| k.height);
        if frames.len() + height > MAX_INCLUDE_DEPTH {
            let mut d = Diagnostic::new(
                codes::E_DOC_PARSE,
                format!(
                    "includes are nested more than {MAX_INCLUDE_DEPTH} files deep at {}",
                    self.display(path).display()
                ),
            );
            if let Some(span) = span {
                d = d.with_span(span);
            }
            self.errors.push(d);
            self.halted = true;
            return;
        }
        if let Some(known) = known {
            if let Err(cause) = known.effect.apply(counters) {
                self.overflow(path, cause, span);
                return;
            }
            raise(frames, known.height, &known.effect);
            return;
        }
        let loaded = match self.load(path) {
            Ok(loaded) => loaded,
            Err(d) => {
                // Reported once; including the file again does nothing.
                self.errors.push(d);
                let effect = SectionEffect::unchanged(counters);
                self.effects.insert(key, Known { effect, height: 1 });
                raise(frames, 1, &effect);
                return;
            }
        };
        let includes = puzzle_doc::include_lines(&loaded.text);
        let lines: Vec<usize> = includes.iter().map(|i| i.line).collect();
        let pass = SectionPass::new(&loaded.text, &self.config, self.mode, &lines);
        self.on_stack.insert(path.to_path_buf());
        frames.push(Frame {
            path: path.to_path_buf(),
            loaded,
            includes,
            pass,
            entry: *counters,
            first: self.seen.insert(path.to_path_buf()),
            height: 1,
        });
    }

    /// Ends the numbering of `frame`, whose file left the counters at `exit`,
    /// and returns what the file did to them.
    fn leave(&mut self, frame: Frame, exit: &SectionCounters) -> SectionEffect {
        let Frame {
            path,
            loaded,
            pass,
            entry,
            first,
            height,
            ..
        } = frame;
        self.on_stack.remove(&path);
        let effect = pass.effect(exit);
        self.effects.insert(
            (path.clone(), entry.title_passed()),
            Known { effect, height },
        );
        if first && loaded.formatted {
            self.numbered.push((path, pass.finish(&loaded.text)));
        }
        effect
    }

    /// Numbers the file that the include line `at` of `from` names.
    fn include(
        &mut self,
        from: &Path,
        at: &IncludeLine,
        counters: &mut SectionCounters,
        frames: &mut Vec<Frame>,
    ) {
        let span = Span {
            file: self.display(from),
            line: u32::try_from(at.line).unwrap_or(u32::MAX),
            column: 1,
        };
        let target = include_path(from, at);
        let Some(path) = fs::canonicalize(&target).ok().filter(|p| p.is_file()) else {
            self.errors.push(
                Diagnostic::new(
                    codes::E_DOC_INCLUDE_NOT_FOUND,
                    format!("include not found: {}", target.display()),
                )
                .with_span(span),
            );
            return;
        };
        if self.on_stack.contains(&path) {
            let chain: Vec<String> = frames
                .iter()
                .map(|f| &f.path)
                .chain([&path])
                .map(|p| self.display(p).display().to_string())
                .collect();
            self.errors.push(
                Diagnostic::new(
                    codes::E_DOC_INCLUDE_CYCLE,
                    format!("circular include: {}", chain.join(" -> ")),
                )
                .with_span(span),
            );
            return;
        }
        self.enter(&path, counters, frames, Some(span));
    }

    /// The path to show for a canonical `path`.
    fn display(&self, path: &Path) -> PathBuf {
        self.names
            .get(path)
            .map_or_else(|| path.to_path_buf(), Clone::clone)
    }
}

/// Where the include line `at` of the file `from` points.
fn include_path(from: &Path, at: &IncludeLine) -> PathBuf {
    from.parent().unwrap_or(Path::new("")).join(&at.target)
}

/// Notes that the file on top of `frames` includes a file whose includes go
/// `height` files deep, itself counted, and that did `effect` to the counters.
fn raise(frames: &mut [Frame], height: usize, effect: &SectionEffect) {
    if let Some(parent) = frames.last_mut() {
        parent.height = parent.height.max(height + 1);
        parent.pass.included(effect);
    }
}
