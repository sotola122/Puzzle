//! Making a draw.io SVG export something Typst can draw.
//!
//! draw.io writes every label as
//! `<switch><foreignObject>…HTML…</foreignObject>FALLBACK</switch>`, where
//! FALLBACK is an SVG `<text>` of the label (plain labels) or an `<image>`
//! with a PNG of it (HTML labels with markup). A browser takes the
//! `foreignObject`; a renderer without HTML support takes the fallback, and
//! Typst's is one of those: it draws the fallback, but warns about the
//! `foreignObject` that is in the file. So the `foreignObject` is cut out and
//! the fallback stays, which keeps the text, wrapping, bold and colour as
//! draw.io laid them out. That holds for draw.io 32. draw.io 26 writes a
//! `<text>` that joins the lines of a label with newlines (one line in SVG) and
//! cuts a long label with `...`; [`label::rebuild`] draws such a label from its
//! HTML instead, and leaves a complete fallback as it is. The last element of such a file is a second
//! `switch` whose only content is the link text "Text is not SVG - cannot
//! display"; Typst draws that text at the foot of the figure, so it goes too.
//!
//! A `switch` without a fallback (nothing but the `foreignObject`) is left as
//! it is: removing the `foreignObject` would delete the label. Its file keeps
//! the notice and the warning, which is the truth about it.
//!
//! Colours: draw.io 26 and later write them as `light-dark(light, dark)` and
//! `var(--ge-…, fallback)`, which Typst's SVG reader does not resolve and
//! paints black. [`light_colors`] writes the light value and the fallback
//! instead, for every draw.io version. (`--theme light` would do the same on
//! draw.io 32, but 26 has `--svg-theme`, which still writes `light-dark(`, and
//! takes an unknown `--theme` as an input file name.)
//!
//! Pages: [`split_pages`] cuts a multi-page `.drawio` into one file per page,
//! so that no page-selection flag is needed (`--page-index` counts from 0
//! before draw.io 27.0.2 and from 1 after).

use crate::label;

const SWITCH_OPEN: &str = "<switch>";
const SWITCH_CLOSE: &str = "</switch>";
const FOREIGN_OPEN: &str = "<foreignObject";
const FOREIGN_CLOSE: &str = "</foreignObject>";
/// Present in the link of the "Text is not SVG" switch only.
const NOTICE_MARK: &str = "svg-export-text-problems";

/// Cuts the `foreignObject` out of every label that has a fallback, and drops
/// the "Text is not SVG" notice when no label is left without one.
pub(crate) fn use_fallback_labels(svg: &str) -> String {
    let mut out = String::with_capacity(svg.len());
    let mut notices = Vec::new();
    let mut unconverted = false;
    let mut rest = svg;
    while let Some(open) = rest.find(SWITCH_OPEN) {
        let body_start = open + SWITCH_OPEN.len();
        let Some(body_len) = rest[body_start..].find(SWITCH_CLOSE) else {
            // Not well-formed: leave the file alone rather than guess.
            return svg.to_owned();
        };
        let body = &rest[body_start..body_start + body_len];
        if body.contains("<switch") {
            return svg.to_owned();
        }
        out.push_str(&rest[..open]);
        if body.contains(NOTICE_MARK) {
            // Position of the notice in `out`, to cut it out later if the
            // labels are all converted.
            notices.push((
                out.len(),
                &rest[open..body_start + body_len + SWITCH_CLOSE.len()],
            ));
        } else if let Some(converted) = convert_label(body) {
            out.push_str(&converted);
        } else {
            if body.contains(FOREIGN_OPEN) {
                unconverted = true;
            }
            out.push_str(SWITCH_OPEN);
            out.push_str(body);
            out.push_str(SWITCH_CLOSE);
        }
        rest = &rest[body_start + body_len + SWITCH_CLOSE.len()..];
    }
    out.push_str(rest);
    if unconverted {
        // Put the notices back where they were (they are rare: one per file).
        for (position, text) in notices.into_iter().rev() {
            out.insert_str(position, text);
        }
    }
    out
}

