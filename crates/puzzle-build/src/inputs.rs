//! Turns the profile and a document's front matter into the values the
//! renderers take: the precedence is front matter, then the profile
//! (overlay over shared), then the theme.

use puzzle_config::{BreakMode, NumberingStyle, PdfStandard as ConfigStandard, Profile};
use puzzle_diag::Diagnostics;
use puzzle_doc::{Break, Meta, Numbering, Page, RenderOptions, Tables, Toc};
use puzzle_pdf::PdfStandard;
use puzzle_theme::{
    ColorTheme, ComponentChoice, ComponentStyles, FontFamilies, Revision, Rgb, TemplateInputs,
    Theme,
};

/// How the profile numbers headings.
pub(crate) fn numbering(profile: &Profile) -> Numbering {
    Numbering {
        enabled: profile.numbering.enabled,
        depth: profile.numbering.depth,
        dotted: profile.numbering.style == NumberingStyle::Dotted,
    }
}

/// `body_width_mm` is the text width of the theme's page.
pub(crate) fn render_options(profile: &Profile, body_width_mm: f64) -> RenderOptions {
    RenderOptions {
        numbering: numbering(profile),
        toc: Toc {
            enabled: profile.toc.enabled,
            depth: profile.toc.depth,
        },
        tables: Tables {
            default_break: match profile.tables.break_mode {
                BreakMode::Auto => Break::Auto,
                BreakMode::Keep => Break::Keep,
            },
            directives: profile.tables.directives,
            wide_columns: profile.tables.wide_columns,
            long_cell: profile.tables.long_cell,
            multiline_cell: profile.tables.multiline_cell,
        },
        page: Page::a4(body_width_mm),
    }
}

pub(crate) fn pdf_standard(profile: &Profile) -> Option<PdfStandard> {
    profile.pdf.standard.map(|s| match s {
        ConfigStandard::A2b => PdfStandard::A2b,
        ConfigStandard::A3b => PdfStandard::A3b,
    })
}

/// The font families the target needs: the profile's lists, or the theme's.
pub(crate) fn font_families(profile: &Profile, theme: &Theme) -> FontFamilies {
    let tokens = &theme.tokens().fonts;
    FontFamilies {
        body: profile
            .fonts
            .body
            .clone()
            .unwrap_or_else(|| tokens.body.clone()),
        heading: profile
            .fonts
            .heading
            .clone()
            .unwrap_or_else(|| tokens.heading.clone()),
        mono: profile
            .fonts
            .mono
            .clone()
            .unwrap_or_else(|| tokens.mono.clone()),
    }
}

fn color(value: Option<&String>) -> Option<Rgb> {
    // The profile was validated when it was loaded.
    value.and_then(|v| v.parse().ok())
}

/// The colour theme of a document: the front matter's `color-theme`, else `[theme] colors`,
/// else the design's default. An empty name counts as not written.
pub(crate) fn color_theme(
    theme: &Theme,
    profile: &Profile,
    document: Option<&str>,
) -> Result<ColorTheme, Diagnostics> {
    let id = [document, profile.theme.colors.as_deref()]
        .into_iter()
        .flatten()
        .find(|id| !id.is_empty())
        .unwrap_or(&theme.tokens().default_colors);
    if id == theme.default_colors().id() {
        Ok(theme.default_colors().clone())
    } else {
        puzzle_theme::resolve_colors(id)
    }
}

/// The styles of the components: the profile's `[theme.alert]`, `[theme.code]`, `[theme.table]`,
/// `[theme.heading]`, `[theme.caption]`, `[theme.quote]` and `[theme.list]` over the design's
/// defaults. An unknown style name is
/// `E_THEME_STYLE_UNKNOWN`.
pub(crate) fn component_styles(
    theme: &Theme,
    profile: &Profile,
) -> Result<ComponentStyles, Diagnostics> {
    let t = &profile.theme;
    theme.components(&ComponentChoice {
        alert: t.alert.style.as_deref(),
        code: t.code.style.as_deref(),
        table: t.table.style.as_deref(),
        heading: t.heading.style.as_deref(),
        chapter_break: t.heading.chapter_break,
        caption: t.caption.style.as_deref(),
        caption_position: t.caption.position.as_deref(),
        quote: t.quote.style.as_deref(),
        list: t.list.style.as_deref(),
        line_numbers: t.code.line_numbers,
        language_label: t.code.language_label,
    })
}

