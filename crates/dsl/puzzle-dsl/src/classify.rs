//! Classification of fences into DSL kinds.

use std::fmt;

/// The diagram language a fence (or a `WaveDrom` JSON file) is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Mermaid,
    Packet,
    RegisterMap,
    MemoryMap,
    Dipsw,
    ApiDoc,
    WaveDrom,
}

impl Kind {
    /// A short lowercase name for messages.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Mermaid => "mermaid",
            Kind::Packet => "packet",
            Kind::RegisterMap => "registermap",
            Kind::MemoryMap => "memorymap",
            Kind::Dipsw => "dipsw",
            Kind::ApiDoc => "apidoc",
            Kind::WaveDrom => "wavedrom",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The result of looking at one fence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Classified {
    /// A DSL this crate renders.
    Dsl(Kind),
    /// A DSL that was removed; the build reports `code` as an error.
    Removed {
        code: &'static str,
        hint: &'static str,
    },
    /// An ordinary code block.
    NotDsl,
}

const PACKET_TABLE_REMOVED: Classified = Classified::Removed {
    code: "PKT_E_TABLE_REMOVED",
    hint: "Migrate legacy packet-table fences to ```packet.",
};

/// Classifies a fence by its info string (the language name) and its source.
pub fn classify(info: &str, source: &str) -> Classified {
    let lang = info.split_whitespace().next().unwrap_or("").to_lowercase();
    match lang.as_str() {
        "mermaid" => Classified::Dsl(classify_mermaid(source)),
        "packet" => Classified::Dsl(Kind::Packet),
        "registermap" | "register" => Classified::Dsl(Kind::RegisterMap),
        "memorymap" | "memory-map" => Classified::Dsl(Kind::MemoryMap),
        "dipsw" => Classified::Dsl(Kind::Dipsw),
        "apidoc" => Classified::Dsl(Kind::ApiDoc),
        "packet-table" => PACKET_TABLE_REMOVED,
        _ => Classified::NotDsl,
    }
}

/// The first line that is neither blank nor a `%%` comment, trimmed.
fn first_keyword_line(source: &str) -> &str {
    source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
        .unwrap_or("")
}

/// True if `line` is `word` alone or `word` followed by whitespace (case-insensitive).
fn starts_with_word(line: &str, word: &str) -> bool {
    let line = line.to_lowercase();
    match line.strip_prefix(word) {
        Some(rest) => rest.is_empty() || rest.starts_with(char::is_whitespace),
        None => false,
    }
}

fn classify_mermaid(source: &str) -> Kind {
    let first = first_keyword_line(source);
    if starts_with_word(first, "packet-beta") || starts_with_word(first, "packet") {
        return Kind::Packet;
    }
    if starts_with_word(first, "register") || starts_with_word(first, "registermap") {
        return Kind::RegisterMap;
    }
    if ["memorymap", "memory-map", "memory_map"]
        .iter()
        .any(|word| starts_with_word(first, word))
    {
        return Kind::MemoryMap;
    }
    if is_headerless_packet(first, source) {
        return Kind::Packet;
    }
    Kind::Mermaid
}

/// A packet description without a `packet` header: a title comment or a
/// `title:`/`cols:`/`wrap:` option first, a `cols:` option somewhere and a
/// `B<n>`/`Byte<n>` row at the start of some line.
fn is_headerless_packet(first: &str, source: &str) -> bool {
    let first_lower = first.to_lowercase();
    let opens = first.starts_with('#')
        || ["title", "cols", "wrap"]
            .iter()
            .any(|key| is_option_line(&first_lower, key));
    opens && has_cols_option(source) && source.lines().any(is_byte_row)
}

/// `key` followed by optional whitespace and `:` at the start of the line.
fn is_option_line(line: &str, key: &str) -> bool {
    line.strip_prefix(key)
        .is_some_and(|rest| rest.trim_start().starts_with(':'))
}

/// `\bcols\s*:` anywhere in the source.
fn has_cols_option(source: &str) -> bool {
    source.match_indices("cols").any(|(index, _)| {
        let before_ok = source[..index]
            .chars()
            .next_back()
            .is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
        let rest = source[index + "cols".len()..].trim_start();
        before_ok && rest.starts_with(':')
    })
}

/// A line starting with `B` or `Byte` followed by a digit.
fn is_byte_row(line: &str) -> bool {
    let rest = line
        .strip_prefix("Byte")
        .or_else(|| line.strip_prefix('B'))
        .unwrap_or("");
    rest.starts_with(|c: char| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_fences_are_not_dsl() {
        for info in ["", "rust", "html", "text", "c"] {
            assert_eq!(classify(info, "x"), Classified::NotDsl, "{info}");
        }
    }

    #[test]
    fn fence_names_map_to_kinds() {
        let cases = [
            ("packet", Kind::Packet),
            ("registermap", Kind::RegisterMap),
            ("register", Kind::RegisterMap),
            ("memorymap", Kind::MemoryMap),
            ("memory-map", Kind::MemoryMap),
            ("dipsw", Kind::Dipsw),
            ("apidoc", Kind::ApiDoc),
            ("mermaid", Kind::Mermaid),
        ];
        for (info, kind) in cases {
            assert_eq!(
                classify(info, "flowchart TD\n A-->B"),
                Classified::Dsl(kind)
            );
        }
    }

    #[test]
    fn info_is_trimmed_to_first_word_and_case_insensitive() {
        assert_eq!(
            classify("Packet title=x", ""),
            Classified::Dsl(Kind::Packet)
        );
    }

    #[test]
    fn packet_table_is_removed() {
        assert_eq!(
            classify("packet-table", ""),
            Classified::Removed {
                code: "PKT_E_TABLE_REMOVED",
                hint: "Migrate legacy packet-table fences to ```packet.",
            }
        );
    }

    #[test]
    fn mermaid_first_line_selects_the_kind() {
        let cases = [
            ("flowchart TD\n  A --> B", Kind::Mermaid),
            ("sequenceDiagram\n  A->>B: hi", Kind::Mermaid),
            ("swimlane\n  lane A", Kind::Mermaid),
            ("packet\ncols: 1\nB1: X", Kind::Packet),
            ("packet-beta\n0-7: X", Kind::Packet),
            ("PACKET", Kind::Packet),
            ("register\nname: R", Kind::RegisterMap),
            ("registermap\nname: R", Kind::RegisterMap),
            ("memorymap\nA", Kind::MemoryMap),
            ("memory-map\nA", Kind::MemoryMap),
            ("memory_map\nA", Kind::MemoryMap),
        ];
        for (source, kind) in cases {
            assert_eq!(
                classify("mermaid", source),
                Classified::Dsl(kind),
                "{source:?}"
            );
        }
    }

    #[test]
    fn a_dipsw_header_in_a_mermaid_fence_is_not_routed() {
        assert_eq!(
            classify("mermaid", "dipsw\nwidth: 2\n0b01 Low"),
            Classified::Dsl(Kind::Mermaid)
        );
        assert_eq!(
            classify("DIPSW", "width: 2\n0b01 Low"),
            Classified::Dsl(Kind::Dipsw)
        );
    }

    #[test]
    fn blank_and_comment_lines_are_skipped() {
        let source = "\n  \n%% a comment\n%% another\npacket\ncols: 1";
        assert_eq!(classify("mermaid", source), Classified::Dsl(Kind::Packet));
    }

    #[test]
    fn keyword_must_be_a_whole_word() {
        assert_eq!(
            classify("mermaid", "packets\nA"),
            Classified::Dsl(Kind::Mermaid)
        );
        assert_eq!(
            classify("mermaid", "registers"),
            Classified::Dsl(Kind::Mermaid)
        );
        assert_eq!(
            classify("mermaid", "memorymaps"),
            Classified::Dsl(Kind::Mermaid)
        );
    }

    #[test]
    fn headerless_packet_needs_cols_and_a_byte_row() {
        assert_eq!(
            classify("mermaid", "# Title\ncols: 1\nB1: X\n"),
            Classified::Dsl(Kind::Packet)
        );
        assert_eq!(
            classify("mermaid", "title: T\ncols : 4\nByte2: Y"),
            Classified::Dsl(Kind::Packet)
        );
        // No cols option.
        assert_eq!(
            classify("mermaid", "# Title\nB1: X"),
            Classified::Dsl(Kind::Mermaid)
        );
        // No byte row.
        assert_eq!(
            classify("mermaid", "# Title\ncols: 1"),
            Classified::Dsl(Kind::Mermaid)
        );
        // A diagram that merely mentions `cols:` later does not open like a packet.
        assert_eq!(
            classify("mermaid", "flowchart TD\ncols: 1\nB1: X"),
            Classified::Dsl(Kind::Mermaid)
        );
    }

    #[test]
    fn kind_names_are_stable() {
        assert_eq!(Kind::RegisterMap.to_string(), "registermap");
        assert_eq!(Kind::WaveDrom.name(), "wavedrom");
    }
}
