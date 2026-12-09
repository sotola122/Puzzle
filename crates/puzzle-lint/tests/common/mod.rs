//! Helpers shared by the integration tests.

/// 1-based line and UTF-16 column of a UTF-16 offset.
pub fn position(text: &str, offset: usize) -> (u32, u32) {
    let (mut line, mut column, mut seen) = (1, 1, 0);
    for c in text.chars() {
        if seen >= offset {
            break;
        }
        seen += c.len_utf16();
        if c == '\n' {
            line += 1;
            column = 1;
        } else {
            column += c.len_utf16() as u32;
        }
    }
    (line, column)
}
