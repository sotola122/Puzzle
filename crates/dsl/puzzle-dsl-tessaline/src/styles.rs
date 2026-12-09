// Ported from sotola122/Tessaline src/styles.css (MIT, Copyright sotola122)
//
//! The CSS of the HTML fragments. The library's `styles.css` is embedded
//! unchanged; [`stylesheet`] replaces the colour variables of its `:root`
//! block with the roles of a [`Palette`]. The semantic colours
//! (`--if-success-*`, `--if-info-*`, `--if-warn-*`, `--if-danger-*`), the
//! radius and the font stacks keep the library's values.

use puzzle_dsl_core::{Color, Palette, TessalineColors};

/// `styles.css` as shipped by the library.
pub const LIBRARY_STYLES: &str = include_str!("styles.css");

/// The stylesheet with the colour variables of `palette`.
pub fn stylesheet(palette: &Palette) -> String {
    let colors = palette.tessaline_colors();
    // The library's table border is the accent at 28 percent, a little
    // stronger than `--if-border` (24 percent).
    let table_border = palette.tint(palette.accent, 0.28);
    recolor(LIBRARY_STYLES, &colors, table_border)
}

/// `css` with the colour variables of its first `:root` block set from
/// `colors`.
pub fn recolor(css: &str, colors: &TessalineColors, table_border: Color) -> String {
    let Some(start) = css.find(":root {") else {
        return css.to_owned();
    };
    let Some(length) = css[start..].find('}') else {
        return css.to_owned();
    };
    let end = start + length;
    let block = &css[start..end];

    let variables: [(&str, String); 19] = [
        ("--if-bg", colors.bg.to_hex()),
        ("--if-bg-soft", colors.bg_soft.to_hex()),
        ("--if-border", colors.border.to_hex()),
        ("--if-text", colors.text.to_hex()),
        ("--if-muted", colors.muted.to_hex()),
        ("--if-accent", colors.accent.to_hex()),
        ("--if-accent-soft", colors.accent_soft.to_hex()),
        (
            "--if-table-header-bg",
            format!(
                "linear-gradient(90deg, {} 0%, {} 100%)",
                colors.accent.to_hex(),
                colors.header_end.to_hex()
            ),
        ),
        ("--if-table-header-text", colors.header_text.to_hex()),
        ("--if-table-row-bg", colors.bg.to_hex()),
        ("--if-table-row-alt-bg", colors.row_alt.to_hex()),
        ("--if-table-row-hover-bg", colors.row_hover.to_hex()),
        ("--if-table-border", table_border.to_hex()),
        ("--if-code-bg", colors.code_bg.to_hex()),
        ("--if-code-text", colors.code_text.to_hex()),
        ("--if-chip-bg", colors.chip_bg.to_hex()),
        ("--if-chip-text", colors.chip_text.to_hex()),
        ("--if-badge-bg", colors.badge_bg.to_hex()),
        ("--if-badge-text", colors.badge_text.to_hex()),
    ];

    let rewritten: Vec<String> = block
        .split('\n')
        .map(|line| {
            let trimmed = line.trim_start();
            for (name, value) in &variables {
                if let Some(rest) = trimmed.strip_prefix(name)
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

    #[test]
    fn the_library_colours_reproduce_the_library_block_apart_from_the_border_alpha() {
        let recolored = recolor(
            LIBRARY_STYLES,
            &TessalineColors::default(),
            Color::rgb(0xb8, 0xd2, 0xe6),
        );
        let root = |css: &str| {
            css[css.find(":root {").unwrap()..]
                .split('}')
                .next()
                .unwrap()
                .to_owned()
        };
        let kept: Vec<_> = root(&recolored)
            .lines()
            .filter(|l| {
                l.contains("success")
                    || l.contains("danger")
                    || l.contains("--if-radius")
                    || l.contains("--if-font")
            })
            .map(str::to_owned)
            .collect();
        let original: Vec<_> = root(LIBRARY_STYLES)
            .lines()
            .filter(|l| {
                l.contains("success")
                    || l.contains("danger")
                    || l.contains("--if-radius")
                    || l.contains("--if-font")
            })
            .map(str::to_owned)
            .collect();
        assert_eq!(kept, original);
        assert!(root(&recolored).contains("--if-accent: #005ead;"));
        assert!(
            root(&recolored).contains(
                "--if-table-header-bg: linear-gradient(90deg, #005ead 0%, #2d88c8 100%);"
            )
        );
        // Everything after the `:root` block is untouched.
        let after = |css: &str| css[css.find(".if-spec {").unwrap()..].to_owned();
        assert_eq!(after(&recolored), after(LIBRARY_STYLES));
    }

    #[test]
    fn the_palette_colours_the_variables() {
        let css = stylesheet(&Palette::blueprint());
        assert!(css.contains("--if-accent: #2b5797;"), "{}", &css[..900]);
        assert!(css.contains("--if-accent-soft: #3aa0c8;"));
        assert!(css.contains("--if-bg-soft: #f4f6f9;"));
        assert!(css.contains("--if-code-text: #233e66;"));
        assert!(css.contains("--if-success-bg: #ecfdf5;"));
        assert!(!css.contains("--if-border: rgba"));
    }
}
