use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use puzzle_diag::{Diagnostic, Diagnostics, codes};
use rust_embed::RustEmbed;
use serde::Deserialize;

use crate::colors::{ColorTheme, resolve_colors};
use crate::components::{
    AlertStyle, CaptionPosition, CaptionStyle, CodeStyle, ComponentChoice, ComponentStyles,
    HeadingStyle, LineNumbers, ListStyle, QuoteStyle, TableStyle,
};
use crate::tokens::{FontFamilies, PageTokens, Tokens};

/// Every file under `themes/`: one folder per bundled theme, and `_shared/` with the files
/// that several themes mount (fonts, alert icons).
#[derive(RustEmbed)]
#[folder = "../../themes/"]
#[exclude = "*.md"]
pub(crate) struct Themes;

/// The Japanese fonts are in Git LFS. A checkout without it has small pointer files in their
/// place; embedded, they would only show as `E_FONT_MISSING` when a document is built.
/// Kani builds this crate but reads no font, so its CI job does not fetch them.
#[cfg(not(kani))]
const _: () = assert!(
    include_bytes!("../../../themes/_shared/fonts/NotoSansCJK/NotoSansCJK-Regular.ttc").len()
        > 1_000_000
        && include_bytes!("../../../themes/_shared/fonts/NotoSansCJK/NotoSansCJK-Bold.ttc").len()
            > 1_000_000,
    "the fonts in themes/_shared/fonts/NotoSansCJK are Git LFS pointers: run `git lfs pull`"
);

/// The bundled themes, `@puzzle/blueprint` first (it is the default).
const BUILTIN_IDS: &[&str] = &["blueprint", "formal", "datasheet", "report", "classic"];
const BUNDLE_PREFIX: &str = "@puzzle/";
const SHARED_DIR: &str = "_shared";
const REQUIRED_FILES: &[&str] = &[
    "typst/template.typ",
    "icons/alert-note.svg",
    "icons/alert-tip.svg",
    "icons/alert-important.svg",
    "icons/alert-warning.svg",
    "icons/alert-caution.svg",
    "html/components.css",
    "typst/components/alert.typ",
    "typst/components/code.typ",
    "typst/components/table.typ",
    "typst/components/heading.typ",
    "typst/components/caption.typ",
    "typst/components/quote.typ",
    "typst/components/list.typ",
];

/// A resolved theme: its tokens and the files the back ends read.
#[derive(Clone, Debug)]
pub struct Theme {
    reference: String,
    tokens: Tokens,
    colors: ColorTheme,
    cover_themes: Vec<String>,
    typst: Vec<(PathBuf, Vec<u8>)>,
    css: String,
    component_css: String,
    html_files: Vec<(PathBuf, Vec<u8>)>,
    icons: Vec<(PathBuf, Vec<u8>)>,
    fonts: Vec<Cow<'static, [u8]>>,
    components: ComponentStyles,
}

impl Theme {
    /// The reference the theme was resolved from, e.g. `@puzzle/blueprint`.
    pub fn id(&self) -> &str {
        &self.reference
    }

    pub fn cover_themes(&self) -> &[String] {
        &self.cover_themes
    }

    pub fn tokens(&self) -> &Tokens {
        &self.tokens
    }

    /// The colour theme the design uses by default (`default-colors` in `theme.toml`).
    pub fn default_colors(&self) -> &ColorTheme {
        &self.colors
    }

    /// Files under `typst/`, as paths relative to the theme root (`typst/template.typ`),
    /// in ascending path order.
    pub fn typst_files(&self) -> &[(PathBuf, Vec<u8>)] {
        &self.typst
    }

    /// `html/theme.css`.
    pub fn css(&self) -> &str {
        &self.css
    }

    /// The styles of the components the design uses when a profile names none (`[components]`
    /// in `theme.toml`).
    pub fn component_defaults(&self) -> ComponentStyles {
        self.components
    }

    /// The styles of a document: the design's defaults with the choice of the profile applied.
    /// An unknown style name is `E_THEME_STYLE_UNKNOWN`.
    pub fn components(&self, choice: &ComponentChoice) -> Result<ComponentStyles, Diagnostics> {
        self.components.choose(choice)
    }

    /// `html/components.css`: the rules of every component style, which the design's own CSS
    /// parameterises with custom properties.
    pub fn component_css(&self) -> &str {
        &self.component_css
    }

