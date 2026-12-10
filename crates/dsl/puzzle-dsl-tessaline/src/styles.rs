// Ported from sotola122/Tessaline src/styles.css (MIT, Copyright sotola122)
//
//! The CSS of the HTML fragments. The library's `styles.css` is embedded with
//! one change: every colour of its rules is a variable of the `:root` block
//! (the library had literal chip, status and example colours), so that
//! [`stylesheet`] sets all of them from a [`Palette`] and the font lists from
//! [`Fonts`]. The radius keeps the library's value.

use puzzle_dsl_core::{Color, Fonts, Palette, TRANSPORT_CHIPS, TessalineColors, Tone};

/// `styles.css`: the library's, with the colour variables added.
pub const LIBRARY_STYLES: &str = include_str!("styles.css");

/// The stylesheet with the colour variables of `palette` and the font stacks
/// of `fonts`.
pub fn stylesheet(palette: &Palette, fonts: &Fonts) -> String {
    let colors = palette.tessaline_colors();
    // The library's table border is the accent at 28 percent, a little
    // stronger than `--if-border` (24 percent).
    let table_border = palette.tint(palette.accent, 0.28);
    let mut variables = colour_variables(&colors, table_border);
    variables.push(("--if-font".to_owned(), fonts.body_stack()));
    variables.push(("--if-mono".to_owned(), fonts.mono_stack()));
    set_variables(LIBRARY_STYLES, &variables)
}

/// `css` with the colour variables of its first `:root` block set from
/// `colors`.
pub fn recolor(css: &str, colors: &TessalineColors, table_border: Color) -> String {
    set_variables(css, &colour_variables(colors, table_border))
}

fn colour_variables(colors: &TessalineColors, table_border: Color) -> Vec<(String, String)> {
    let named = |name: &str, color: Color| (name.to_owned(), color.to_hex());
    let mut variables = vec![
        named("--if-bg", colors.bg),
        named("--if-bg-soft", colors.bg_soft),
        named("--if-border", colors.border),
        named("--if-text", colors.text),
        named("--if-muted", colors.muted),
        named("--if-accent", colors.accent),
        named("--if-accent-soft", colors.accent_soft),
        (
            "--if-table-header-bg".to_owned(),
            format!(
                "linear-gradient(90deg, {} 0%, {} 100%)",
                colors.accent.to_hex(),
                colors.header_end.to_hex()
            ),
        ),
        named("--if-table-header-text", colors.header_text),
        named("--if-table-row-bg", colors.bg),
        named("--if-table-row-alt-bg", colors.row_alt),
        named("--if-table-row-hover-bg", colors.row_hover),
        named("--if-table-border", table_border),
        named("--if-code-bg", colors.code_bg),
        named("--if-code-text", colors.code_text),
        named("--if-chip-bg", colors.chip_bg),
        named("--if-chip-text", colors.chip_text),
        named("--if-chip-border", colors.chip_border),
        named("--if-badge-bg", colors.badge_bg),
        named("--if-badge-text", colors.badge_text),
        named("--if-soft-border", colors.soft_border),
        named("--if-example-bg", colors.example_bg),
        named("--if-example-text", colors.example_text),
    ];
    let mut tone = |name: String, tone: Tone| {
        variables.push(named(&format!("--if-{name}-bg"), tone.bg));
        variables.push(named(&format!("--if-{name}-text"), tone.text));
        variables.push(named(&format!("--if-{name}-border"), tone.border));
    };
    tone("success".to_owned(), colors.success);
    tone("info".to_owned(), colors.info);
    tone("warn".to_owned(), colors.warn);
    tone("danger".to_owned(), colors.danger);
    for (name, chip) in TRANSPORT_CHIPS.iter().zip(colors.transports) {
        tone(format!("chip-{name}"), chip);
    }
    variables
}

/// `css` with the variables of its first `:root` block set, each on its own
/// line. A variable the block does not declare is left out.
fn set_variables(css: &str, variables: &[(String, String)]) -> String {
    let Some(start) = css.find(":root {") else {
        return css.to_owned();
    };
    let Some(length) = css[start..].find('}') else {
        return css.to_owned();
    };
    let end = start + length;
    let block = &css[start..end];

    let rewritten: Vec<String> = block
        .split('\n')
        .map(|line| {
            let trimmed = line.trim_start();
            for (name, value) in variables {
                if let Some(rest) = trimmed.strip_prefix(name.as_str())
                    && rest.starts_with(':')
                    && rest.trim_end().ends_with(';')
                {
                    let indent = &line[..line.len() - trimmed.len()];
                    return format!("{indent}{name}: {value};");
                }
            }
            line.to_owned()
        })
        .collect();
    format!("{}{}{}", &css[..start], rewritten.join("\n"), &css[end..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(css: &str) -> Vec<String> {
        css[css.find(":root {").unwrap()..]
            .split('}')
            .next()
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn the_library_colours_reproduce_the_library_block_apart_from_the_border_alpha() {
        let recolored = recolor(
            LIBRARY_STYLES,
            &TessalineColors::default(),
            Color::rgb(0xb8, 0xd2, 0xe6),
        );
        let (got, library) = (root(&recolored), root(LIBRARY_STYLES));
        assert_eq!(got.len(), library.len());
        let differing: Vec<_> = got
            .iter()
            .zip(&library)
            .filter(|(a, b)| a != b)
            .map(|(a, _)| a.trim().split(':').next().unwrap().to_owned())
            .collect();
        assert_eq!(differing, ["--if-border", "--if-table-border"]);
        // Everything after the `:root` block is untouched.
        let after = |css: &str| css[css.find(".if-spec {").unwrap()..].to_owned();
        assert_eq!(after(&recolored), after(LIBRARY_STYLES));
    }

    #[test]
    fn no_rule_carries_a_colour_of_its_own() {
        let rules = &LIBRARY_STYLES[LIBRARY_STYLES.find(".if-spec {").unwrap()..];
        for needle in ["#", "rgb(", "rgba(", "hsl(", " white;", " black;"] {
            assert!(!rules.contains(needle), "{needle}");
        }
    }

    #[test]
    fn the_palette_colours_the_variables() {
        let css = stylesheet(&Palette::blueprint(), &Fonts::default());
        assert!(css.contains("--if-accent: #2b5797;"), "{}", &css[..900]);
        assert!(css.contains("--if-accent-soft: #3aa0c8;"));
        assert!(css.contains("--if-bg-soft: #f4f6f9;"));
        assert!(css.contains("--if-code-text: #233e66;"));
        assert!(!css.contains("--if-border: rgba"));
        assert!(!css.contains("--if-success-bg: #ecfdf5;"));
        assert!(
            !css.contains("#0f172a"),
            "the library's dark example block is gone"
        );
        assert!(css.contains("--if-font: 'Inter','Noto Sans CJK JP',sans-serif;"));
        assert!(css.contains("--if-mono: 'Intel One Mono','Noto Sans Mono CJK JP',monospace;"));
    }
}
