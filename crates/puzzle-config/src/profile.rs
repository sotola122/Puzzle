//! The build profile, version 2 (`config/build-profile.toml`).
//!
//! Every section deserializes with defaults, so a missing key takes the value
//! documented for it. Unknown keys are errors.

use std::collections::BTreeMap;
use std::path::PathBuf;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer};

/// The profile version this crate reads.
pub const PROFILE_VERSION: &str = "2";

/// A profile with every section resolved: the shared profile with a target's
/// overlay applied. Paths are as written (relative to the workspace root);
/// [`crate::load`] resolves the ones that name locations on disk.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Profile {
    pub(crate) version: String,
    pub document: Document,
    pub cover: Cover,
    pub theme: ThemeSelection,
    pub fonts: Fonts,
    pub toc: Toc,
    pub numbering: Numbering,
    pub tables: Tables,
    pub html: Html,
    pub pdf: Pdf,
    pub dsl: Dsl,
    pub format: Format,
    pub lint: Lint,
    pub verify: Verify,
    pub preview: Preview,
    pub review: Review,
    pub tools: Tools,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            version: PROFILE_VERSION.to_owned(),
            document: Document::default(),
            cover: Cover::default(),
            theme: ThemeSelection::default(),
            fonts: Fonts::default(),
            toc: Toc::default(),
            numbering: Numbering::default(),
            tables: Tables::default(),
            html: Html::default(),
            pdf: Pdf::default(),
            dsl: Dsl::default(),
            format: Format::default(),
            lint: Lint::default(),
            verify: Verify::default(),
            preview: Preview::default(),
            review: Review::default(),
            tools: Tools::default(),
        }
    }
}

/// The sections a per-target overlay may contain. `[theme]` may carry only the component styles
/// (`[theme.alert]`, `[theme.code]`, `[theme.table]`); the design and the colours belong to the
/// whole workspace.
pub(crate) const OVERLAY_SECTIONS: [&str; 8] = [
    "document",
    "cover",
    "theme",
    "toc",
    "numbering",
    "tables",
    "pdf",
    "verify",
];

/// The shape of an overlay file: only the overlay sections, no other key.
/// Used to validate keys and types; the values are merged as TOML tables so
/// that only the keys written in the overlay replace the profile's.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
pub(crate) struct OverlayShape {
    document: Option<Document>,
    cover: Option<Cover>,
    theme: Option<ThemeOverlay>,
    toc: Option<Toc>,
    numbering: Option<Numbering>,
    tables: Option<Tables>,
    pdf: Option<Pdf>,
    verify: Option<Verify>,
}

/// `[document]`: values that appear on the cover and in the footer.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Document {
    pub company: Option<String>,
    pub department: Option<String>,
    pub author: Option<String>,
    pub copyright_year: Option<i32>,
    /// Logo image, relative to the workspace root with `/` separators.
    pub logo: Option<String>,
    pub confidential: Option<String>,
    /// `#rrggbb`. `None` takes the theme's `confidential` colour.
    pub confidential_color: Option<String>,
    pub watermark: Option<String>,
    pub stamps: Vec<String>,
}

/// `[cover]`
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Cover {
    /// A cover theme of the theme in `[theme] id`; `None` takes the theme's `default-cover`.
    /// The names differ per theme: `@puzzle/blueprint` has seven patterns, `@puzzle/formal` has
    /// the title page `standard`.
    pub theme: Option<String>,
    pub ratio: (f64, f64),
    pub seed: i64,
}

impl Default for Cover {
    fn default() -> Self {
        Self {
            theme: None,
            ratio: (7.0, 3.0),
            seed: 0,
        }
    }
}

