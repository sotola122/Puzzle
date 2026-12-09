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
        ThemeCommand::Use { id, cover } => use_theme(ctx, id.as_deref(), cover.as_deref()),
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
    for id in puzzle_theme::builtin_ids() {
        let theme = resolve(ctx, &format!("{BUNDLE_PREFIX}{id}"))?;
        let tokens = theme.tokens();
        ctx.printer.info(format!(
            "{}  {}  (cover themes: {}; default: {})",
            theme.id(),
            tokens.name,
            theme.cover_themes().join(", "),
            tokens.default_cover
        ));
    }
    Ok(())
}

fn show(ctx: &Ctx, id: &str) -> Result<(), Diagnostics> {
    let theme = resolve(ctx, &reference(id))?;
    let t = theme.tokens();
    let p = &ctx.printer;
    p.info(format!("id: {}", theme.id()));
    p.info(format!("name: {}", t.name));
    p.info(format!("cover themes: {}", theme.cover_themes().join(", ")));
    p.info(format!("default cover: {}", t.default_cover));
    p.info(format!(
        "body area: {} x {} mm",
        t.page.body_width_mm, t.page.body_height_mm
    ));
    let c = &t.colors;
    p.info(format!(
        "colors: ink {}, mute {}, faint {}, accent {}, accent2 {}, confidential {}",
        c.ink, c.mute, c.faint, c.accent, c.accent2, c.confidential
    ));
    p.info(format!(
        "fonts: body {}; heading {}; mono {}",
        t.fonts.body.join(", "),
        t.fonts.heading.join(", "),
        t.fonts.mono.join(", ")
    ));
    Ok(())
}

/// What the profile says about the theme today.
struct Current {
    theme: String,
    cover: Option<String>,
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
    })
}

fn use_theme(ctx: &Ctx, id: Option<&str>, cover: Option<&str>) -> Result<(), Diagnostics> {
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

    let (new_theme, new_cover) = match (id, cover) {
        (None, None) => choose(ctx, &now)?,
        (id, cover) => (id.map(reference), cover.map(str::to_owned)),
    };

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

    let edited = puzzle_config::set_theme(&text, new_theme.as_deref(), new_cover.as_deref())?;
    if edited != text {
        write_text(&path, &edited)?;
    }
    ctx.printer.info(format!("theme: {}", theme.id()));
    if let Some(cover) = cover_ref {
        ctx.printer.info(format!("cover theme: {cover}"));
    }
    Ok(())
}

/// Asks for a theme and a cover theme. Only at a terminal.
fn choose(ctx: &Ctx, now: &Current) -> Result<(Option<String>, Option<String>), Diagnostics> {
    if !(std::io::stdin().is_terminal() && std::io::stderr().is_terminal()) {
        return Err(Diagnostic::new(
            codes::E_USAGE,
            "theme use needs a theme id or --cover when it is not run in a terminal",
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
    Ok((Some(theme_ref), Some(cover)))
}
