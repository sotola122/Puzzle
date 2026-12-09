//! One DSL render, served from `.puzzle/cache/dsl/<sha256>.json` when the
//! same input was drawn before.
//!
//! The key covers everything the result depends on: the renderer version,
//! the kind, the description, the files it reads (path and content), the id
//! prefix, the options and what was asked for. The entry is the `Output`
//! itself. A result with warnings is not stored, so that the warnings come
//! back on the next build. The cache is advisory: an entry that cannot be
//! read or written is as good as none.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use puzzle_diag::Diagnostics;
use puzzle_dsl::{Input, Options, Output, RENDERER_VERSION, Want};
use sha2::{Digest, Sha256};

use crate::fsio::write_atomic;

/// A render and its warnings (none when it came from the cache).
pub(crate) struct Drawn {
    pub output: Output,
    pub warnings: Diagnostics,
}

pub(crate) fn render(
    cache: &Path,
    input: &Input,
    options: &Options,
    want: Want,
) -> Result<Drawn, Diagnostics> {
    let entry = cache.join(format!("{}.json", key(input, options, want)));
    if let Some(output) = fs::read(&entry)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Output>(&bytes).ok())
    {
        return Ok(Drawn {
            output,
            warnings: Diagnostics::new(),
        });
    }
    let rendered = puzzle_dsl::render_with_warnings(input, options, want)?;
    if rendered.warnings.is_empty()
        && let Ok(bytes) = serde_json::to_vec(&rendered.output)
    {
        let _ = write_atomic(&entry, &bytes);
    }
    Ok(Drawn {
        output: rendered.output,
        warnings: rendered.warnings,
    })
}

fn key(input: &Input, options: &Options, want: Want) -> String {
    let mut hasher = Sha256::new();
    let mut field = |bytes: &[u8]| {
        hasher.update((bytes.len() as u64).to_le_bytes());
        hasher.update(bytes);
    };
    field(RENDERER_VERSION.as_bytes());
    field(input.kind.name().as_bytes());
    field(input.source.as_bytes());
    for (path, content) in input.files {
        field(path.as_bytes());
        field(content.as_bytes());
    }
    field(&[0xff]);
    field(input.id_prefix.as_bytes());
    field(format!("{options:?}").as_bytes());
    field(format!("{want:?}").as_bytes());
    hasher.finalize().iter().fold(String::new(), |mut hex, b| {
        let _ = write!(hex, "{b:02x}");
        hex
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use puzzle_dsl::Kind;

    fn key_of(source: &str, files: &[(String, String)], prefix: &str, want: Want) -> String {
        let input = Input {
            kind: Kind::ApiDoc,
            source,
            files,
            id_prefix: prefix,
        };
        key(&input, &Options::default(), want)
    }

    #[test]
    fn the_key_follows_every_input() {
        let file = |c: &str| vec![("a.yml".to_owned(), c.to_owned())];
        let base = key_of("s", &file("x"), "f0-", Want::Svg);
        assert_eq!(base, key_of("s", &file("x"), "f0-", Want::Svg));
        assert_ne!(base, key_of("t", &file("x"), "f0-", Want::Svg));
        assert_ne!(base, key_of("s", &file("y"), "f0-", Want::Svg));
        assert_ne!(base, key_of("s", &file("x"), "f1-", Want::Svg));
        assert_ne!(base, key_of("s", &file("x"), "f0-", Want::Html));
        // Field boundaries matter: moving text between source and file path
        // gives another key.
        let a = key_of("ab", &[("c".into(), "d".into())], "", Want::Svg);
        let b = key_of("a", &[("bc".into(), "d".into())], "", Want::Svg);
        assert_ne!(a, b);
    }
}
