//! `puzzle theme list | show | use`.

use std::io::IsTerminal;
use std::process::ExitCode;

use puzzle_config::{ComponentEdit, ThemeSelection};
use puzzle_diag::{Diagnostic, Diagnostics, codes};
use puzzle_theme::{
    AlertStyle, CaptionStyle, CodeStyle, ComponentStyles, HeadingStyle, ListStyle, QuoteStyle,
    TableStyle, Theme,
};

use crate::args::{ThemeArgs, ThemeCommand};
use crate::ctx::Ctx;
use crate::files::{read_text, write_text};

const PROFILE_FILE: &str = "config/build-profile.toml";
const BUNDLE_PREFIX: &str = "@puzzle/";

pub fn run(ctx: &Ctx, args: &ThemeArgs) -> ExitCode {
    let result = match &args.command {
        ThemeCommand::List => list(ctx),
        ThemeCommand::Show { id } => show(ctx, id),
        ThemeCommand::Use {
            id,
            cover,
            colors,
            styles,
        } => use_theme(
            ctx,
            Change {
                theme: id.as_deref().map(reference),
                cover: cover.clone(),
                colors: colors.clone(),
                styles: [
                    &styles.alert,
                    &styles.code,
                    &styles.table,
                    &styles.heading,
                    &styles.caption,
                    &styles.quote,
                    &styles.list,
                ]
                .map(Clone::clone),
            },
        ),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(d) => ctx.printer.fail(&d),
    }
}

/// `@puzzle/<id>` as written, or a bundled theme's bare id.
fn reference(id: &str) -> String {
    if id.starts_with('@') {
        id.to_owned()
    } else {
        format!("{BUNDLE_PREFIX}{id}")
    }
}

fn resolve(ctx: &Ctx, reference: &str) -> Result<Theme, Diagnostics> {
    puzzle_theme::resolve(reference, &ctx.dir)
}

/// A family of component styles as the profile (`[theme.<key>] style`) and the command line
/// (`--<key>`) name it.
struct Family {
    key: &'static str,
    /// What `theme list` calls the group, and what the prompt of `theme use` calls it.
    title: &'static str,
    /// Every style: its name and what it looks like.
    styles: fn() -> Vec<(&'static str, &'static str)>,
    /// Whether a style of this name exists.
    check: fn(&str) -> Result<(), Diagnostics>,
    /// The design's default.
    default: fn(&ComponentStyles) -> &'static str,
}

/// The families, in the order of `Change::styles` and of the listing.
const FAMILIES: [Family; 7] = [
    Family {
        key: "alert",
        title: "alert",
        styles: || {
            AlertStyle::ALL
                .iter()
                .map(|s| (s.name(), s.description()))
                .collect()
        },
        check: |name| AlertStyle::parse(name).map(drop),
        default: |s| s.alert.name(),
    },
    Family {
        key: "code",
        title: "code",
        styles: || {
            CodeStyle::ALL
                .iter()
                .map(|s| (s.name(), s.description()))
                .collect()
        },
        check: |name| CodeStyle::parse(name).map(drop),
        default: |s| s.code.name(),
    },
    Family {
        key: "table",
        title: "table",
        styles: || {
            TableStyle::ALL
                .iter()
                .map(|s| (s.name(), s.description()))
                .collect()
        },
        check: |name| TableStyle::parse(name).map(drop),
        default: |s| s.table.name(),
    },
    Family {
        key: "heading",
        title: "heading",
        styles: || {
            HeadingStyle::ALL
                .iter()
                .map(|s| (s.name(), s.description()))
                .collect()
        },
        check: |name| HeadingStyle::parse(name).map(drop),
        default: |s| s.heading.name(),
    },
    Family {
        key: "caption",
        title: "caption",
        styles: || {
            CaptionStyle::ALL
                .iter()
                .map(|s| (s.name(), s.description()))
                .collect()
        },
        check: |name| CaptionStyle::parse(name).map(drop),
        default: |s| s.caption.name(),
    },
    Family {
        key: "quote",
        title: "quote",
        styles: || {
            QuoteStyle::ALL
                .iter()
                .map(|s| (s.name(), s.description()))
                .collect()
        },
        check: |name| QuoteStyle::parse(name).map(drop),
        default: |s| s.quote.name(),
    },
    Family {
        key: "list",
        title: "list",
        styles: || {
            ListStyle::ALL
                .iter()
                .map(|s| (s.name(), s.description()))
                .collect()
        },
        check: |name| ListStyle::parse(name).map(drop),
        default: |s| s.list.name(),
    },
];

