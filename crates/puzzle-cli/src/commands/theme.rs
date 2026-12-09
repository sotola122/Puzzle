//! `puzzle theme list | show | use`.

use std::io::IsTerminal;
use std::process::ExitCode;

use puzzle_config::ThemeSelection;
use puzzle_diag::{Diagnostic, Diagnostics, codes};
use puzzle_theme::Theme;

use crate::args::{ThemeArgs, ThemeCommand};
use crate::ctx::Ctx;
use crate::files::{read_text, write_text};

const PROFILE_FILE: &str = "config/build-profile.toml";
const BUNDLE_PREFIX: &str = "@puzzle/";

pub fn run(ctx: &Ctx, args: &ThemeArgs) -> ExitCode {
    let result = match &args.command {
        ThemeCommand::List => list(ctx),
        ThemeCommand::Show { id } => show(ctx, id),
        ThemeCommand::Use { id, cover, colors } => {
            use_theme(ctx, id.as_deref(), cover.as_deref(), colors.as_deref())
        }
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

fn list(ctx: &Ctx) -> Result<(), Diagnostics> {
    let p = &ctx.printer;
    p.info("designs:");
    for id in puzzle_theme::builtin_ids() {
        let theme = resolve(ctx, &format!("{BUNDLE_PREFIX}{id}"))?;
        let tokens = theme.tokens();
        p.info(format!(
            "  {}  {}  (cover themes: {}; default: {}; default colour theme: {})",
            theme.id(),
            tokens.name,
            theme.cover_themes().join(", "),
            tokens.default_cover,
            tokens.default_colors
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

/// What the profile says about the theme today.
struct Current {
    theme: String,
    cover: Option<String>,
    colors: Option<String>,
}

fn current(text: &str) -> Result<Current, Diagnostics> {
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| {
        Diagnostics::from(Diagnostic::new(
            codes::E_CONFIG_PARSE,
            format!("{PROFILE_FILE}: {}", e.message()),
        ))
    })?;
    let string_at = |section: &str, key: &str| {
        table
            .get(section)
            .and_then(|s| s.get(key))
            .and_then(toml::Value::as_str)
            .map(str::to_owned)
    };
    Ok(Current {
        theme: string_at("theme", "id").unwrap_or_else(|| ThemeSelection::default().id),
        cover: string_at("cover", "theme"),
        colors: string_at("theme", "colors"),
    })
}

fn use_theme(
    ctx: &Ctx,
    id: Option<&str>,
    cover: Option<&str>,
    colors: Option<&str>,
) -> Result<(), Diagnostics> {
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

    let (new_theme, new_cover, new_colors) = match (id, cover, colors) {
        (None, None, None) => choose(ctx, &now)?,
        (id, cover, colors) => (
            id.map(reference),
            cover.map(str::to_owned),
            colors.map(str::to_owned),
        ),
    };
    // A colour theme, new or already in the profile, must exist.
    if let Some(name) = new_colors.as_deref().or(now.colors.as_deref()) {
        puzzle_theme::resolve_colors(name)?;
    }

    // The theme the profile will name, and the cover it will name; a cover
    // already in the profile must exist in a new theme.
    let theme_ref = new_theme.as_deref().unwrap_or(&now.theme);
    let theme = resolve(ctx, theme_ref)?;
    let cover_ref = new_cover.as_deref().or(now.cover.as_deref());
    if let Some(name) = cover_ref
        && !theme.cover_themes().iter().any(|c| c == name)
    {
        let hint = if new_cover.is_none() {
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
        new_theme.as_deref(),
        new_cover.as_deref(),
        new_colors.as_deref(),
    )?;
    if edited != text {
        write_text(&path, &edited)?;
    }
    ctx.printer.info(format!("theme: {}", theme.id()));
    if let Some(cover) = cover_ref {
        ctx.printer.info(format!("cover theme: {cover}"));
    }
    ctx.printer.info(format!(
        "colour theme: {}",
        new_colors
            .as_deref()
            .or(now.colors.as_deref())
            .unwrap_or(&theme.tokens().default_colors)
    ));
    Ok(())
}

type Chosen = (Option<String>, Option<String>, Option<String>);

/// Asks for a design, a cover theme and a colour theme. Only at a terminal.
fn choose(ctx: &Ctx, now: &Current) -> Result<Chosen, Diagnostics> {
    if !(std::io::stdin().is_terminal() && std::io::stderr().is_terminal()) {
        return Err(Diagnostic::new(
            codes::E_USAGE,
            "theme use needs a theme id, --cover or --colors when it is not run in a terminal",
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
    Ok((Some(theme_ref), Some(cover), Some(colors)))
}
