use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use puzzle_diag::{Diagnostic, Diagnostics, codes};
use rust_embed::RustEmbed;
use serde::Deserialize;

use crate::tokens::{ColorTokens, FontFamilies, PageTokens, Rgb, Tokens};

#[derive(RustEmbed)]
#[folder = "../../themes/blueprint/"]
#[exclude = "*.md"]
struct Blueprint;

const BUILTIN_IDS: &[&str] = &["blueprint"];
const BUNDLE_PREFIX: &str = "@puzzle/";
const REQUIRED_FILES: &[&str] = &[
    "typst/template.typ",
    "typst/cover.typ",
    "typst/cover-kit.typ",
    "highlight.tmTheme",
    "icons/alert-note.svg",
    "icons/alert-tip.svg",
    "icons/alert-important.svg",
    "icons/alert-warning.svg",
    "icons/alert-caution.svg",
];

/// A resolved theme: its tokens and the files the back ends read.
#[derive(Clone, Debug)]
pub struct Theme {
    reference: String,
    tokens: Tokens,
    cover_themes: Vec<String>,
    typst: Vec<(PathBuf, Vec<u8>)>,
    css: String,
    html_files: Vec<(PathBuf, Vec<u8>)>,
    icons: Vec<(PathBuf, Vec<u8>)>,
    highlight: Vec<u8>,
    fonts: Vec<Vec<u8>>,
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

    /// Files under `typst/`, as paths relative to the theme root (`typst/template.typ`),
    /// in ascending path order.
    pub fn typst_files(&self) -> &[(PathBuf, Vec<u8>)] {
        &self.typst
    }