    /// The other files under `html/` (images the CSS or the page refers to), as paths relative
    /// to the theme root (`html/mark.svg`), in ascending path order. `html/theme.css` is not
    /// listed; read it with [`Theme::css`].
    pub fn html_files(&self) -> &[(PathBuf, Vec<u8>)] {
        &self.html_files
    }

    /// The `.svg` files under `icons/`, as paths relative to the theme root
    /// (`icons/alert-note.svg`), in ascending path order. Both back ends draw from them: the
    /// PDF template reads them through `/theme/icons/…`, and `puzzle-html` inlines the alert
    /// icons. Every icon is a single-colour drawing whose fill is `currentColor`.
    pub fn icons(&self) -> &[(PathBuf, Vec<u8>)] {
        &self.icons
    }

    /// The SVG text of the alert icon of `kind` (`note`, `tip`, `important`, `warning` or
    /// `caution`), from `icons/alert-<kind>.svg`.
    pub fn alert_icon(&self, kind: &str) -> Option<&str> {
        let name = format!("icons/alert-{kind}.svg");
        let (_, data) = self
            .icons
            .iter()
            .find(|(p, _)| p.as_path() == Path::new(&name))?;
        std::str::from_utf8(data).ok()
    }

    /// The font files under `fonts/`, in ascending path order.
    pub fn fonts(&self) -> &[Cow<'static, [u8]>] {
        &self.fonts
    }
}

/// IDs of the bundled themes, without the `@puzzle/` prefix.
pub fn builtin_ids() -> &'static [&'static str] {
    BUILTIN_IDS
}

/// Resolves a theme reference. Only `@puzzle/<id>` is supported; `@local/<id>` is not yet.
pub fn resolve(reference: &str, _workspace_root: &Path) -> Result<Theme, Diagnostics> {
    let unknown = || {
        let list = BUILTIN_IDS
            .iter()
            .map(|id| format!("{BUNDLE_PREFIX}{id}"))
            .collect::<Vec<_>>()
            .join(", ");
        Diagnostics::from(
            Diagnostic::new(
                codes::E_THEME_UNKNOWN,
                format!("unknown theme {reference:?}"),
            )
            .with_hint(format!(
                "available: {list}. `@local/<id>` themes are not supported yet."
            )),
        )
    };
    let id = reference.strip_prefix(BUNDLE_PREFIX).ok_or_else(unknown)?;
    if !is_valid_id(id) || !BUILTIN_IDS.contains(&id) {
        return Err(unknown());
    }
    let prefix = format!("{id}/");
    let mut files = BTreeMap::new();
    let mut shared = BTreeMap::new();
    for path in Themes::iter() {
        let Some(file) = Themes::get(&path) else {
            continue;
        };
        if let Some(rest) = path.strip_prefix(&prefix) {
            files.insert(rest.to_string(), file.data);
        } else if let Some(rest) = path
            .strip_prefix(SHARED_DIR)
            .and_then(|r| r.strip_prefix('/'))
        {
            shared.insert(rest.to_string(), file.data);
        }
    }
    Theme::from_files(reference, id, files, &shared)
}