/// `body_toc` is `Body.toc`: whether the document qualifies for a table of
/// contents. `palette` is the document's colour theme (see [`color_theme`]).
pub(crate) fn template_inputs(
    theme: &Theme,
    palette: &ColorTheme,
    meta: &Meta,
    profile: &Profile,
    body_toc: bool,
) -> TemplateInputs {
    let mut inputs = TemplateInputs::from_theme(theme, meta.title.clone());
    inputs.apply_colors(palette);
    let document = &profile.document;

    inputs.doc_id.clone_from(&meta.doc_id);
    inputs.version.clone_from(&meta.version);
    inputs.date.clone_from(&meta.date);
    inputs.author = meta.author.clone().or_else(|| document.author.clone());

    inputs.company.clone_from(&document.company);
    inputs.department.clone_from(&document.department);
    inputs.copyright_year = document.copyright_year;
    inputs.logo = document.logo.as_ref().map(|logo| logo.replace('\\', "/"));
    if let Some(rgb) = color(document.confidential_color.as_ref()) {
        inputs.confidential_color = rgb;
    }

    inputs.confidential = meta
        .confidential
        .clone()
        .or_else(|| document.confidential.clone());
    inputs.watermark = meta
        .watermark
        .clone()
        .or_else(|| document.watermark.clone());
    inputs.stamps = meta
        .stamps
        .clone()
        .unwrap_or_else(|| document.stamps.clone());

    if let Some(name) = meta
        .cover_theme
        .clone()
        .filter(|name| !name.is_empty())
        .or_else(|| profile.cover.theme.clone())
    {
        inputs.cover_theme = name;
    }
    inputs.cover_seed = meta.cover_seed.unwrap_or(profile.cover.seed);
    inputs.cover_ratio = profile.cover.ratio;

    if let Some(rgb) = color(profile.theme.accent.as_ref()) {
        inputs.accent = rgb;
    }
    if let Some(rgb) = color(profile.theme.accent2.as_ref()) {
        inputs.accent2 = rgb;
    }

    inputs.revisions = meta
        .revisions
        .iter()
        .map(|r| Revision {
            version: r.version.clone(),
            date: r.date.clone(),
            note: r.note.clone(),
            author: r.author.clone(),
        })
        .collect();
    inputs.features.clone_from(&meta.features);

    inputs.toc_depth = if profile.toc.enabled && body_toc {
        profile.toc.depth
    } else {
        0
    };
    inputs.number_depth = if profile.numbering.enabled {
        profile.numbering.depth
    } else {
        0
    };
    inputs.fonts = font_families(profile, theme);
    inputs
}

