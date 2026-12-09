#![allow(
    clippy::format_push_string,
    clippy::format_collect,
    reason = "tests build expected text with format!"
)]
#![allow(dead_code)]

//! Builds small PDFs with `lopdf` for the negative tests. Everything here is fictional.

use std::path::{Path, PathBuf};

use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};

/// A PDF under construction with one shared resource dictionary and a flat page list.
pub struct Fixture {
    document: Document,
    fonts: ObjectId,
    resources: ObjectId,
    pages_id: ObjectId,
    pages: Vec<ObjectId>,
    outlines: Option<ObjectId>,
}

impl Fixture {
    pub fn new() -> Self {
        let mut document = Document::with_version("1.7");
        let fonts = document.add_object(Dictionary::new());
        let resources = document.add_object(dictionary! { "Font" => fonts });
        let pages_id = document.new_object_id();
        Self {
            document,
            fonts,
            resources,
            pages_id,
            pages: Vec::new(),
            outlines: None,
        }
    }

    pub fn helvetica(&mut self, resource: &str) -> ObjectId {
        let font = self.document.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
            "Encoding" => "WinAnsiEncoding",
        });
        self.resource(resource, font);
        font
    }

    /// A Type 0 font with an Identity-H encoding. `unicode` maps 2-byte codes to text through a
    /// `/ToUnicode` `CMap`; an empty slice leaves `/ToUnicode` out.
    pub fn type0(&mut self, resource: &str, embedded: bool, unicode: &[(u16, &str)]) -> ObjectId {
        let mut descriptor = dictionary! {
            "Type" => "FontDescriptor",
            "FontName" => "Fixture",
            "Flags" => 4,
            "FontBBox" => vec![0.into(), 0.into(), 1000.into(), 1000.into()],
            "ItalicAngle" => 0,
            "Ascent" => 800,
            "Descent" => -200,
            "CapHeight" => 700,
            "StemV" => 80,
        };
        if embedded {
            let program = self
                .document
                .add_object(Stream::new(Dictionary::new(), vec![0u8; 8]));
            descriptor.set("FontFile2", program);
        }
        let descriptor = self.document.add_object(descriptor);
        let descendant = self.document.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "CIDFontType2",
            "BaseFont" => "Fixture",
            "CIDSystemInfo" => dictionary! {
                "Registry" => Object::string_literal("Adobe"),
                "Ordering" => Object::string_literal("Identity"),
                "Supplement" => 0,
            },
            "FontDescriptor" => descriptor,
            "CIDToGIDMap" => "Identity",
        });

        let mut font = dictionary! {
            "Type" => "Font",
            "Subtype" => "Type0",
            "BaseFont" => "Fixture",
            "Encoding" => "Identity-H",
            "DescendantFonts" => vec![Object::Reference(descendant)],
        };
        if !unicode.is_empty() {
            let cmap = self
                .document
                .add_object(Stream::new(Dictionary::new(), cmap(unicode).into_bytes()));
            font.set("ToUnicode", cmap);
        }
        let font = self.document.add_object(font);
        self.resource(resource, font);
        font
    }

    fn resource(&mut self, name: &str, font: ObjectId) {
        self.document
            .get_dictionary_mut(self.fonts)
            .expect("font dictionary")
            .set(name.as_bytes().to_vec(), font);
    }

    pub fn page(&mut self) {
        let content = self
            .document
            .add_object(Stream::new(Dictionary::new(), b"q Q".to_vec()));
        let page = self.document.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => self.pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Resources" => self.resources,
            "Contents" => content,
        });
        self.pages.push(page);
    }

    /// Adds a content stream that shows `operand` with resource `resource`.
    pub fn text(&mut self, resource: &str, operand: &str) {
        let content = format!("BT /{resource} 12 Tf 72 720 Td {operand} Tj ET");
        self.content(content.as_bytes());
    }

    /// Replaces the current page's content stream with raw operators.
    pub fn content(&mut self, bytes: &[u8]) {
        let content = self
            .document
            .add_object(Stream::new(Dictionary::new(), bytes.to_vec()));
        let page = *self.pages.last().expect("a page before its content");
        self.document
            .get_dictionary_mut(page)
            .expect("page dictionary")
            .set("Contents", content);
    }

    /// Places a form `XObject` on the current page. The form has its own resources holding a
    /// Helvetica font, so the page's own `/Font` dictionary does not mention it.
    pub fn form_with_helvetica(&mut self, resource: &str) {
        let font = self.document.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
            "Encoding" => "WinAnsiEncoding",
        });
        let fonts = self.document.add_object(dictionary! { resource => font });
        let resources = self.document.add_object(dictionary! { "Font" => fonts });
        let form = self.document.add_object(Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Form",
                "BBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
                "Resources" => resources,
            },
            b"q Q".to_vec(),
        ));
        self.document
            .get_dictionary_mut(self.resources)
            .expect("resource dictionary")
            .set("XObject", dictionary! { "Fm1" => form });
        self.content(b"q /Fm1 Do Q");
    }

    /// Adds an outline root with one item that points at the first page.
    pub fn outline(&mut self, title: &str) {
        let page = *self.pages.first().expect("a page before the outline");
        let root = self.document.new_object_id();
        let item = self.document.add_object(dictionary! {
            "Title" => Object::string_literal(title),
            "Parent" => root,
            "Dest" => vec![
                Object::Reference(page),
                Object::Name(b"Fit".to_vec()),
            ],
        });
        self.document.objects.insert(
            root,
            Object::Dictionary(dictionary! {
                "Type" => "Outlines",
                "First" => item,
                "Last" => item,
                "Count" => 1,
            }),
        );
        self.outlines = Some(root);
    }

    pub fn save(mut self) -> Vec<u8> {
        let pages = self.pages.clone();
        self.document.objects.insert(
            self.pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => pages
                    .iter()
                    .map(|id| Object::Reference(*id))
                    .collect::<Vec<_>>(),
                "Count" => pages.len() as i64,
            }),
        );

        let mut catalog = dictionary! {
            "Type" => "Catalog",
            "Pages" => self.pages_id,
        };
        if let Some(outlines) = self.outlines {
            catalog.set("Outlines", outlines);
        }
        let catalog = self.document.add_object(catalog);
        self.document.trailer.set("Root", catalog);

        let mut bytes = Vec::new();
        self.document
            .save_to(&mut bytes)
            .expect("a fixture PDF saves");
        bytes
    }
}

fn cmap(unicode: &[(u16, &str)]) -> String {
    let mut text = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n\
         1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    text.push_str(&format!("{} beginbfchar\n", unicode.len()));
    for (code, value) in unicode {
        let hex: String = value
            .encode_utf16()
            .map(|unit| format!("{unit:04X}"))
            .collect();
        text.push_str(&format!("<{code:04X}> <{hex}>\n"));
    }
    text.push_str("endbfchar\nendcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    text
}

/// Writes `bytes` under the test target directory and returns the path.
pub fn write(name: &str, bytes: &[u8]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("puzzle-verify");
    std::fs::create_dir_all(&dir).expect("the scratch directory is writable");
    let path = dir.join(name);
    std::fs::write(&path, bytes).expect("the fixture is writable");
    path
}