    /// `html/theme.css`.
    pub fn css(&self) -> &str {
        &self.css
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

    /// The `highlight.tmTheme` file.
    pub fn highlight(&self) -> &[u8] {
        &self.highlight
    }

    /// The font files under `fonts/`, in ascending path order.
    pub fn fonts(&self) -> &[Vec<u8>] {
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
    let mut files = BTreeMap::new();
    for path in Blueprint::iter() {
        if let Some(file) = Blueprint::get(&path) {
            files.insert(path.to_string(), file.data.into_owned());
        }
    }
    Theme::from_files(reference, id, &files)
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
    page: RawPage,
    colors: RawColors,
    fonts: RawFonts,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct RawPage {
    body_width_mm: f64,
    body_height_mm: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct RawColors {
    ink: String,
    mute: String,
    faint: String,
    accent: String,
    accent2: String,
    confidential: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct RawFonts {
    body: Vec<String>,
    heading: Vec<String>,
    mono: Vec<String>,
}

impl Theme {
    /// Builds a theme from its files (paths relative to the theme root, `/`-separated).
    fn from_files(
        reference: &str,
        id: &str,
        files: &BTreeMap<String, Vec<u8>>,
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

        let colour = |name: &str, value: &str| {
            value
                .parse::<Rgb>()
                .map_err(|e| invalid(format!("[colors] {name}: {e}")))
        };
        let colors = ColorTokens {
            ink: colour("ink", &raw.colors.ink)?,
            mute: colour("mute", &raw.colors.mute)?,
            faint: colour("faint", &raw.colors.faint)?,
            accent: colour("accent", &raw.colors.accent)?,
            accent2: colour("accent2", &raw.colors.accent2)?,
            confidential: colour("confidential", &raw.colors.confidential)?,
        };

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
                icons.push((PathBuf::from(path), data.clone()));
            } else if path.starts_with("typst/") {
                typst.push((PathBuf::from(path), data.clone()));
            } else if path.starts_with("html/") && path != "html/theme.css" {
                html_files.push((PathBuf::from(path), data.clone()));
            } else if let Some(name) = path.strip_prefix("fonts/") {
                let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
                if matches!(ext.as_deref(), Some("otf" | "ttf" | "ttc" | "otc")) {
                    fonts.push(data.clone());
                }
            }
        }
        let css = match files.get("html/theme.css") {
            Some(bytes) => String::from_utf8(bytes.clone())
                .map_err(|_| invalid("html/theme.css is not valid UTF-8".into()))?,
            None => String::new(),
        };

        Ok(Theme {
            reference: reference.to_string(),
            tokens: Tokens {
                name: raw.name,
                default_cover: raw.default_cover,
                page,
                colors,
                fonts: FontFamilies {
                    body: raw.fonts.body,
                    heading: raw.fonts.heading,
                    mono: raw.fonts.mono,
                },
            },
            cover_themes: raw.cover_themes,
            typst,
            css,
            html_files,
            icons,
            highlight: files["highlight.tmTheme"].clone(),
            fonts,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn embedded() -> BTreeMap<String, Vec<u8>> {
        Blueprint::iter()
            .map(|p| (p.to_string(), Blueprint::get(&p).unwrap().data.into_owned()))
            .collect()
    }

    #[allow(
        clippy::needless_pass_by_value,
        reason = "the signature is fixed by the From trait"
    )]
    fn from(files: BTreeMap<String, Vec<u8>>) -> Result<Theme, Diagnostics> {
        Theme::from_files("@puzzle/blueprint", "blueprint", &files)
    }

    fn code_of(r: Result<Theme, Diagnostics>) -> &'static str {
        r.unwrap_err().iter().next().unwrap().code
    }

    fn edited_toml(f: impl Fn(&str) -> String) -> BTreeMap<String, Vec<u8>> {
        let mut files = embedded();
        let text = String::from_utf8(files["theme.toml"].clone()).unwrap();
        files.insert("theme.toml".into(), f(&text).into_bytes());
        files
    }

    #[test]
    fn lists_html_files_except_the_css() {
        let mut files = embedded();
        files.insert("html/b.svg".into(), b"<svg/>".to_vec());
        files.insert("html/a/c.png".into(), vec![1, 2]);
        files.insert("html/theme.css".into(), b"p{}".to_vec());
        let theme = from(files).unwrap();
        assert_eq!(theme.css(), "p{}");
        let paths: Vec<_> = theme.html_files().iter().map(|(p, _)| p.clone()).collect();
        assert_eq!(
            paths,
            [PathBuf::from("html/a/c.png"), PathBuf::from("html/b.svg")]
        );
    }

    #[test]
    fn resolves_the_bundled_theme() {
        let theme = resolve("@puzzle/blueprint", Path::new(".")).unwrap();
        assert_eq!(theme.id(), "@puzzle/blueprint");
        assert_eq!(theme.tokens().name, "Blueprint");
        assert_eq!(theme.tokens().default_cover, "mosaic");
        assert_eq!(theme.tokens().page.body_width_mm, 160.0);
        assert_eq!(theme.tokens().colors.accent, Rgb(0x2b, 0x57, 0x97));
        assert_eq!(theme.cover_themes().len(), 7);
        assert_eq!(builtin_ids(), ["blueprint"]);
        assert_ne!(theme.highlight(), []);
        assert!(theme.css().contains("var(--accent)"));
        assert_eq!(theme.html_files(), []);

        let paths: Vec<_> = theme.typst_files().iter().map(|(p, _)| p.clone()).collect();
        let mut sorted = paths.clone();
        sorted.sort();
        assert_eq!(paths, sorted);
        for name in theme.cover_themes() {
            let want = PathBuf::from(format!("typst/cover-themes/{name}.typ"));
            assert!(paths.contains(&want), "{want:?}");
        }
        assert!(paths.contains(&PathBuf::from("typst/template.typ")));
        assert!(paths.iter().all(|p| p.starts_with("typst")));
    }

    #[test]
    fn bundled_alert_icons_are_single_colour_svgs() {
        let theme = resolve("@puzzle/blueprint", Path::new(".")).unwrap();
        for kind in ["note", "tip", "important", "warning", "caution"] {
            let svg = theme.alert_icon(kind).unwrap();
            assert!(svg.starts_with("<svg "), "{kind}");
            assert!(svg.contains("fill=\"currentColor\""), "{kind}");
        }
        assert_eq!(theme.alert_icon("bogus"), None);
        let paths: Vec<_> = theme.icons().iter().map(|(p, _)| p.clone()).collect();
        assert!(paths.iter().all(|p| p.starts_with("icons")), "{paths:?}");
        assert!(paths.contains(&PathBuf::from("icons/alert-tip.svg")));
    }

    #[test]
    fn an_icon_that_is_not_text_is_invalid() {
        let mut files = embedded();
        files.insert("icons/alert-note.svg".into(), vec![0xff, 0xfe]);
        assert_eq!(code_of(from(files)), codes::E_THEME_INVALID);
    }

    #[test]
    fn bundled_fonts_are_embedded() {
        let theme = resolve("@puzzle/blueprint", Path::new(".")).unwrap();
        assert_eq!(theme.fonts().len(), 4);
        assert!(theme.fonts().iter().all(|f| f.len() > 100_000));
    }

    #[test]
    fn unknown_references_list_the_available_themes() {
        for reference in [
            "@puzzle/nope",
            "@puzzle/Blueprint",
            "@puzzle/",
            "@puzzle/-x",
            "@local/blueprint",
            "blueprint",
        ] {
            let err = resolve(reference, Path::new(".")).unwrap_err();
            let d = err.iter().next().unwrap();
            assert_eq!(d.code, codes::E_THEME_UNKNOWN, "{reference}");
            assert!(d.hint.as_ref().unwrap().contains("@puzzle/blueprint"));
        }
    }

    #[test]
    fn theme_toml_problems_are_invalid() {
        let unknown_key = edited_toml(|t| format!("{t}\nextra = 1\n"));
        assert_eq!(code_of(from(unknown_key)), codes::E_THEME_INVALID);

        let bad_id = edited_toml(|t| t.replace("id = \"blueprint\"", "id = \"other\""));
        assert_eq!(code_of(from(bad_id)), codes::E_THEME_INVALID);

        let bad_color = edited_toml(|t| t.replace("#16181d", "16181d"));
        assert_eq!(code_of(from(bad_color)), codes::E_THEME_INVALID);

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
            "typst/cover.typ",
            "typst/cover-kit.typ",
            "highlight.tmTheme",
            "icons/alert-note.svg",
            "icons/alert-caution.svg",
            "theme.toml",
        ] {
            let mut files = embedded();
            files.remove(file);
            let err = from(files).unwrap_err();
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
