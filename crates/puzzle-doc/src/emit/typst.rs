//! Typst strings that are written by hand: template calls, figures, images.

use std::fmt::Write as _;

/// A Typst string literal.
pub(crate) fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `alert(kind:, title:)[...]`. `kind` is lower case; `inner` is Typst markup.
pub(crate) fn alert(kind: &str, title: &str, inner: &str) -> String {
    let title = if title.is_empty() {
        String::new()
    } else {
        format!(", title: {}", quoted(title))
    };
    format!("#alert(kind: {}{title})[\n{inner}\n]", quoted(kind))
}

/// `table-block(compact:, keep:, landscape:)[...]`.
pub(crate) fn table_block(compact: bool, keep: bool, landscape: bool, inner: &str) -> String {
    format!("#table-block(compact: {compact}, keep: {keep}, landscape: {landscape})[\n{inner}\n]")
}

/// `image(path, alt: ...)`; `alt` is left out when empty. No width or height: Typst
/// uses the natural size of the file and shrinks it to the container.
pub(crate) fn image(path: &str, alt: &str) -> String {
    let mut out = format!("image({}", quoted(path));
    if !alt.is_empty() {
        let _ = write!(out, ", alt: {}", quoted(alt));
    }
    out.push(')');
    out
}

/// One image, or several stacked from top to bottom.
pub(crate) fn picture(images: &[(&str, &str)]) -> String {
    match images {
        [(path, alt)] => image(path, alt),
        many => {
            let items: Vec<String> = many.iter().map(|(p, a)| image(p, a)).collect();
            format!("stack(dir: ttb, spacing: 4mm, {})", items.join(", "))
        }
    }
}

/// A numbered figure. `caption` is Typst markup, empty for "number only".
pub(crate) fn figure(images: &[(&str, &str)], caption: &str) -> String {
    format!(
        "#figure(\n  {},\n  kind: image,\n  caption: [{caption}],\n)",
        picture(images)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoting() {
        assert_eq!(quoted("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
    }

    #[test]
    fn alert_call() {
        assert_eq!(alert("note", "", "x"), "#alert(kind: \"note\")[\nx\n]");
        assert_eq!(
            alert("tip", "題", "x"),
            "#alert(kind: \"tip\", title: \"題\")[\nx\n]"
        );
    }

    #[test]
    fn figures() {
        assert_eq!(
            figure(&[("/target/a.svg", "代替")], "題"),
            "#figure(\n  image(\"/target/a.svg\", alt: \"代替\"),\n  kind: image,\n  caption: [題],\n)"
        );
        assert_eq!(
            picture(&[("/gen/a.svg", ""), ("/gen/b.svg", "")]),
            "stack(dir: ttb, spacing: 4mm, image(\"/gen/a.svg\"), image(\"/gen/b.svg\"))"
        );
    }
}
