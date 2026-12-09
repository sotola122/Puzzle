//! Colour themes: named palettes, independent of the design (the layout, typography and
//! component shapes of `themes/<id>/`). A palette gives a colour to every role the designs use;
//! a design names the roles, never a colour, and says which palette it uses by default.

use puzzle_diag::{Diagnostic, Diagnostics, codes};
use serde::Deserialize;

use crate::theme::Themes;
use crate::tokens::Rgb;

/// IDs of the bundled colour themes, without any prefix. The files are `themes/_colors/<id>.toml`.
const COLOR_IDS: &[&str] = &[
    "blue", "navy", "teal", "green", "orange", "charcoal", "burgundy", "mono",
];
const COLORS_DIR: &str = "_colors";

/// The colour of every role. The names in `theme list` and in the files are the kebab-case ones
/// from [`ColorRoles::named`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ColorRoles {
    /// Text.
    pub ink: Rgb,
    /// Secondary text.
    pub mute: Rgb,
    /// The faintest text and marks (line numbers, leaders).
    pub faint: Rgb,
    /// The one accent colour: numbers, links, marks.
    pub accent: Rgb,
    /// The second colour of diagrams.
    pub accent2: Rgb,
    /// The confidentiality mark. (The field is `mark`, the role is named `confidential` in the
    /// files and in the templates.)
    pub mark: Rgb,
    /// Hairlines and borders.
    pub rule: Rgb,
    /// A light neutral fill: table headers, shaded cells.
    pub surface: Rgb,
    /// The fill of code.
    pub code: Rgb,
    /// A light fill of the accent: a heading band, a box.
    pub tint: Rgb,
    /// The outline of the watermark.
    pub watermark: Rgb,
    pub alert_note: Rgb,
    pub alert_tip: Rgb,
    pub alert_important: Rgb,
    pub alert_warning: Rgb,
    pub alert_caution: Rgb,
}

impl ColorRoles {
    /// Every role with its kebab-case name, in display order.
    pub fn named(&self) -> [(&'static str, Rgb); 16] {
        [
            ("ink", self.ink),
            ("mute", self.mute),
            ("faint", self.faint),
            ("accent", self.accent),
            ("accent2", self.accent2),
            ("confidential", self.mark),
            ("rule", self.rule),
            ("surface", self.surface),
            ("code", self.code),
            ("tint", self.tint),
            ("watermark", self.watermark),
            ("alert-note", self.alert_note),
            ("alert-tip", self.alert_tip),
            ("alert-important", self.alert_important),
            ("alert-warning", self.alert_warning),
            ("alert-caution", self.alert_caution),
        ]
    }
}

/// A resolved colour theme.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ColorTheme {
    id: String,
    name: String,
    pub roles: ColorRoles,
}

