//! Colour themes: named palettes, independent of the design (the layout, typography and
//! component shapes of `themes/<id>/`). A palette gives a colour to every role the designs use;
//! a design names the roles, never a colour, and says which palette it uses by default.

use std::fmt::Write as _;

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
    /// The colours of syntax highlighting, readable on `code`.
    pub syntax: SyntaxRoles,
}

/// The colours of the syntax roles. In the files they are `syntax-<role>`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SyntaxRoles {
    pub comment: Rgb,
    /// Keywords and storage (`fn`, `if`, `int`, `const`).
    pub keyword: Rgb,
    pub string: Rgb,
    /// Numbers, character constants and language constants (`true`, `NULL`).
    pub number: Rgb,
    pub function: Rgb,
    /// Type and class names.
    pub type_name: Rgb,
    /// Parameters, other variables and tag names.
    pub variable: Rgb,
    pub attribute: Rgb,
    /// Operators (`+`, `==`, `->`).
    pub operator: Rgb,
    /// What the syntax does not accept.
    pub invalid: Rgb,
}

/// The least contrast of the `dark` code style's text and syntax colours against its ground.
pub const DARK_CODE_CONTRAST: f64 = 4.5;

/// The colours of the `dark` code style.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DarkCode {
    /// The fill of the block.
    pub ground: Rgb,
    /// Plain code and punctuation.
    pub text: Rgb,
    /// Line numbers and the language label.
    pub faint: Rgb,
    /// The dividing line of the header strip.
    pub rule: Rgb,
    pub syntax: SyntaxRoles,
}

/// The `.tmTheme` text: `foreground` on `background`, and the syntax roles on the scopes.
fn tm_theme(
    foreground: Rgb,
    background: Rgb,
    rule: Rgb,
    line: Rgb,
    syntax: &SyntaxRoles,
) -> String {
    const SCOPES: [(&str, &str); 10] = [
        ("comment", "comment, punctuation.definition.comment"),
        (
            "keyword",
            "keyword, storage, storage.type, storage.modifier",
        ),
        (
            "string",
            "string, string.quoted, punctuation.definition.string",
        ),
        (
            "number",
            "constant.numeric, constant.language, constant.character, support.constant",
        ),
        (
            "function",
            "entity.name.function, support.function, meta.function-call",
        ),
        (
            "type",
            "entity.name.type, entity.name.class, support.type, support.class",
        ),
        (
            "variable",
            "variable.parameter, variable.other, entity.name.tag",
        ),
        ("attribute", "entity.other.attribute-name"),
        ("operator", "keyword.operator"),
        ("invalid", "invalid"),
    ];
    let mut out = String::from(concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
        "<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" ",
        "\"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n",
        "<plist version=\"1.0\">\n<dict>\n<key>name</key>\n<string>puzzle</string>\n",
        "<key>settings</key>\n<array>\n"
    ));
    let _ = write!(
        out,
        "<dict>\n<key>settings</key>\n<dict>\n<key>foreground</key>\n<string>{foreground}</string>\n\
         <key>background</key>\n<string>{background}</string>\n<key>caret</key>\n<string>{foreground}</string>\n\
         <key>selection</key>\n<string>{rule}</string>\n<key>lineHighlight</key>\n<string>{line}</string>\n\
         </dict>\n</dict>\n",
    );
    let syntax = syntax.named();
    for (role, scope) in SCOPES {
        let color = syntax
            .iter()
            .find(|(name, _)| *name == role)
            .map_or(foreground, |(_, c)| *c);
        let _ = write!(
            out,
            "<dict>\n<key>scope</key>\n<string>{scope}</string>\n<key>settings</key>\n<dict>\n\
             <key>foreground</key>\n<string>{color}</string>\n</dict>\n</dict>\n"
        );
    }
    out.push_str("</array>\n</dict>\n</plist>\n");
    out
}

impl SyntaxRoles {
    /// Every syntax role with its kebab-case name (without `syntax-`), in display order.
    pub fn named(&self) -> [(&'static str, Rgb); 10] {
        [
            ("comment", self.comment),
            ("keyword", self.keyword),
            ("string", self.string),
            ("number", self.number),
            ("function", self.function),
            ("type", self.type_name),
            ("variable", self.variable),
            ("attribute", self.attribute),
            ("operator", self.operator),
            ("invalid", self.invalid),
        ]
    }
}

impl ColorRoles {
    /// The highlight theme (a `TextMate` `.tmTheme` file) both back ends colour code with: Typst's
    /// `raw` reads it as `/theme/highlight.tmTheme`, and the HTML output hands it to `syntect`.
    /// It is made from the roles, so a colour theme recolours the code: `ink` on `code` is the
    /// base, and each syntax role colours the scopes below.
    pub fn highlight_theme(&self) -> String {
        tm_theme(self.ink, self.code, self.rule, self.surface, &self.syntax)
    }

