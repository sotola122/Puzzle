use std::path::Path;

use puzzle_diag::{Diagnostic, Diagnostics, codes};

use crate::colors::{ColorRoles, ColorTheme};
use crate::components::ComponentStyles;
use crate::theme::Theme;
use crate::tokens::{FontFamilies, Rgb};

/// One row of the revision history.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Revision {
    pub version: String,
    pub date: String,
    pub note: String,
    /// Who made the revision; `None` or empty leaves it out.
    pub author: Option<String>,
}

/// The variables the Typst template receives, after the document, overlay, profile and theme
/// values have been layered (the layering is done by the caller). An empty string in an
/// `Option<String>` field means the same as `None`: leave it out.
#[derive(Clone, PartialEq, Debug)]
pub struct TemplateInputs {
    pub title: String,
    pub doc_id: Option<String>,
    pub version: Option<String>,
    pub date: Option<String>,
    pub author: Option<String>,
    pub company: Option<String>,
    pub department: Option<String>,
    pub copyright_year: Option<i32>,
    /// Path of the logo relative to the workspace root, `/`-separated.
    pub logo: Option<String>,
    pub confidential: Option<String>,
    pub confidential_color: Rgb,
    pub watermark: Option<String>,
    pub cover_theme: String,
    pub cover_ratio: (f64, f64),
    pub cover_seed: i64,
    pub stamps: Vec<String>,
    pub accent: Rgb,
    pub accent2: Rgb,
    /// The colour of every role, from the colour theme. `accent`, `accent2` and
    /// `confidential_color` above are the ones a profile or document may replace; the back ends
    /// read those three from there, not from here.
    pub colors: ColorRoles,
    pub revisions: Vec<Revision>,
    /// Feature statements for the `datasheet` theme's first page; every other theme ignores
    /// them. Empty means no list.
    pub features: Vec<String>,
    /// 0..=5; 0 leaves the table of contents out.
    pub toc_depth: u8,
    /// 0..=5; 0 leaves heading numbers out.
    pub number_depth: u8,
    pub fonts: FontFamilies,
    /// How alerts, code blocks and tables are drawn: the design's defaults, with the profile's
    /// choice applied by the caller.
    pub components: ComponentStyles,
}

const MAX_DEPTH: u8 = 5;

impl TemplateInputs {
    /// The theme's tokens and its default colour theme as defaults. Document values (everything but `title`) are empty.
    pub fn from_theme(theme: &Theme, title: impl Into<String>) -> TemplateInputs {
        let tokens = theme.tokens();
        let roles = theme.default_colors().roles;
        TemplateInputs {
            title: title.into(),
            doc_id: None,
            version: None,
            date: None,
            author: None,
            company: None,
            department: None,
            copyright_year: None,
            logo: None,
            confidential: None,
            confidential_color: roles.mark,
            watermark: None,
            cover_theme: tokens.default_cover.clone(),
            cover_ratio: (7.0, 3.0),
            cover_seed: 0,
            stamps: Vec::new(),
            accent: roles.accent,
            accent2: roles.accent2,
            colors: roles,
            revisions: Vec::new(),
            features: Vec::new(),
            toc_depth: 3,
            number_depth: 4,
            fonts: tokens.fonts.clone(),
            components: theme.component_defaults(),
        }
    }

    /// Takes the colours of `palette`: every role, and the accent colours and the confidentiality
    /// colour that a profile may then replace.
    pub fn apply_colors(&mut self, palette: &ColorTheme) {
        self.colors = palette.roles;
        self.accent = palette.roles.accent;
        self.accent2 = palette.roles.accent2;
        self.confidential_color = palette.roles.mark;
    }

    /// `cover_theme` exists in the theme, `cover_ratio` is finite, non-negative and sums to a
    /// positive number, and both depths are at most 5.
    pub fn check(&self, theme: &Theme) -> Result<(), Diagnostics> {
        let mut found = Diagnostics::new();
        if !theme.cover_themes().contains(&self.cover_theme) {
            found.push(
                Diagnostic::new(
                    codes::E_COVER_UNKNOWN,
                    format!(
                        "unknown cover theme {:?} in {}; available: {}",
                        self.cover_theme,
                        theme.id(),
                        theme.cover_themes().join(", ")
                    ),
                )
                .with_hint(
                    "cover themes belong to a theme: remove `[cover] theme` (and `cover-theme` \
                     in the front matter) to use the theme's own title page, or choose one it has",
                ),
            );
        }
        let (a, b) = self.cover_ratio;
        if !(a.is_finite() && b.is_finite() && a >= 0.0 && b >= 0.0 && a + b > 0.0) {
            found.push(Diagnostic::new(
                codes::E_CONFIG_SCHEMA,
                format!("cover ratio ({a}, {b}) must be two finite numbers, at least 0, with a positive sum"),
            ));
        }
        for (name, depth) in [
            ("toc depth", self.toc_depth),
            ("number depth", self.number_depth),
        ] {
            if depth > MAX_DEPTH {
                found.push(Diagnostic::new(
                    codes::E_CONFIG_SCHEMA,
                    format!("{name} {depth} must be at most {MAX_DEPTH}"),
                ));
            }
        }
        if found.is_empty() { Ok(()) } else { Err(found) }
    }
}

