//! The few JavaScript string and number semantics the TypeScript relies on.
//!
//! `String.prototype.trim`, `\s` and `Number(text)` differ from Rust's
//! `str::trim`, `\s` and `str::parse` in corner cases (U+FEFF is white space in
//! JavaScript, U+0085 is not; `Number("")` is 0, `Number("0x10")` is 16). The
//! parsers use these helpers so that every input reaches the same branch as in
//! the original.

/// `WhiteSpace` or `LineTerminator` of ECMAScript: what `\s` and `trim()` match.
pub(crate) fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// The same set as a regex character-class body (without the brackets).
pub(crate) const SPACE_CLASS: &str =
    r"\t\n\x0B\f\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}";

/// `text.trim()`.
pub(crate) fn trim(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// `text.trimEnd()`.
pub(crate) fn trim_end(text: &str) -> &str {
    text.trim_end_matches(is_space)
}

/// The text after `^key\s*:` (case-insensitive, ASCII key), if `text` starts
/// with it. `text.replace(/^key\s*:/i, "")` without the replace.
pub(crate) fn after_key<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let head = text.as_bytes().get(..key.len())?;
    if !head.eq_ignore_ascii_case(key.as_bytes()) {
        return None;
    }
    let rest = text[key.len()..].trim_start_matches(is_space);
    rest.strip_prefix(':')
}

/// `Number(text)`.
pub(crate) fn number(text: &str) -> f64 {
    let t = trim(text);
    if t.is_empty() {
        return 0.0;
    }
    let bytes = t.as_bytes();
    if bytes.len() > 2 && bytes[0] == b'0' {
        let radix = match bytes[1] {
            b'x' | b'X' => Some(16),
            b'o' | b'O' => Some(8),
            b'b' | b'B' => Some(2),
            _ => None,
        };
        if let Some(radix) = radix {
            return int_digits(&t[2..], radix);
        }
    }
    match t {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    if is_decimal_literal(t) {
        t.parse::<f64>().unwrap_or(f64::NAN)
    } else {
        f64::NAN
    }
}

/// `StrDecimalLiteral` without the `Infinity` forms:
/// `[+-]? (digits [. digits?]? | . digits) ([eE] [+-]? digits)?`.
fn is_decimal_literal(text: &str) -> bool {
    let b = text.as_bytes();
    let mut i = 0;
    if matches!(b.first(), Some(b'+' | b'-')) {
        i += 1;
    }
    let digits = |from: usize| b[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    let int = digits(i);
    i += int;
    let mut frac = 0;
    if b.get(i) == Some(&b'.') {
        i += 1;
        frac = digits(i);
        i += frac;
    }
    if int == 0 && frac == 0 {
        return false;
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(b.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let exp = digits(i);
        if exp == 0 {
            return false;
        }
        i += exp;
    }
    i == b.len()
}

/// The value of `digits` in `radix`, NaN if any character is not a digit.
fn int_digits(digits: &str, radix: u32) -> f64 {
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return f64::NAN;
    }
    digits_value(digits, radix)
}

/// The value of an all-digit string. Exact up to 2^128, then accumulated in
/// floating point (JavaScript's `parseInt` also loses precision there).
fn digits_value(digits: &str, radix: u32) -> f64 {
    if let Ok(v) = u128::from_str_radix(digits, radix) {
        return v as f64;
    }
    digits.chars().fold(0.0, |acc, c| {
        acc * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0))
    })
}

/// `Number.parseInt(digits, 10)` for a string of ASCII digits.
pub(crate) fn parse_int(digits: &str) -> f64 {
    if digits.is_empty() {
        return f64::NAN;
    }
    // The decimal parser rounds correctly for any length.
    digits.parse::<f64>().unwrap_or(f64::NAN)
}

/// `Number.parseInt(text, 16)` for `0x`-prefixed or bare hexadecimal digits.
pub(crate) fn parse_hex(text: &str) -> f64 {
    let digits = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    let end = digits
        .find(|c: char| !c.is_ascii_hexdigit())
        .unwrap_or(digits.len());
    if end == 0 {
        return f64::NAN;
    }
    digits_value(&digits[..end], 16)
}

/// `value.toString(16)` for a non-negative integer-valued number.
pub(crate) fn to_hex(value: f64) -> String {
    const EXACT: f64 = 9_007_199_254_740_992.0; // 2^53
    if !(value.is_finite() && value >= 0.0) {
        return puzzle_dsl_core::js_number(value);
    }
    if value < EXACT {
        return format!("{:x}", value as u64);
    }
    // value = mantissa * 2^exponent with a 53-bit mantissa and exponent >= 0.
    let bits = value.to_bits();
    let exponent = ((bits >> 52) & 0x7ff) as i32 - 1075;
    let mantissa = (bits & ((1 << 52) - 1)) | (1 << 52);
    let shift = exponent.rem_euclid(4) as u32;
    format!(
        "{:x}{}",
        mantissa << shift,
        "0".repeat((exponent / 4) as usize)
    )
}

/// JavaScript string length: UTF-16 code units.
pub(crate) fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trim_follows_ecmascript_white_space() {
        assert_eq!(trim("\u{feff} a \u{3000}"), "a");
        assert_eq!(trim("\u{85}a\u{85}"), "\u{85}a\u{85}");
        assert_eq!(trim_end(" a \n"), " a");
    }

    #[test]
    fn number_follows_string_to_number() {
        let nan = |t: &str| number(t).is_nan();
        assert_eq!(number(""), 0.0);
        assert_eq!(number("  16 "), 16.0);
        assert_eq!(number("0x10"), 16.0);
        assert_eq!(number("0b101"), 5.0);
        assert_eq!(number("1e3"), 1000.0);
        assert_eq!(number(".5"), 0.5);
        assert_eq!(number("5."), 5.0);
        assert_eq!(number("-Infinity"), f64::NEG_INFINITY);
        for bad in ["abc", "1_0", "0x", "1e", "--1", "inf", "nan", "1 2", "."] {
            assert!(nan(bad), "{bad}");
        }
    }

    #[test]
    fn keys_are_matched_without_case() {
        assert_eq!(after_key("Title : x", "title"), Some(" x"));
        assert_eq!(after_key("titles: x", "title"), None);
        assert_eq!(after_key("ti", "title"), None);
        assert_eq!(after_key("title x", "title"), None);
    }

    #[test]
    fn hex_round_trips_large_values() {
        assert_eq!(to_hex(255.0), "ff");
        assert_eq!(to_hex(4_294_967_295.0), "ffffffff");
        assert_eq!(to_hex(2f64.powi(60)), "1000000000000000");
        assert_eq!(parse_hex("0xFFFFFFFF"), 4_294_967_295.0);
        assert_eq!(parse_hex("0X10"), 16.0);
        assert_eq!(parse_int("0042"), 42.0);
    }
}