/// `^[a-z0-9]+(?:-[a-z0-9]+)*$`, at most 63 characters.
fn is_valid_id(id: &str) -> bool {
    id.len() <= 63
        && id.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct RawTheme {
    id: String,
    name: String,
    cover_themes: Vec<String>,
    default_cover: String,
    default_colors: String,
    #[serde(default)]
    shared: Vec<String>,
    page: RawPage,
    fonts: RawFonts,
    components: RawComponents,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct RawPage {
    body_width_mm: f64,
    body_height_mm: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct RawComponents {
    alert: String,
    code: String,
    table: String,
    heading: String,
    chapter_break: bool,
    caption: String,
    quote: String,
    list: String,
    code_line_numbers: Vec<String>,
}

impl RawComponents {
    fn styles(&self) -> Result<ComponentStyles, String> {
        let first = |d: Diagnostics| {
            d.iter()
                .next()
                .map_or_else(String::new, |d| d.message.clone())
        };
        let mut line_numbers = LineNumbers::default();
        for backend in &self.code_line_numbers {
            match backend.as_str() {
                "pdf" => line_numbers.pdf = true,
                "html" => line_numbers.html = true,
                other => {
                    return Err(format!(
                        "[components] code-line-numbers lists {other:?}; use \"pdf\" and \"html\""
                    ));
                }
            }
        }
        Ok(ComponentStyles {
            alert: AlertStyle::parse(&self.alert).map_err(first)?,
            code: CodeStyle::parse(&self.code).map_err(first)?,
            table: TableStyle::parse(&self.table).map_err(first)?,
            heading: HeadingStyle::parse(&self.heading).map_err(first)?,
            chapter_break: self.chapter_break,
            caption: CaptionStyle::parse(&self.caption).map_err(first)?,
            caption_position: CaptionPosition::default(),
            quote: QuoteStyle::parse(&self.quote).map_err(first)?,
            list: ListStyle::parse(&self.list).map_err(first)?,
            line_numbers,
            language_label: false,
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct RawFonts {
    body: Vec<String>,
    heading: Vec<String>,
    mono: Vec<String>,
}

/// Theme files by relative path. The embedded ones stay borrowed: the Japanese fonts alone
/// are 40 MB.
type Files = BTreeMap<String, Cow<'static, [u8]>>;

impl Theme {
    /// Builds a theme from its own files (paths relative to the theme root, `/`-separated)
    /// and the shared files its `theme.toml` mounts. A theme's own file wins over a shared
    /// file of the same path.
    fn from_files(
        reference: &str,
        id: &str,
        mut files: Files,
        shared: &Files,
    ) -> Result<Theme, Diagnostics> {
        let invalid = |why: String| {
            Diagnostics::from(Diagnostic::new(
                codes::E_THEME_INVALID,
                format!("theme {reference}: {why}"),
            ))
        };

        let toml_bytes = files
            .get("theme.toml")
            .ok_or_else(|| invalid("theme.toml is missing".into()))?;
        let toml_text = std::str::from_utf8(toml_bytes)
            .map_err(|_| invalid("theme.toml is not valid UTF-8".into()))?;
        let raw: RawTheme = toml::from_str(toml_text)
            .map_err(|e| invalid(format!("theme.toml: {}", e.message())))?;

        if raw.id != id {
            return Err(invalid(format!(
                "theme.toml id {:?} does not match {id:?}",
                raw.id
            )));
        }
        mount_shared(&raw.shared, shared, &mut files).map_err(invalid)?;
        let files = &files;
        for required in REQUIRED_FILES {
            if !files.contains_key(*required) {
                return Err(invalid(format!("{required} is missing")));
            }
        }

        if raw.cover_themes.is_empty() {
            return Err(invalid("cover-themes is empty".into()));
        }
        for (i, name) in raw.cover_themes.iter().enumerate() {
            let well_formed = !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
            if !well_formed {
                return Err(invalid(format!(
                    "cover theme name {name:?} must match ^[a-z0-9]+$"
                )));
            }
            if raw.cover_themes[..i].contains(name) {
                return Err(invalid(format!("cover theme {name:?} is listed twice")));
            }
            let file = format!("typst/cover-themes/{name}.typ");
            if !files.contains_key(&file) {
                return Err(invalid(format!("{file} is missing")));
            }
        }
        if !raw.cover_themes.contains(&raw.default_cover) {
            return Err(invalid(format!(
                "default-cover {:?} is not in cover-themes",
                raw.default_cover
            )));
        }

        let positive = |name: &str, v: f64| {
            if v.is_finite() && v > 0.0 {
                Ok(v)
            } else {
                Err(invalid(format!("[page] {name} must be a positive number")))
            }
        };
        let page = PageTokens {
            body_width_mm: positive("body-width-mm", raw.page.body_width_mm)?,
            body_height_mm: positive("body-height-mm", raw.page.body_height_mm)?,
        };

        let colors = resolve_colors(&raw.default_colors).map_err(|e| {
            invalid(format!(
                "default-colors: {}",
                e.iter()
                    .next()
                    .map_or_else(String::new, |d| d.message.clone())
            ))
        })?;

        for (name, list) in [
            ("body", &raw.fonts.body),
            ("heading", &raw.fonts.heading),
            ("mono", &raw.fonts.mono),
        ] {
            if list.is_empty() || list.iter().any(std::string::String::is_empty) {
                return Err(invalid(format!(
                    "[fonts] {name} must list at least one family name"
                )));
            }
        }

        let mut typst = Vec::new();
        let mut html_files = Vec::new();
        let mut icons = Vec::new();
        let mut fonts = Vec::new();
        for (path, data) in files {
            let is_svg = Path::new(path)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("svg"));
            if path.starts_with("icons/") && is_svg {
                if std::str::from_utf8(data).is_err() {
                    return Err(invalid(format!("{path} is not valid UTF-8")));
                }
                icons.push((PathBuf::from(path), data.to_vec()));
            } else if path.starts_with("typst/") {
                typst.push((PathBuf::from(path), data.to_vec()));
            } else if path.starts_with("html/")
                && path != "html/theme.css"
                && path != "html/components.css"
            {
                html_files.push((PathBuf::from(path), data.to_vec()));
            } else if let Some(name) = path.strip_prefix("fonts/") {
                let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
                if matches!(ext.as_deref(), Some("otf" | "ttf" | "ttc" | "otc")) {
                    fonts.push(data.clone());
                }
            }
        }
        let css = match files.get("html/theme.css") {
            Some(bytes) => String::from_utf8(bytes.to_vec())
                .map_err(|_| invalid("html/theme.css is not valid UTF-8".into()))?,
            None => String::new(),
        };
        let component_css = match files.get("html/components.css") {
            Some(bytes) => String::from_utf8(bytes.to_vec())
                .map_err(|_| invalid("html/components.css is not valid UTF-8".into()))?,
            None => String::new(),
        };
        let components = raw
            .components
            .styles()
            .map_err(|why| invalid(format!("theme.toml: {why}")))?;

        Ok(Theme {
            reference: reference.to_string(),
            tokens: Tokens {
                name: raw.name,
                default_cover: raw.default_cover,
                default_colors: raw.default_colors,
                page,
                fonts: FontFamilies {
                    body: raw.fonts.body,
                    heading: raw.fonts.heading,
                    mono: raw.fonts.mono,
                },
            },
            colors,
            cover_themes: raw.cover_themes,
            typst,
            css,
            component_css,
            components,
            html_files,
            icons,
            fonts,
        })
    }
}

/// Copies the shared files under each `mounts` path (a file, or a folder and everything below
/// it) into `files`, at the same path.
fn mount_shared(mounts: &[String], shared: &Files, files: &mut Files) -> Result<(), String> {
    for mount in mounts {
        let well_formed = !mount.is_empty()
            && !mount.starts_with('/')
            && !mount.ends_with('/')
            && !mount.contains('\\')
            && mount
                .split('/')
                .all(|part| !part.is_empty() && part != "." && part != "..");
        if !well_formed {
            return Err(format!(
                "shared path {mount:?} must be relative and use `/`"
            ));
        }
        let folder = format!("{mount}/");
        let mut found = false;
        for (path, data) in shared {
            if path == mount || path.starts_with(&folder) {
                found = true;
                files.entry(path.clone()).or_insert_with(|| data.clone());
            }
        }
        if !found {
            return Err(format!("shared path {mount:?} matches no shared file"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The own files of a bundled theme.
    fn own_files(id: &str) -> Files {
        let prefix = format!("{id}/");
        Themes::iter()
            .filter_map(|p| {
                let rest = p.strip_prefix(&prefix)?.to_string();
                Some((rest, Themes::get(&p).unwrap().data))
            })
            .collect()
    }

    fn shared_files() -> Files {
        let prefix = format!("{SHARED_DIR}/");
        Themes::iter()
            .filter_map(|p| {
                let rest = p.strip_prefix(&prefix)?.to_string();
                Some((rest, Themes::get(&p).unwrap().data))
            })
            .collect()
    }

    /// The `blueprint` files, to be edited and built again.
    fn embedded() -> Files {
        own_files("blueprint")
    }

    #[allow(
        clippy::needless_pass_by_value,
        reason = "the signature is fixed by the From trait"
    )]
    fn from(files: Files) -> Result<Theme, Diagnostics> {
        Theme::from_files("@puzzle/blueprint", "blueprint", files, &shared_files())
    }

    fn code_of(r: Result<Theme, Diagnostics>) -> &'static str {
        r.unwrap_err().iter().next().unwrap().code
    }

    fn edited_toml(f: impl Fn(&str) -> String) -> Files {
        let mut files = embedded();
        let text = String::from_utf8(files["theme.toml"].to_vec()).unwrap();
        files.insert("theme.toml".into(), f(&text).into_bytes().into());
        files
    }

    fn bundled() -> Vec<Theme> {
        BUILTIN_IDS
            .iter()
            .map(|id| resolve(&format!("{BUNDLE_PREFIX}{id}"), Path::new(".")).unwrap())
            .collect()
    }

    #[test]
    fn every_theme_folder_is_listed_and_every_listed_theme_has_a_folder() {
        let mut folders: Vec<String> = Themes::iter()
            .filter_map(|p| Some(p.split_once('/')?.0.to_string()))
            .filter(|dir| dir != SHARED_DIR && dir != "_colors")
            .collect();
        folders.sort();
        folders.dedup();
        let mut listed: Vec<String> = BUILTIN_IDS.iter().map(ToString::to_string).collect();
        listed.sort();
        assert_eq!(folders, listed);
        assert_eq!(
            builtin_ids(),
            ["blueprint", "formal", "datasheet", "report", "classic"]
        );
    }

    #[test]
    fn every_bundled_theme_resolves_with_its_own_id() {
        for (id, theme) in BUILTIN_IDS.iter().zip(bundled()) {
            assert_eq!(theme.id(), format!("@puzzle/{id}"));
            assert!(!theme.tokens().name.is_empty());
            assert!(!theme.cover_themes().is_empty());
            assert!(
                theme.cover_themes().contains(&theme.tokens().default_cover),
                "{id}"
            );
            assert!(!theme.css().is_empty(), "{id}");
            assert!(
                theme
                    .typst_files()
                    .iter()
                    .all(|(p, _)| p.starts_with("typst")),
                "{id}"
            );
            // The body a template draws is the same for every theme: the five alert icons.
            for kind in ["note", "tip", "important", "warning", "caution"] {
                let svg = theme.alert_icon(kind).unwrap();
                assert!(svg.starts_with("<svg "), "{id} {kind}");
                assert!(svg.contains("fill=\"currentColor\""), "{id} {kind}");
            }
        }
    }

    #[test]
    fn every_theme_has_the_files_of_its_cover_themes() {
        for theme in bundled() {
            let paths: Vec<_> = theme.typst_files().iter().map(|(p, _)| p.clone()).collect();
            let mut sorted = paths.clone();
            sorted.sort();
            assert_eq!(paths, sorted);
            for name in theme.cover_themes() {
                let want = PathBuf::from(format!("typst/cover-themes/{name}.typ"));
                assert!(paths.contains(&want), "{} {want:?}", theme.id());
            }
            assert!(paths.contains(&PathBuf::from("typst/template.typ")));
        }
    }

    #[test]
    fn lists_html_files_except_the_css() {
        let mut files = embedded();
        files.insert("html/b.svg".into(), b"<svg/>".into());
        files.insert("html/a/c.png".into(), vec![1, 2].into());
        files.insert("html/theme.css".into(), b"p{}".into());
        let theme = from(files).unwrap();
        assert_eq!(theme.css(), "p{}");
        let paths: Vec<_> = theme.html_files().iter().map(|(p, _)| p.clone()).collect();
        assert_eq!(
            paths,
            [PathBuf::from("html/a/c.png"), PathBuf::from("html/b.svg")]
        );
    }

    #[test]
    fn resolves_the_blueprint_theme() {
        let theme = resolve("@puzzle/blueprint", Path::new(".")).unwrap();
        assert_eq!(theme.tokens().name, "Blueprint");
        assert_eq!(theme.tokens().default_cover, "mosaic");
        assert_eq!(theme.tokens().page.body_width_mm, 160.0);
        assert_eq!(theme.tokens().default_colors, "blue");
        assert_eq!(
            theme.default_colors().roles.accent,
            crate::tokens::Rgb(0x2b, 0x57, 0x97)
        );
        assert_eq!(theme.cover_themes().len(), 7);
        assert!(theme.css().contains("var(--accent)"));
        assert_eq!(theme.html_files(), []);
    }

    #[test]
    fn every_design_has_a_default_palette_that_keeps_its_look() {
        // (design, palette, accent, accent2, ink) as the designs were first drawn.
        for (id, palette, accent, accent2, ink) in [
            ("blueprint", "blue", "#2b5797", "#3aa0c8", "#16181d"),
            ("formal", "navy", "#1c2b4a", "#4d5561", "#111111"),
            ("datasheet", "green", "#0b6b4f", "#e0a100", "#1b1f23"),
            ("report", "charcoal", "#d9622b", "#23262b", "#23262b"),
            ("classic", "mono", "#1f1f1f", "#5a5a5a", "#141414"),
        ] {
            let theme = resolve(&format!("@puzzle/{id}"), Path::new(".")).unwrap();
            assert_eq!(theme.tokens().default_colors, palette, "{id}");
            let roles = theme.default_colors().roles;
            assert_eq!(theme.default_colors().id(), palette, "{id}");
            assert_eq!(roles.accent.to_string(), accent, "{id}");
            assert_eq!(roles.accent2.to_string(), accent2, "{id}");
            assert_eq!(roles.ink.to_string(), ink, "{id}");
        }
    }

    #[test]
    fn no_design_writes_a_colour() {
        // The designs name roles; the only literal colour is white, as the keyword `white`, for
        // paper and for text on a dark or coloured fill. The colours of the code are roles too
        // (`syntax-*`): the highlight theme is made from the palette, and no design ships one.
        let hex = |text: &str| {
            let b = text.as_bytes();
            (0..b.len().saturating_sub(6))
                .any(|i| b[i] == b'#' && b[i + 1..i + 7].iter().all(u8::is_ascii_hexdigit))
        };
        for id in BUILTIN_IDS {
            let theme = resolve(&format!("@puzzle/{id}"), Path::new(".")).unwrap();
            assert!(!hex(theme.css()), "{id}: html/theme.css");
            assert!(!hex(theme.component_css()), "{id}: html/components.css");
            for (path, data) in theme.typst_files() {
                let text = std::str::from_utf8(data).unwrap();
                assert!(!hex(text), "{id}: {}", path.display());
            }
        }
    }

    #[test]
    fn every_design_names_the_styles_it_used_before_they_were_choosable() {
        use crate::components::{AlertStyle as A, CodeStyle as C, TableStyle as T};
        // (design, alert, code, table, lines numbered in the PDF)
        for (id, alert, code, table, numbered) in [
            ("blueprint", A::Bar, C::Box, T::Rule, true),
            ("formal", A::Box, C::Box, T::Grid, true),
            ("datasheet", A::Strip, C::Bar, T::Zebra, false),
            ("report", A::Tint, C::Soft, T::Band, false),
            ("classic", A::Tab, C::Box, T::Grid, false),
        ] {
            let styles = resolve(&format!("@puzzle/{id}"), Path::new("."))
                .unwrap()
                .component_defaults();
            assert_eq!(
                (styles.alert, styles.code, styles.table),
                (alert, code, table),
                "{id}"
            );
            // The HTML never numbered its lines, and a language label is always opt-in.
            assert_eq!(styles.line_numbers.pdf, numbered, "{id}");
            assert!(!styles.line_numbers.html, "{id}");
            assert!(!styles.language_label, "{id}");
        }
    }

    #[test]
    fn every_design_names_the_headings_captions_quotes_and_lists_it_had() {
        use crate::components::{
            CaptionPosition, CaptionStyle, HeadingStyle as H, ListStyle, QuoteStyle,
        };
        // (design, heading, a chapter starts a page)
        for (id, heading, chapter_break) in [
            ("blueprint", H::Rule, true),
            ("formal", H::Underline, true),
            ("datasheet", H::Panel, false),
            ("report", H::Number, true),
            ("classic", H::Chapter, true),
        ] {
            let styles = resolve(&format!("@puzzle/{id}"), Path::new("."))
                .unwrap()
                .component_defaults();
            assert_eq!(styles.heading, heading, "{id}");
            assert_eq!(styles.chapter_break, chapter_break, "{id}");
            // Captions, quotes and lists were drawn the same way in every design's own terms.
            assert_eq!(styles.caption, CaptionStyle::Label, "{id}");
            assert_eq!(styles.caption_position, CaptionPosition::Below, "{id}");
            assert_eq!(styles.quote, QuoteStyle::Native, "{id}");
            assert_eq!(styles.list, ListStyle::Native, "{id}");
        }
    }

    #[test]
    fn a_choice_is_applied_over_the_design_and_an_unknown_style_is_refused() {
        use crate::components::{AlertStyle, ComponentChoice};
        let theme = resolve("@puzzle/formal", Path::new(".")).unwrap();
        let styles = theme
            .components(&ComponentChoice {
                alert: Some("card"),
                ..ComponentChoice::default()
            })
            .unwrap();
        assert_eq!(styles.alert, AlertStyle::Card);
        assert_eq!(styles.table, theme.component_defaults().table);
        let err = theme
            .components(&ComponentChoice {
                table: Some("lattice"),
                ..ComponentChoice::default()
            })
            .unwrap_err();
        assert_eq!(
            err.iter().next().unwrap().code,
            codes::E_THEME_STYLE_UNKNOWN
        );
    }

    #[test]
    fn a_theme_that_names_a_style_it_does_not_have_is_invalid() {
        for (old, to) in [
            ("alert = \"bar\"", "alert = \"ribbon\""),
            ("code = \"box\"", "code = \"\""),
            (
                "code-line-numbers = [\"pdf\"]",
                "code-line-numbers = [\"epub\"]",
            ),
        ] {
            let files = edited_toml(|text| text.replace(old, to));
            assert_eq!(code_of(from(files)), codes::E_THEME_INVALID, "{to}");
        }
    }

    #[test]
    fn no_design_ships_a_highlight_theme() {
        for path in Themes::iter() {
            assert!(!path.ends_with(".tmTheme"), "{path}");
        }
    }

    #[test]
    fn the_formal_theme_has_one_fixed_title_page() {
        let formal = resolve("@puzzle/formal", Path::new(".")).unwrap();
        assert_eq!(formal.cover_themes(), ["standard"]);
        assert_eq!(formal.tokens().default_cover, "standard");
        assert_eq!(formal.tokens().fonts.body, ["Noto Serif CJK JP"]);
        assert_eq!(formal.tokens().fonts.heading, ["Noto Sans CJK JP"]);
    }

    #[test]
    fn bundled_alert_icons_are_single_colour_svgs() {
        let theme = resolve("@puzzle/blueprint", Path::new(".")).unwrap();
        assert_eq!(theme.alert_icon("bogus"), None);
        let paths: Vec<_> = theme.icons().iter().map(|(p, _)| p.clone()).collect();
        assert!(paths.iter().all(|p| p.starts_with("icons")), "{paths:?}");
        assert!(paths.contains(&PathBuf::from("icons/alert-tip.svg")));
    }

    #[test]
    fn an_icon_that_is_not_text_is_invalid() {
        let mut files = embedded();
        files.insert("icons/alert-note.svg".into(), vec![0xff, 0xfe].into());
        assert_eq!(code_of(from(files)), codes::E_THEME_INVALID);
    }

    #[test]
    fn bundled_fonts_come_from_the_shared_folder() {
        let blueprint = resolve("@puzzle/blueprint", Path::new(".")).unwrap();
        assert_eq!(blueprint.fonts().len(), 6);
        assert!(blueprint.fonts().iter().all(|f| f.len() > 100_000));
        // A theme gets only the fonts it mounts: the formal theme does not use Inter.
        let formal = resolve("@puzzle/formal", Path::new(".")).unwrap();
        assert!(formal.fonts().len() < blueprint.fonts().len());
        for theme in bundled() {
            assert!(
                theme.fonts().iter().all(|f| f.len() > 100_000),
                "{}",
                theme.id()
            );
        }
    }

    #[test]
    fn a_theme_file_wins_over_a_shared_one_and_shared_paths_are_checked() {
        let mut files = embedded();
        files.insert(
            "icons/alert-note.svg".into(),
            b"<svg fill=\"currentColor\"/>".into(),
        );
        let theme = from(files).unwrap();
        assert_eq!(
            theme.alert_icon("note"),
            Some("<svg fill=\"currentColor\"/>")
        );
        assert!(theme.alert_icon("tip").unwrap().starts_with("<svg "));

        for bad in [
            "nowhere",
            "/icons",
            "icons/",
            "fonts/../icons",
            "a\\\\b",
            "",
        ] {
            let files = edited_toml(|t| t.replace("shared = [", &format!("shared = [{bad:?}, ")));
            assert_eq!(code_of(from(files)), codes::E_THEME_INVALID, "{bad:?}");
        }

        // Without the mounts the icons are missing.
        let files = edited_toml(|t| t.replace("\"icons\", ", ""));
        let err = from(files).unwrap_err();
        assert!(err.iter().next().unwrap().message.contains("icons/alert-"));
    }

    #[test]
    fn unknown_references_list_the_available_themes() {
        for reference in [
            "@puzzle/nope",
            "@puzzle/Blueprint",
            "@puzzle/",
            "@puzzle/-x",
            "@puzzle/_shared",
            "@puzzle/_colors",
            "@local/blueprint",
            "blueprint",
        ] {
            let err = resolve(reference, Path::new(".")).unwrap_err();
            let d = err.iter().next().unwrap();
            assert_eq!(d.code, codes::E_THEME_UNKNOWN, "{reference}");
            let hint = d.hint.as_ref().unwrap();
            for id in BUILTIN_IDS {
                assert!(hint.contains(&format!("@puzzle/{id}")), "{hint}");
            }
        }
    }

    #[test]
    fn theme_toml_problems_are_invalid() {
        let unknown_key = edited_toml(|t| format!("{t}\nextra = 1\n"));
        assert_eq!(code_of(from(unknown_key)), codes::E_THEME_INVALID);

        let bad_id = edited_toml(|t| t.replace("id = \"blueprint\"", "id = \"other\""));
        assert_eq!(code_of(from(bad_id)), codes::E_THEME_INVALID);

        let bad_colors =
            edited_toml(|t| t.replace("default-colors = \"blue\"", "default-colors = \"plaid\""));
        assert_eq!(code_of(from(bad_colors)), codes::E_THEME_INVALID);

        let no_colors = edited_toml(|t| t.replace("default-colors = \"blue\"\n", ""));
        assert_eq!(code_of(from(no_colors)), codes::E_THEME_INVALID);

        let own_colors = edited_toml(|t| format!("{t}\n[colors]\nink = \"#000000\"\n"));
        assert_eq!(code_of(from(own_colors)), codes::E_THEME_INVALID);

        let bad_page = edited_toml(|t| t.replace("body-width-mm = 160", "body-width-mm = 0"));
        assert_eq!(code_of(from(bad_page)), codes::E_THEME_INVALID);

        let bad_default =
            edited_toml(|t| t.replace("default-cover = \"mosaic\"", "default-cover = \"none\""));
        assert_eq!(code_of(from(bad_default)), codes::E_THEME_INVALID);

        let empty_fonts = edited_toml(|t| {
            t.replace(
                "mono = [\"Intel One Mono\", \"Noto Sans Mono CJK JP\"]",
                "mono = []",
            )
        });
        assert_eq!(code_of(from(empty_fonts)), codes::E_THEME_INVALID);

        let dup_cover =
            edited_toml(|t| t.replace("\"geometric\", \"facet\"", "\"geometric\", \"geometric\""));
        assert_eq!(code_of(from(dup_cover)), codes::E_THEME_INVALID);
    }

    #[test]
    fn missing_files_are_invalid() {
        for file in [
            "typst/cover-themes/facet.typ",
            "typst/template.typ",
            "icons/alert-note.svg",
            "icons/alert-caution.svg",
            "theme.toml",
        ] {
            let mut files = embedded();
            files.remove(file);
            // An icon is shared: take it away from the mounts too.
            let shared: Files = shared_files()
                .into_iter()
                .filter(|(p, _)| p != file)
                .collect();
            let err =
                Theme::from_files("@puzzle/blueprint", "blueprint", files, &shared).unwrap_err();
            let d = err.iter().next().unwrap();
            assert_eq!(d.code, codes::E_THEME_INVALID, "{file}");
            assert!(d.message.contains(file), "{}", d.message);
        }
    }

    #[test]
    fn id_rule() {
        assert!(is_valid_id("blueprint"));
        assert!(is_valid_id("a-b-1"));
        assert!(!is_valid_id(""));
        assert!(!is_valid_id("a--b"));
        assert!(!is_valid_id("A"));
        assert!(!is_valid_id(&"a".repeat(64)));
        assert!(is_valid_id(&"a".repeat(63)));
    }
}
