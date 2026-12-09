//! Number formatting that reproduces the JavaScript rules the TypeScript
//! renderers rely on, so that Rust output can be compared with their goldens.
//!
//! Three operations cover everything the libraries do: a number interpolated
//! into a template string (`${x}`, [`js_number`]), `Number.prototype.toFixed`
//! ([`to_fixed`]) and `Math.round` ([`js_round`]).

/// `String(x)` / `${x}` in JavaScript: the shortest decimal that round-trips,
/// without an exponent for magnitudes in `[1e-6, 1e21)`, `-0` printed as `0`.
pub fn js_number(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_owned();
    }
    if x == 0.0 {
        return "0".to_owned();
    }
    if x.is_infinite() {
        return if x < 0.0 { "-Infinity" } else { "Infinity" }.to_owned();
    }
    let sign = if x < 0.0 { "-" } else { "" };
    // `{:e}` prints the shortest round-trip digits: `d.ddde<exp>`.
    let sci = format!("{:e}", x.abs());
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    format!("{sign}{}", layout(&digits, exp))
}

/// Where the decimal point goes, as in the ECMAScript `Number::toString` steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
    /// The digits, then `zeros` zeros.
    Integer { zeros: usize },
    /// The point after `at` digits, with `0 < at < k`.
    Split { at: usize },
    /// `0.`, `zeros` zeros, then the digits.
    Fraction { zeros: usize },
    /// `d[.ddd]e±x` with the decimal exponent `exp`.
    Exponent { exp: i32 },
}

/// The layout of a run of `k >= 1` digits for the decimal exponent `exp` of the value's
/// scientific form `d.ddd * 10^exp` (a finite `f64` has `-324 <= exp <= 308`).
fn plan(k: i32, exp: i32) -> Layout {
    // value = 0.<digits> * 10^n.
    let n = exp + 1;
    if k <= n && n <= 21 {
        Layout::Integer {
            zeros: (n - k) as usize,
        }
    } else if 0 < n && n <= 21 {
        Layout::Split { at: n as usize }
    } else if -6 < n && n <= 0 {
        Layout::Fraction {
            zeros: (-n) as usize,
        }
    } else {
        Layout::Exponent { exp: n - 1 }
    }
}

/// Places the decimal point of `0.<digits> * 10^(exp + 1)`. `digits` is the shortest
/// round-trip digit run: it is not empty, starts with a non-zero digit and has no trailing
/// zeros.
fn layout(digits: &str, exp: i32) -> String {
    match plan(digits.len() as i32, exp) {
        Layout::Integer { zeros } => format!("{digits}{}", "0".repeat(zeros)),
        Layout::Split { at } => format!("{}.{}", &digits[..at], &digits[at..]),
        Layout::Fraction { zeros } => format!("0.{}{digits}", "0".repeat(zeros)),
        Layout::Exponent { exp: e } => {
            let e_sign = if e < 0 { '-' } else { '+' };
            if digits.len() == 1 {
                format!("{digits}e{e_sign}{}", e.abs())
            } else {
                format!("{}.{}e{e_sign}{}", &digits[..1], &digits[1..], e.abs())
            }
        }
    }
}

/// `x.toFixed(digits)`: the exact binary value rounded to `digits` decimals,
/// ties away from zero (Rust's formatter rounds exact ties to even).
pub fn to_fixed(x: f64, digits: u32) -> String {
    if !x.is_finite() || x.abs() >= 1e21 {
        return js_number(x);
    }
    let digits = digits.min(100);
    let abs = x.abs();
    let probe = if is_tie(abs, digits) {
        abs.next_up()
    } else {
        abs
    };
    let body = format!("{:.*}", digits as usize, probe);
    if x < 0.0 { format!("-{body}") } else { body }
}