/// `[theme]`
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct ThemeSelection {
    /// The design: layout, typography, cover, header and footer. The bundled designs are
    /// `@puzzle/blueprint` (the default), `@puzzle/formal`, `@puzzle/datasheet`,
    /// `@puzzle/report` and `@puzzle/classic`.
    pub id: String,
    /// The colour theme, a palette independent of the design: `blue`, `navy`, `teal`, `green`,
    /// `orange`, `charcoal`, `burgundy` or `mono`. `None` takes the design's `default-colors`.
    /// `accent` and `accent2` below replace the palette's accent colours.
    pub colors: Option<String>,
    pub accent: Option<String>,
    pub accent2: Option<String>,
    /// How alerts are drawn: `[theme.alert] style`.
    pub alert: AlertSettings,
    /// How code blocks are drawn: `[theme.code] style`, `line-numbers`, `language-label`.
    pub code: CodeSettings,
    /// How tables are drawn: `[theme.table] style`.
    pub table: TableSettings,
    /// How headings are drawn: `[theme.heading] style`, `chapter-break`.
    pub heading: HeadingSettings,
    /// How figure captions are drawn: `[theme.caption] style`, `position`.
    pub caption: CaptionSettings,
    /// How block quotes are drawn: `[theme.quote] style`.
    pub quote: QuoteSettings,
    /// How lists are drawn: `[theme.list] style`.
    pub list: ListSettings,
}

impl Default for ThemeSelection {
    fn default() -> Self {
        Self {
            id: "@puzzle/blueprint".to_owned(),
            colors: None,
            accent: None,
            accent2: None,
            alert: AlertSettings::default(),
            code: CodeSettings::default(),
            table: TableSettings::default(),
            heading: HeadingSettings::default(),
            caption: CaptionSettings::default(),
            quote: QuoteSettings::default(),
            list: ListSettings::default(),
        }
    }
}

/// The component styles of `[theme]`, the only part of it an overlay may write.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
pub(crate) struct ThemeOverlay {
    alert: Option<AlertSettings>,
    code: Option<CodeSettings>,
    table: Option<TableSettings>,
    heading: Option<HeadingSettings>,
    caption: Option<CaptionSettings>,
    quote: Option<QuoteSettings>,
    list: Option<ListSettings>,
}

/// The alert styles, by name. `puzzle theme list` shows what each looks like.
pub const ALERT_STYLES: [&str; 7] = ["bar", "box", "strip", "tint", "tab", "card", "minimal"];
/// The code block styles, by name.
pub const CODE_STYLES: [&str; 6] = ["box", "bar", "soft", "plain", "header", "dark"];
/// The table styles, by name.
pub const TABLE_STYLES: [&str; 4] = ["rule", "grid", "zebra", "band"];
/// The heading styles, by name.
pub const HEADING_STYLES: [&str; 8] = [
    "rule",
    "underline",
    "panel",
    "number",
    "chapter",
    "block",
    "side",
    "plain",
];
/// The figure caption styles, by name.
pub const CAPTION_STYLES: [&str; 4] = ["label", "plain", "left", "strip"];
/// Where a figure caption sits.
pub const CAPTION_POSITIONS: [&str; 2] = ["below", "above"];
/// The block quote styles, by name.
pub const QUOTE_STYLES: [&str; 5] = ["native", "bar", "indent", "mark", "box"];
/// The list styles, by name.
pub const LIST_STYLES: [&str; 5] = ["native", "dot", "dash", "square", "plain"];

/// A string that is one of `names`, or null (the design's own style).
fn style_schema(names: &[&str]) -> Schema {
    let mut values: Vec<serde_json::Value> = names.iter().map(|n| (*n).into()).collect();
    values.push(serde_json::Value::Null);
    json_schema!({ "type": ["string", "null"], "enum": values })
}

fn alert_style_schema(_: &mut SchemaGenerator) -> Schema {
    style_schema(&ALERT_STYLES)
}

fn code_style_schema(_: &mut SchemaGenerator) -> Schema {
    style_schema(&CODE_STYLES)
}

fn table_style_schema(_: &mut SchemaGenerator) -> Schema {
    style_schema(&TABLE_STYLES)
}

fn heading_style_schema(_: &mut SchemaGenerator) -> Schema {
    style_schema(&HEADING_STYLES)
}