/// The options of the DSL renderers: the palette from the theme tokens (the
/// profile's accents over them) and the colour theme's alert and code roles,
/// the font lists, and the packet settings on the theme's body size.
pub(crate) fn dsl_options(
    theme: &Theme,
    palette: &ColorTheme,
    profile: &Profile,
) -> puzzle_dsl::Options {
    use puzzle_dsl::{Color, Fonts, PacketFontSizes, PacketOptions, PacketWidth, Palette, Status};

    let colors = &palette.roles;
    let accent = color(profile.theme.accent.as_ref()).unwrap_or(colors.accent);
    let accent2 = color(profile.theme.accent2.as_ref()).unwrap_or(colors.accent2);
    let paint = |c: Rgb| Color::rgb(c.0, c.1, c.2);

    let families = font_families(profile, theme);
    let defaults = PacketFontSizes::default();
    let sizes = &profile.dsl.packet.font_sizes;
    let page = theme.tokens().page;
    puzzle_dsl::Options {
        palette: Palette::from_tokens(
            paint(colors.ink),
            paint(colors.mute),
            paint(colors.faint),
            paint(accent),
            paint(accent2),
        )
        .with_status(Status {
            success: paint(colors.alert_tip),
            info: paint(colors.alert_note),
            important: paint(colors.alert_important),
            warn: paint(colors.alert_warning),
            danger: paint(colors.alert_caution),
            code: paint(colors.code),
        }),
        fonts: Fonts {
            body: families.body,
            mono: families.mono,
        },
        packet: PacketOptions {
            body_width_mm: page.body_width_mm,
            body_height_mm: page.body_height_mm,
            width: match profile.dsl.packet.width {
                puzzle_config::PacketWidth::Available => PacketWidth::Available,
                puzzle_config::PacketWidth::Fixed => PacketWidth::Fixed,
            },
            font_sizes: PacketFontSizes {
                ruler: sizes.ruler.unwrap_or(defaults.ruler),
                label: sizes.label.unwrap_or(defaults.label),
                size: sizes.size.unwrap_or(defaults.size),
                value: sizes.value.unwrap_or(defaults.value),
                detail_title: sizes.detail_title.unwrap_or(defaults.detail_title),
                detail_body: sizes.detail_body.unwrap_or(defaults.detail_body),
                detail_stack: sizes.detail_stack.unwrap_or(defaults.detail_stack),
                badge: sizes.badge.unwrap_or(defaults.badge),
            },
            ..PacketOptions::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use puzzle_doc::Revision as DocRevision;

    fn theme() -> Theme {
        puzzle_theme::resolve("@puzzle/blueprint", std::path::Path::new(".")).unwrap()
    }

    #[test]
    fn a_profile_without_the_style_keys_takes_every_design_s_own_styles() {
        for id in puzzle_theme::builtin_ids() {
            let theme =
                puzzle_theme::resolve(&format!("@puzzle/{id}"), std::path::Path::new(".")).unwrap();
            assert_eq!(
                component_styles(&theme, &Profile::default()).unwrap(),
                theme.component_defaults(),
                "{id}"
            );
        }
    }

    #[test]
    fn the_style_keys_of_every_family_reach_the_styles() {
        let mut profile = Profile::default();
        profile.theme.heading.style = Some("block".into());
        profile.theme.heading.chapter_break = Some(false);
        profile.theme.caption.style = Some("strip".into());
        profile.theme.caption.position = Some("above".into());
        profile.theme.quote.style = Some("box".into());
        profile.theme.list.style = Some("square".into());
        let styles = component_styles(&theme(), &profile).unwrap();
        assert_eq!(styles.heading.name(), "block");
        assert!(!styles.chapter_break);
        assert_eq!(styles.caption.name(), "strip");
        assert_eq!(styles.caption_position.name(), "above");
        assert_eq!(styles.quote.name(), "box");
        assert_eq!(styles.list.name(), "square");
        // An unknown name is refused, and so is an unknown position.
        profile.theme.list.style = Some("bullets".into());
        profile.theme.caption.position = Some("beside".into());
        let err = component_styles(&theme(), &profile).unwrap_err();
        assert_eq!(err.iter().count(), 2);
    }

    fn meta() -> Meta {
        Meta {
            title: "Spec".to_owned(),
            doc_id: None,
            version: None,
            date: None,
            author: None,
            confidential: None,
            watermark: None,
            stamps: None,
            cover_theme: None,
            cover_seed: None,
            color_theme: None,
            revisions: Vec::new(),
            features: Vec::new(),
        }
    }

    fn profile(text: &str) -> Profile {
        let mut full = String::from("version = \"2\"\n");
        full.push_str(text);
        // Reuse the loader's types through a throwaway workspace.
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("config")).unwrap();
        std::fs::create_dir_all(dir.path().join("t/src")).unwrap();
        std::fs::write(dir.path().join("t/src/index.md"), "# T\n").unwrap();
        std::fs::write(dir.path().join("config/build-profile.toml"), full).unwrap();
        std::fs::write(
            dir.path().join("build-targets.toml"),
            "[[targets]]\nid = \"t\"\nroot = \"t\"\n",
        )
        .unwrap();
        let workspace = puzzle_config::load(dir.path(), &puzzle_config::Env::default()).unwrap();
        workspace.targets[0].profile.clone()
    }

    #[test]
    fn theme_values_are_the_floor() {
        let theme = theme();
        let inputs = template_inputs(&theme, theme.default_colors(), &meta(), &profile(""), true);
        let defaults = TemplateInputs::from_theme(&theme, "Spec");
        assert_eq!(inputs.accent, defaults.accent);
        assert_eq!(inputs.cover_theme, defaults.cover_theme);
        assert_eq!(inputs.fonts, defaults.fonts);
        assert_eq!(inputs.toc_depth, 3);
        assert_eq!(inputs.number_depth, 4);
        assert_eq!(inputs.watermark, None);
        assert_eq!(inputs.stamps, [] as [std::string::String; 0]);
    }

    #[test]
    fn front_matter_beats_profile_beats_theme() {
        let theme = theme();
        let p = profile(
            "[document]\nauthor = \"Profile\"\nwatermark = \"Profile mark\"\nconfidential = \"Profile conf\"\nstamps = [\"A\"]\ncompany = \"Co\"\n[cover]\ntheme = \"facet\"\nseed = 5\n",
        );

        let from_profile = template_inputs(&theme, theme.default_colors(), &meta(), &p, true);
        assert_eq!(from_profile.author.as_deref(), Some("Profile"));
        assert_eq!(from_profile.watermark.as_deref(), Some("Profile mark"));
        assert_eq!(from_profile.stamps, ["A"]);
        assert_eq!(from_profile.cover_theme, "facet");
        assert_eq!(from_profile.cover_seed, 5);
        assert_eq!(from_profile.company.as_deref(), Some("Co"));

        let mut m = meta();
        m.author = Some("FM".into());
        m.watermark = Some(String::new());
        m.stamps = Some(Vec::new());
        m.cover_theme = Some("mosaic".into());
        m.cover_seed = Some(9);
        m.confidential = Some("FM conf".into());
        let from_fm = template_inputs(&theme, theme.default_colors(), &m, &p, true);
        assert_eq!(from_fm.author.as_deref(), Some("FM"));
        // An empty front matter value switches the profile's value off.
        assert_eq!(from_fm.watermark.as_deref(), Some(""));
        assert_eq!(from_fm.stamps, [] as [std::string::String; 0]);
        assert_eq!(from_fm.cover_theme, "mosaic");
        assert_eq!(from_fm.cover_seed, 9);
        assert_eq!(from_fm.confidential.as_deref(), Some("FM conf"));
    }

    #[test]
    fn depths_follow_the_switches_and_the_document() {
        let theme = theme();
        let p = profile("[toc]\ndepth = 2\n[numbering]\ndepth = 3\n");
        let on = template_inputs(&theme, theme.default_colors(), &meta(), &p, true);
        assert_eq!((on.toc_depth, on.number_depth), (2, 3));
        // A document with nothing to list gets no table of contents.
        let none = template_inputs(&theme, theme.default_colors(), &meta(), &p, false);
        assert_eq!(none.toc_depth, 0);

        let off = profile("[toc]\nenabled = false\n[numbering]\nenabled = false\n");
        let inputs = template_inputs(&theme, theme.default_colors(), &meta(), &off, true);
        assert_eq!((inputs.toc_depth, inputs.number_depth), (0, 0));
    }

    #[test]
    fn accent_fonts_and_revisions() {
        let theme = theme();
        let p = profile(
            "[theme]\naccent = \"#112233\"\n[fonts]\nbody = [\"Inter\"]\n[cover]\nratio = [1, 1]\n",
        );
        let mut m = meta();
        m.revisions = vec![DocRevision {
            version: "1.0".into(),
            date: "2026-01-01".into(),
            note: "First".into(),
            author: Some("A. Writer".into()),
        }];
        let inputs = template_inputs(&theme, theme.default_colors(), &m, &p, true);
        assert_eq!(inputs.accent, Rgb(0x11, 0x22, 0x33));
        assert_eq!(
            inputs.accent2,
            TemplateInputs::from_theme(&theme, "").accent2
        );
        assert_eq!(inputs.fonts.body, ["Inter"]);
        assert_eq!(inputs.fonts.mono, theme.tokens().fonts.mono);
        assert_eq!(inputs.cover_ratio, (1.0, 1.0));
        assert_eq!(inputs.revisions.len(), 1);
        assert_eq!(inputs.revisions[0].note, "First");
        assert_eq!(inputs.revisions[0].author.as_deref(), Some("A. Writer"));
        m.features = vec!["One".into(), "Two".into()];
        let with_features = template_inputs(&theme, theme.default_colors(), &m, &p, true);
        assert_eq!(with_features.features, ["One", "Two"]);
    }

    #[test]
    fn render_options_carry_the_table_settings() {
        let p = profile("[tables]\nbreak = \"keep\"\nwide-columns = 5\n[toc]\ndepth = 2\n");
        let options = render_options(&p, 160.0);
        assert_eq!(options.page.landscape_width_mm, 247.0);
        assert!(matches!(options.tables.default_break, Break::Keep));
        assert_eq!(options.tables.wide_columns, 5);
        assert_eq!(options.tables.long_cell, 80);
        assert_eq!(options.toc.depth, 2);
        assert!(options.numbering.enabled);
    }

    #[test]
    fn the_colour_theme_is_the_documents_then_the_profiles_then_the_designs() {
        let theme = theme();
        let plain = profile("");
        let id = |p: &Profile, document: Option<&str>| {
            color_theme(&theme, p, document).unwrap().id().to_owned()
        };
        assert_eq!(id(&plain, None), "blue");
        let teal = profile("[theme]\ncolors = \"teal\"\n");
        assert_eq!(id(&teal, None), "teal");
        assert_eq!(id(&teal, Some("mono")), "mono");
        // An empty name counts as not written.
        assert_eq!(id(&teal, Some("")), "teal");
        assert_eq!(id(&plain, Some("")), "blue");
    }

    #[test]
    fn an_unknown_colour_theme_is_an_error_with_its_own_code() {
        let theme = theme();
        let bad = profile("[theme]\ncolors = \"plaid\"\n");
        let err = color_theme(&theme, &bad, None).unwrap_err();
        assert_eq!(
            err.iter().next().unwrap().code,
            puzzle_diag::codes::E_THEME_COLORS_UNKNOWN
        );
        let err = color_theme(&theme, &profile(""), Some("plaid")).unwrap_err();
        assert_eq!(
            err.iter().next().unwrap().code,
            puzzle_diag::codes::E_THEME_COLORS_UNKNOWN
        );
    }

    #[test]
    fn the_palette_reaches_the_template_inputs_and_the_diagram_palette() {
        let theme = theme();
        let p = profile("[theme]\ncolors = \"burgundy\"\naccent = \"#112233\"\n");
        let palette = color_theme(&theme, &p, None).unwrap();
        let inputs = template_inputs(&theme, &palette, &meta(), &p, true);
        // Every role is the palette's; the accent is the profile's.
        assert_eq!(inputs.colors, palette.roles);
        assert_eq!(inputs.accent, Rgb(0x11, 0x22, 0x33));
        assert_eq!(inputs.accent2, palette.roles.accent2);
        assert_eq!(inputs.confidential_color, palette.roles.mark);
        // The diagrams are drawn in the same colours as the document.
        let blue = dsl_options(&theme, theme.default_colors(), &p);
        let burgundy = dsl_options(&theme, &palette, &p);
        assert_ne!(
            format!("{:?}", blue.palette),
            format!("{:?}", burgundy.palette)
        );
    }
}