/// Whether the exact binary value `abs` (finite, not negative) is a tie when rounded to
/// `digits` decimals.
///
/// The decimal expansion of a double with `s` fractional bits has exactly `s` fractional
/// digits and ends in 5. It is a tie at `digits` places iff it has `digits + 1` fractional
/// digits, i.e. `abs * 2^(digits+1)` is an integer and `abs * 2^digits` is not. Scaling by a
/// power of two is exact. `digits` is at most 100.
fn is_tie(abs: f64, digits: u32) -> bool {
    let up = exp2_exact(digits + 1);
    (abs * up).fract() == 0.0 && (abs * (up / 2.0)).fract() != 0.0
}

/// `Math.round(x)`: ties toward positive infinity.
pub fn js_round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// `Number(x.toFixed(digits))`: `x` rounded to `digits` decimals, as a number.
pub fn round_to_fixed(x: f64, digits: u32) -> f64 {
    to_fixed(x, digits).parse().unwrap_or(x)
}

/// `Math.round(x * 10^digits) / 10^digits`.
pub fn round_to(x: f64, digits: u32) -> f64 {
    let scale = pow10_exact(digits);
    js_round(x * scale) / scale
}

/// `2^n` for `n <= 1023`, built from the exponent bits. `f64::powi` has unspecified
/// precision (Miri perturbs it on purpose), so it cannot back an "exact scaling" argument.
fn exp2_exact(n: u32) -> f64 {
    f64::from_bits((1023 + u64::from(n)) << 52)
}