fn caption_style_schema(_: &mut SchemaGenerator) -> Schema {
    style_schema(&CAPTION_STYLES)
}

fn caption_position_schema(_: &mut SchemaGenerator) -> Schema {
    style_schema(&CAPTION_POSITIONS)
}

fn quote_style_schema(_: &mut SchemaGenerator) -> Schema {
    style_schema(&QUOTE_STYLES)
}

fn list_style_schema(_: &mut SchemaGenerator) -> Schema {
    style_schema(&LIST_STYLES)
}

/// `[theme.alert]`
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct AlertSettings {
    /// One of `bar`, `box`, `strip`, `tint`, `tab`, `card`, `minimal`. `None` takes the design's.
    #[schemars(schema_with = "alert_style_schema")]
    pub style: Option<String>,
}

/// `[theme.code]`
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct CodeSettings {
    /// One of `box`, `bar`, `soft`, `plain`, `header`, `dark`. `None` takes the design's.
    #[schemars(schema_with = "code_style_schema")]
    pub style: Option<String>,
    /// Number the lines of a code block, in both outputs. `None` takes the design's.
    pub line_numbers: Option<bool>,
    /// Show the language of a code block in a corner of it. `None` leaves it out.
    pub language_label: Option<bool>,
}

/// `[theme.table]`
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct TableSettings {
    /// One of `rule`, `grid`, `zebra`, `band`. `None` takes the design's.
    #[schemars(schema_with = "table_style_schema")]
    pub style: Option<String>,
}

/// `[theme.heading]`
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct HeadingSettings {
    /// One of `rule`, `underline`, `panel`, `number`, `chapter`, `block`, `side`, `plain`. `None`
    /// takes the design's.
    #[schemars(schema_with = "heading_style_schema")]
    pub style: Option<String>,
    /// Whether a chapter starts a new page (in the PDF, and when the HTML is printed). `None`
    /// takes the design's.
    pub chapter_break: Option<bool>,
}

/// `[theme.caption]`
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct CaptionSettings {
    /// One of `label`, `plain`, `left`, `strip`. `None` takes the design's.
    #[schemars(schema_with = "caption_style_schema")]
    pub style: Option<String>,
    /// `below` (the default) or `above` the figure.
    #[schemars(schema_with = "caption_position_schema")]
    pub position: Option<String>,
}

/// `[theme.quote]`
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct QuoteSettings {
    /// One of `native`, `bar`, `indent`, `mark`, `box`. `None` takes the design's.
    #[schemars(schema_with = "quote_style_schema")]
    pub style: Option<String>,
}

/// `[theme.list]`
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct ListSettings {
    /// One of `native`, `dot`, `dash`, `square`, `plain`. `None` takes the design's.
    #[schemars(schema_with = "list_style_schema")]
    pub style: Option<String>,
}

/// `[fonts]`. A `None` list takes the theme's.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Fonts {
    pub body: Option<Vec<String>>,
    pub heading: Option<Vec<String>>,
    pub mono: Option<Vec<String>>,
    pub dirs: Vec<PathBuf>,
}

impl Default for Fonts {
    fn default() -> Self {
        Self {
            body: None,
            heading: None,
            mono: None,
            dirs: vec![PathBuf::from("config/assets/fonts")],
        }
    }
}

/// `[toc]`. `depth` counts levels from H2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Toc {
    pub enabled: bool,
    #[schemars(range(min = 1, max = 5))]
    pub depth: u8,
}

