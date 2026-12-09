//! Reading the files a page refers to and turning them into `data:` URIs.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use puzzle_theme::{Roots, Theme};

/// What a URL refers to.
pub(crate) enum Lookup {
    /// Not a Puzzle path: an external URL, a fragment, a `data:` URI. The caller leaves it.
    Other,
    /// The `data:` URI of the file.
    Found(String),
    /// The path is one of ours but the file cannot be used. The text is the message.
    Failed(String),
}

#[derive(Clone, Copy)]
enum Root {
    Target,
    Generated,
    Workspace,
    Theme,
}

const PREFIXES: [(&str, Root); 4] = [
    ("/target/", Root::Target),
    ("/gen/", Root::Generated),
    ("/workspace/", Root::Workspace),
    ("/theme/", Root::Theme),
];

pub(crate) struct Assets<'a> {
    roots: Roots<'a>,
    theme: &'a Theme,
    cache: RefCell<HashMap<String, Result<String, String>>>,
}

impl<'a> Assets<'a> {
    pub(crate) fn new(roots: Roots<'a>, theme: &'a Theme) -> Self {
        Assets {
            roots,
            theme,
            cache: RefCell::new(HashMap::new()),
        }
    }

    /// Resolves `/target/…`, `/gen/…`, `/workspace/…` and `/theme/…`. The path after `/theme/` is
    /// relative to the theme root and must be one of the theme's `html/` files.
    pub(crate) fn embed_virtual(&self, url: &str) -> Lookup {
        let Some((root, rest)) = PREFIXES
            .iter()
            .find_map(|(prefix, root)| url.strip_prefix(prefix).map(|rest| (*root, rest)))
        else {
            return Lookup::Other;
        };
        self.cached(url, || match root {
            Root::Theme => self.theme_file(url, rest),
            Root::Target => embed_file(url, self.roots.target, rest),
            Root::Generated => embed_file(url, self.roots.generated, rest),
            Root::Workspace => embed_file(url, self.roots.workspace, rest),
        })
    }

    /// A file named by a relative `url(...)` of a stylesheet that lives in `dir`.
    pub(crate) fn embed_beside(&self, dir: &Path, relative: &str) -> Lookup {
        let key = format!("{}\0{relative}", dir.display());
        self.cached(&key, || embed_file(relative, dir, relative))
    }

    /// A relative `url(...)` of the theme's stylesheet: a file under the theme's `html/`.
    pub(crate) fn embed_theme_relative(&self, relative: &str) -> Lookup {
        let url = format!("/theme/html/{relative}");
        self.cached(&url, || self.theme_file(&url, &format!("html/{relative}")))
    }

    fn cached(&self, key: &str, load: impl FnOnce() -> Result<String, String>) -> Lookup {
        if let Some(hit) = self.cache.borrow().get(key) {
            return hit.clone().map_or_else(Lookup::Failed, Lookup::Found);
        }
        let result = load();
        self.cache
            .borrow_mut()
            .insert(key.to_string(), result.clone());
        result.map_or_else(Lookup::Failed, Lookup::Found)
    }

    fn theme_file(&self, url: &str, rest: &str) -> Result<String, String> {
        let wanted = normalise(rest).ok_or_else(|| escapes(url))?;
        let found = self
            .theme
            .html_files()
            .iter()
            .find(|(path, _)| path.to_string_lossy().replace('\\', "/") == wanted);
        match found {
            Some((_, data)) => data_uri(url, &wanted, data),
            None => Err(format!(
                "file not found: {url} (the theme has no file {wanted})"
            )),
        }
    }
}

fn escapes(url: &str) -> String {
    format!("path leaves its directory: {url}")
}

/// The `/`-separated path without empty and `.` segments; `None` if it has `..`, a backslash
/// or a NUL.
fn normalise(path: &str) -> Option<String> {
    if path.contains(['\\', '\0']) {
        return None;
    }
    let mut parts = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => return None,
            s => parts.push(s),
        }
    }
    Some(parts.join("/"))
}

fn embed_file(url: &str, base: &Path, rest: &str) -> Result<String, String> {
    let wanted = normalise(rest).ok_or_else(|| escapes(url))?;
    let mut candidates = vec![wanted.clone()];
    if wanted.contains('%')
        && let Some(decoded) = percent_decode(&wanted)
        && let Some(decoded) = normalise(&decoded)
    {
        candidates.push(decoded);
    }
    let path = candidates
        .iter()
        .map(|c| base.join(c))
        .find(|p| p.is_file())
        .ok_or_else(|| {
            format!(
                "file not found: {url} (looked for {})",
                base.join(&wanted).display()
            )
        })?;
    let data = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    data_uri(url, &path.to_string_lossy(), &data)
}

fn data_uri(url: &str, name: &str, data: &[u8]) -> Result<String, String> {
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map_or_default(str::to_ascii_lowercase);
    let mime = mime_of(&ext)
        .ok_or_else(|| format!("unsupported file type for embedding: {url} (extension {ext:?})"))?;
    Ok(format!("data:{mime};base64,{}", STANDARD.encode(data)))
}

fn mime_of(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        _ => return None,
    })
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = text.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The directory of a stylesheet file, for resolving its relative `url(...)`.
pub(crate) fn dir_of(file: &Path) -> PathBuf {
    file.parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalises_paths() {
        assert_eq!(normalise("a//b/./c.svg").as_deref(), Some("a/b/c.svg"));
        assert_eq!(normalise("a/../b"), None);
        assert_eq!(normalise("a\\b"), None);
    }

    #[test]
    fn decodes_percent_escapes() {
        assert_eq!(percent_decode("a%20b%E3%81%82").as_deref(), Some("a bあ"));
        assert_eq!(percent_decode("a%2"), None);
        assert_eq!(percent_decode("a%zz"), None);
    }

    #[test]
    fn knows_the_embeddable_types() {
        assert_eq!(mime_of("svg"), Some("image/svg+xml"));
        assert_eq!(mime_of("pdf"), None);
    }
}
