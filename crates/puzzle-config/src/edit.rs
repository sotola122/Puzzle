//! Format-preserving edits of the profile, for `puzzle theme use`.

use std::path::PathBuf;

use puzzle_diag::{Diagnostic, Diagnostics, Span, codes};
use toml_edit::{DocumentMut, Item, Table, TableLike, Value};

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

    let mut doc = parse(profile_text)?;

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

/// The component styles `puzzle theme use` writes: `[theme.<family>] style` for each family. A
/// `None` leaves that key alone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ComponentEdit<'a> {
    pub alert: Option<&'a str>,
    pub code: Option<&'a str>,
    pub table: Option<&'a str>,
    pub heading: Option<&'a str>,
    pub caption: Option<&'a str>,
    pub quote: Option<&'a str>,
    pub list: Option<&'a str>,
}

/// Sets the component styles in the text of `config/build-profile.toml`, keeping comments,
/// order and spacing. With all `None` the text comes back unchanged. The caller checks that the
/// styles exist.
pub fn set_components(profile_text: &str, edit: &ComponentEdit) -> Result<String, Diagnostics> {
    let writes = [
        ("alert", "alert style", edit.alert),
        ("code", "code style", edit.code),
        ("table", "table style", edit.table),
        ("heading", "heading style", edit.heading),
        ("caption", "caption style", edit.caption),
        ("quote", "quote style", edit.quote),
        ("list", "list style", edit.list),
    ];
    for (_, what, value) in writes {
        if value.is_some_and(str::is_empty) {
            return Err(
                Diagnostic::new(codes::E_USAGE, format!("the {what} must not be empty")).into(),
            );
        }
    }
    if writes.iter().all(|(_, _, value)| value.is_none()) {
        return Ok(profile_text.to_owned());
    }
    let mut doc = parse(profile_text)?;
    for (family, _, value) in writes {
        if let Some(name) = value {
            set_at(&mut doc, &["theme", family], "style", name)?;
        }
    }
    Ok(doc.to_string())
}

fn parse(profile_text: &str) -> Result<DocumentMut, Diagnostics> {
    profile_text.parse().map_err(|e: toml_edit::TomlError| {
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
    })
}

fn set_key(
    doc: &mut DocumentMut,
    section: &str,
    key: &str,
    value: &str,
) -> Result<(), Diagnostics> {
    set_at(doc, &[section], key, value)
}

/// Sets `key` in the table at `path` (`["theme", "alert"]` is `[theme.alert]`), creating the
/// tables that are missing.
fn set_at(doc: &mut DocumentMut, path: &[&str], key: &str, value: &str) -> Result<(), Diagnostics> {
    let mut table: &mut dyn TableLike = doc.as_table_mut();
    for (depth, name) in path.iter().enumerate() {
        let last = depth + 1 == path.len();
        let item = table.entry(name).or_insert_with(|| {
            let mut created = Table::new();
            // `[theme]` is not written on its own when only `[theme.alert]` is needed.
            created.set_implicit(!last);
            Item::Table(created)
        });
        let Some(next) = item.as_table_like_mut() else {
            return Err(Diagnostic::new(
                codes::E_CONFIG_SCHEMA,
                format!(
                    "config/build-profile.toml: [{}] must be a table",
                    path[..=depth].join(".")
                ),
            )
            .into());
        };
        table = next;
    }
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
