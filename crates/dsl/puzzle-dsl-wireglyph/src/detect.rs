// Ported from Wireglyph (not publicly available) src/detect.ts (MIT, Copyright (c) sotola122)
//
//! Which Wireglyph language a source is written in.

use std::sync::LazyLock;

use regex::Regex;

use crate::js::{self, SPACE_CLASS};

/// `WireglyphKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WireglyphKind {
    Packet,
    RegisterMap,
    MemoryMap,
    Dipsw,
}

fn regex(pattern: &str) -> Regex {
    puzzle_dsl_core::static_regex(pattern)
}

static DIPSW: LazyLock<Regex> = LazyLock::new(|| regex(&format!("^dipsw(?:[{SPACE_CLASS}]|$)")));
static REGISTER: LazyLock<Regex> =
    LazyLock::new(|| regex(&format!("^register(map)?(?:[{SPACE_CLASS}]|$)")));
static MEMORY: LazyLock<Regex> =
    LazyLock::new(|| regex(&format!("^memory[-_]?map(?:[{SPACE_CLASS}]|$)")));
static PACKET_BETA: LazyLock<Regex> =
    LazyLock::new(|| regex(&format!("^packet-beta(?:[{SPACE_CLASS}]|$)")));
static PACKET: LazyLock<Regex> = LazyLock::new(|| regex(&format!("^packet(?:[{SPACE_CLASS}]|$)")));
static MEMORY_ADDRESS: LazyLock<Regex> = LazyLock::new(|| {
    regex(&format!(
        "^(?:(?i-u:\\[0x[0-9a-f]+)|(?i-u:0x[0-9a-f]+)[{SPACE_CLASS}]*-)"
    ))
});
static REGISTER_BITS: LazyLock<Regex> = LazyLock::new(|| regex(r"^\[[0-9]+(?::[0-9]+)?\]"));
static PACKET_KEY: LazyLock<Regex> = LazyLock::new(|| {
    regex(&format!(
        "^(?:(?i-u:title|cols|wrap|ruler)[{SPACE_CLASS}]*:|(?i-u:byte|b)[0-9])"
    ))
});

/// The first line that is not blank, `//` or `%%`, trimmed. `firstKeywordLine`.
pub fn first_keyword_line(text: &str) -> &str {
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let trimmed = js::trim(line);
        if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with("%%") {
            continue;
        }
        return trimmed;
    }
    ""
}

/// `detectWireglyphKind`: the language of `text`, or `None` if it is none of them.
pub fn detect_wireglyph_kind(text: &str) -> Option<WireglyphKind> {
    let first = first_keyword_line(text);
    let lower = first.to_lowercase();
    if DIPSW.is_match(&lower) {
        return Some(WireglyphKind::Dipsw);
    }
    if REGISTER.is_match(&lower) {
        return Some(WireglyphKind::RegisterMap);
    }
    if MEMORY.is_match(&lower) {
        return Some(WireglyphKind::MemoryMap);
    }
    if PACKET_BETA.is_match(&lower) || PACKET.is_match(&lower) {
        return Some(WireglyphKind::Packet);
    }
    if MEMORY_ADDRESS.is_match(first) {
        return Some(WireglyphKind::MemoryMap);
    }
    if REGISTER_BITS.is_match(first) {
        return Some(WireglyphKind::RegisterMap);
    }
    if PACKET_KEY.is_match(first) {
        return Some(WireglyphKind::Packet);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use WireglyphKind::*;

    #[test]
    fn detects_by_keyword_line() {
        for (source, kind) in [
            ("dipsw\nwidth: 4", Some(Dipsw)),
            ("DIPSW", Some(Dipsw)),
            ("dipsw-x", None),
            ("register\nwidth: 8", Some(RegisterMap)),
            ("RegisterMap", Some(RegisterMap)),
            ("memorymap", Some(MemoryMap)),
            ("memory_map\n", Some(MemoryMap)),
            ("memory-map x", Some(MemoryMap)),
            ("packet-beta", Some(Packet)),
            ("packet\ncols: 1", Some(Packet)),
            ("\n// note\n%% c\n  [0x0-0xff] ROM", Some(MemoryMap)),
            ("0x1000 - 0x1fff: RAM", Some(MemoryMap)),
            ("[31:16] High", Some(RegisterMap)),
            ("[3] Bit", Some(RegisterMap)),
            ("Title : x", Some(Packet)),
            ("COLS:8", Some(Packet)),
            ("B1-4: Source", Some(Packet)),
            ("Byte12", Some(Packet)),
            ("flowchart TD", None),
            ("packets", None),
            ("registers", None),
            ("", None),
        ] {
            assert_eq!(detect_wireglyph_kind(source), kind, "{source:?}");
        }
    }

    #[test]
    fn crlf_and_unicode_space_are_trimmed_like_javascript() {
        assert_eq!(first_keyword_line("\r\n\u{feff} cols: 8\r\nx"), "cols: 8");
        assert_eq!(detect_wireglyph_kind("packet\u{3000}x"), Some(Packet));
    }
}
