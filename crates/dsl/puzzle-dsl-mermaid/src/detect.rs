// Ported from sotola122/beautiful-mermaid src/detect.ts (MIT, Copyright (c) 2026 Craft Docs;
// fork maintained by sotola122).

//! Which pipeline a source belongs to.

/// `firstKeywordLine`: the first line that is not blank and not a `%%` comment, trimmed.
pub fn first_keyword_line(text: &str) -> String {
    for line in text.replace("\r\n", "\n").split('\n') {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("%%") {
            continue;
        }
        return trimmed.to_owned();
    }
    String::new()
}

/// `ExtendedKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtendedKind {
    Swimlane,
    Packet,
    PacketBeta,
    RegisterMap,
    MemoryMap,
}

impl ExtendedKind {
    /// The keyword of the original (`packet-beta`, `registermap`, ...).
    pub fn as_str(self) -> &'static str {
        match self {
            ExtendedKind::Swimlane => "swimlane",
            ExtendedKind::Packet => "packet",
            ExtendedKind::PacketBeta => "packet-beta",
            ExtendedKind::RegisterMap => "registermap",
            ExtendedKind::MemoryMap => "memorymap",
        }
    }
}

/// `detectExtendedKind`.
pub fn detect_extended_kind(text: &str) -> Option<ExtendedKind> {
    let first = first_keyword_line(text).to_lowercase();
    if re!(r"^swimlane(-beta)?(\s|$)").is_match(&first) {
        return Some(ExtendedKind::Swimlane);
    }
    if re!(r"^packet-beta(\s|$)").is_match(&first) {
        return Some(ExtendedKind::PacketBeta);
    }
    if re!(r"^packet(\s|$)").is_match(&first) {
        return Some(ExtendedKind::Packet);
    }
    if re!(r"^register(map)?(\s|$)").is_match(&first) {
        return Some(ExtendedKind::RegisterMap);
    }
    if re!(r"^memory[-_]?map(\s|$)").is_match(&first) {
        return Some(ExtendedKind::MemoryMap);
    }
    None
}

/// `isWireglyphSource`.
pub fn is_wireglyph_source(text: &str) -> bool {
    if matches!(
        detect_extended_kind(text),
        Some(
            ExtendedKind::Packet
                | ExtendedKind::PacketBeta
                | ExtendedKind::RegisterMap
                | ExtendedKind::MemoryMap
        )
    ) {
        return true;
    }
    let first = first_keyword_line(text);
    (first.starts_with('#') || re!(r"(?i)^(title|cols|wrap)\s*:").is_match(&first))
        && re!(r"\bcols\s*:").is_match(text)
        && re!(r"(?m)^(?:B|Byte)[0-9]+").is_match(text)
}

/// `detectDiagramType` of `index.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagramType {
    Flowchart,
    Sequence,
    Class,
    Er,
    XyChart,
    Swimlane,
}

impl DiagramType {
    /// The name in the golden `meta.json` (`diagramType`).
    pub fn as_str(self) -> &'static str {
        match self {
            DiagramType::Flowchart => "flowchart",
            DiagramType::Sequence => "sequence",
            DiagramType::Class => "class",
            DiagramType::Er => "er",
            DiagramType::XyChart => "xychart",
            DiagramType::Swimlane => "swimlane",
        }
    }
}

/// `detectDiagramType`: the first line up to `\n` or `;` (comments are not skipped here).
pub fn detect_diagram_type(text: &str) -> DiagramType {
    if detect_extended_kind(text) == Some(ExtendedKind::Swimlane) {
        return DiagramType::Swimlane;
    }
    let trimmed = text.trim();
    let first_line = trimmed
        .split(['\n', ';'])
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase();
    if re!(r"^xychart(-beta)?\b").is_match(&first_line) {
        return DiagramType::XyChart;
    }
    if re!(r"^sequencediagram\s*$").is_match(&first_line) {
        return DiagramType::Sequence;
    }
    if re!(r"^classdiagram\s*$").is_match(&first_line) {
        return DiagramType::Class;
    }
    if re!(r"^erdiagram\s*$").is_match(&first_line) {
        return DiagramType::Er;
    }
    DiagramType::Flowchart
}
