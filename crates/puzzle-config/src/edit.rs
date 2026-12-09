//! Format-preserving edits of the profile, for `puzzle theme use`.

use std::path::PathBuf;

use puzzle_diag::{Diagnostic, Diagnostics, Span, codes};
use toml_edit::{DocumentMut, Item, Table, Value};

/// Sets `[theme] id`, `[theme] colors` and `[cover] theme` in the text of
/// `config/build-profile.toml`, keeping comments, order and spacing. A `None`
/// leaves that key alone; with all `None` the text comes back unchanged. A
/// missing section is appended at the end. The caller checks that the theme,
/// colour theme and cover exist.
pub fn set_theme(
    profile_text: &str,
    theme_id: Option<&str>,
    cover: Option<&str>,
    colors: Option<&str>,
) -> Result<String, Diagnostics> {
    for (what, value) in [
        ("theme id", theme_id),
        ("cover theme", cover),
        ("colour theme", colors),
    ] {
        if value.is_some_and(str::is_empty) {
            return Err(
                Diagnostic::new(codes::E_USAGE, format!("the {what} must not be empty")).into(),
            );
        }
    }
    if theme_id.is_none() && cover.is_none() && colors.is_none() {
        return Ok(profile_text.to_owned());
    }

    let mut doc: DocumentMut = profile_text.parse().map_err(|e: toml_edit::TomlError| {
        let mut d = Diagnostic::new(codes::E_CONFIG_PARSE, e.message().trim().to_owned());
        if let Some(span) = e.span() {
            let (line, column) = crate::line_column(profile_text, span.start);
            d = d.with_span(Span {
                file: PathBuf::from("config/build-profile.toml"),
                line,
                column,
            });
        }
        Diagnostics::from(d)
    })?;

    if let Some(id) = theme_id {
        set_key(&mut doc, "theme", "id", id)?;
    }
    if let Some(name) = colors {
        set_key(&mut doc, "theme", "colors", name)?;
    }
    if let Some(name) = cover {
        set_key(&mut doc, "cover", "theme", name)?;
    }
    Ok(doc.to_string())
}

fn set_key(
    doc: &mut DocumentMut,
    section: &str,
    key: &str,
    value: &str,
) -> Result<(), Diagnostics> {
    let item = doc
        .entry(section)
        .or_insert_with(|| Item::Table(Table::new()));
    let Some(table) = item.as_table_like_mut() else {
        return Err(Diagnostic::new(
            codes::E_CONFIG_SCHEMA,
            format!("config/build-profile.toml: [{section}] must be a table"),
        )
        .into());
    };
    let mut new = Value::from(value);
    // Assign through the existing item so the key keeps its comments and spacing.
    match table.get_mut(key) {
        Some(item) => {
            if let Some(old) = item.as_value() {
                *new.decor_mut() = old.decor().clone();
            }
            *item = Item::Value(new);
        }
        None => {
            table.insert(key, Item::Value(new));
        }
    }
    Ok(())
}
