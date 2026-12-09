//! A deterministic SVG/XML writer.
//!
//! Attributes are written in insertion order, numbers with the JavaScript
//! formatting rules of [`crate::num`], text and attribute values escaped with
//! [`escape_xml`]. One element per line, no indentation: the TypeScript
//! libraries differ in layout and the goldens are compared structurally.

use crate::num::{js_number, to_fixed};
use crate::xml::escape_xml;

/// A value that can be written as an attribute. `None` writes nothing (the
/// `attr()` helper of Wireglyph skips `undefined` and `null` the same way).
pub trait AttrValue {
    fn render(&self) -> Option<String>;
}

impl AttrValue for &str {
    fn render(&self) -> Option<String> {
        Some(escape_xml(self))
    }
}

impl AttrValue for String {
    fn render(&self) -> Option<String> {
        Some(escape_xml(self))
    }
}

impl AttrValue for &String {
    fn render(&self) -> Option<String> {
        Some(escape_xml(self))
    }
}

impl AttrValue for f64 {
    /// Written like a JavaScript number in a template string.
    fn render(&self) -> Option<String> {
        Some(js_number(*self))
    }
}

macro_rules! integer_attr {
    ($($t:ty),*) => {$(
        impl AttrValue for $t {
            fn render(&self) -> Option<String> {
                Some(self.to_string())
            }
        }
    )*};
}
integer_attr!(i32, i64, u8, u16, u32, u64, usize);

impl<T: AttrValue> AttrValue for Option<T> {
    fn render(&self) -> Option<String> {
        self.as_ref().and_then(AttrValue::render)
    }
}

/// An ordered attribute list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Attrs {
    items: Vec<(String, String)>,
}

impl Attrs {
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends `name="value"`; nothing for `None`. Setting a name twice writes
    /// it twice (invalid XML); renderers build each list once.
    #[must_use]
    #[allow(
        clippy::needless_pass_by_value,
        reason = "callers pass numbers and string literals by value; AttrValue is implemented for those"
    )]
    pub fn set(mut self, name: &str, value: impl AttrValue) -> Self {
        if let Some(text) = value.render() {
            self.items.push((name.to_owned(), text));
        }
        self
    }

    /// Appends a number written with `toFixed(digits)`.
    #[must_use]
    pub fn fixed(mut self, name: &str, value: f64, digits: u32) -> Self {
        self.items.push((name.to_owned(), to_fixed(value, digits)));
        self
    }

    /// Appends an already-escaped value verbatim (a `points` list, a `d` path).
    #[must_use]
    pub fn raw(mut self, name: &str, value: impl Into<String>) -> Self {
        self.items.push((name.to_owned(), value.into()));
        self
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    fn write_to(&self, out: &mut String) {
        for (name, value) in &self.items {
            out.push(' ');
            out.push_str(name);
            out.push_str("=\"");
            out.push_str(value);
            out.push('"');
        }
    }
}

/// Builds an SVG document element by element.
#[derive(Debug, Default)]
pub struct SvgWriter {
    out: String,
    open: Vec<String>,
}

impl SvgWriter {
    pub fn new() -> Self {
        Self::default()
    }

    /// `<name attrs>` and remembers `name` for [`SvgWriter::close`].
    pub fn open(&mut self, name: &str, attrs: &Attrs) -> &mut Self {
        self.start_tag(name, attrs, ">");
        self.out.push('\n');
        self.open.push(name.to_owned());
        self
    }

    /// `</name>` for the innermost open element. Does nothing if none is open.
    pub fn close(&mut self) -> &mut Self {
        if let Some(name) = self.open.pop() {
            self.out.push_str("</");
            self.out.push_str(&name);
            self.out.push_str(">\n");
        }
        self
    }

    /// `<name attrs/>`.
    pub fn empty(&mut self, name: &str, attrs: &Attrs) -> &mut Self {
        self.start_tag(name, attrs, "/>");
        self.out.push('\n');
        self
    }

    /// `<name attrs>text</name>` with the text escaped.
    pub fn text(&mut self, name: &str, attrs: &Attrs, text: &str) -> &mut Self {
        self.start_tag(name, attrs, ">");
        self.out.push_str(&escape_xml(text));
        self.out.push_str("</");
        self.out.push_str(name);
        self.out.push_str(">\n");
        self
    }

    /// `<name attrs>content</name>` with the content verbatim (nested markup,
    /// a pre-escaped label, a `<![CDATA[...]]>` section).
    pub fn raw_element(&mut self, name: &str, attrs: &Attrs, content: &str) -> &mut Self {
        self.start_tag(name, attrs, ">");
        self.out.push_str(content);
        self.out.push_str("</");
        self.out.push_str(name);
        self.out.push_str(">\n");
        self
    }

    /// Appends `markup` followed by a newline, unchecked.
    pub fn raw(&mut self, markup: &str) -> &mut Self {
        self.out.push_str(markup);
        self.out.push('\n');
        self
    }

    /// Closes every element still open and returns the document.
    pub fn finish(mut self) -> String {
        while !self.open.is_empty() {
            self.close();
        }
        self.out
    }

    fn start_tag(&mut self, name: &str, attrs: &Attrs, end: &str) {
        self.out.push('<');
        self.out.push_str(name);
        attrs.write_to(&mut self.out);
        self.out.push_str(end);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attributes_keep_insertion_order_and_skip_none() {
        let attrs = Attrs::new()
            .set("x", 10.0)
            .set("y", 47.611_999_999_999_995)
            .set("class", Some("a&b"))
            .set("data-none", None::<&str>)
            .set("n", 3_u32)
            .fixed("h", 2.0, 2)
            .raw("points", "0,0 1,1");
        let mut w = SvgWriter::new();
        w.empty("rect", &attrs);
        assert_eq!(
            w.finish(),
            "<rect x=\"10\" y=\"47.611999999999995\" class=\"a&amp;b\" n=\"3\" h=\"2.00\" points=\"0,0 1,1\"/>\n"
        );
    }

    #[test]
    fn nesting_and_finish_close_everything() {
        let mut w = SvgWriter::new();
        w.open("svg", &Attrs::new().set("width", 5.0));
        w.open("g", &Attrs::new());
        w.text("text", &Attrs::new().set("x", 1.0), "a < b");
        // `g` and `svg` are closed by finish.
        assert_eq!(
            w.finish(),
            "<svg width=\"5\">\n<g>\n<text x=\"1\">a &lt; b</text>\n</g>\n</svg>\n"
        );
    }

    #[test]
    fn raw_content_is_not_escaped() {
        let mut w = SvgWriter::new();
        w.raw_element("style", &Attrs::new(), "<![CDATA[.a{b:c}]]>");
        w.raw("<!-- x -->");
        assert_eq!(
            w.finish(),
            "<style><![CDATA[.a{b:c}]]></style>\n<!-- x -->\n"
        );
    }

    #[test]
    fn close_without_open_is_a_no_op() {
        let mut w = SvgWriter::new();
        w.close();
        assert_eq!(w.finish(), "");
    }

    #[test]
    fn same_calls_give_same_bytes() {
        let build = || {
            let mut w = SvgWriter::new();
            w.open("svg", &Attrs::new().set("viewBox", "0 0 1 1"));
            w.empty("circle", &Attrs::new().set("r", 0.1 + 0.2));
            w.finish()
        };
        assert_eq!(build(), build());
    }
}
