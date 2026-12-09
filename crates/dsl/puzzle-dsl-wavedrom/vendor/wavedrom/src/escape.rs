// Ported from https://github.com/coastalwhite/wavedrom-rs @ 8975d8e07b810edca143b9833b9aa9eeef5b6fd0
// (wavedrom/src/escape.rs, MIT OR Apache-2.0, Copyright 2023 Gijs Burghoorn); Puzzle changes in the design document.
use std::borrow::Cow;

pub fn escape_str(s: &str) -> Cow<str> {
    if !s.contains(['<', '>', '"', '&']) {
        return Cow::Borrowed(s);
    }

    let mut output = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '&' => output.push_str("&amp;"),
            _ => output.push(c),
        }
    }

    Cow::Owned(output)
}