    /// The colours of the `dark` code style: `ink` as the ground, the light `code` fill as the
    /// text, and every syntax role lightened towards white until it reads on the ground.
    pub fn dark_code(&self) -> DarkCode {
        let ground = self.ink;
        let text = self.code.lightened_for(ground, DARK_CODE_CONTRAST);
        let on_ground = |c: Rgb| c.lightened_for(ground, DARK_CODE_CONTRAST);
        let s = &self.syntax;
        DarkCode {
            ground,
            text,
            faint: on_ground(self.faint),
            rule: ground.mix(text, 0.22),
            syntax: SyntaxRoles {
                comment: on_ground(s.comment),
                keyword: on_ground(s.keyword),
                string: on_ground(s.string),
                number: on_ground(s.number),
                function: on_ground(s.function),
                type_name: on_ground(s.type_name),
                variable: on_ground(s.variable),
                attribute: on_ground(s.attribute),
                operator: on_ground(s.operator),
                invalid: on_ground(s.invalid),
            },
        }
    }

    /// The highlight theme of the `dark` code style: light text on `ink`, with the syntax colours
    /// of [`ColorRoles::dark_code`]. Typst reads it as `/theme/highlight-dark.tmTheme`.
    pub fn highlight_theme_dark(&self) -> String {
        let dark = self.dark_code();
        tm_theme(dark.text, dark.ground, dark.rule, dark.rule, &dark.syntax)
    }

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
    syntax_comment: String,
    syntax_keyword: String,
    syntax_string: String,
    syntax_number: String,
    syntax_function: String,
    syntax_type: String,
    syntax_variable: String,
    syntax_attribute: String,
    syntax_operator: String,
    syntax_invalid: String,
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
            syntax: SyntaxRoles {
                comment: role("syntax-comment", &raw.syntax_comment)?,
                keyword: role("syntax-keyword", &raw.syntax_keyword)?,
                string: role("syntax-string", &raw.syntax_string)?,
                number: role("syntax-number", &raw.syntax_number)?,
                function: role("syntax-function", &raw.syntax_function)?,
                type_name: role("syntax-type", &raw.syntax_type)?,
                variable: role("syntax-variable", &raw.syntax_variable)?,
                attribute: role("syntax-attribute", &raw.syntax_attribute)?,
                operator: role("syntax-operator", &raw.syntax_operator)?,
                invalid: role("syntax-invalid", &raw.syntax_invalid)?,
            },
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

    /// The luminance of a colour, 0 (black) to 1 (white).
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

    /// The contrast ratio of two colours, 1 to 21.
    fn contrast(a: Rgb, b: Rgb) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_syntax_role_is_readable_on_the_code_fill_of_every_palette() {
        // At least 4.5:1 for every role, comments included: a comment is text people read, so
        // it gets no lower threshold.
        for id in color_theme_ids() {
            let r = resolve_colors(id).unwrap().roles;
            for (name, c) in r.syntax.named() {
                let ratio = contrast(c, r.code);
                assert!(
                    ratio >= 4.5,
                    "{id} syntax-{name} {c} on {}: {ratio:.2}",
                    r.code
                );
            }
        }
    }

    #[test]
    fn the_dark_code_style_reads_on_its_ground_in_every_palette() {
        // Text, line numbers and every syntax role reach 4.5:1 on the dark ground, and a
        // role that already did is left as it was.
        for id in color_theme_ids() {
            let r = resolve_colors(id).unwrap().roles;
            let dark = r.dark_code();
            assert_eq!(dark.ground, r.ink, "{id}");
            assert!(contrast(dark.text, dark.ground) >= 4.5, "{id} text");
            assert!(contrast(dark.faint, dark.ground) >= 4.5, "{id} faint");
            for ((name, c), (_, original)) in dark.syntax.named().into_iter().zip(r.syntax.named())
            {
                let ratio = contrast(c, dark.ground);
                assert!(
                    ratio >= 4.5,
                    "{id} syntax-{name} {c} on {}: {ratio:.2}",
                    dark.ground
                );
                if contrast(original, dark.ground) >= 4.5 {
                    assert_eq!(c, original, "{id} syntax-{name}");
                }
            }
            let theme = r.highlight_theme_dark();
            assert!(theme.contains(&dark.ground.to_string()), "{id}");
            assert!(theme.contains(&dark.syntax.keyword.to_string()), "{id}");
        }
    }

