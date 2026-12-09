//! Rebuilding a draw.io HTML label as SVG text.
//!
//! draw.io writes a label as `<switch><foreignObject>HTML</foreignObject>
//! <text>…</text></switch>`. The `<text>` is meant for renderers without HTML,
//! but how good it is depends on the draw.io version. 32 lays the label out
//! itself: one `<tspan x y>` per line, wrapped to the label's width. 26 does
//! not: the lines of a label are joined with newlines inside one `<text>`,
//! which SVG renders as a single line, and a text that is long or has several
//! lines is cut short with `...` (`Unit A<br>CPU:100MHz<br>…` becomes
//! `Unit A...`). Typst draws that fallback, so the PDF lost content.
//!
//! [`rebuild`] reads the HTML label instead: its text with `<br>` and block
//! boundaries as line breaks, the size, family, colour, weight and slant of
//! every run, wrapped to the width the label's own styles give it. A fallback
//! that already says everything the label says (32's, or a single line that
//! fits) is kept as draw.io wrote it.
//!
//! The geometry is draw.io's own. The label is a flex container
//! (`width`, `height`, `padding-top`, `margin-left` give its box;
//! `justify-content` and `align-items` give the anchor) around one
//! `display: inline-block` `div` that holds the text. Widths come from a
//! table of average advances per kind of character, not from a font, so a
//! wrapped label can break a character earlier or later than a browser.

use std::fmt::Write as _;

/// The line-height draw.io writes when the label has none.
const DEFAULT_LINE_HEIGHT: f64 = 1.2;
/// Where a baseline sits in its line, below the middle, in font sizes.
const BASELINE_BELOW_MIDDLE: f64 = 0.3;
/// A line may be this much wider than the box before it is wrapped.
const WRAP_SLACK: f64 = 0.5;

/// The `<text>` that replaces `fallback` for the label `foreign` (the whole
/// `<foreignObject>` element), or `None` to keep `fallback`: when it already
/// has the label's text, when it is not a `<text>`, or when `foreign` is not a
/// label this module understands.
pub(crate) fn rebuild(foreign: &str, fallback: &str) -> Option<String> {
    if fallback.contains("<image") || fallback.matches("<text").count() > 1 {
        return None;
    }
    let label = Label::parse(foreign)?;
    let wanted = label.text();
    if wanted.is_empty() {
        return None;
    }
    let lines = label.layout();
    if fallback.contains("<text") {
        let drawn_by_draw_io = fallback.contains("<tspan");
        if fallback_text(fallback) == wanted && (drawn_by_draw_io || lines.len() == 1) {
            return None;
        }
    }
    Some(label.emit(&lines))
}