/// The body of a label `switch` without its `foreignObject`, when there is a
/// `foreignObject` and a `text` or an `image` after it, or the label can be
/// rebuilt from its HTML. A `<text>` that lacks what the HTML label says
/// (draw.io 26 cuts and joins lines) is replaced by [`label::rebuild`].
fn convert_label(body: &str) -> Option<String> {
    let start = body.find(FOREIGN_OPEN)?;
    let end = start + body[start..].find(FOREIGN_CLOSE)? + FOREIGN_CLOSE.len();
    let fallback = &body[end..];
    let rebuilt = label::rebuild(&body[start..end], fallback);
    if rebuilt.is_none() && !fallback.contains("<image") && !fallback.contains("<text") {
        return None;
    }
    Some(format!(
        "{}{}",
        &body[..start],
        rebuilt.as_deref().unwrap_or(fallback)
    ))
}

/// Writes the light value of every `light-dark(light, dark)` and the
/// fallback of every `var(--ge-…, fallback)` (draw.io's own adaptive-colour
/// variables). Anything else is left as it is.
pub(crate) fn light_colors(svg: &str) -> String {
    let lit = replace_call(svg, "light-dark", |args| {
        split_top_level(args).map(|(first, _)| first.trim().to_owned())
    });
    replace_call(&lit, "var", |args| {
        let (name, fallback) = split_top_level(args)?;
        name.trim()
            .starts_with("--ge-")
            .then(|| fallback.trim().to_owned())
    })
}

/// Replaces every call `name(args)` for which `replace(args)` has a value by
/// that value. Calls are matched by balanced parentheses.
fn replace_call(text: &str, name: &str, replace: impl Fn(&str) -> Option<String>) -> String {
    let needle = format!("{name}(");
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(&needle) {
        let args_start = at + needle.len();
        let word_start = rest[..at]
            .chars()
            .next_back()
            .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        let close = word_start
            .then(|| matching_paren(&rest[args_start..]))
            .flatten();
        let replaced = close.and_then(|close| {
            replace(&rest[args_start..args_start + close]).map(|value| (close, value))
        });
        if let Some((close, value)) = replaced {
            out.push_str(&rest[..at]);
            out.push_str(&value);
            rest = &rest[args_start + close + 1..];
        } else {
            out.push_str(&rest[..args_start]);
            rest = &rest[args_start..];
        }
    }
    out.push_str(rest);
    out
}

/// The offset of the `)` that closes the call whose arguments start `args`.
fn matching_paren(args: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (at, c) in args.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => return Some(at),
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// `a, b` split at the first comma that is not inside parentheses.
fn split_top_level(args: &str) -> Option<(&str, &str)> {
    let mut depth = 0usize;
    for (at, c) in args.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => return Some((&args[..at], &args[at + 1..])),
            _ => {}
        }
    }
    None
}

/// The `<diagram>` elements of a `.drawio` file, as byte ranges.
fn diagram_spans(drawio: &str) -> Vec<(usize, usize)> {
    const OPEN: &str = "<diagram";
    const CLOSE: &str = "</diagram>";
    let mut spans = Vec::new();
    let mut from = 0;
    while let Some(found) = drawio[from..].find(OPEN) {
        let start = from + found;
        let after = start + OPEN.len();
        if !drawio[after..].starts_with(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/') {
            from = after;
            continue;
        }
        let Some(tag_end) = tag_end(drawio, after) else {
            break;
        };
        let end = if drawio[..tag_end].ends_with('/') {
            tag_end + 1
        } else if let Some(close) = drawio[tag_end..].find(CLOSE) {
            tag_end + close + CLOSE.len()
        } else {
            break;
        };
        spans.push((start, end));
        from = end;
    }
    spans
}

/// The offset of the `>` that ends the tag whose attributes start at `from`
/// (a `>` inside a quoted value does not count).
fn tag_end(text: &str, from: usize) -> Option<usize> {
    let mut quote = None;
    for (at, c) in text[from..].char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, '>') => return Some(from + at),
            _ => {}
        }
    }
    None
}

