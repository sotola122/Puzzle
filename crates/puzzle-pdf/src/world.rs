//! The Typst `World`: a virtual file system with four roots, the font set and a fixed clock.
//!
//! | virtual path | source |
//! | --- | --- |
//! | `/main.typ` | the composed text |
//! | `/theme/typst/**`, `/theme/icons/**` | the theme's files, in memory |
//! | `/theme/highlight.tmTheme` | the highlight theme made from the document's colour theme |
//! | `/target/**`, `/gen/**`, `/workspace/**` | the matching directory of [`Roots`] |
//!
//! Everything else is "not found".

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use puzzle_theme::{Roots, Theme};
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};

use crate::fonts::FontSet;

pub(crate) fn library() -> &'static LazyHash<Library> {
    static LIBRARY: std::sync::LazyLock<LazyHash<Library>> =
        std::sync::LazyLock::new(|| LazyHash::new(Library::builder().build()));
    &LIBRARY
}

pub(crate) struct PuzzleWorld<'a> {
    library: &'a LazyHash<Library>,
    fonts: &'a FontSet,
    theme_id: &'a str,
    theme_files: HashMap<String, &'a [u8]>,
    highlight: String,
    roots: Roots<'a>,
    main: FileId,
    main_source: Source,
    now: Datetime,
    cache: Mutex<HashMap<FileId, FileResult<Bytes>>>,
}

impl<'a> PuzzleWorld<'a> {
    #[allow(clippy::expect_used, reason = "invariant: a fixed, valid virtual path")]
    pub(crate) fn new(
        theme: &'a Theme,
        fonts: &'a FontSet,
        roots: Roots<'a>,
        main_text: String,
        highlight: String,
        now: Datetime,
    ) -> Self {
        let mut theme_files: HashMap<String, &[u8]> = theme
            .typst_files()
            .iter()
            .map(|(path, data)| (path.to_string_lossy().replace('\\', "/"), data.as_slice()))
            .collect();
        theme_files.extend(
            theme
                .icons()
                .iter()
                .map(|(path, data)| (path.to_string_lossy().replace('\\', "/"), data.as_slice())),
        );
        let main = RootedPath::new(
            VirtualRoot::Project,
            VirtualPath::new("/main.typ").expect("a fixed, valid virtual path"),
        )
        .intern();
        PuzzleWorld {
            library: library(),
            fonts,
            theme_id: theme.id(),
            theme_files,
            highlight,
            roots,
            main,
            main_source: Source::new(main, main_text),
            now,
            cache: Mutex::new(HashMap::new()),
        }
    }

    fn read(&self, id: FileId) -> FileResult<Vec<u8>> {
        let vpath = id.vpath();
        let not_found = || FileError::NotFound(vpath.get_with_slash().into());
        let (head, rest) = vpath
            .get_without_slash()
            .split_once('/')
            .ok_or_else(not_found)?;
        let base = match head {
            "theme" => {
                if rest == "highlight.tmTheme" {
                    return Ok(self.highlight.clone().into_bytes());
                }
                return self
                    .theme_files
                    .get(rest)
                    .map(|b| b.to_vec())
                    .ok_or_else(not_found);
            }
            "target" => self.roots.target,
            "gen" => self.roots.generated,
            "workspace" => self.roots.workspace,
            _ => return Err(not_found()),
        };
        let rest = VirtualPath::new(format!("/{rest}")).map_err(|_| FileError::AccessDenied)?;
        let path = rest.realize(base).map_err(|_| FileError::AccessDenied)?;
        std::fs::read(&path).map_err(|e| FileError::from_io(e, &path))
    }

    /// The file name to show in a diagnostic for `id`.
    pub(crate) fn display_path(&self, id: FileId) -> PathBuf {
        let vpath = id.vpath();
        let rooted = vpath.get_without_slash();
        if rooted == "main.typ" {
            return PathBuf::from("main.typ");
        }
        let Some((head, rest)) = rooted.split_once('/') else {
            return PathBuf::from(rooted);
        };
        let real_base = match head {
            "theme" => return PathBuf::from(self.theme_id).join(rest),
            "target" => self.roots.target,
            "gen" => self.roots.generated,
            "workspace" => self.roots.workspace,
            _ => return PathBuf::from(rooted),
        };
        real_base.join(rest)
    }
}

impl World for PuzzleWorld<'_> {
    fn library(&self) -> &LazyHash<Library> {
        self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        self.fonts.store.book()
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main {
            return Ok(self.main_source.clone());
        }
        let bytes = self.file(id)?;
        let text = String::from_utf8(bytes.to_vec()).map_err(|_| FileError::InvalidUtf8)?;
        Ok(Source::new(id, text))
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        let mut cache = self
            .cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        cache
            .entry(id)
            .or_insert_with(|| self.read(id).map(Bytes::new))
            .clone()
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.store.font(index)
    }

    fn today(&self, _offset: Option<typst::foundations::Duration>) -> Option<Datetime> {
        Some(self.now)
    }
}