fn list(ctx: &Ctx) -> Result<(), Diagnostics> {
    let p = &ctx.printer;
    p.info("designs:");
    for id in puzzle_theme::builtin_ids() {
        let theme = resolve(ctx, &format!("{BUNDLE_PREFIX}{id}"))?;
        let tokens = theme.tokens();
        let styles = theme.component_defaults();
        let defaults: Vec<String> = FAMILIES
            .iter()
            .map(|f| format!("{} {}", f.key, (f.default)(&styles)))
            .collect();
        p.info(format!(
            "  {}  {}  (cover themes: {}; default: {}; default colour theme: {}; default styles: {})",
            theme.id(),
            tokens.name,
            theme.cover_themes().join(", "),
            tokens.default_cover,
            tokens.default_colors,
            defaults.join(", ")
        ));
    }
    p.info("colour themes:");
    for id in puzzle_theme::color_theme_ids() {
        let palette = puzzle_theme::resolve_colors(id)?;
        let r = &palette.roles;
        p.info(format!(
            "  {}  {}  (ink {}, accent {}, accent2 {})",
            palette.id(),
            palette.name(),
            r.ink,
            r.accent,
            r.accent2
        ));
    }
    for family in &FAMILIES {
        let note = match family.key {
            "code" => "; line-numbers and language-label go with every style",
            "heading" => "; chapter-break says whether a chapter starts a page",
            "caption" => "; position puts the caption below or above",
            _ => "",
        };
        p.info(format!(
            "{} styles ([theme.{key}] style, --{key}{note}):",
            family.title,
            key = family.key
        ));
        for (name, description) in (family.styles)() {
            p.info(format!("  {name}  {description}"));
        }
    }
    Ok(())
}

fn print_roles(ctx: &Ctx, palette: &puzzle_theme::ColorTheme) {
    ctx.printer.info("color roles:");
    for (name, value) in palette.roles.named() {
        ctx.printer.info(format!("  {name}  {value}"));
    }
    ctx.printer.info("syntax roles:");
    for (name, value) in palette.roles.syntax.named() {
        ctx.printer.info(format!("  syntax-{name}  {value}"));
    }
}

fn show(ctx: &Ctx, id: &str) -> Result<(), Diagnostics> {
    // A colour theme is named by its bare id, a design by `@puzzle/<id>` or its bare id.
    if !id.starts_with('@') && puzzle_theme::color_theme_ids().contains(&id) {
        let palette = puzzle_theme::resolve_colors(id)?;
        ctx.printer.info(format!("colour theme: {}", palette.id()));
        ctx.printer.info(format!("name: {}", palette.name()));
        print_roles(ctx, &palette);
        return Ok(());
    }
    let theme = resolve(ctx, &reference(id)).map_err(|found| {
        // Say that the name could also have been a colour theme.
        let mut out = Diagnostics::new();
        for d in &found {
            let mut d = d.clone();
            if d.code == codes::E_THEME_UNKNOWN {
                let hint = d.hint.take().unwrap_or_default();
                d.hint = Some(format!(
                    "{hint} Colour themes: {}.",
                    puzzle_theme::color_theme_ids().join(", ")
                ));
            }
            out.push(d);
        }
        out
    })?;
    let t = theme.tokens();
    let p = &ctx.printer;
    p.info(format!("id: {}", theme.id()));
    p.info(format!("name: {}", t.name));
    p.info(format!("cover themes: {}", theme.cover_themes().join(", ")));
    p.info(format!("default cover: {}", t.default_cover));
    p.info(format!("default colors: {}", t.default_colors));
    let styles = theme.component_defaults();
    for family in &FAMILIES {
        let default = (family.default)(&styles);
        let extra = match family.key {
            "code" => format!(" (line numbers: {})", line_numbers(styles.line_numbers)),
            "heading" => format!(
                " (a chapter starts a page: {})",
                if styles.chapter_break { "yes" } else { "no" }
            ),
            _ => String::new(),
        };
        p.info(format!("default {} style: {default}{extra}", family.title));
    }
    p.info(format!(
        "body area: {} x {} mm",
        t.page.body_width_mm, t.page.body_height_mm
    ));
    p.info(format!(
        "fonts: body {}; heading {}; mono {}",
        t.fonts.body.join(", "),
        t.fonts.heading.join(", "),
        t.fonts.mono.join(", ")
    ));
    print_roles(ctx, theme.default_colors());
    Ok(())
}

