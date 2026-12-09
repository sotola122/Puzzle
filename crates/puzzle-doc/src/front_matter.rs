//! Front matter: cutting it out of the text and reading it into [`Meta`].

use serde::Deserialize;

/// What the front matter and the first H1 say about the document.
///
/// Every value is the text as written in the YAML.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Meta {
    /// Plain text of the first H1; empty when there is none.
    pub title: String,
    pub doc_id: Option<String>,
    pub version: Option<String>,
    pub date: Option<String>,
    pub author: Option<String>,
    /// `Some("")` means "show nothing".
    pub confidential: Option<String>,
    /// `Some("")` means "show nothing".
    pub watermark: Option<String>,
    /// `Some(empty)` means "show nothing".
    pub stamps: Option<Vec<String>>,
    pub cover_theme: Option<String>,
    pub cover_seed: Option<i64>,
    /// A colour theme for this document, over `[theme] colors` and the design's default.
    pub color_theme: Option<String>,
    pub revisions: Vec<Revision>,
    /// Short feature statements, one per entry, in the order written. The `datasheet` theme
    /// shows them in a two-column list on the first page; the other themes ignore them.
    pub features: Vec<String>,
}

/// One row of the revision history.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Revision {
    pub version: String,
    pub date: String,
    pub note: String,
    /// Who made the revision. Optional; a theme that has a column for it leaves the cell empty.
    #[serde(default)]
    pub author: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
struct FrontMatter {
    doc_id: Option<String>,
    version: Option<String>,
    date: Option<String>,
    author: Option<String>,
    confidential: Option<String>,
    watermark: Option<String>,
    stamps: Option<Vec<String>>,
    cover_theme: Option<String>,
    cover_seed: Option<i64>,
    color_theme: Option<String>,
    revisions: Option<Vec<Revision>>,
    features: Option<Vec<String>>,
}

/// A front matter error with its position inside the YAML (1-based).
#[derive(Debug)]
pub(crate) struct YamlError {
    pub message: String,
    pub line: u32,
    pub column: u32,
}

/// Reads the YAML between the `---` lines.
pub(crate) fn read(yaml: &str) -> Result<Meta, YamlError> {
    if yaml.trim().is_empty() {
        return Ok(Meta::default());
    }
    let fm: FrontMatter = serde_saphyr::from_str(yaml).map_err(|e| {
        let (line, column) = e
            .location()
            .map_or((1, 1), |l| (l.line() as u32, l.column() as u32));
        YamlError {
            message: e.to_string(),
            line,
            column,
        }
    })?;
    Ok(Meta {
        title: String::new(),
        doc_id: fm.doc_id,
        version: fm.version,
        date: fm.date,
        author: fm.author,
        confidential: fm.confidential,
        watermark: fm.watermark,
        stamps: fm.stamps,
        cover_theme: fm.cover_theme,
        cover_seed: fm.cover_seed,
        color_theme: fm.color_theme,
        revisions: fm.revisions.unwrap_or_default(),
        features: fm.features.unwrap_or_default(),
    })
}

/// Cuts the front matter out of `lines`.
///
/// The first line must be `---` and a later line `---` or `...`. The cut lines (fences
/// included) become empty so that line numbers stay the same. Returns the YAML and the
/// 1-based assembled line of its first line.
pub(crate) fn cut(lines: &mut [String]) -> Option<(String, u32)> {
    if lines.first()?.trim_end() != "---" {
        return None;
    }
    let close = lines[1..]
        .iter()
        .position(|l| matches!(l.trim_end(), "---" | "..."))?
        + 1;
    let yaml = lines[1..close].join("\n");
    for line in &mut lines[..=close] {
        line.clear();
    }
    Some((yaml, 2))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(s: &str) -> Vec<String> {
        s.split('\n').map(String::from).collect()
    }

    #[test]
    fn scalars_are_kept_as_written() {
        let m = read(
            "doc-id: SPEC-001\nversion: 1.0\ndate: 2026-12-06\nauthor: A. Writer\nconfidential: \"\"\nwatermark: DRAFT\nstamps: [承認, 作成]\ncover-theme: mosaic\ncover-seed: 3\nrevisions:\n  - version: 1.0\n    date: 2026-12-06\n    note: 初版\n  - {version: 1.1, date: 2026-12-07, note: 修正, author: B. Reviewer}\nbook:\n  title: x\n",
        )
        .unwrap();
        assert_eq!(m.doc_id.as_deref(), Some("SPEC-001"));
        assert_eq!(m.version.as_deref(), Some("1.0"));
        assert_eq!(m.date.as_deref(), Some("2026-12-06"));
        assert_eq!(m.confidential.as_deref(), Some(""));
        assert_eq!(m.watermark.as_deref(), Some("DRAFT"));
        assert_eq!(m.stamps, Some(vec!["承認".into(), "作成".into()]));
        assert_eq!(m.cover_theme.as_deref(), Some("mosaic"));
        assert_eq!(m.cover_seed, Some(3));
        assert_eq!(m.revisions.len(), 2);
        assert_eq!(m.revisions[1].version, "1.1");
        assert_eq!(m.revisions[0].note, "初版");
        assert_eq!(m.revisions[0].author, None);
        assert_eq!(m.revisions[1].author.as_deref(), Some("B. Reviewer"));
    }

    #[test]
    fn features_are_a_list_of_strings_read_as_written() {
        let m = read("features: [BLE 5.0, 8 MiB, 1.5]\n").unwrap();
        assert_eq!(m.features, ["BLE 5.0", "8 MiB", "1.5"]);
        let m = read("features:\n  - 通知は 1 秒周期\n  - \"OTA: 予備スロット\"\n").unwrap();
        assert_eq!(m.features, ["通知は 1 秒周期", "OTA: 予備スロット"]);
        assert!(read("doc-id: A\n").unwrap().features.is_empty());
        assert_eq!(
            read("color-theme: mono\n").unwrap().color_theme.as_deref(),
            Some("mono")
        );
        // A scalar or a nested list is a type error with a position.
        assert_eq!(read("version: 1\nfeatures: text\n").err().unwrap().line, 2);
        assert!(read("features: [[a]]\n").is_err());
    }

    #[test]
    fn unknown_keys_are_ignored_and_empty_is_default() {
        assert_eq!(
            read("book:\n  title: x\n  nested: [1, 2]\n").unwrap(),
            Meta::default()
        );
        assert_eq!(read("").unwrap(), Meta::default());
    }

    #[test]
    fn type_errors_have_positions() {
        let e = read("author: a\nversion: [1]\n").err().unwrap();
        assert_eq!(e.line, 2);
        let e = read("cover-seed: abc\n").err().unwrap();
        assert_eq!(e.line, 1);
        assert!(read("revisions:\n  - version: 1\n    date: x\n").is_err());
    }

    #[test]
    fn cut_blanks_the_lines_and_keeps_numbers() {
        let mut l = lines("---\na: 1\n---\n# T");
        let (yaml, first) = cut(&mut l).unwrap();
        assert_eq!(yaml, "a: 1");
        assert_eq!(first, 2);
        assert_eq!(l, ["", "", "", "# T"]);
        let mut l = lines("---  \na: 1\n...\nx");
        assert!(cut(&mut l).is_some());
    }

    #[test]
    fn unclosed_or_late_front_matter_is_text() {
        let mut l = lines("---\na: 1\n# T");
        assert!(cut(&mut l).is_none());
        assert_eq!(l[0], "---");
        let mut l = lines("\n---\na: 1\n---");
        assert!(cut(&mut l).is_none());
    }
}