/// The text of a `<text>` fallback without whitespace, to compare with
/// [`Label::text`].
fn fallback_text(fallback: &str) -> String {
    let mut text = String::new();
    let mut rest = fallback;
    while let Some(open) = rest.find('<') {
        text.push_str(&rest[..open]);
        match rest[open..].find('>') {
            Some(close) => rest = &rest[open + close + 1..],
            None => return String::new(),
        }
    }
    text.push_str(rest);
    decode_entities(&text)
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
struct Style {
    /// px.
    size: f64,
    /// As written in the style, quotes normalised to `'`.
    family: Option<String>,
    color: Option<String>,
    bold: bool,
    italic: bool,
    decoration: Decoration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Decoration {
    underline: bool,
    strike: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Start,
    Center,
    End,
}

/// A logical line: the characters with the index of their style, and the
/// style a blank line takes its height from.
#[derive(Debug)]
struct Line {
    chars: Vec<(char, usize)>,
    blank: usize,
}

#[derive(Debug)]
struct Label {
    /// The flex container's box.
    left: f64,
    top: f64,
    width: f64,
    height: f64,
    justify: Place,
    align: Place,
    wrap: bool,
    line_height: f64,
    base: usize,
    styles: Vec<Style>,
    lines: Vec<Line>,
}

/// A line to draw.
struct Visual {
    chars: Vec<(char, usize)>,
    /// The largest font size on the line, px.
    size: f64,
}

impl Label {
    fn parse(foreign: &str) -> Option<Self> {
        let mut container: Option<Vec<(String, String)>> = None;
        let mut label: Option<Builder> = None;
        // Elements open inside the label `div`: the name, the style before it,
        // and whether it hides its content.
        let mut stack: Vec<(String, usize, bool)> = Vec::new();
        let mut hidden = 0usize;

        for token in tokens(foreign) {
            let Some(builder) = label.as_mut() else {
                if let Token::Open { name, attrs, .. } = &token
                    && name == "div"
                {
                    let style = style_of(attrs);
                    if container.is_none() {
                        // Vertical text is not laid out here.
                        if get(&style, "display").is_none_or(|d| !d.contains("flex"))
                            || get(&style, "writing-mode")
                                .is_some_and(|m| m.starts_with("vertical"))
                        {
                            return None;
                        }
                        container = Some(style);
                    } else if get(&style, "display").is_some_and(|d| d.contains("inline-block")) {
                        label = Some(Builder::new(&style));
                    }
                }
                continue;
            };
            match token {
                Token::Text(text) => {
                    if hidden == 0 {
                        builder.text(&decode_entities(text));
                    }
                }
                Token::Open {
                    name,
                    attrs,
                    self_closing,
                } => {
                    if name == "br" {
                        if hidden == 0 {
                            builder.finish(true);
                        }
                        continue;
                    }
                    if matches!(name.as_str(), "img" | "hr" | "wbr" | "input") {
                        continue;
                    }
                    if is_block(&name) {
                        builder.finish(false);
                    } else if matches!(name.as_str(), "td" | "th") {
                        builder.text(" ");
                    }
                    let before = builder.current;
                    let hides = builder.enter(&name, attrs);
                    if self_closing {
                        builder.current = before;
                        if is_block(&name) {
                            builder.finish(false);
                        }
                    } else {
                        hidden += usize::from(hides);
                        stack.push((name, before, hides));
                    }
                }
                Token::Close(name) => {
                    if let Some(at) = stack.iter().rposition(|(open, _, _)| *open == name) {
                        for (open, before, hides) in stack.drain(at..).rev() {
                            hidden -= usize::from(hides);
                            builder.current = before;
                            if is_block(&open) {
                                builder.finish(false);
                            }
                        }
                    } else if name == "div" {
                        // The label's own `div`.
                        break;
                    }
                }
            }
        }

        let container = container?;
        let mut builder = label?;
        builder.finish(false);
        let length = |key: &str| get(&container, key).and_then(|v| px(&v)).unwrap_or(0.0);
        let place = |key: &str, center: Place| match get(&container, key) {
            None => center,
            Some(value) => match value
                .trim_start_matches("unsafe ")
                .trim_start_matches("safe ")
                .trim()
            {
                "flex-start" | "start" | "left" | "top" => Place::Start,
                "flex-end" | "end" | "right" | "bottom" => Place::End,
                _ => Place::Center,
            },
        };
        Some(Self {
            left: length("margin-left"),
            top: length("padding-top"),
            width: length("width"),
            height: length("height"),
            justify: place("justify-content", Place::Center),
            align: place("align-items", Place::Center),
            wrap: builder.wrap,
            line_height: builder.line_height,
            base: builder.base,
            styles: builder.styles,
            lines: builder.lines,
        })
    }

    /// Every visible character, without whitespace.
    fn text(&self) -> String {
        self.lines
            .iter()
            .flat_map(|line| line.chars.iter())
            .map(|&(c, _)| c)
            .filter(|c| !c.is_ascii_whitespace())
            .collect()
    }

    /// The lines as they are drawn: wrapped to the box when the label wraps.
    fn layout(&self) -> Vec<Visual> {
        let mut visual = Vec::new();
        let wrap_at = (self.wrap && self.width > 1.0).then_some(self.width);
        for line in &self.lines {
            if line.chars.is_empty() {
                visual.push(self.visual(Vec::new(), line.blank));
                continue;
            }
            match wrap_at {
                Some(width) => {
                    for chars in self.wrap_line(&line.chars, width) {
                        visual.push(self.visual(chars, line.blank));
                    }
                }
                None => visual.push(self.visual(line.chars.clone(), line.blank)),
            }
        }
        visual
    }

    fn visual(&self, chars: Vec<(char, usize)>, blank: usize) -> Visual {
        let size = chars
            .iter()
            .map(|&(_, style)| self.styles[style].size)
            .reduce(f64::max)
            .unwrap_or(self.styles[blank].size);
        Visual { chars, size }
    }

    fn advance(&self, (c, style): (char, usize)) -> f64 {
        let style = &self.styles[style];
        let bold = if style.bold && c.is_ascii() {
            1.05
        } else {
            1.0
        };
        em(c) * style.size * bold
    }

    /// Breaks a line between words, between any two East Asian characters,
    /// and nowhere that Japanese line breaking forbids (a closing mark does
    /// not start a line, an opening one does not end it).
    fn wrap_line(&self, chars: &[(char, usize)], width: f64) -> Vec<Vec<(char, usize)>> {
        let mut atoms: Vec<(usize, usize)> = Vec::new();
        let mut at = 0;
        while at < chars.len() {
            let start = at;
            let c = chars[at].0;
            if c == ' ' || is_wide(c) {
                at += 1;
            } else {
                while at < chars.len() && chars[at].0 != ' ' && !is_wide(chars[at].0) {
                    at += 1;
                }
            }
            while at < chars.len() && NO_LINE_START.contains(chars[at].0) {
                at += 1;
            }
            match atoms.last_mut() {
                Some(last) if NO_LINE_END.contains(chars[last.1 - 1].0) => last.1 = at,
                _ => atoms.push((start, at)),
            }
        }

        let mut lines: Vec<Vec<(char, usize)>> = Vec::new();
        let mut line: Vec<(char, usize)> = Vec::new();
        let mut used = 0.0;
        for (start, end) in atoms {
            let atom = &chars[start..end];
            let size: f64 = atom.iter().map(|&c| self.advance(c)).sum();
            if atom[0].0 == ' ' {
                if !line.is_empty() {
                    line.extend_from_slice(atom);
                    used += size;
                }
                continue;
            }
            // `used` already holds the space before the word, so the space counts in the fit
            // test; it is dropped only when the break is taken.
            if !line.is_empty() && used + size > width + WRAP_SLACK {
                while line.last().is_some_and(|&(c, _)| c == ' ') {
                    line.pop();
                }
                lines.push(std::mem::take(&mut line));
                used = 0.0;
            }
            line.extend_from_slice(atom);
            used += size;
        }
        if !line.is_empty() {
            lines.push(line);
        }
        lines
    }

    /// The `<text>` element for `lines`.
    fn emit(&self, lines: &[Visual]) -> String {
        let base = &self.styles[self.base];
        let line_heights: Vec<f64> = lines.iter().map(|l| l.size * self.line_height).collect();
        let offsets: Vec<f64> = {
            let mut above = 0.0;
            lines
                .iter()
                .zip(&line_heights)
                .map(|(line, height)| {
                    let offset = above + height / 2.0 + BASELINE_BELOW_MIDDLE * line.size;
                    above += height;
                    offset
                })
                .collect()
        };
        let total: f64 = line_heights.iter().sum();
        let last = offsets.last().copied().unwrap_or(0.0);
        let first_top = match self.align {
            Place::Start => self.top,
            Place::Center => {
                self.top
                    + if self.height > 1.0 {
                        self.height / 2.0
                    } else {
                        0.0
                    }
                    - total / 2.0
            }
            Place::End => self.top + self.height - 1.0 - last,
        };
        let x = match (self.justify, self.width > 1.0) {
            (Place::Center, true) => self.left + self.width / 2.0,
            (Place::End, true) => self.left + self.width,
            _ => self.left,
        };
        let anchor = match self.justify {
            Place::Start => "start",
            Place::Center => "middle",
            Place::End => "end",
        };

        let x_text = num(x);
        let mut out = String::new();
        let y = first_top + offsets.first().copied().unwrap_or(0.0);
        let _ = write!(out, r#"<text x="{x_text}" y="{}""#, num(y));
        if let Some(color) = &base.color {
            let _ = write!(out, r#" fill="{}""#, attribute(color));
        }
        if let Some(family) = &base.family {
            let _ = write!(out, r#" font-family="{}""#, attribute(family));
        }
        let _ = write!(
            out,
            r#" font-size="{}px" text-anchor="{anchor}""#,
            num(base.size)
        );
        let _ = write!(out, "{}", Self::style_attributes(base, None));
        out.push('>');
        for (line, offset) in lines.iter().zip(&offsets) {
            let y = num(first_top + offset);
            let mut first = true;
            let mut at = 0;
            while at < line.chars.len() {
                let style = line.chars[at].1;
                let end = at
                    + line.chars[at..]
                        .iter()
                        .take_while(|&&(_, s)| s == style)
                        .count();
                let text: String = line.chars[at..end].iter().map(|&(c, _)| c).collect();
                out.push_str("<tspan");
                if first {
                    let _ = write!(out, r#" x="{x_text}" y="{y}""#);
                    first = false;
                }
                let _ = write!(
                    out,
                    "{}>{}</tspan>",
                    Self::run_attributes(&self.styles[style], base),
                    escape(&text)
                );
                at = end;
            }
        }
        out.push_str("</text>");
        out
    }

    /// `font-weight`, `font-style` and `text-decoration` of `style`, as
    /// attributes, those that differ from `against` when it is given.
    fn style_attributes(style: &Style, against: Option<&Style>) -> String {
        let mut out = String::new();
        if style.bold != against.is_some_and(|b| b.bold) {
            let _ = write!(
                out,
                r#" font-weight="{}""#,
                if style.bold { "bold" } else { "normal" }
            );
        }
        if style.italic != against.is_some_and(|b| b.italic) {
            let _ = write!(
                out,
                r#" font-style="{}""#,
                if style.italic { "italic" } else { "normal" }
            );
        }
        if style.decoration != against.map_or_else(Decoration::default, |s| s.decoration) {
            let mut value = Vec::new();
            if style.decoration.underline {
                value.push("underline");
            }
            if style.decoration.strike {
                value.push("line-through");
            }
            let _ = write!(
                out,
                r#" text-decoration="{}""#,
                if value.is_empty() {
                    "none".to_owned()
                } else {
                    value.join(" ")
                }
            );
        }
        out
    }

    /// What a run changes from the label's base style.
    fn run_attributes(style: &Style, base: &Style) -> String {
        let mut out = String::new();
        if style.color != base.color
            && let Some(color) = &style.color
        {
            let _ = write!(out, r#" fill="{}""#, attribute(color));
        }
        if style.family != base.family
            && let Some(family) = &style.family
        {
            let _ = write!(out, r#" font-family="{}""#, attribute(family));
        }
        if style.size != base.size {
            let _ = write!(out, r#" font-size="{}px""#, num(style.size));
        }
        out.push_str(&Self::style_attributes(style, Some(base)));
        out
    }
}

/// Collects the characters of the label `div` into lines.
struct Builder {
    styles: Vec<Style>,
    base: usize,
    current: usize,
    wrap: bool,
    line_height: f64,
    lines: Vec<Line>,
    line: Vec<(char, usize)>,
}

impl Builder {
    fn new(label_style: &[(String, String)]) -> Self {
        let mut builder = Self {
            styles: Vec::new(),
            base: 0,
            current: 0,
            wrap: false,
            line_height: DEFAULT_LINE_HEIGHT,
            lines: Vec::new(),
            line: Vec::new(),
        };
        let start = Style {
            size: 12.0,
            family: None,
            color: None,
            bold: false,
            italic: false,
            decoration: Decoration::default(),
        };
        let style = apply(start, label_style);
        builder.styles.push(style.clone());
        builder.wrap = get(label_style, "white-space")
            .is_some_and(|w| matches!(w.as_str(), "normal" | "pre-wrap" | "break-spaces"));
        if let Some(value) = get(label_style, "line-height") {
            builder.line_height = if let Some(pixels) = px(&value) {
                pixels / style.size
            } else {
                value.parse().unwrap_or(DEFAULT_LINE_HEIGHT)
            };
        }
        builder
    }

    /// Starts element `name` with the attributes `attrs`; true when it hides
    /// its content.
    fn enter(&mut self, name: &str, attrs: &str) -> bool {
        let mut style = self.styles[self.current].clone();
        match name {
            "b" | "strong" => style.bold = true,
            "i" | "em" | "cite" => style.italic = true,
            "u" | "ins" => style.decoration.underline = true,
            "s" | "strike" | "del" => style.decoration.strike = true,
            _ => {}
        }
        let mut css = style_of(attrs);
        if name == "font" {
            for (key, value) in attributes(attrs) {
                match key.as_str() {
                    "color" => css.insert(0, ("color".to_owned(), value)),
                    "face" => css.insert(0, ("font-family".to_owned(), value)),
                    _ => {}
                }
            }
        }
        let hides = get(&css, "display").is_some_and(|d| d == "none")
            || get(&css, "font-size").is_some_and(|s| px(&s).is_some_and(|p| p == 0.0));
        let style = apply(style, &css);
        self.current = self
            .styles
            .iter()
            .position(|s| *s == style)
            .unwrap_or_else(|| {
                self.styles.push(style);
                self.styles.len() - 1
            });
        hides
    }

    /// Adds text, collapsing whitespace as HTML does.
    fn text(&mut self, text: &str) {
        for c in text.chars() {
            if c.is_whitespace() && c != '\u{a0}' {
                if !self.line.is_empty() && self.line.last().is_some_and(|&(l, _)| l != ' ') {
                    self.line.push((' ', self.current));
                }
            } else {
                self.line.push((c, self.current));
            }
        }
    }

    /// Ends the line; an empty one only when `force`d (a `<br>`).
    fn finish(&mut self, force: bool) {
        while self.line.last().is_some_and(|&(c, _)| c == ' ') {
            self.line.pop();
        }
        if force || !self.line.is_empty() {
            self.lines.push(Line {
                chars: std::mem::take(&mut self.line),
                blank: self.current,
            });
        }
    }
}

fn is_block(name: &str) -> bool {
    matches!(
        name,
        "div"
            | "p"
            | "li"
            | "ul"
            | "ol"
            | "table"
            | "tr"
            | "blockquote"
            | "pre"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
    )
}

/// `style` applied to `style`: size, family, colour, weight, slant and
/// decoration.
fn apply(mut style: Style, css: &[(String, String)]) -> Style {
    for (key, value) in css {
        match key.as_str() {
            "font-size" => {
                if let Some(size) = px(value) {
                    style.size = size;
                }
            }
            "font-family" => style.family = Some(value.clone()),
            "color" => {
                style.color = Some(value.clone());
            }
            "font-weight" => {
                style.bold = value == "bold"
                    || value == "bolder"
                    || value.parse::<u32>().is_ok_and(|w| w >= 600);
            }
            "font-style" => style.italic = value == "italic" || value == "oblique",
            "text-decoration" | "text-decoration-line" => {
                style.decoration = Decoration {
                    underline: value.contains("underline"),
                    strike: value.contains("line-through"),
                };
            }
            _ => {}
        }
    }
    style
}

/// A length in px (`12px`, `9pt`, `0`).
fn px(value: &str) -> Option<f64> {
    let value = value.trim();
    if let Some(n) = value.strip_suffix("px") {
        n.trim().parse().ok()
    } else if let Some(n) = value.strip_suffix("pt") {
        n.trim().parse::<f64>().ok().map(|pt| pt * 4.0 / 3.0)
    } else {
        value.parse().ok().filter(|n: &f64| *n == 0.0)
    }
}

fn get(css: &[(String, String)], key: &str) -> Option<String> {
    css.iter()
        .rev()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.clone())
}

/// The `style` attribute of a tag as properties, in order.
fn style_of(attrs: &str) -> Vec<(String, String)> {
    let Some((_, style)) = attributes(attrs).into_iter().find(|(k, _)| k == "style") else {
        return Vec::new();
    };
    let mut properties = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (at, c) in style
        .char_indices()
        .chain(std::iter::once((style.len(), ';')))
    {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ';' if depth == 0 => {
                if let Some((key, value)) = style[start..at].split_once(':') {
                    properties.push((
                        key.trim().to_ascii_lowercase(),
                        value.trim().replace('"', "'"),
                    ));
                }
                start = at + 1;
            }
            _ => {}
        }
    }
    properties
}

/// The attributes of a tag, with entities decoded (`&quot;` becomes `"`, so
/// that a `style` can be split at its `;`).
fn attributes(attrs: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = attrs.trim_start();
    while !rest.is_empty() {
        let key_end = rest
            .find(|c: char| c == '=' || c.is_whitespace())
            .unwrap_or(rest.len());
        let key = rest[..key_end].to_ascii_lowercase();
        rest = rest[key_end..].trim_start();
        let mut value = String::new();
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            let (quote, body) = match after.chars().next() {
                Some(q @ ('"' | '\'')) => (Some(q), &after[1..]),
                _ => (None, after),
            };
            let end = match quote {
                Some(q) => body.find(q).unwrap_or(body.len()),
                None => body.find(char::is_whitespace).unwrap_or(body.len()),
            };
            value = decode_entities(&body[..end]);
            rest = body[(end + usize::from(quote.is_some())).min(body.len())..].trim_start();
        }
        if !key.is_empty() {
            out.push((key, value));
        }
    }
    out
}

enum Token<'a> {
    Text(&'a str),
    Open {
        name: String,
        attrs: &'a str,
        self_closing: bool,
    },
    Close(String),
}

/// A lenient tokenizer for the XHTML draw.io writes.
fn tokens(html: &str) -> Vec<Token<'_>> {
    let mut out = Vec::new();
    let mut rest = html;
    while !rest.is_empty() {
        let Some(open) = rest.find('<') else {
            out.push(Token::Text(rest));
            break;
        };
        if open > 0 {
            out.push(Token::Text(&rest[..open]));
        }
        rest = &rest[open..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.find("-->").map_or("", |end| &comment[end + 3..]);
            continue;
        }
        let mut quote = None;
        let mut end = None;
        for (at, c) in rest.char_indices().skip(1) {
            match (quote, c) {
                (None, '"' | '\'') => quote = Some(c),
                (Some(q), c) if c == q => quote = None,
                (None, '>') => {
                    end = Some(at);
                    break;
                }
                _ => {}
            }
        }
        let Some(end) = end else { break };
        let inner = &rest[1..end];
        rest = &rest[end + 1..];
        if let Some(name) = inner.strip_prefix('/') {
            out.push(Token::Close(name.trim().to_ascii_lowercase()));
        } else if !inner.starts_with(['!', '?']) {
            let name_end = inner
                .find(|c: char| c.is_whitespace() || c == '/')
                .unwrap_or(inner.len());
            let attrs = &inner[name_end..];
            out.push(Token::Open {
                name: inner[..name_end].to_ascii_lowercase(),
                attrs: attrs.trim_end_matches('/'),
                self_closing: attrs.trim_end().ends_with('/'),
            });
        }
    }
    out
}

fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let decoded = rest.find(';').filter(|&end| end <= 10).and_then(|end| {
            let name = &rest[1..end];
            let c = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some('\u{a0}'),
                _ => name.strip_prefix('#').and_then(|number| {
                    match number.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok(),
                        None => number.parse().ok(),
                    }
                    .and_then(char::from_u32)
                }),
            };
            c.map(|c| (c, end))
        });
        if let Some((c, end)) = decoded {
            out.push(c);
            rest = &rest[end + 1..];
        } else {
            out.push('&');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn attribute(value: &str) -> String {
    escape(value).replace('"', "&quot;")
}

/// A coordinate with at most one decimal.
fn num(value: f64) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    if rounded.fract() == 0.0 {
        format!("{}", rounded as i64)
    } else {
        format!("{rounded}")
    }
}

/// A character that may be broken after and before: East Asian text and
/// symbols.
fn is_wide(c: char) -> bool {
    matches!(u32::from(c),
        0x2460..=0x2BFF
        | 0x2E80..=0xA4CF
        | 0xAC00..=0xD7AF
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x20000..=0x3FFFF)
}

/// Marks that do not start a line.
const NO_LINE_START: &str =
    "、。，．）」』】〕〉》］｝！？：；・ー…‥ゝゞ々ぁぃぅぇぉっゃゅょゎァィゥェォッャュョヮ";
/// Marks that do not end a line.
const NO_LINE_END: &str = "（「『【〔〈《［｛";

/// The advance of a character in ems: an average of the common sans-serif and
/// serif faces for Latin text, one em for East Asian text.
fn em(c: char) -> f64 {
    match c {
        ' ' | '\u{a0}' => 0.28,
        'i' | 'j' | 'l' | '!' | '|' | '\'' | '.' | ',' | ':' | ';' | '`' => 0.27,
        'I' | 't' | 'f' | 'r' | '(' | ')' | '[' | ']' | '{' | '}' | '/' | '\\' | '-' | '"' => 0.36,
        'm' | 'w' | 'M' | 'W' | '@' | '%' => 0.85,
        'A'..='Z' => 0.66,
        '0'..='9' => 0.56,
        '\u{ff61}'..='\u{ff9f}' => 0.5,
        c if u32::from(c) < 0x2000 => 0.56,
        _ => 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(flex: &str, inner: &str, content: &str) -> String {
        format!(
            concat!(
                r#"<foreignObject style="overflow: visible; text-align: left;" pointer-events="none" width="100%" height="100%" requiredFeatures="http://www.w3.org/TR/SVG11/feature#Extensibility">"#,
                r#"<div xmlns="http://www.w3.org/1999/xhtml" style="display: flex; {flex}">"#,
                r#"<div style="box-sizing: border-box; font-size: 0; text-align: center; color: #172033; ">"#,
                r#"<div style="display: inline-block; {inner} line-height: 1.2; pointer-events: all; ">{content}</div>"#,
                r"</div></div></foreignObject>"
            ),
            flex = flex,
            inner = inner,
            content = content
        )
    }

    const CENTER_POINT: &str = "align-items: unsafe center; justify-content: unsafe center; width: 1px; height: 1px; padding-top: 100px; margin-left: 200px;";
    const NOWRAP: &str = "font-size: 16px; font-family: &quot;Sample Sans&quot;; color: #172033; white-space: nowrap;";

    fn truncated(text: &str) -> String {
        format!(
            r##"<text x="200" y="105" fill="#172033" font-size="16px" text-anchor="middle">{text}</text>"##
        )
    }

    #[test]
    fn a_label_with_line_breaks_gets_every_line() {
        let html = label(CENTER_POINT, NOWRAP, "Alpha one<br />Beta two<br />(Gamma)");
        let out = rebuild(&html, &truncated("Alpha one...")).unwrap();
        assert_eq!(
            out,
            concat!(
                r##"<text x="200" y="85.6" fill="#172033" font-family="'Sample Sans'" font-size="16px" text-anchor="middle">"##,
                r#"<tspan x="200" y="85.6">Alpha one</tspan><tspan x="200" y="104.8">Beta two</tspan>"#,
                r#"<tspan x="200" y="124">(Gamma)</tspan></text>"#
            )
        );
    }

    #[test]
    fn draw_io_26_newline_text_is_not_trusted() {
        // 26 joins the lines with a newline inside one `<text>`: one line in SVG.
        let html = label(CENTER_POINT, NOWRAP, "Alpha<br />Beta");
        let out = rebuild(&html, &truncated("Alpha&#xa;Beta")).unwrap();
        assert_eq!(out.matches("<tspan").count(), 2);
    }

    #[test]
    fn a_wrapped_label_is_broken_to_its_width() {
        let flex = "align-items: unsafe center; justify-content: unsafe center; width: 100px; height: 1px; padding-top: 50px; margin-left: 10px;";
        let inner = "font-size: 20px; color: #000000; white-space: normal; word-wrap: normal;";
        let html = label(flex, inner, "あいうえおかきくけこ");
        let out = rebuild(&html, &truncated("あいうえおかきくけこ")).unwrap();
        assert_eq!(
            out,
            concat!(
                r##"<text x="60" y="44" fill="#000000" font-size="20px" text-anchor="middle">"##,
                r#"<tspan x="60" y="44">あいうえお</tspan><tspan x="60" y="68">かきくけこ</tspan></text>"#
            )
        );
    }

    /// Lines of `content` wrapped in a box `width` px wide at 10 px (`00` is 11.2 px, a space 2.8).
    fn wrapped_lines(width: u32, content: &str) -> Vec<String> {
        let flex = format!(
            "align-items: unsafe center; justify-content: unsafe center; width: {width}px; height: 1px; padding-top: 50px; margin-left: 10px;"
        );
        let html = label(&flex, "font-size: 10px; white-space: normal;", content);
        let out = rebuild(&html, &truncated("00")).unwrap();
        out.split("</tspan>")
            .filter_map(|part| part.rsplit_once('>').map(|(_, text)| text.to_owned()))
            .filter(|text| !text.is_empty())
            .collect()
    }

    #[test]
    fn words_that_fill_the_width_exactly_stay_on_one_line() {
        // "00 00" is 25.2 px: within the 0.5 px slack of a 25 px box, a third word is not.
        assert_eq!(wrapped_lines(25, "00 00"), ["00 00"]);
        assert_eq!(wrapped_lines(25, "00 00 00 00"), ["00 00", "00 00"]);
    }

    #[test]
    fn the_space_between_words_counts_toward_the_width() {
        // The words are 22.4 px without the space and 25.2 px with it: too wide for 22 px.
        assert_eq!(wrapped_lines(22, "00 00 00"), ["00", "00", "00"]);
    }

    #[test]
    fn a_closing_mark_never_starts_a_line() {
        let flex = "align-items: unsafe center; justify-content: unsafe center; width: 100px; height: 1px; padding-top: 50px; margin-left: 10px;";
        let inner = "font-size: 20px; white-space: normal;";
        let html = label(flex, inner, "あいうえお）");
        let out = rebuild(&html, &truncated("あいうえお）")).unwrap();
        assert!(out.contains(">あいうえ</tspan>"), "{out}");
        assert!(out.contains(">お）</tspan>"), "{out}");
    }

    #[test]
    fn a_nowrap_label_is_not_wrapped() {
        let flex = "align-items: unsafe center; justify-content: unsafe center; width: 20px; height: 1px; padding-top: 50px; margin-left: 10px;";
        let html = label(flex, "font-size: 20px; white-space: nowrap;", "あいうえお");
        // Fits the fallback's single line: kept.
        assert_eq!(rebuild(&html, &truncated("あいうえお")), None);
    }

    #[test]
    fn a_fallback_with_the_whole_text_is_kept() {
        let html = label(CENTER_POINT, NOWRAP, "Alpha<br />Beta");
        let drawn = concat!(
            r#"<text x="200" y="90" text-anchor="middle"><tspan x="200" y="90">Alpha</tspan>"#,
            r#"<tspan x="200" y="109">Beta</tspan></text>"#
        );
        assert_eq!(rebuild(&html, drawn), None);
        let single = label(CENTER_POINT, NOWRAP, "Alpha");
        assert_eq!(rebuild(&single, &truncated("Alpha")), None);
    }

    #[test]
    fn text_hidden_in_the_label_is_not_drawn() {
        let content =
            r#"Port_3<span style="font-size: 0px; color: #fff;">%3Chidden%3Epasted</span>"#;
        let html = label(CENTER_POINT, NOWRAP, content);
        let out = rebuild(&html, &truncated("Port_3%3Chidden%3Epasted")).unwrap();
        assert!(out.contains(">Port_3</tspan>"), "{out}");
        assert!(!out.contains("pasted"));
    }

    #[test]
    fn nested_blocks_and_font_sizes_make_lines() {
        let content = concat!(
            r#"<font style="font-size: 16px;">Head</font><div><font style="font-size: 16px;"><br /></font></div>"#,
            r#"<div><div><font style="font-size: 16px;">Tail</font></div></div>"#
        );
        let html = label(
            "align-items: unsafe center; justify-content: unsafe center; width: 1px; height: 1px; padding-top: 300px; margin-left: 200px;",
            "font-size: 12px; white-space: normal;",
            content,
        );
        let out = rebuild(&html, &truncated("Head...")).unwrap();
        assert_eq!(
            out,
            concat!(
                r#"<text x="200" y="285.6" font-size="12px" text-anchor="middle">"#,
                r#"<tspan x="200" y="285.6" font-size="16px">Head</tspan>"#,
                r#"<tspan x="200" y="324" font-size="16px">Tail</tspan></text>"#
            )
        );
    }

    #[test]
    fn runs_keep_weight_and_entities_are_escaped() {
        let html = label(CENTER_POINT, NOWRAP, "<b>R&amp;D</b> x &lt; y");
        let out = rebuild(&html, &truncated("R&amp;D x &lt; y...")).unwrap();
        assert!(
            out.contains(r#"font-weight="bold">R&amp;D</tspan><tspan> x &lt; y</tspan>"#),
            "{out}"
        );
    }

    #[test]
    fn an_edge_label_is_anchored_at_its_bottom_and_end() {
        let flex = "align-items: unsafe flex-end; justify-content: unsafe flex-end; width: 1px; height: 1px; padding-top: 537px; margin-left: 95px;";
        let html = label(
            flex,
            "font-size: 11px; white-space: nowrap;",
            "One<div>Two</div>",
        );
        let out = rebuild(&html, &truncated("One...")).unwrap();
        assert_eq!(
            out,
            concat!(
                r#"<text x="95" y="523.8" font-size="11px" text-anchor="end">"#,
                r#"<tspan x="95" y="523.8">One</tspan><tspan x="95" y="537">Two</tspan></text>"#
            )
        );
    }

    #[test]
    fn a_label_that_is_not_understood_or_has_a_picture_is_left_alone() {
        assert_eq!(
            rebuild(
                "<foreignObject><div>x</div></foreignObject>",
                "<text>x</text>"
            ),
            None
        );
        let html = label(CENTER_POINT, NOWRAP, "A<br />B");
        assert_eq!(rebuild(&html, r#"<image x="1" y="2"/>"#), None);
    }

    #[test]
    fn vertical_text_is_left_to_draw_io() {
        let flex = "writing-mode: vertical-lr;width: 1px; height: 76px; padding-top: 242px; margin-left: 600px;";
        let html = label(flex, NOWRAP, "A<br />B");
        assert_eq!(rebuild(&html, &truncated("A...")), None);
    }

    #[test]
    fn a_label_without_any_fallback_is_rebuilt() {
        let html = label(CENTER_POINT, NOWRAP, "Solo");
        assert!(rebuild(&html, "").unwrap().contains(">Solo</tspan>"));
    }
}
