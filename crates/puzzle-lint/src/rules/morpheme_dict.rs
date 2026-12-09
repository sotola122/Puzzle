//! `morpheme-match` and `morpheme-match-all`: dictionaries whose entries are
//! lists of morphemes to look for, with the rules' own data in `../data/`.
//!
//! An expected morpheme lists the fields a morpheme must have (a field holds
//! one value or several to choose from). One marked skippable may be absent.
//! Entries are fed the morphemes of a text one by one, and a failed match
//! starts over with the next morpheme.

use serde_json::Value;

use crate::morph::Token;

#[derive(Debug, Clone)]
pub(crate) struct ExpectedToken {
    /// Field name and the values it may have. Meta keys (`_...`) are not here.
    pub fields: Vec<(String, Vec<String>)>,
    pub skippable: bool,
    /// The placeholder (`$1`) this morpheme stands for in messages.
    pub capture: Option<String>,
    /// A function in the original data decides what the placeholder is
    /// replaced by in the corrected text.
    pub capture_to_expected: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct Entry {
    pub id: Option<String>,
    pub disabled: bool,
    pub allows: Vec<String>,
    pub message: String,
    pub expected: Option<String>,
    pub tokens: Vec<ExpectedToken>,
}

/// Parses a dictionary of the JSON shape that `data/*.json` have.
#[allow(
    clippy::expect_used,
    reason = "invariant: bundled dictionary is valid JSON"
)]
pub(crate) fn parse(json: &str) -> Vec<Entry> {
    let value: Value = serde_json::from_str(json).expect("bundled dictionary is valid JSON");
    value
        .as_array()
        .expect("a list of entries")
        .iter()
        .map(|entry| {
            let tokens = entry["tokens"]
                .as_array()
                .expect("tokens")
                .iter()
                .map(|t| {
                    let object = t.as_object().expect("a token is an object");
                    let mut fields = Vec::new();
                    for (key, v) in object {
                        if key.starts_with('_') {
                            continue;
                        }
                        let values = match v {
                            Value::Array(a) => a
                                .iter()
                                .filter_map(|x| x.as_str().map(str::to_string))
                                .collect(),
                            Value::String(s) => vec![s.clone()],
                            _ => Vec::new(),
                        };
                        fields.push((key.clone(), values));
                    }
                    ExpectedToken {
                        fields,
                        skippable: object
                            .get("_skippable")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                        capture: object
                            .get("_capture")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        capture_to_expected: object.contains_key("_capture_to_expected"),
                    }
                })
                .collect();
            Entry {
                id: entry["id"].as_str().map(str::to_string),
                disabled: entry["disabled"].as_bool().unwrap_or(false),
                allows: entry["allows"].as_array().map_or_default(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(str::to_string))
                        .collect()
                }),
                message: entry["message"].as_str().unwrap_or_default().to_string(),
                expected: entry["expected"].as_str().map(str::to_string),
                tokens,
            }
        })
        .collect()
}

fn matches(token: &Token, expected: &ExpectedToken) -> bool {
    expected.fields.iter().all(|(name, values)| {
        token
            .field(name)
            .is_some_and(|actual| values.iter().any(|v| v == actual))
    })
}

#[derive(Debug, Clone)]
pub(crate) struct Match {
    pub entry: usize,
    /// Indexes into the token list of the morphemes that matched.
    pub tokens: Vec<usize>,
    /// For each expected morpheme, whether it was skipped.
    pub skipped: Vec<bool>,
}

/// Feeds `tokens` to every entry and returns the matches in the order they
/// complete (`morphemeMatchAll`).
pub(crate) fn match_all(entries: &[Entry], tokens: &[Token]) -> Vec<Match> {
    struct State {
        position: usize,
        matched: Vec<usize>,
        skipped: Vec<bool>,
    }
    let mut states: Vec<State> = entries
        .iter()
        .map(|_| State {
            position: 0,
            matched: Vec::new(),
            skipped: Vec::new(),
        })
        .collect();
    let mut results = Vec::new();
    for (ti, token) in tokens.iter().enumerate() {
        for (ei, entry) in entries.iter().enumerate() {
            let state = &mut states[ei];
            let count = entry.tokens.len();
            while state.position < count {
                let expected = &entry.tokens[state.position];
                if matches(token, expected) {
                    state.matched.push(ti);
                    state.skipped.push(false);
                    state.position += 1;
                    break;
                } else if expected.skippable {
                    state.position += 1;
                    state.skipped.push(true);
                } else {
                    state.matched.clear();
                    state.skipped.clear();
                    state.position = 0;
                    break;
                }
            }
            if state.position == count {
                results.push(Match {
                    entry: ei,
                    tokens: std::mem::take(&mut state.matched),
                    skipped: std::mem::take(&mut state.skipped),
                });
                state.position = 0;
            }
        }
    }
    results
}

/// `text.split(from).join(to)`; nothing happens for an empty `from`.
pub(crate) fn replace_all(text: &str, from: Option<&str>, to: &str) -> String {
    match from {
        Some(from) if !from.is_empty() => text.split(from).collect::<Vec<_>>().join(to),
        _ => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(surface: &str, pos: &str) -> Token {
        Token {
            surface_form: surface.into(),
            pos: pos.into(),
            pos_detail_1: "*".into(),
            pos_detail_2: "*".into(),
            pos_detail_3: "*".into(),
            conjugated_type: "*".into(),
            conjugated_form: "*".into(),
            basic_form: surface.into(),
            reading: None,
            pronunciation: None,
            word_position: 1,
        }
    }

    fn entry(json: &str) -> Vec<Entry> {
        parse(json)
    }

    #[test]
    fn a_failed_match_restarts_with_the_next_morpheme() {
        let entries =
            entry(r#"[{"message":"m","tokens":[{"surface_form":"a"},{"surface_form":"b"}]}]"#);
        // `a a b`: the second `a` fails the match for `b` and is not retried
        // as a start, so nothing matches.
        let tokens = [token("a", "x"), token("a", "x"), token("b", "x")];
        assert!(match_all(&entries, &tokens).is_empty());
        let tokens = [
            token("a", "x"),
            token("b", "x"),
            token("a", "x"),
            token("b", "x"),
        ];
        assert_eq!(match_all(&entries, &tokens).len(), 2);
    }

    #[test]
    fn a_skippable_morpheme_may_be_absent() {
        let entries = entry(
            r#"[{"message":"m","tokens":[{"surface_form":"a"},{"surface_form":["、"],"_skippable":true},{"surface_form":"b"}]}]"#,
        );
        let with = [token("a", "x"), token("、", "x"), token("b", "x")];
        let without = [token("a", "x"), token("b", "x")];
        let found = match_all(&entries, &with);
        assert_eq!(found[0].skipped, [false, false, false]);
        let found = match_all(&entries, &without);
        assert_eq!(found[0].skipped, [false, true, false]);
        assert_eq!(found[0].tokens, [0, 1]);
    }
}