/// Where the lines of a code block are numbered by default.
fn line_numbers(lines: puzzle_theme::LineNumbers) -> &'static str {
    match (lines.pdf, lines.html) {
        (true, true) => "PDF and HTML",
        (true, false) => "PDF",
        (false, true) => "HTML",
        (false, false) => "none",
    }
}

/// What the profile says about the theme today.
struct Current {
    theme: String,
    cover: Option<String>,
    colors: Option<String>,
    /// The style each family names, in the order of [`FAMILIES`].
    styles: [Option<String>; 7],
}

fn current(text: &str) -> Result<Current, Diagnostics> {
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| {
        Diagnostics::from(Diagnostic::new(
            codes::E_CONFIG_PARSE,
            format!("{PROFILE_FILE}: {}", e.message()),
        ))
    })?;
    // The string at `key` of the table at `path` (`["theme", "alert"]` is `[theme.alert]`).
    let string_at = |path: &[&str], key: &str| {
        let mut node = &table;
        for name in path {
            node = node.get(*name)?.as_table()?;
        }
        node.get(key)?.as_str().map(str::to_owned)
    };
    Ok(Current {
        theme: string_at(&["theme"], "id").unwrap_or_else(|| ThemeSelection::default().id),
        cover: string_at(&["cover"], "theme"),
        colors: string_at(&["theme"], "colors"),
        styles: FAMILIES.map(|f| string_at(&["theme", f.key], "style")),
    })
}

/// What `theme use` was asked to change; a `None` leaves that setting alone.
#[derive(Default)]
struct Change {
    theme: Option<String>,
    cover: Option<String>,
    colors: Option<String>,
    /// In the order of [`FAMILIES`].
    styles: [Option<String>; 7],
}

impl Change {
    fn is_empty(&self) -> bool {
        self.theme.is_none()
            && self.cover.is_none()
            && self.colors.is_none()
            && self.styles.iter().all(Option::is_none)
    }
}

fn use_theme(ctx: &Ctx, change: Change) -> Result<(), Diagnostics> {
    let path = ctx.dir.join(PROFILE_FILE);
    if !path.is_file() {
        return Err(Diagnostic::new(
            codes::E_CONFIG_NOT_FOUND,
            format!("{PROFILE_FILE} not found in {}", ctx.dir.display()),
        )
        .into());
    }
    let text = read_text(&path)?;
    let now = current(&text)?;

    let change = if change.is_empty() {
        choose(ctx, &now)?
    } else {
        change
    };
    // A colour theme, new or already in the profile, must exist.
    if let Some(name) = change.colors.as_deref().or(now.colors.as_deref()) {
        puzzle_theme::resolve_colors(name)?;
    }
    // So must a component style that is about to be written.
    let mut unknown = Diagnostics::new();
    for (family, name) in FAMILIES.iter().zip(&change.styles) {
        if let Some(name) = name
            && let Err(d) = (family.check)(name)
        {
            unknown.extend(d);
        }
    }
    if !unknown.is_empty() {
        return Err(unknown);
    }

    // The theme the profile will name, and the cover it will name; a cover
    // already in the profile must exist in a new theme.
    let theme_ref = change.theme.as_deref().unwrap_or(&now.theme);
    let theme = resolve(ctx, theme_ref)?;
    let cover_ref = change.cover.as_deref().or(now.cover.as_deref());
    if let Some(name) = cover_ref
        && !theme.cover_themes().iter().any(|c| c == name)
    {
        let hint = if change.cover.is_none() {
            format!(
                "the cover theme in {PROFILE_FILE} is not in this theme; choose one with --cover. Available: {}",
                theme.cover_themes().join(", ")
            )
        } else {
            format!("available: {}", theme.cover_themes().join(", "))
        };
        return Err(Diagnostic::new(
            codes::E_COVER_UNKNOWN,
            format!("unknown cover theme `{name}` in {}", theme.id()),
        )
        .with_hint(hint)
        .into());
    }

    let edited = puzzle_config::set_theme(
        &text,
        change.theme.as_deref(),
        change.cover.as_deref(),
        change.colors.as_deref(),
    )?;
    let edited = puzzle_config::set_components(
        &edited,
        &ComponentEdit {
            alert: change.styles[0].as_deref(),
            code: change.styles[1].as_deref(),
            table: change.styles[2].as_deref(),
            heading: change.styles[3].as_deref(),
            caption: change.styles[4].as_deref(),
            quote: change.styles[5].as_deref(),
            list: change.styles[6].as_deref(),
        },
    )?;
    if edited != text {
        write_text(&path, &edited)?;
    }
    let defaults = theme.component_defaults();
    ctx.printer.info(format!("theme: {}", theme.id()));
    if let Some(cover) = cover_ref {
        ctx.printer.info(format!("cover theme: {cover}"));
    }
    ctx.printer.info(format!(
        "colour theme: {}",
        change
            .colors
            .as_deref()
            .or(now.colors.as_deref())
            .unwrap_or(&theme.tokens().default_colors)
    ));
    for (i, family) in FAMILIES.iter().enumerate() {
        let name = change.styles[i]
            .clone()
            .or_else(|| now.styles[i].clone())
            .unwrap_or_else(|| (family.default)(&defaults).to_owned());
        ctx.printer.info(format!("{} style: {name}", family.title));
    }
    Ok(())
}