/// `10^n` correctly rounded: a literal table for the exactly representable range,
/// the parser (correctly rounded) beyond it. `f64::powi` is not used, see [`exp2_exact`].
fn pow10_exact(n: u32) -> f64 {
    const TABLE: [f64; 23] = [
        1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16,
        1e17, 1e18, 1e19, 1e20, 1e21, 1e22,
    ];
    match TABLE.get(n as usize) {
        Some(&p) => p,
        None => format!("1e{n}").parse().unwrap_or(f64::INFINITY),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn js_number_matches_javascript() {
        let cases: [(f64, &str); 16] = [
            (0.0, "0"),
            (-0.0, "0"),
            (1.0, "1"),
            (-12.5, "-12.5"),
            (0.1 + 0.2, "0.30000000000000004"),
            (47.611_999_999_999_995, "47.611999999999995"),
            (1092.5495, "1092.5495"),
            (1e21, "1e+21"),
            (1.5e21, "1.5e+21"),
            (123_456_789_012_345_680_000.0, "123456789012345680000"),
            (1e-6, "0.000001"),
            (1.5e-7, "1.5e-7"),
            (1e-7, "1e-7"),
            (0.000_123, "0.000123"),
            (f64::NAN, "NaN"),
            (f64::NEG_INFINITY, "-Infinity"),
        ];
        for (x, want) in cases {
            assert_eq!(js_number(x), want, "{x:?}");
        }
    }

    #[test]
    fn to_fixed_rounds_ties_away_from_zero() {
        // Exact binary ties: JavaScript picks the larger magnitude.
        assert_eq!(to_fixed(0.125, 2), "0.13");
        assert_eq!(to_fixed(0.375, 2), "0.38");
        assert_eq!(to_fixed(2.5, 0), "3");
        assert_eq!(to_fixed(-2.5, 0), "-3");
        assert_eq!(to_fixed(0.5, 0), "1");
        assert_eq!(to_fixed(1.5, 0), "2");
    }

    #[test]
    fn to_fixed_uses_the_exact_binary_value_otherwise() {
        // 1.005 is stored as 1.00499999999999989..., so it rounds down.
        assert_eq!(to_fixed(1.005, 2), "1.00");
        assert_eq!(to_fixed(1.0, 2), "1.00");
        assert_eq!(to_fixed(1234.5678, 2), "1234.57");
        assert_eq!(to_fixed(4.56789, 4), "4.5679");
        assert_eq!(to_fixed(0.0, 2), "0.00");
        assert_eq!(to_fixed(-0.0, 2), "0.00");
        assert_eq!(to_fixed(-0.001, 2), "-0.00");
        assert_eq!(to_fixed(-1.25, 1), "-1.3");
        assert_eq!(to_fixed(1e21, 2), "1e+21");
    }

    #[test]
    fn js_round_ties_toward_positive_infinity() {
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
        assert_eq!(js_round(-0.5), 0.0);
        assert_eq!(js_round(0.499_999_999_999_999_94), 0.0);
        assert_eq!(js_round(1.4), 1.0);
        assert_eq!(js_round(-1.6), -2.0);
    }

    #[test]
    fn rounding_helpers() {
        assert_eq!(round_to(1.2345, 2), 1.23);
        assert_eq!(round_to(-1.2345, 2), -1.23);
        assert_eq!(round_to_fixed(12.34567, 4), 12.3457);
        assert_eq!(js_number(round_to_fixed(8.5, 4)), "8.5");
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// For every digit count a shortest round-trip run can have (1..=17) and every exponent a
    /// finite `f64` can have, the layout is the one ECMAScript prescribes, the counts it
    /// derives do not underflow, and `layout` can slice the digits where it says to.
    #[kani::proof]
    fn js_number_plan_follows_ecmascript() {
        let k: i32 = kani::any();
        let exp: i32 = kani::any();
        kani::assume((1..=17).contains(&k) && (-324..=308).contains(&exp));
        let n = exp + 1;
        match plan(k, exp) {
            Layout::Integer { zeros } => {
                assert!(k <= n && n <= 21);
                assert!(zeros as i32 == n - k && zeros <= 20);
            }
            Layout::Split { at } => {
                assert!(0 < n && n < k);
                assert!(at as i32 == n && 0 < at && (at as i32) < k);
            }
            Layout::Fraction { zeros } => {
                assert!(-6 < n && n <= 0);
                assert!(zeros as i32 == -n && zeros <= 5);
            }
            Layout::Exponent { exp: e } => {
                assert!(n <= -6 || n > 21);
                assert!(e == exp);
            }
        }
    }

    /// `Math.round`: an integer, within half a unit of `x`, ties toward +infinity.
    #[kani::proof]
    fn js_round_is_the_nearest_integer() {
        let x: f64 = kani::any();
        kani::assume(x.is_finite() && x.abs() < 4_503_599_627_370_496.0); // 2^52
        let r = js_round(x);
        assert!(r == r.floor());
        assert!(r - x <= 0.5 && x - r < 0.5);
    }

    /// `js_round` returns NaN and the infinities unchanged and never panics.
    #[kani::proof]
    fn js_round_passes_non_finite_values_through() {
        let x: f64 = kani::any();
        let r = js_round(x);
        if x.is_nan() {
            assert!(r.is_nan());
        } else if x.is_infinite() {
            assert!(r == x);
        }
    }

    /// `js_round` is monotone and leaves integers alone.
    #[kani::proof]
    fn js_round_is_monotone_and_fixes_integers() {
        let x: f64 = kani::any();
        let y: f64 = kani::any();
        kani::assume(x.abs() < 1e9 && y.abs() < 1e9);
        if x <= y {
            assert!(js_round(x) <= js_round(y));
        }
        let i: i32 = kani::any();
        assert!(js_round(f64::from(i)) == f64::from(i));
    }

    /// `is_tie` is true exactly when the dyadic value `k / 8` has `digits + 1` fractional
    /// bits, i.e. when its decimal expansion ends with the 5 that makes a tie.
    #[kani::proof]
    fn to_fixed_tie_detection_counts_fractional_bits() {
        let k: u16 = kani::any();
        let digits: u32 = kani::any();
        kani::assume(digits <= 3);
        let abs = f64::from(k) / 8.0;
        let frac_bits = if k % 8 == 0 {
            0
        } else {
            3 - (k % 8).trailing_zeros()
        };
        assert!(is_tie(abs, digits) == (frac_bits == digits + 1));
    }
}