impl ColorTheme {
    /// The id, e.g. `blue`.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The display name, e.g. `Blue`.
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// IDs of the bundled colour themes.
pub fn color_theme_ids() -> &'static [&'static str] {
    COLOR_IDS
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct RawColors {
    id: String,
    name: String,
    ink: String,
    mute: String,
    faint: String,
    accent: String,
    accent2: String,
    confidential: String,
    rule: String,
    surface: String,
    code: String,
    tint: String,
    watermark: String,
    alert_note: String,
    alert_tip: String,
    alert_important: String,
    alert_warning: String,
    alert_caution: String,
}

/// Resolves a colour theme by id (`blue`, `mono`, …). An unknown id is `E_THEME_COLORS_UNKNOWN`
/// and the hint lists the available ones.
pub fn resolve_colors(id: &str) -> Result<ColorTheme, Diagnostics> {
    if !COLOR_IDS.contains(&id) {
        return Err(Diagnostics::from(
            Diagnostic::new(
                codes::E_THEME_COLORS_UNKNOWN,
                format!("unknown colour theme {id:?}"),
            )
            .with_hint(format!("available: {}", COLOR_IDS.join(", "))),
        ));
    }
    let invalid = |why: String| {
        Diagnostics::from(Diagnostic::new(
            codes::E_THEME_INVALID,
            format!("colour theme {id}: {why}"),
        ))
    };
    let path = format!("{COLORS_DIR}/{id}.toml");
    let file = Themes::get(&path).ok_or_else(|| invalid(format!("{path} is missing")))?;
    let text = std::str::from_utf8(&file.data).map_err(|_| invalid("not valid UTF-8".into()))?;
    let raw: RawColors = toml::from_str(text).map_err(|e| invalid(e.message().to_owned()))?;
    if raw.id != id {
        return Err(invalid(format!(
            "id {:?} does not match the file name",
            raw.id
        )));
    }
    let role = |name: &str, value: &str| {
        value
            .parse::<Rgb>()
            .map_err(|e| invalid(format!("{name}: {e}")))
    };
    Ok(ColorTheme {
        id: raw.id,
        name: raw.name,
        roles: ColorRoles {
            ink: role("ink", &raw.ink)?,
            mute: role("mute", &raw.mute)?,
            faint: role("faint", &raw.faint)?,
            accent: role("accent", &raw.accent)?,
            accent2: role("accent2", &raw.accent2)?,
            mark: role("confidential", &raw.confidential)?,
            rule: role("rule", &raw.rule)?,
            surface: role("surface", &raw.surface)?,
            code: role("code", &raw.code)?,
            tint: role("tint", &raw.tint)?,
            watermark: role("watermark", &raw.watermark)?,
            alert_note: role("alert-note", &raw.alert_note)?,
            alert_tip: role("alert-tip", &raw.alert_tip)?,
            alert_important: role("alert-important", &raw.alert_important)?,
            alert_warning: role("alert-warning", &raw.alert_warning)?,
            alert_caution: role("alert-caution", &raw.alert_caution)?,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_palette_resolves_with_its_own_id_and_every_file_is_listed() {
        for id in color_theme_ids() {
            let palette = resolve_colors(id).unwrap();
            assert_eq!(palette.id(), *id);
            assert!(!palette.name().is_empty());
        }
        let mut files: Vec<String> = Themes::iter()
            .filter_map(|p| {
                p.strip_prefix("_colors/")?
                    .strip_suffix(".toml")
                    .map(str::to_owned)
            })
            .collect();
        files.sort();
        let mut listed: Vec<String> = COLOR_IDS.iter().map(ToString::to_string).collect();
        listed.sort();
        assert_eq!(files, listed);
        assert_eq!(color_theme_ids().len(), 8);
    }

    #[test]
    fn the_roles_are_named_once_each_and_the_blue_palette_keeps_the_blueprint_colours() {
        let blue = resolve_colors("blue").unwrap().roles;
        let names: Vec<_> = blue.named().iter().map(|(n, _)| *n).collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), names.len());
        assert_eq!(blue.accent, Rgb(0x2b, 0x57, 0x97));
        assert_eq!(blue.accent2, Rgb(0x3a, 0xa0, 0xc8));
        assert_eq!(blue.mark, Rgb(0xc8, 0x10, 0x2e));
        assert_eq!(blue.ink, Rgb(0x16, 0x18, 0x1d));
    }

    #[test]
    fn every_palette_has_readable_text_and_a_distinct_accent_in_greyscale() {
        // The luminance of a colour, 0 (black) to 1 (white).
        fn luminance(c: Rgb) -> f64 {
            let lin = |v: u8| {
                let v = f64::from(v) / 255.0;
                if v <= 0.039_28 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * lin(c.0) + 0.7152 * lin(c.1) + 0.0722 * lin(c.2)
        }
        let contrast = |c: Rgb| 1.05 / (luminance(c) + 0.05);
        for id in color_theme_ids() {
            let r = resolve_colors(id).unwrap().roles;
            assert!(contrast(r.ink) >= 12.0, "{id} ink");
            assert!(contrast(r.mute) >= 4.5, "{id} mute");
            // The accent carries numbers and links on white: at least large-text contrast.
            assert!(contrast(r.accent) >= 3.5, "{id} accent");
            for (name, c) in [
                ("alert-note", r.alert_note),
                ("alert-tip", r.alert_tip),
                ("alert-important", r.alert_important),
                ("alert-warning", r.alert_warning),
                ("alert-caution", r.alert_caution),
            ] {
                assert!(contrast(c) >= 3.5, "{id} {name}");
            }
            // The light fills stay light, so text on them stays readable.
            for (name, c) in [("surface", r.surface), ("code", r.code), ("tint", r.tint)] {
                assert!(contrast(c) <= 1.3, "{id} {name}");
            }
        }
    }

    #[test]
    fn an_unknown_palette_is_its_own_error_and_lists_the_available_ones() {
        let err = resolve_colors("plaid").unwrap_err();
        let d = err.iter().next().unwrap();
        assert_eq!(d.code, codes::E_THEME_COLORS_UNKNOWN);
        let hint = d.hint.as_ref().unwrap();
        for id in color_theme_ids() {
            assert!(hint.contains(id), "{hint}");
        }
        assert!(resolve_colors("").is_err());
        assert!(resolve_colors("../blue").is_err());
        assert!(resolve_colors("Blue").is_err());
    }
}
