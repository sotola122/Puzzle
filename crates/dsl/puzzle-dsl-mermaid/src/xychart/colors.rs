// Ported from sotola122/beautiful-mermaid src/xychart/colors.ts (MIT, Copyright (c) 2026 Craft Docs; fork
// maintained by sotola122).

use puzzle_dsl_core::Color;

/// `CHART_ACCENT_FALLBACK`.
pub const CHART_ACCENT_FALLBACK: Color = Color::rgb(0x3b, 0x82, 0xf6);

fn hex_to_hsl(c: Color) -> (f64, f64, f64) {
    let ri = f64::from(c.r) / 255.0;
    let gi = f64::from(c.g) / 255.0;
    let bi = f64::from(c.b) / 255.0;
    let max = ri.max(gi).max(bi);
    let min = ri.min(gi).min(bi);
    let l = f64::midpoint(max, min);
    if max == min {
        return (0.0, 0.0, l * 100.0);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let hue = if max == ri {
        ((gi - bi) / d + if gi < bi { 6.0 } else { 0.0 }) / 6.0
    } else if max == gi {
        ((bi - ri) / d + 2.0) / 6.0
    } else {
        ((ri - gi) / d + 4.0) / 6.0
    };
    (hue * 360.0, s * 100.0, l * 100.0)
}

fn hsl_to_color(h: f64, s: f64, l: f64) -> Color {
    let si = s / 100.0;
    let li = l / 100.0;
    let c = (1.0 - (2.0 * li - 1.0).abs()) * si;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = li - c / 2.0;
    let (r, g, b) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    let to = |v: f64| puzzle_dsl_core::js_round((v + m) * 255.0).clamp(0.0, 255.0) as u8;
    Color::rgb(to(r), to(g), to(b))
}

fn is_dark(bg: Color) -> bool {
    hex_to_hsl(bg).2 < 50.0
}

/// `getSeriesColor`: index 0 is the accent; further series alternate between darker and lighter
/// shades of its hue.
pub fn get_series_color(index: usize, accent: Color, bg: Option<Color>) -> Color {
    if index == 0 {
        return accent;
    }
    let (h, s, _) = hex_to_hsl(accent);
    // A grey accent (a greyscale palette) keeps its further series grey; the
    // library would give them a saturation of 55 percent at hue 0, which is red.
    let chart_s = if s == 0.0 {
        0.0
    } else {
        55.0f64.max(85.0f64.min(s))
    };
    let tier = (index as f64 / 2.0).ceil();
    let odd = index % 2 == 1;
    let dark = match bg {
        Some(bg) if is_dark(bg) => !odd,
        _ => odd,
    };
    let l = if dark {
        25.0f64.max(48.0 - tier * 13.0)
    } else {
        78.0f64.min(55.0 + tier * 11.0)
    };
    let h_shift = (if dark { -8.0 } else { 12.0 }) * tier;
    let new_h = (((h + h_shift) % 360.0) + 360.0) % 360.0;
    hsl_to_color(new_h, chart_s, l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_series_of_a_grey_accent_are_grey() {
        let accent = Color::rgb(0x1f, 0x1f, 0x1f);
        for index in 0..8 {
            let color = get_series_color(index, accent, Some(Color::WHITE));
            assert!(color.r == color.g && color.g == color.b, "{index}: {color}");
        }
    }

    #[test]
    fn the_series_of_a_coloured_accent_keep_their_hue() {
        let accent = Color::rgb(0x2b, 0x57, 0x97);
        let second = get_series_color(1, accent, Some(Color::WHITE));
        assert!(second.b > second.r, "{second}");
    }
}
