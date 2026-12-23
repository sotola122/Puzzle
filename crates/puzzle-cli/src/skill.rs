//! `puzzle --skill`: the skill for coding agents and the reference pages
//! behind it.
//!
//! The skill is `skill/SKILL.md`. A reference page is one of the user
//! documents in `docs/`, embedded in the binary and adapted for an agent when
//! printed: the pages are the single source of truth for usage.

use clap::builder::PossibleValuesParser;

/// The skill; `{{version}}` stands where the version of the binary goes.
const SKILL: &str = include_str!("../skill/SKILL.md");

/// A reference page, reached with `puzzle --skill <name>`.
pub struct Topic {
    pub name: &'static str,
    pub page: &'static str,
}

pub const TOPICS: &[Topic] = &[
    Topic {
        name: "getting-started",
        page: include_str!("../../../docs/getting-started.md"),
    },
    Topic {
        name: "writing",
        page: include_str!("../../../docs/writing.md"),
    },
    Topic {
        name: "diagrams",
        page: include_str!("../../../docs/diagrams.md"),
    },
    Topic {
        name: "configuration",
        page: include_str!("../../../docs/configuration.md"),
    },
    Topic {
        name: "commands",
        page: include_str!("../../../docs/commands.md"),
    },
    Topic {
        name: "themes",
        page: include_str!("../../../docs/themes.md"),
    },
    Topic {
        name: "lint",
        page: include_str!("../../../docs/lint.md"),
    },
    Topic {
        name: "review",
        page: include_str!("../../../docs/review.md"),
    },
    Topic {
        name: "model",
        page: include_str!("../../../docs/model.md"),
    },
    Topic {
        name: "migrating",
        page: include_str!("../../../docs/migrating.md"),
    },
];

/// The clap parser of `--skill`'s value: it rejects an unknown topic and
/// lists the valid ones.
pub fn topic_parser() -> PossibleValuesParser {
    PossibleValuesParser::new(TOPICS.iter().map(|topic| topic.name))
}

/// The text `puzzle --skill [TOPIC]` prints, or `None` for an unknown topic.
pub fn render(topic: Option<&str>, version: &str) -> Option<String> {
    let Some(name) = topic else {
        return Some(SKILL.replace("{{version}}", version));
    };
    let found = TOPICS.iter().find(|topic| topic.name == name)?;
    Some(adapt(found.page, found.name, version))
}

/// Adapts a documentation page for a reader that has no file tree around it.
///
/// Outside code, a link to another page becomes a pointer to
/// `puzzle --skill <topic>`, a link to a file that is not embedded becomes a
/// link to that file at the tag of `version`, and an image becomes its
/// alternative text. A link to a place in the same page, and a link with a
/// scheme, stay as they are. Fenced blocks and code spans are copied as
/// written: they show Markdown, they do not use it.
pub fn adapt(page: &str, current: &str, version: &str) -> String {
    let mut out = String::with_capacity(page.len());
    let mut fence: Option<(u8, usize)> = None;
    for line in page.split_inclusive('\n') {
        let (body, end) = match line.strip_suffix('\n') {
            Some(body) => (body, "\n"),
            None => (line, ""),
        };
        match (fence, fence_marker(body)) {
            (None, Some(marker)) => fence = Some(marker),
            (Some((open, len)), Some((close, run)))
                if open == close && run >= len && body.trim().bytes().all(|b| b == close) =>
            {
                fence = None;
            }
            (None, None) => {
                out.push_str(&adapt_line(body, current, version));
                out.push_str(end);
                continue;
            }
            _ => {}
        }
        out.push_str(line);
    }
    out
}

/// The fence character and length when the line opens or closes a fence.
fn fence_marker(line: &str) -> Option<(u8, usize)> {
    let trimmed = line.trim_start();
    let first = *trimmed.as_bytes().first()?;
    if first != b'`' && first != b'~' {
        return None;
    }
    let run = trimmed.bytes().take_while(|&b| b == first).count();
    (run >= 3).then_some((first, run))
}