    #[test]
    fn the_mono_palette_stays_greyscale_in_its_syntax_colours_too() {
        let r = resolve_colors("mono").unwrap().roles;
        for (name, c) in r.syntax.named() {
            assert!(c.0 == c.1 && c.1 == c.2, "syntax-{name} {c}");
        }
        // And the roles are not all one grey: the tones tell the scopes apart.
        let mut tones: Vec<_> = r.syntax.named().iter().map(|(_, c)| c.0).collect();
        tones.sort_unstable();
        tones.dedup();
        assert!(tones.len() >= 7, "{tones:?}");
    }

    #[test]
    fn the_highlight_theme_is_made_from_the_palette() {
        let blue = resolve_colors("blue").unwrap().roles;
        let theme = blue.highlight_theme();
        assert!(theme.starts_with("<?xml"));
        // The base is ink on the code fill; every syntax role colours its scopes.
        assert!(theme.contains(&format!(
            "<key>background</key>\n<string>{}</string>",
            blue.code
        )));
        assert!(theme.contains(&format!(
            "<key>foreground</key>\n<string>{}</string>",
            blue.ink
        )));
        for (name, c) in blue.syntax.named() {
            assert!(theme.contains(&format!("<string>{c}</string>")), "{name}");
        }
        assert!(theme.contains("<string>keyword.operator</string>"));
        // Another palette gives another theme, with none of the first one's syntax colours.
        let teal = resolve_colors("teal").unwrap().roles;
        let other = teal.highlight_theme();
        assert_ne!(theme, other);
        assert!(other.contains(&format!("<string>{}</string>", teal.syntax.keyword)));
        assert!(!other.contains(&format!("<string>{}</string>", blue.syntax.keyword)));
        // Every palette gives a different theme.
        let mut all: Vec<String> = color_theme_ids()
            .iter()
            .map(|id| resolve_colors(id).unwrap().roles.highlight_theme())
            .collect();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), color_theme_ids().len());
    }

    #[test]
    fn a_design_with_its_default_palette_keeps_the_highlight_it_had() {
        use crate::resolve;
        // The highlight.tmTheme colours of each design before the syntax colours became roles:
        // comment, keyword, string, number, function, type, variable, attribute, invalid.
        // Operators had no colour of their own: `keyword.operator` took the keyword colour.
        let before: [(&str, [&str; 9]); 5] = [
            (
                "blueprint",
                [
                    "#6a737d", "#d73a49", "#032f62", "#005cc5", "#6f42c1", "#6f42c1", "#22863a",
                    "#6f42c1", "#b31d28",
                ],
            ),
            (
                "formal",
                [
                    "#5c5c5c", "#1c2b4a", "#3f4a5f", "#1c2b4a", "#111111", "#2a3b5e", "#222222",
                    "#333333", "#7a1f1f",
                ],
            ),
            (
                "datasheet",
                [
                    "#5c6670", "#0b6b4f", "#7a4b00", "#8a3b12", "#1b1f23", "#0b5a68", "#1b1f23",
                    "#0b5a68", "#b3261e",
                ],
            ),
            (
                "report",
                [
                    "#7a7f87", "#c2501f", "#2f6f58", "#a1481b", "#23262b", "#3d4a8a", "#23262b",
                    "#3d4a8a", "#b3261e",
                ],
            ),
            (
                "classic",
                [
                    "#5c5c5c", "#141414", "#3f3f3f", "#141414", "#2a2a2a", "#333333", "#222222",
                    "#383838", "#7a1f1f",
                ],
            ),
        ];
        // The differences, each with the reason: a colour moved to reach 4.5:1 on the code fill,
        // or classic's red `invalid` became grey because its palette is greyscale, and its `number`
        // is the `mono` palette's #1f1f1f (it was #141414, the keyword's colour).
        let changed: [(&str, &str, &str); 7] = [
            ("blueprint", "comment", "#656e78"),
            ("blueprint", "keyword", "#c53443"),
            ("blueprint", "variable", "#1e7a34"),
            ("report", "comment", "#666a71"),
            ("report", "keyword", "#b2481b"),
            ("classic", "number", "#1f1f1f"),
            ("classic", "invalid", "#1a1a1a"),
        ];
        let roles = [
            "comment",
            "keyword",
            "string",
            "number",
            "function",
            "type",
            "variable",
            "attribute",
            "invalid",
        ];
        for (design, old) in before {
            let theme = resolve(&format!("@puzzle/{design}"), std::path::Path::new(".")).unwrap();
            let now = theme.default_colors().roles.syntax.named();
            for (role, was) in roles.iter().zip(old) {
                let got = now.iter().find(|(n, _)| n == role).unwrap().1.to_string();
                match changed.iter().find(|(d, r, _)| d == &design && r == role) {
                    Some((_, _, new)) if *new != was => {
                        assert_eq!(&got, new, "{design} {role} (was {was})");
                    }
                    _ => assert_eq!(got, was, "{design} {role}"),
                }
            }
        }
    }
}