/// One complete `.drawio` file per page when there are several pages (the
/// file's own `<mxfile>` tag, one `<diagram>`), `None` for a single page.
pub(crate) fn split_pages(drawio: &str) -> Option<Vec<String>> {
    let spans = diagram_spans(drawio);
    if spans.len() < 2 {
        return None;
    }
    let header = &drawio[..spans[0].0];
    let header = if header.contains("<mxfile") {
        header
    } else {
        "<mxfile>"
    };
    Some(
        spans
            .iter()
            .map(|&(start, end)| format!("{header}{}</mxfile>", &drawio[start..end]))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const LABEL: &str = concat!(
        r#"<g><switch><foreignObject width="100%"><div xmlns="http://www.w3.org/1999/xhtml">S1</div>"#,
        r#"</foreignObject><image x="1" y="2" width="3" height="4" xlink:href="data:image/png;base64,AA=="/></switch></g>"#
    );
    const NOTICE: &str = concat!(
        r#"<switch><g requiredFeatures="http://www.w3.org/TR/SVG11/feature#Extensibility"/>"#,
        r#"<a xlink:href="https://www.drawio.com/doc/faq/svg-export-text-problems"><text>Text is not SVG - cannot display</text></a></switch>"#
    );

    #[test]
    fn a_label_keeps_its_fallback_and_loses_the_foreign_object() {
        let svg = format!("<svg>{LABEL}{LABEL}{NOTICE}</svg>");
        let out = use_fallback_labels(&svg);
        assert_eq!(
            out,
            concat!(
                r#"<svg><g><image x="1" y="2" width="3" height="4" xlink:href="data:image/png;base64,AA=="/></g>"#,
                r#"<g><image x="1" y="2" width="3" height="4" xlink:href="data:image/png;base64,AA=="/></g></svg>"#
            )
        );
    }

    #[test]
    fn a_text_fallback_counts_like_an_image() {
        let label = concat!(
            r#"<g><switch><foreignObject><div>S</div></foreignObject>"#,
            r#"<text x="1" y="2"><tspan>S</tspan></text></switch></g>"#
        );
        let out = use_fallback_labels(&format!("<svg>{label}{NOTICE}</svg>"));
        assert_eq!(
            out,
            r#"<svg><g><text x="1" y="2"><tspan>S</tspan></text></g></svg>"#
        );
    }

    /// draw.io 26: the lines joined with a newline, a long label cut with `...`.
    fn label_26(html: &str, fallback_text: &str) -> String {
        format!(
            concat!(
                r#"<g><switch><foreignObject style="overflow: visible; text-align: left;" pointer-events="none" width="100%" height="100%" requiredFeatures="http://www.w3.org/TR/SVG11/feature#Extensibility">"#,
                r#"<div xmlns="http://www.w3.org/1999/xhtml" style="display: flex; align-items: unsafe center; justify-content: unsafe center; width: 1px; height: 1px; padding-top: 100px; margin-left: 200px;">"#,
                r#"<div style="box-sizing: border-box; font-size: 0; text-align: center; color: #112233; ">"#,
                r#"<div style="display: inline-block; font-size: 10px; font-family: &quot;Sample Sans&quot;; color: #112233; line-height: 1.2; pointer-events: all; white-space: nowrap; ">{html}</div>"#,
                r"</div></div></foreignObject>",
                r##"<text x="200" y="103" fill="#112233" font-family="&quot;Sample Sans&quot;" font-size="10px" text-anchor="middle">{text}</text></switch></g>"##
            ),
            html = html,
            text = fallback_text
        )
    }

    #[test]
    fn a_label_draw_io_26_cut_short_keeps_all_its_lines() {
        let label = label_26("Alpha<br />Beta<br />Gamma", "Alpha...");
        let out = use_fallback_labels(&format!("<svg>{label}{NOTICE}</svg>"));
        assert!(!out.contains("foreignObject") && !out.contains("Text is not SVG"));
        assert!(!out.contains("..."));
        for line in ["Alpha", "Beta", "Gamma"] {
            assert!(out.contains(&format!(">{line}</tspan>")), "{out}");
        }
        assert_eq!(out.matches("<tspan").count(), 3);
    }

    #[test]
    fn a_fallback_that_draw_io_laid_out_is_kept_byte_for_byte() {
        let fallback = concat!(
            r##"<text x="200" y="95" fill="#112233" font-size="10px" text-anchor="middle">"##,
            r#"<tspan x="200" y="95">Alpha</tspan><tspan x="200" y="107">Beta</tspan></text>"#
        );
        let label = label_26("Alpha<br />Beta", "").replace(
            r##"<text x="200" y="103" fill="#112233" font-family="&quot;Sample Sans&quot;" font-size="10px" text-anchor="middle"></text>"##,
            fallback,
        );
        let out = use_fallback_labels(&format!("<svg>{label}{NOTICE}</svg>"));
        assert_eq!(out, format!("<svg><g>{fallback}</g></svg>"));
    }

    #[test]
    fn a_label_without_a_fallback_is_left_alone_with_the_notice() {
        let bare = r"<g><switch><foreignObject><div>x</div></foreignObject></switch></g>";
        let svg = format!("<svg>{LABEL}{bare}{NOTICE}</svg>");
        let out = use_fallback_labels(&svg);
        assert!(out.contains(bare));
        assert!(out.contains("Text is not SVG"));
        // The label that had a fallback is still converted.
        assert_eq!(out.matches("<foreignObject").count(), 1);
        assert_eq!(out.matches("<image").count(), 1);
    }

    #[test]
    fn a_file_without_switches_is_unchanged() {
        let svg = r#"<svg><image x="0"/><text>a</text></svg>"#;
        assert_eq!(use_fallback_labels(svg), svg);
    }

    #[test]
    fn an_unclosed_switch_leaves_the_file_unchanged() {
        let svg = "<svg><switch><foreignObject></foreignObject></svg>";
        assert_eq!(use_fallback_labels(svg), svg);
    }

    #[test]
    fn pages_are_the_diagram_elements() {
        let one = r#"<mxfile><diagram id="a" name="A"><mxGraphModel/></diagram></mxfile>"#;
        let three = r#"<mxfile><diagram id="a"/><diagram
 id="b"></diagram><diagram>x</diagram></mxfile>"#;
        assert_eq!(diagram_spans(one).len(), 1);
        assert_eq!(diagram_spans(three).len(), 3);
        assert_eq!(diagram_spans("<mxGraphModel/>").len(), 0);
        assert_eq!(diagram_spans("<diagrams/>").len(), 0);
    }

    #[test]
    fn light_dark_gives_its_first_argument_whatever_it_is_made_of() {
        let svg = concat!(
            r#"style="fill: light-dark(rgb(245, 245, 255), rgb(25, 25, 33)); "#,
            r#"stroke: light-dark(#000000, #ffffff); color: light-dark(#fff, var(--ge-dark-color, #121212))""#
        );
        assert_eq!(
            light_colors(svg),
            r#"style="fill: rgb(245, 245, 255); stroke: #000000; color: #fff""#
        );
    }

    #[test]
    fn only_the_adaptive_variables_of_draw_io_are_replaced_by_their_fallback() {
        let svg = "a: var(--ge-adaptive-fg, #0000ff); b: var(--mine, red); c: xvar(--ge-x, 1)";
        assert_eq!(
            light_colors(svg),
            "a: #0000ff; b: var(--mine, red); c: xvar(--ge-x, 1)"
        );
    }

    #[test]
    fn colours_that_cannot_be_read_are_left_alone() {
        for svg in [
            "light-dark(one)",
            "light-dark(a, b",
            "no colours here",
            "mylight-dark(a, b)",
        ] {
            assert_eq!(light_colors(svg), svg);
        }
    }

    #[test]
    fn a_multi_page_file_splits_into_one_file_per_page() {
        let file = concat!(
            r#"<?xml version="1.0"?><mxfile host="x"><diagram id="a" name="A>B">"#,
            r#"<mxGraphModel/></diagram><diagram id="b"/><diagram id="c">zip</diagram></mxfile>"#
        );
        let pages = split_pages(file).unwrap();
        assert_eq!(pages.len(), 3);
        let header = r#"<?xml version="1.0"?><mxfile host="x">"#;
        assert_eq!(
            pages[0],
            format!(r#"{header}<diagram id="a" name="A>B"><mxGraphModel/></diagram></mxfile>"#)
        );
        assert_eq!(pages[1], format!(r#"{header}<diagram id="b"/></mxfile>"#));
        assert_eq!(
            pages[2],
            format!(r#"{header}<diagram id="c">zip</diagram></mxfile>"#)
        );
    }

    #[test]
    fn a_single_page_file_is_not_split() {
        assert_eq!(split_pages(r#"<mxfile><diagram id="a"/></mxfile>"#), None);
        assert_eq!(split_pages("<mxGraphModel/>"), None);
    }
}
