//! The font-embedding check: every font a page uses must carry its own font program.

use std::collections::HashSet;

use lopdf::{Dictionary, Document, Object, ObjectId};

use crate::Check;

/// One font dictionary found while walking the page resources.
struct Font {
    /// `/BaseFont` as written (a subset prefix such as `ABCDEF+` is kept); the resource name
    /// such as `F1` when the font has no `/BaseFont`.
    name: String,
    embedded: bool,
}

#[derive(Default)]
struct Scan {
    fonts: Vec<Font>,
    /// Font dictionaries already seen, by reference.
    seen_fonts: HashSet<ObjectId>,
    /// Directly written font dictionaries already seen, by `/BaseFont` and `/Subtype`.
    seen_inline: HashSet<(String, String)>,
    /// Resource dictionaries and form `XObjects` already walked.
    seen_resources: HashSet<ObjectId>,
}

pub(crate) fn check(document: &Document) -> Check {
    let mut scan = Scan::default();
    let mut error = None;

    'pages: for page in document.get_pages().into_values() {
        let (direct, referenced) = match document.get_page_resources(page) {
            Ok(resources) => resources,
            Err(why) => {
                error = Some(why);
                break 'pages;
            }
        };
        if let Some(resources) = direct {
            walk(document, resources, &mut scan);
        }
        for id in referenced {
            if !scan.seen_resources.insert(id) {
                continue;
            }
            if let Ok(resources) = document.get_dictionary(id) {
                walk(document, resources, &mut scan);
            }
        }
    }

    if let Some(error) = error {
        return Check::fail("fonts", format!("cannot read the fonts: {error}"));
    }

    let total = scan.fonts.len();
    let missing: Vec<&str> = scan
        .fonts
        .iter()
        .filter(|font| !font.embedded)
        .map(|font| font.name.as_str())
        .collect();

    if missing.is_empty() {
        let detail = if total == 0 {
            "no fonts".to_owned()
        } else {
            format!("{total} fonts, all embedded")
        };
        Check::pass("fonts", detail)
    } else {
        Check::fail(
            "fonts",
            format!(
                "{} of {total} fonts not embedded: {}",
                missing.len(),
                missing.join(", ")
            ),
        )
    }
}

fn walk(document: &Document, resources: &Dictionary, scan: &mut Scan) {
    if let Ok(fonts) = resources.get(b"Font")
        && let Some(fonts) = resolve(document, fonts).and_then(|object| object.as_dict().ok())
    {
        for (name, value) in fonts {
            add_font(document, name, value, scan);
        }
    }

    if let Ok(xobjects) = resources.get(b"XObject")
        && let Some(xobjects) = resolve(document, xobjects).and_then(|object| object.as_dict().ok())
    {
        for value in xobjects.iter().map(|(_, value)| value) {
            let Ok((Some(id), object)) = document.dereference(value) else {
                continue;
            };
            let Ok(stream) = object.as_stream() else {
                continue;
            };
            if name(&stream.dict, b"Subtype").as_deref() != Some("Form") {
                continue;
            }
            if !scan.seen_resources.insert(id) {
                continue;
            }
            if let Ok(resources) = stream.dict.get(b"Resources")
                && let Some(resources) =
                    resolve(document, resources).and_then(|object| object.as_dict().ok())
            {
                walk(document, resources, scan);
            }
        }
    }
}

fn add_font(document: &Document, resource: &[u8], value: &Object, scan: &mut Scan) {
    let Ok((id, object)) = document.dereference(value) else {
        return;
    };
    let Ok(dictionary) = object.as_dict() else {
        return;
    };

    let key = (
        name(dictionary, b"BaseFont").unwrap_or_default(),
        name(dictionary, b"Subtype").unwrap_or_default(),
    );
    match id {
        Some(id) => {
            if !scan.seen_fonts.insert(id) {
                return;
            }
        }
        None => {
            if !scan.seen_inline.insert(key) {
                return;
            }
        }
    }

    let name = name(dictionary, b"BaseFont")
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| String::from_utf8_lossy(resource).into_owned());
    scan.fonts.push(Font {
        embedded: is_embedded(document, dictionary),
        name,
    });
}

/// Whether this font carries an embedded font program. Type 3 fonts draw their glyphs from the
/// content stream, so they are embedded by construction; a Type 0 font delegates to its
/// descendants and is embedded only when every one of them is.
fn is_embedded(document: &Document, font: &Dictionary) -> bool {
    match name(font, b"Subtype").as_deref() {
        Some("Type3") => true,
        Some("Type0") => {
            let descendants = font
                .get(b"DescendantFonts")
                .ok()
                .and_then(|object| resolve(document, object))
                .and_then(|object| object.as_array().ok());
            match descendants {
                Some(descendants) if !descendants.is_empty() => descendants.iter().all(|font| {
                    resolve(document, font)
                        .and_then(|object| object.as_dict().ok())
                        .is_some_and(|font| described_embedded(document, font))
                }),
                _ => false,
            }
        }
        _ => described_embedded(document, font),
    }
}

/// A simple font is embedded when its descriptor holds a font file. The program's content is
/// not decoded; a stream for `/FontFile`, `/FontFile2` or `/FontFile3` is enough.
fn described_embedded(document: &Document, font: &Dictionary) -> bool {
    let Some(descriptor) = font
        .get(b"FontDescriptor")
        .ok()
        .and_then(|object| resolve(document, object))
        .and_then(|object| object.as_dict().ok())
    else {
        return false;
    };
    [b"FontFile".as_slice(), b"FontFile2", b"FontFile3"]
        .into_iter()
        .any(|key| {
            descriptor
                .get(key)
                .ok()
                .and_then(|object| resolve(document, object))
                .is_some_and(|object| object.as_stream().is_ok())
        })
}

fn resolve<'a>(document: &'a Document, object: &'a Object) -> Option<&'a Object> {
    document.dereference(object).ok().map(|(_, object)| object)
}

fn name(dictionary: &Dictionary, key: &[u8]) -> Option<String> {
    let name = dictionary.get(key).ok()?.as_name().ok()?;
    Some(String::from_utf8_lossy(name).into_owned())
}