/// Asks for a design, a cover theme, a colour theme and the component styles. Only at a
/// terminal.
fn choose(ctx: &Ctx, now: &Current) -> Result<Change, Diagnostics> {
    if !(std::io::stdin().is_terminal() && std::io::stderr().is_terminal()) {
        return Err(Diagnostic::new(
            codes::E_USAGE,
            "theme use needs a theme id, --cover, --colors or the style of a component (--alert, --code, --table, --heading, --caption, --quote, --list) when it is not run in a terminal",
        )
        .with_hint("puzzle theme list shows the themes")
        .into());
    }
    let prompt_error = |e: inquire::InquireError| {
        Diagnostics::from(Diagnostic::new(
            codes::E_USAGE,
            format!("no theme chosen: {e}"),
        ))
    };

    let themes: Vec<String> = puzzle_theme::builtin_ids()
        .iter()
        .map(|id| format!("{BUNDLE_PREFIX}{id}"))
        .collect();
    let start = themes.iter().position(|t| *t == now.theme).unwrap_or(0);
    let theme_ref = inquire::Select::new("Theme", themes)
        .with_starting_cursor(start)
        .prompt()
        .map_err(prompt_error)?;

    let theme = resolve(ctx, &theme_ref)?;
    let covers: Vec<String> = theme.cover_themes().to_vec();
    let start = covers
        .iter()
        .position(|c| Some(c) == now.cover.as_ref() || *c == theme.tokens().default_cover)
        .unwrap_or(0);
    let cover = inquire::Select::new("Cover theme", covers)
        .with_starting_cursor(start)
        .prompt()
        .map_err(prompt_error)?;

    let palettes: Vec<String> = puzzle_theme::color_theme_ids()
        .iter()
        .map(|id| (*id).to_owned())
        .collect();
    let start = palettes
        .iter()
        .position(|c| Some(c) == now.colors.as_ref() || *c == theme.tokens().default_colors)
        .unwrap_or(0);
    let colors = inquire::Select::new("Colour theme", palettes)
        .with_starting_cursor(start)
        .prompt()
        .map_err(prompt_error)?;

    let defaults = theme.component_defaults();
    let ask = |prompt: &str,
               names: Vec<&'static str>,
               now: Option<&String>,
               default: &str|
     -> Result<String, Diagnostics> {
        let start = names
            .iter()
            .position(|n| Some(*n) == now.map(String::as_str) || *n == default)
            .unwrap_or(0);
        inquire::Select::new(prompt, names)
            .with_starting_cursor(start)
            .prompt()
            .map(str::to_owned)
            .map_err(prompt_error)
    };
    let mut styles: [Option<String>; 7] = Default::default();
    for (i, family) in FAMILIES.iter().enumerate() {
        let names: Vec<&'static str> = (family.styles)().into_iter().map(|(n, _)| n).collect();
        let prompt = format!("{} style", family.title);
        styles[i] = Some(ask(
            &prompt,
            names,
            now.styles[i].as_ref(),
            (family.default)(&defaults),
        )?);
    }
    Ok(Change {
        theme: Some(theme_ref),
        cover: Some(cover),
        colors: Some(colors),
        styles,
    })
}