fn adapt_line(line: &str, current: &str, version: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut at = 0;
    while at < line.len() {
        let rest = &line[at..];
        if rest.starts_with('`') {
            let len = code_span_len(rest);
            out.push_str(&rest[..len]);
            at += len;
            continue;
        }
        let (image, candidate) = match rest.strip_prefix('!') {
            Some(after) if after.starts_with('[') => (true, after),
            _ => (false, rest),
        };
        if let Some(link) = Link::parse(candidate) {
            out.push_str(&link.replacement(image, current, version));
            at += usize::from(image) + link.len;
            continue;
        }
        let len = rest.chars().next().map_or(1, char::len_utf8);
        out.push_str(&rest[..len]);
        at += len;
    }
    out
}

/// The length of the code span at the start of `text`, or of its opening
/// backticks when it never closes.
fn code_span_len(text: &str) -> usize {
    let run = text.bytes().take_while(|&b| b == b'`').count();
    let mut at = run;
    while let Some(found) = text[at..].find('`') {
        let start = at + found;
        let len = text[start..].bytes().take_while(|&b| b == b'`').count();
        if len == run {
            return start + len;
        }
        at = start + len;
    }
    run
}

/// An inline link `[label](destination "title")`.
struct Link<'a> {
    label: &'a str,
    destination: &'a str,
    /// Bytes from the `[` to the closing `)`.
    len: usize,
}

impl<'a> Link<'a> {
    /// Parses the link that starts at the `[` at the start of `text`.
    fn parse(text: &'a str) -> Option<Self> {
        if !text.starts_with('[') {
            return None;
        }
        let mut at = 1;
        let mut depth = 1;
        let close = loop {
            let rest = text.get(at..)?;
            let c = rest.chars().next()?;
            match c {
                '`' => at += code_span_len(rest),
                '\\' => at += 1 + rest[1..].chars().next().map_or(0, char::len_utf8),
                '[' => {
                    depth += 1;
                    at += 1;
                }
                ']' => {
                    depth -= 1;
                    if depth == 0 {
                        break at;
                    }
                    at += 1;
                }
                _ => at += c.len_utf8(),
            }
        };
        let inner = text[close + 1..].strip_prefix('(')?;
        let end = inner.find(')')?;
        let destination = inner[..end]
            .split_whitespace()
            .next()?
            .trim_matches(['<', '>']);
        Some(Self {
            label: &text[1..close],
            destination,
            len: close + 2 + end + 1,
        })
    }

    fn replacement(&self, image: bool, current: &str, version: &str) -> String {
        let label = self.label;
        if image {
            return if label.is_empty() {
                String::new()
            } else {
                format!("(image: {label})")
            };
        }
        let destination = self.destination;
        if destination.starts_with('#') || destination.contains(':') {
            return format!("[{label}]({destination})");
        }
        let (path, fragment) = match destination.split_once('#') {
            Some((path, fragment)) => (path, Some(fragment)),
            None => (destination, None),
        };
        let path = resolve_from_docs(path);
        let topic = path
            .strip_prefix("docs/")
            .and_then(|name| name.strip_suffix(".md"))
            .filter(|name| TOPICS.iter().any(|topic| topic.name == *name));
        match (topic, fragment) {
            (Some(topic), Some(fragment)) if topic == current => {
                format!("[{label}](#{fragment})")
            }
            (Some(topic), None) if topic == current => label.to_owned(),
            (Some(topic), Some(fragment)) => {
                format!("{label} (`puzzle --skill {topic}`, #{fragment})")
            }
            (Some(topic), None) => format!("{label} (`puzzle --skill {topic}`)"),
            (None, _) => {
                let repository = env!("CARGO_PKG_REPOSITORY");
                let anchor = fragment.map_or_else(String::new, |f| format!("#{f}"));
                format!("[{label}]({repository}/blob/v{version}/{path}{anchor})")
            }
        }
    }
}