impl Default for Toc {
    fn default() -> Self {
        Self {
            enabled: true,
            depth: 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
pub enum NumberingStyle {
    #[serde(rename = "1.")]
    Dotted,
    #[serde(rename = "1")]
    Plain,
}

/// `[numbering]`. `depth` counts levels from H2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Numbering {
    pub enabled: bool,
    #[schemars(range(min = 1, max = 5))]
    pub depth: u8,
    pub style: NumberingStyle,
}

impl Default for Numbering {
    fn default() -> Self {
        Self {
            enabled: true,
            depth: 4,
            style: NumberingStyle::Dotted,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum BreakMode {
    Auto,
    Keep,
}

/// `[tables]`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Tables {
    #[serde(rename = "break")]
    pub break_mode: BreakMode,
    pub directives: bool,
    #[schemars(range(min = 2))]
    pub wide_columns: u32,
    #[schemars(range(min = 20))]
    pub long_cell: u32,
    #[schemars(range(min = 1))]
    pub multiline_cell: u32,
}

impl Default for Tables {
    fn default() -> Self {
        Self {
            break_mode: BreakMode::Auto,
            directives: true,
            wide_columns: 7,
            long_cell: 80,
            multiline_cell: 3,
        }
    }
}

/// `[html]`
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Html {
    pub stylesheets: Vec<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfStandard {
    A2b,
    A3b,
}

fn pdf_standard<'de, D: Deserializer<'de>>(d: D) -> Result<Option<PdfStandard>, D::Error> {
    match String::deserialize(d)?.as_str() {
        "" => Ok(None),
        "a-2b" => Ok(Some(PdfStandard::A2b)),
        "a-3b" => Ok(Some(PdfStandard::A3b)),
        other => Err(serde::de::Error::custom(format!(
            "unknown PDF standard `{other}`, expected one of \"\", \"a-2b\", \"a-3b\""
        ))),
    }
}

fn pdf_standard_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "type": "string", "enum": ["", "a-2b", "a-3b"] })
}

/// `[pdf]`
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Pdf {
    #[serde(deserialize_with = "pdf_standard")]
    #[schemars(schema_with = "pdf_standard_schema")]
    pub standard: Option<PdfStandard>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum PacketWidth {
    Available,
    Fixed,
}

/// `[dsl.packet.font-sizes]`, in pt. A `None` size takes the renderer's default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct PacketFontSizes {
    pub ruler: Option<f64>,
    pub label: Option<f64>,
    pub size: Option<f64>,
    pub value: Option<f64>,
    pub detail_title: Option<f64>,
    pub detail_body: Option<f64>,
    pub detail_stack: Option<f64>,
    pub badge: Option<f64>,
}

impl PacketFontSizes {
    fn entries(&self) -> [(&'static str, Option<f64>); 8] {
        [
            ("ruler", self.ruler),
            ("label", self.label),
            ("size", self.size),
            ("value", self.value),
            ("detail-title", self.detail_title),
            ("detail-body", self.detail_body),
            ("detail-stack", self.detail_stack),
            ("badge", self.badge),
        ]
    }
}

/// `[dsl.packet]`
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct PacketSettings {
    pub width: PacketWidth,
    pub font_sizes: PacketFontSizes,
}

impl Default for PacketSettings {
    fn default() -> Self {
        Self {
            width: PacketWidth::Available,
            font_sizes: PacketFontSizes::default(),
        }
    }
}

/// `[dsl]`
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Dsl {
    pub packet: PacketSettings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
pub enum ListMarker {
    #[serde(rename = "-")]
    Dash,
    #[serde(rename = "*")]
    Star,
    #[serde(rename = "+")]
    Plus,
}

/// `[format]`. `patterns` is `None` when not written; [`crate::FormatSettings`]
/// holds the resolved default.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Format {
    pub enabled: bool,
    pub list_marker: ListMarker,
    pub patterns: Option<Vec<String>>,
}

impl Default for Format {
    fn default() -> Self {
        Self {
            enabled: true,
            list_marker: ListMarker::Dash,
            patterns: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, JsonSchema)]
pub enum LintPreset {
    #[serde(rename = "ja-spacing")]
    JaSpacing,
    #[serde(rename = "ja-technical-writing")]
    JaTechnicalWriting,
    #[serde(rename = "links")]
    Links,
    #[serde(rename = "en")]
    En,
}

/// The setting of one lint rule: on or off, or its options.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum RuleSetting {
    Enabled(bool),
    Options(#[schemars(with = "serde_json::Map<String, serde_json::Value>")] toml::Table),
}

/// How a finding counts: an error fails the lint, a warning does not.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum LintSeverity {
    #[default]
    Error,
    Warning,
}

/// One entry of `[[lint.forbid]]`: a word or a `/regular expression/flags`
/// that must not be in the text.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct ForbidRule {
    pub pattern: String,
    pub message: String,
    #[serde(default)]
    pub severity: LintSeverity,
}

/// One entry of `[[lint.overrides]]`: rule settings for the files that match.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct LintOverride {
    /// Globs relative to the workspace root; a leading `!` excludes.
    pub files: Vec<String>,
    pub rules: BTreeMap<String, RuleSetting>,
}

/// `[lint]`. `patterns` is `None` when not written.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Lint {
    pub enabled: bool,
    pub patterns: Option<Vec<String>>,
    pub presets: Vec<LintPreset>,
    pub prh: Vec<PathBuf>,
    pub dictionary: Option<PathBuf>,
    pub rules: BTreeMap<String, RuleSetting>,
    /// Words, or `/regular expressions/flags`, that no rule reports.
    pub allow: Vec<String>,
    pub forbid: Vec<ForbidRule>,
    pub overrides: Vec<LintOverride>,
}

