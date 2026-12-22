//! `<workspace>/.env`: settings of one machine, which do not belong in the
//! shared profile.

/// The last value of `key` in the text of a `.env` file; `None` when it is
/// missing or empty. Lines are `KEY=value`, with an optional `export ` and
/// optional quotes around the value. The value is taken literally: nothing is
/// expanded and a backslash is a backslash, so Windows paths need no escaping.
/// Lines meant for other tools are skipped.
pub(crate) fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .rev()
        .find_map(|line| {
            let line = line.trim();
            let line = line.strip_prefix("export ").unwrap_or(line);
            let (name, value) = line.split_once('=')?;
            (name.trim() == key).then(|| unquote(value.trim()))
        })
        .filter(|value| !value.is_empty())
}

fn unquote(value: &str) -> &str {
    ['"', '\'']
        .into_iter()
        .find_map(|quote| value.strip_prefix(quote)?.strip_suffix(quote))
        .unwrap_or(value)
}

#[cfg(test)]
mod tests {
    use super::value;

    #[test]
    fn values_are_literal_and_quotes_are_optional() {
        let path = r"C:\Program Files\draw.io\draw.io.exe";
        for text in [
            format!("K={path}"),
            format!("K=\"{path}\"\r\n"),
            format!("\u{feff}export K = '{path}'\n"),
            format!("not a setting\nOTHER=1\nK=old\nK={path}\n# K=comment\n"),
        ] {
            assert_eq!(value(&text, "K"), Some(path), "{text:?}");
        }
    }

    #[test]
    fn missing_commented_and_empty_values_are_none() {
        for text in ["", "# K=x\n", "KK=x\n", "K=\n", "K=\"\"\n"] {
            assert_eq!(value(text, "K"), None, "{text:?}");
        }
    }
}