/// Joins `path` to the `docs` directory, resolving `.` and `..`.
fn resolve_from_docs(path: &str) -> String {
    let mut parts = vec!["docs"];
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    const VERSION: &str = "9.9.9";

    fn adapted(page: &str) -> String {
        adapt(page, "writing", VERSION)
    }

    #[test]
    fn a_link_to_another_page_points_to_its_topic() {
        assert_eq!(
            adapted("See [Diagrams](diagrams.md) and [`format`](commands.md#puzzle-format).\n"),
            "See Diagrams (`puzzle --skill diagrams`) and `format` (`puzzle --skill commands`, #puzzle-format).\n"
        );
    }

    #[test]
    fn a_link_into_the_same_page_stays_a_page_link() {
        assert_eq!(
            adapted("[Front matter](writing.md#front-matter), [up](#top), [self](writing.md)"),
            "[Front matter](#front-matter), [up](#top), self"
        );
    }

    #[test]
    fn a_link_to_a_file_that_is_not_embedded_points_at_the_tag() {
        assert_eq!(
            adapted("[CHANGELOG.md](../CHANGELOG.md), [install](install.md#linux)"),
            "[CHANGELOG.md](https://github.com/sotola122/Puzzle/blob/v9.9.9/CHANGELOG.md), \
             [install](https://github.com/sotola122/Puzzle/blob/v9.9.9/docs/install.md#linux)"
        );
    }

    #[test]
    fn links_with_a_scheme_are_kept() {
        let line = "[textlint](https://textlint.github.io/) [mail](mailto:a@example.com)\n";
        assert_eq!(adapted(line), line);
    }

    #[test]
    fn an_image_becomes_its_alternative_text() {
        assert_eq!(
            adapted(
                "![A cover page](images/cover.png)\n![](images/x.png)\nText ![inline](docs/images/y.png) end"
            ),
            "(image: A cover page)\n\nText (image: inline) end"
        );
    }

    #[test]
    fn a_title_after_the_destination_is_dropped_with_the_link() {
        assert_eq!(
            adapted("[Diagrams](diagrams.md \"The diagrams\")"),
            "Diagrams (`puzzle --skill diagrams`)"
        );
    }

    #[test]
    fn fences_and_code_spans_are_copied_as_written() {
        let page = "Write `[include](chapters/intro.md)` and ``[a](b.md)``.\n\
                    \n\
                    ````markdown\n\
                    ```text\n\
                    [include](chapters/tables.md)\n\
                    ```\n\
                    ![x](../../assets/images/layout.svg)\n\
                    ````\n\
                    ~~~\n\
                    [a](b.md)\n\
                    ~~~\n\
                    [b](b.md)\n";
        let out = adapted(page);
        assert_eq!(
            out,
            page.replace(
                "[b](b.md)\n",
                format!(
                    "[b]({}/blob/v9.9.9/docs/b.md)\n",
                    env!("CARGO_PKG_REPOSITORY")
                )
                .as_str()
            )
        );
    }

    #[test]
    fn brackets_that_are_not_links_survive() {
        let line =
            "A footnote[^1], a tag [!NOTE], a label [x] (not a link), \u{3042}[\u{3044}](#u).\n";
        assert_eq!(adapted(line), line);
    }

    #[test]
    fn a_text_without_a_final_newline_keeps_none() {
        assert_eq!(adapted("[a](commands.md)"), "a (`puzzle --skill commands`)");
    }

    #[test]
    fn every_page_is_free_of_relative_links_and_image_paths() {
        for topic in TOPICS {
            let out = adapt(topic.page, topic.name, VERSION);
            let mut fence = false;
            for line in out.lines() {
                if fence_marker(line).is_some() {
                    fence = !fence;
                    continue;
                }
                if fence {
                    continue;
                }
                let prose = strip_code_spans(line);
                assert!(!prose.contains("images/"), "{}: {line}", topic.name);
                for (at, _) in prose.match_indices("](") {
                    let destination = &prose[at + 2..];
                    assert!(
                        destination.starts_with('#') || destination.starts_with("https://"),
                        "{}: relative link in {line}",
                        topic.name
                    );
                }
            }
        }
    }

    fn strip_code_spans(line: &str) -> String {
        let mut out = String::new();
        let mut at = 0;
        while at < line.len() {
            let rest = &line[at..];
            let step = if rest.starts_with('`') {
                code_span_len(rest)
            } else {
                rest.chars().next().map_or(1, char::len_utf8)
            };
            if !rest.starts_with('`') {
                out.push_str(&rest[..step]);
            }
            at += step;
        }
        out
    }

    #[test]
    fn an_unknown_topic_is_not_rendered() {
        assert!(render(Some("nope"), VERSION).is_none());
        assert!(render(Some("diagrams"), VERSION).is_some());
    }

    #[test]
    fn the_skill_carries_the_version() {
        let skill = render(None, VERSION).unwrap();
        assert!(skill.contains("Written by puzzle 9.9.9."));
        assert!(!skill.contains("{{version}}"));
    }
}