impl Default for Lint {
    fn default() -> Self {
        Self {
            enabled: true,
            patterns: None,
            presets: Vec::new(),
            prh: Vec::new(),
            dictionary: None,
            rules: BTreeMap::new(),
            allow: Vec::new(),
            forbid: Vec::new(),
            overrides: Vec::new(),
        }
    }
}

/// `[verify]`
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Verify {
    pub lint: bool,
}

/// `[preview]`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Preview {
    #[schemars(range(min = 1))]
    pub port: u16,
}

impl Default for Preview {
    fn default() -> Self {
        Self { port: 8000 }
    }
}

/// Where the comments of `puzzle review` are kept by default.
pub const REVIEW_DIR: &str = ".puzzle/_review";

/// `[review]`
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Review {
    /// The directory of the comment files, relative to the workspace root.
    pub dir: String,
}

impl Default for Review {
    fn default() -> Self {
        Self {
            dir: REVIEW_DIR.to_owned(),
        }
    }
}

/// `[tools]`: the draw.io executable and the arguments placed before the
/// file arguments.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Tools {
    pub drawio: Vec<String>,
}

impl Default for Tools {
    fn default() -> Self {
        Self {
            drawio: vec!["drawio".to_owned()],
        }
    }
}

/// True for `#rrggbb` (any hex case).
fn is_color(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// True for a path inside the workspace written relatively: no root, no
/// drive, no `..`.
pub(crate) fn is_workspace_relative(value: &str) -> bool {
    let slashed = value.replace('\\', "/");
    !slashed.is_empty()
        && !slashed.starts_with('/')
        && !slashed.split('/').any(|part| part == "..")
        && (slashed.len() < 2 || slashed.as_bytes()[1] != b':')
}

/// True for a path in `.puzzle/` that `puzzle clean` removes: everything but `_review`.
fn is_cleaned(value: &str) -> bool {
    let slashed = value.replace('\\', "/");
    let mut parts = slashed.split('/').filter(|p| !matches!(*p, "" | "."));
    // The file system may not tell letter cases apart.
    parts
        .next()
        .is_some_and(|p| p.eq_ignore_ascii_case(".puzzle"))
        && parts.next() != Some("_review")
}

fn check_depth(problems: &mut Vec<String>, key: &str, depth: u8) {
    if !(1..=5).contains(&depth) {
        problems.push(format!("{key} must be between 1 and 5, got {depth}"));
    }
}

fn check_color(problems: &mut Vec<String>, key: &str, value: Option<&String>) {
    if let Some(value) = value
        && !is_color(value)
    {
        problems.push(format!(
            "{key} must be a colour like #rrggbb, got \"{value}\""
        ));
    }
}

fn check_families(problems: &mut Vec<String>, key: &str, value: Option<&Vec<String>>) {
    if let Some(list) = value
        && (list.is_empty() || list.iter().any(|name| name.trim().is_empty()))
    {
        problems.push(format!("{key} must list at least one non-empty family"));
    }
}

fn check_lint(problems: &mut Vec<String>, lint: &Lint) {
    for (n, word) in lint.allow.iter().enumerate() {
        if word.is_empty() {
            problems.push(format!("lint.allow[{n}] must not be empty"));
        }
    }
    for (n, rule) in lint.forbid.iter().enumerate() {
        for (key, value) in [("pattern", &rule.pattern), ("message", &rule.message)] {
            if value.is_empty() {
                problems.push(format!("lint.forbid[{n}].{key} must not be empty"));
            }
        }
    }
    for (n, entry) in lint.overrides.iter().enumerate() {
        if entry.files.is_empty() {
            problems.push(format!(
                "lint.overrides[{n}].files must list at least one glob"
            ));
        }
    }
}

impl Profile {
    /// Value checks beyond what the types express. Each problem names its key.
    pub(crate) fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();

        check_color(
            &mut problems,
            "document.confidential-color",
            self.document.confidential_color.as_ref(),
        );
        if let Some(logo) = &self.document.logo
            && !is_workspace_relative(logo)
        {
            problems.push(format!(
                "document.logo must be a relative path inside the workspace, got \"{logo}\""
            ));
        }

        let (a, b) = self.cover.ratio;
        if !(a.is_finite() && b.is_finite() && a >= 0.0 && b >= 0.0 && a + b > 0.0) {
            problems.push(format!(
                "cover.ratio must be two finite numbers, both 0 or more, with a positive sum, got [{a}, {b}]"
            ));
        }
        if let Some(name) = &self.cover.theme
            && name.is_empty()
        {
            problems.push("cover.theme must not be empty".to_owned());
        }

        if self.theme.id.is_empty() {
            problems.push("theme.id must not be empty".to_owned());
        }
        check_color(&mut problems, "theme.accent", self.theme.accent.as_ref());
        check_color(&mut problems, "theme.accent2", self.theme.accent2.as_ref());

        check_families(&mut problems, "fonts.body", self.fonts.body.as_ref());
        check_families(&mut problems, "fonts.heading", self.fonts.heading.as_ref());
        check_families(&mut problems, "fonts.mono", self.fonts.mono.as_ref());

        check_depth(&mut problems, "toc.depth", self.toc.depth);
        check_depth(&mut problems, "numbering.depth", self.numbering.depth);

        if self.tables.wide_columns < 2 {
            problems.push("tables.wide-columns must be 2 or more".to_owned());
        }
        if self.tables.long_cell < 20 {
            problems.push("tables.long-cell must be 20 or more".to_owned());
        }
        if self.tables.multiline_cell < 1 {
            problems.push("tables.multiline-cell must be 1 or more".to_owned());
        }

        for (name, size) in self.dsl.packet.font_sizes.entries() {
            if let Some(size) = size
                && !(size.is_finite() && size > 0.0)
            {
                problems.push(format!(
                    "dsl.packet.font-sizes.{name} must be a positive number, got {size}"
                ));
            }
        }

        check_lint(&mut problems, &self.lint);
        if self.preview.port == 0 {
            problems.push("preview.port must be between 1 and 65535".to_owned());
        }
        if !is_workspace_relative(&self.review.dir) {
            problems.push(format!(
                "review.dir must be a relative path inside the workspace, got \"{}\"",
                self.review.dir
            ));
        } else if is_cleaned(&self.review.dir) {
            problems.push(format!(
                "review.dir must not be in .puzzle/ outside .puzzle/_review, because `puzzle clean` removes it, got \"{}\"",
                self.review.dir
            ));
        }
        if self.tools.drawio.is_empty() || self.tools.drawio[0].trim().is_empty() {
            problems.push("tools.drawio must start with the executable name".to_owned());
        }
        problems
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Profile, toml::de::Error> {
        toml::from_str(text)
    }

    #[test]
    fn defaults_match_the_documented_table() {
        let p = parse("version = \"2\"").unwrap();
        assert_eq!(p, Profile::default());
        assert_eq!(p.theme.id, "@puzzle/blueprint");
        assert_eq!(p.cover.ratio, (7.0, 3.0));
        assert_eq!(
            p.toc,
            Toc {
                enabled: true,
                depth: 3
            }
        );
        assert_eq!(p.numbering.depth, 4);
        assert_eq!(p.numbering.style, NumberingStyle::Dotted);
        assert_eq!(p.tables.wide_columns, 7);
        assert_eq!(p.tables.long_cell, 80);
        assert_eq!(p.tables.multiline_cell, 3);
        assert_eq!(p.pdf.standard, None);
        assert_eq!(p.preview.port, 8000);
        assert_eq!(p.review.dir, ".puzzle/_review");
        assert_eq!(p.tools.drawio, ["drawio"]);
        assert_eq!(p.fonts.dirs, [PathBuf::from("config/assets/fonts")]);
        assert!(p.problems().is_empty());
    }

    #[test]
    fn every_documented_key_is_accepted() {
        let p = parse(
            r##"
version = "2"
[document]
company = "Example Corp."
department = "R&D"
author = "A"
copyright-year = 2026
logo = "config/assets/logo.svg"
confidential = "Strictly Confidential"
confidential-color = "#c8102e"
watermark = "Draft"
stamps = ["Approved", "Reviewed"]
[cover]
theme = "mosaic"
ratio = [7, 3]
seed = 4
[theme]
id = "@puzzle/blueprint"
accent = "#2B5797"
accent2 = "#3AA0C8"
[fonts]
body = ["Inter"]
heading = ["Inter"]
mono = ["Intel One Mono"]
dirs = ["fonts"]
[toc]
enabled = false
depth = 2
[numbering]
enabled = true
depth = 3
style = "1"
[tables]
break = "keep"
directives = false
wide-columns = 5
long-cell = 40
multiline-cell = 2
[html]
stylesheets = ["config/extra.css"]
[pdf]
standard = "a-2b"
[dsl.packet]
width = "fixed"
[dsl.packet.font-sizes]
ruler = 6
label = 7.5
size = 6
value = 6
detail-title = 8
detail-body = 7
detail-stack = 7
badge = 6
[format]
enabled = true
list-marker = "*"
patterns = ["a/**/*.md"]
[lint]
enabled = true
patterns = ["a/**/*.md"]
presets = ["ja-spacing", "ja-technical-writing", "links"]
prh = ["dict.yml"]
dictionary = "ipadic"
allow = ["MODE", '/MODE-\d+/']
[lint.rules]
sentence-length = { max = 120 }
no-exclamation-question-mark = false
[[lint.forbid]]
pattern = "TBD"
message = "write the value"
[[lint.forbid]]
pattern = "/maybe/i"
message = "decide"
severity = "warning"
[[lint.overrides]]
files = ["**/history.md"]
rules = { sentence-length = false }
[verify]
lint = true
[preview]
port = 9000
[review]
dir = "reviews"
[tools]
drawio = ["flatpak", "run", "com.jgraph.drawio.desktop"]
"##,
        )
        .unwrap();
        assert!(p.problems().is_empty(), "{:?}", p.problems());
        assert_eq!(p.document.stamps.len(), 2);
        assert_eq!(p.cover.ratio, (7.0, 3.0));
        assert_eq!(p.tables.break_mode, BreakMode::Keep);
        assert_eq!(p.pdf.standard, Some(PdfStandard::A2b));
        assert_eq!(p.dsl.packet.font_sizes.label, Some(7.5));
        assert_eq!(p.dsl.packet.width, PacketWidth::Fixed);
        assert_eq!(p.format.list_marker, ListMarker::Star);
        assert_eq!(p.lint.presets.len(), 3);
        assert_eq!(p.lint.allow.len(), 2);
        assert_eq!(p.lint.forbid[0].severity, LintSeverity::Error);
        assert_eq!(p.lint.forbid[1].severity, LintSeverity::Warning);
        assert_eq!(
            p.lint.overrides[0].rules["sentence-length"],
            RuleSetting::Enabled(false)
        );
        assert_eq!(
            p.lint.rules["no-exclamation-question-mark"],
            RuleSetting::Enabled(false)
        );
        assert!(matches!(
            p.lint.rules["sentence-length"],
            RuleSetting::Options(_)
        ));
        assert_eq!(p.tools.drawio.len(), 3);
    }

    #[test]
    fn unknown_keys_are_rejected() {
        for text in [
            "bogus = 1",
            "[document]\ncompany-name = \"x\"",
            "[toc]\nlevels = 2",
            "[dsl.packet]\nfont-family = \"x\"",
            "[lint]\nconfig-file = \"x\"",
            "[[lint.forbid]]\npattern = \"x\"\nmessage = \"y\"\nlevel = \"error\"",
        ] {
            let err = parse(text).unwrap_err().to_string();
            assert!(err.contains("unknown field"), "{text}: {err}");
        }
    }

    #[test]
    fn enum_values_are_checked() {
        for text in [
            "[pdf]\nstandard = \"a-1b\"",
            "[tables]\nbreak = \"never\"",
            "[numbering]\nstyle = \"i\"",
            "[format]\nlist-marker = \"x\"",
            "[lint]\npresets = [\"textlint\"]",
            "[dsl.packet]\nwidth = \"wide\"",
        ] {
            assert!(parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn empty_pdf_standard_means_none() {
        assert_eq!(parse("[pdf]\nstandard = \"\"").unwrap().pdf.standard, None);
    }

    #[test]
    fn value_checks_name_the_key() {
        let cases = [
            ("[toc]\ndepth = 0", "toc.depth"),
            ("[toc]\ndepth = 6", "toc.depth"),
            ("[numbering]\ndepth = 9", "numbering.depth"),
            (
                "[document]\nconfidential-color = \"red\"",
                "document.confidential-color",
            ),
            ("[document]\nlogo = \"/abs/logo.svg\"", "document.logo"),
            ("[document]\nlogo = \"../logo.svg\"", "document.logo"),
            ("[theme]\naccent = \"#12345\"", "theme.accent"),
            ("[cover]\nratio = [0, 0]", "cover.ratio"),
            ("[cover]\nratio = [-1, 2]", "cover.ratio"),
            ("[tables]\nwide-columns = 1", "tables.wide-columns"),
            ("[tables]\nlong-cell = 19", "tables.long-cell"),
            ("[tables]\nmultiline-cell = 0", "tables.multiline-cell"),
            ("[preview]\nport = 0", "preview.port"),
            ("[review]\ndir = \"../reviews\"", "review.dir"),
            ("[review]\ndir = \".puzzle\"", "review.dir"),
            ("[review]\ndir = \"./.puzzle/spec\"", "review.dir"),
            ("[fonts]\nbody = []", "fonts.body"),
            ("[tools]\ndrawio = []", "tools.drawio"),
            ("[lint]\nallow = [\"a\", \"\"]", "lint.allow[1]"),
            (
                "[[lint.forbid]]\npattern = \"\"\nmessage = \"m\"",
                "lint.forbid[0].pattern",
            ),
            (
                "[[lint.forbid]]\npattern = \"p\"\nmessage = \"\"",
                "lint.forbid[0].message",
            ),
            (
                "[[lint.overrides]]\nfiles = []\nrules = {}",
                "lint.overrides[0].files",
            ),
            (
                "[dsl.packet.font-sizes]\nbadge = 0",
                "dsl.packet.font-sizes.badge",
            ),
        ];
        for (text, key) in cases {
            let problems = parse(text).unwrap().problems();
            assert!(
                problems.iter().any(|p| p.contains(key)),
                "{text}: {problems:?}"
            );
        }
    }

    #[test]
    fn port_out_of_range_is_a_type_error() {
        assert!(parse("[preview]\nport = 70000").is_err());
    }
}
