use std::path::PathBuf;

use puzzle_diag::{Diagnostic, Diagnostics, codes};
use puzzle_theme::Theme;
use typst::foundations::Bytes;
use typst::text::Font;
use typst_kit::fonts::FontStore;

/// The fonts Typst may use. Loaded once and shared by every build.
pub struct FontSet {
    pub(crate) store: FontStore,
    /// Where the fonts came from, for `E_FONT_MISSING` hints.
    searched: String,
}

impl std::fmt::Debug for FontSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FontSet").finish_non_exhaustive()
    }
}

impl FontSet {
    /// Loads the theme's fonts, then `dirs`, then the system's, in that order: when two fonts
    /// have the same family and variant, the earlier one is used. Directories that do not exist
    /// are skipped. Every name in `families` must be available, or each missing one is an
    /// `E_FONT_MISSING`.
    pub fn load(
        theme: &Theme,
        dirs: &[PathBuf],
        families: &[String],
    ) -> Result<FontSet, Diagnostics> {
        Self::build(theme, dirs, families, true)
    }

    /// Like [`FontSet::load`] but without the system's fonts, so the result does not depend on
    /// the host. For tests and for checking reproducibility.
    pub fn load_isolated(
        theme: &Theme,
        dirs: &[PathBuf],
        families: &[String],
    ) -> Result<FontSet, Diagnostics> {
        Self::build(theme, dirs, families, false)
    }

    fn build(
        theme: &Theme,
        dirs: &[PathBuf],
        families: &[String],
        system: bool,
    ) -> Result<FontSet, Diagnostics> {
        let mut store = FontStore::new();
        for data in theme.fonts() {
            for font in Font::iter(Bytes::new(data.clone())) {
                let info = font.info().clone();
                store.push((font, info));
            }
        }

        let mut places = vec![format!("theme fonts ({} files)", theme.fonts().len())];
        let mut found_dirs = Vec::new();
        for dir in dirs {
            let found = dir.is_dir();
            if found {
                store.extend(typst_kit::fonts::scan(dir));
            }
            found_dirs.push(format!(
                "{}{}",
                dir.display(),
                if found { "" } else { " (not found)" }
            ));
        }
        if !found_dirs.is_empty() {
            places.push(format!("dirs: {}", found_dirs.join(", ")));
        }
        if system {
            let before = face_count(&store);
            store.extend(typst_kit::fonts::system());
            places.push(format!("system ({} faces)", face_count(&store) - before));
        }

        let set = FontSet {
            store,
            searched: places.join(", "),
        };
        let missing = families
            .iter()
            .filter(|f| !set.has_family(f))
            .map(|f| set.missing(f))
            .collect::<Diagnostics>();
        if missing.is_empty() {
            Ok(set)
        } else {
            Err(missing)
        }
    }

    /// Whether a family of this name is loaded (case-insensitive).
    pub fn has_family(&self, name: &str) -> bool {
        self.store.book().contains_family(&name.to_lowercase())
    }

    pub(crate) fn missing(&self, name: &str) -> Diagnostic {
        Diagnostic::new(
            codes::E_FONT_MISSING,
            format!("font family {name:?} not found"),
        )
        .with_hint(format!(
            "searched: {}. Install the font or add its directory to [fonts] dirs.",
            self.searched
        ))
    }

    /// Number of font faces loaded.
    pub fn faces(&self) -> usize {
        face_count(&self.store)
    }
}

#[allow(
    clippy::maybe_infinite_iter,
    reason = "take_while ends at the first font index the store does not know"
)]
fn face_count(store: &FontStore) -> usize {
    (0..)
        .take_while(|&i| store.book().info(i).is_some())
        .count()
}