/// The skill must not drift from the binary it ships in: everything it names
/// is looked up in the clap tree, the profile schema, the diagnostic codes and
/// the topic list.
#[cfg(test)]
mod skill_tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use clap::CommandFactory;
    use serde_json::Value;

    use super::*;
    use crate::args::Cli;

    fn skill() -> String {
        render(None, env!("CARGO_PKG_VERSION")).unwrap()
    }

    /// The body after the front matter.
    fn body(skill: &str) -> &str {
        let rest = skill.strip_prefix("---\n").unwrap();
        rest.split_once("\n---\n").unwrap().1
    }

    /// The text of every inline code span of the body, with its line.
    fn spans(skill: &str) -> Vec<(&str, &str)> {
        let mut spans = Vec::new();
        for line in body(skill).lines() {
            for (index, part) in line.split('`').enumerate() {
                if index % 2 == 1 {
                    spans.push((part, line));
                }
            }
        }
        spans
    }

    fn all_commands(command: &clap::Command, found: &mut Vec<clap::Command>) {
        found.push(command.clone());
        for sub in command.get_subcommands() {
            all_commands(sub, found);
        }
    }

    #[test]
    fn the_front_matter_is_valid_yaml_with_a_name_and_a_description() {
        let skill = skill();
        let front = skill
            .strip_prefix("---\n")
            .and_then(|rest| rest.split_once("\n---\n"))
            .unwrap()
            .0;
        let keys: std::collections::BTreeMap<String, String> =
            serde_saphyr::from_str(front).unwrap();
        assert_eq!(keys.keys().collect::<Vec<_>>(), ["description", "name"]);
        assert_eq!(keys["name"], "puzzle");
        let description = &keys["description"];
        assert!(description.starts_with("Puzzle"));
        assert!(description.len() <= 1024, "{} bytes", description.len());
    }

    #[test]
    fn the_skill_stays_short() {
        let lines = skill().lines().count();
        assert!((60..=120).contains(&lines), "{lines} lines");
    }

    #[test]
    fn every_command_and_flag_it_names_exists() {
        let mut commands = Vec::new();
        all_commands(&Cli::command(), &mut commands);
        let flags: BTreeSet<String> = commands
            .iter()
            .flat_map(|command| command.get_arguments().filter_map(|a| a.get_long()))
            .chain(["help", "version"])
            .map(str::to_owned)
            .collect();
        let skill = skill();
        for (span, _) in spans(&skill) {
            for token in span.split_whitespace() {
                if let Some(flag) = token
                    .strip_prefix("--")
                    .filter(|flag| flag.starts_with(|c: char| c.is_ascii_lowercase()))
                {
                    let flag = flag.split('=').next().unwrap();
                    assert!(flags.contains(flag), "unknown flag in `{span}`");
                }
            }
            let mut tokens = span.split_whitespace();
            if tokens.next() != Some("puzzle") {
                continue;
            }
            let root = Cli::command();
            let mut command = &root;
            for token in tokens {
                if token == ">" || token.starts_with(['<', '[', '-']) {
                    break;
                }
                match command.find_subcommand(token) {
                    Some(sub) => command = sub,
                    None => assert!(
                        !command.has_subcommands(),
                        "unknown subcommand `{token}` in `{span}`"
                    ),
                }
            }
        }
    }

    #[test]
    fn the_skill_points_to_every_topic_and_only_to_topics() {
        let skill = skill();
        let pointed: BTreeSet<&str> = spans(&skill)
            .into_iter()
            .filter_map(|(span, _)| {
                span.strip_prefix("puzzle --skill ")?
                    .split_whitespace()
                    .next()
            })
            .filter(|topic| topic.starts_with(|c: char| c.is_ascii_lowercase()))
            .collect();
        let topics: BTreeSet<&str> = TOPICS.iter().map(|topic| topic.name).collect();
        assert_eq!(pointed, topics);
    }

    /// Follows `$ref`, `anyOf`, `allOf` and `oneOf` from `node` to the schema
    /// of the property `key`.
    fn property<'a>(root: &'a Value, node: &'a Value, key: &str) -> Option<&'a Value> {
        if let Some(found) = node.get("properties").and_then(|p| p.get(key)) {
            return Some(found);
        }
        if let Some(target) = node.get("$ref").and_then(Value::as_str) {
            let target = target.strip_prefix('#')?;
            return property(root, root.pointer(target)?, key);
        }
        ["anyOf", "allOf", "oneOf"]
            .iter()
            .filter_map(|combinator| node.get(combinator)?.as_array())
            .flatten()
            .find_map(|branch| property(root, branch, key))
    }

    /// Whether the section path, and the key under it, are in the schema.
    fn in_schema(schema: &Value, path: &str, key: Option<&str>) -> bool {
        let mut node = schema;
        for part in path.split('.') {
            match property(schema, node, part) {
                Some(next) => node = next,
                None => return false,
            }
        }
        key.is_none_or(|key| property(schema, node, key).is_some())
    }

    #[test]
    fn every_section_and_key_it_names_is_in_the_schema() {
        let profile = puzzle_config::schema(puzzle_config::SchemaKind::Profile);
        let targets = puzzle_config::schema(puzzle_config::SchemaKind::Targets);
        let skill = skill();
        let mut checked = 0;
        for (span, _) in spans(&skill) {
            let Some(rest) = span.strip_prefix('[') else {
                continue;
            };
            if rest.starts_with('!') || span.contains("](") {
                continue;
            }
            if span == "[[targets]]" {
                assert!(in_schema(&targets, "targets", None));
                checked += 1;
                continue;
            }
            let (section, key) = match rest.split_once("] ") {
                Some((section, key)) => (section, Some(key)),
                None => (rest.strip_suffix(']').unwrap(), None),
            };
            assert!(
                in_schema(&profile, section, key),
                "`{span}` is not in the schema"
            );
            checked += 1;
        }
        assert!(checked >= 5, "only {checked} sections found");
    }

    #[test]
    fn every_front_matter_key_it_names_is_documented() {
        let skill = skill();
        let writing = TOPICS.iter().find(|t| t.name == "writing").unwrap().page;
        let (_, line) = spans(&skill)
            .into_iter()
            .find(|(span, _)| *span == "doc-id")
            .unwrap();
        let keys: Vec<&str> = line.split('`').skip(1).step_by(2).collect();
        assert!(keys.len() >= 5);
        for key in keys {
            assert!(
                writing.contains(&format!("| `{key}` |")),
                "`{key}` is not a front matter key of the writing page"
            );
        }
    }

    fn read_sources(dir: &Path, text: &mut String) {
        for entry in walkdir::WalkDir::new(dir).into_iter().flatten() {
            if entry.path().extension().is_some_and(|ext| ext == "rs") {
                text.push_str(&std::fs::read_to_string(entry.path()).unwrap());
            }
        }
    }

    #[test]
    fn every_diagnostic_code_it_names_exists() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut known = String::new();
        read_sources(&crates.join("puzzle-diag/src"), &mut known);
        read_sources(&crates.join("dsl"), &mut known);
        let skill = skill();
        let mut checked = 0;
        for (span, _) in spans(&skill) {
            let is_code = span.split('_').count() > 1
                && span
                    .trim_end_matches('*')
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
            if !is_code {
                continue;
            }
            let probe = span.trim_end_matches('*');
            let wanted = if span.ends_with('*') {
                format!("\"{probe}")
            } else {
                format!("\"{probe}\"")
            };
            assert!(known.contains(&wanted), "`{span}` is not a diagnostic code");
            checked += 1;
        }
        assert!(checked >= 8, "only {checked} codes found");
    }
}