/// Where Typst and HTML output may read files from. The body refers to them as absolute paths:
/// `/target/...`, `/gen/...`, `/workspace/...`.
#[derive(Clone, Copy, Debug)]
pub struct Roots<'a> {
    pub target: &'a Path,
    pub generated: &'a Path,
    pub workspace: &'a Path,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resolve;

    fn theme() -> Theme {
        resolve("@puzzle/blueprint", Path::new(".")).unwrap()
    }

    #[test]
    fn from_theme_takes_the_tokens() {
        let theme = theme();
        let inputs = TemplateInputs::from_theme(&theme, "Doc");
        assert_eq!(inputs.title, "Doc");
        assert_eq!(inputs.cover_theme, "mosaic");
        assert_eq!(inputs.confidential_color, Rgb(0xc8, 0x10, 0x2e));
        assert_eq!(inputs.colors, theme.default_colors().roles);
        assert_eq!(inputs.fonts, theme.tokens().fonts);
        assert!(inputs.check(&theme).is_ok());
    }

    #[test]
    fn a_colour_theme_replaces_every_role_and_the_three_overridable_colours() {
        let theme = theme();
        let mut inputs = TemplateInputs::from_theme(&theme, "Doc");
        let mono = crate::resolve_colors("mono").unwrap();
        inputs.apply_colors(&mono);
        assert_eq!(inputs.colors, mono.roles);
        assert_eq!(inputs.accent, mono.roles.accent);
        assert_eq!(inputs.accent2, mono.roles.accent2);
        assert_eq!(inputs.confidential_color, mono.roles.mark);
        // The design does not change: a colour theme is not a cover theme.
        assert_eq!(inputs.cover_theme, "mosaic");
        assert!(inputs.check(&theme).is_ok());
    }

    #[test]
    fn unknown_cover_theme_lists_the_names() {
        let theme = theme();
        let mut inputs = TemplateInputs::from_theme(&theme, "Doc");
        inputs.cover_theme = "nope".into();
        let err = inputs.check(&theme).unwrap_err();
        let d = err.iter().next().unwrap();
        assert_eq!(d.code, codes::E_COVER_UNKNOWN);
        assert!(d.message.contains("nope") && d.message.contains("bauhaus"));
    }

    #[test]
    fn the_defaults_of_every_bundled_theme_are_valid_and_a_pattern_of_another_theme_is_not() {
        for id in crate::builtin_ids() {
            let theme = resolve(&format!("@puzzle/{id}"), Path::new(".")).unwrap();
            let mut inputs = TemplateInputs::from_theme(&theme, "Doc");
            assert_eq!(inputs.cover_theme, theme.tokens().default_cover, "{id}");
            assert!(inputs.check(&theme).is_ok(), "{id}");
            // `mosaic` is a pattern of the blueprint theme only.
            inputs.cover_theme = "mosaic".into();
            let wrong = inputs.check(&theme).is_err();
            assert_eq!(wrong, *id != "blueprint", "{id}");
        }
        let formal = resolve("@puzzle/formal", Path::new(".")).unwrap();
        let mut inputs = TemplateInputs::from_theme(&formal, "Doc");
        inputs.cover_theme = "mosaic".into();
        let err = inputs.check(&formal).unwrap_err();
        let d = err.iter().next().unwrap();
        assert!(d.message.contains("@puzzle/formal") && d.message.contains("standard"));
        assert!(d.hint.as_ref().unwrap().contains("remove `[cover] theme`"));
    }

    #[test]
    fn ratio_and_depth_ranges() {
        let theme = theme();
        let base = TemplateInputs::from_theme(&theme, "Doc");
        for ratio in [
            (0.0, 0.0),
            (-1.0, 2.0),
            (f64::NAN, 1.0),
            (1.0, f64::INFINITY),
        ] {
            let mut i = base.clone();
            i.cover_ratio = ratio;
            assert!(i.check(&theme).is_err(), "{ratio:?}");
        }
        let mut i = base.clone();
        i.cover_ratio = (0.0, 1.0);
        assert!(i.check(&theme).is_ok());
        i.toc_depth = 6;
        i.number_depth = 6;
        assert_eq!(i.check(&theme).unwrap_err().len(), 2);
    }
}
