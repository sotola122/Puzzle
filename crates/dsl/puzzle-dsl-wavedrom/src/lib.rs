//! `WaveDrom` timing diagrams: the vendored `wavedrom-rs` signal renderer with CJK-aware text widths,
//! the palette's `WaveDrom` colours (strokes, text and the fills of the data states) and the font
//! stack of the document.
//!
//! The renderer itself lives in `vendor/wavedrom/` and is compiled into this crate as the private
//! module `wavedrom` (see the license files there). The input is the content of a `WaveDrom` JSON
//! file, read as JSON5 (comments, unquoted keys and trailing commas are fine).
//!
//! Entry points: [`render`] for `puzzle-dsl` (a [`Request`] in, a [`Rendered`] out) and
//! [`render_json5`] for the same renderer with explicit [`Settings`] (its `Default` is the look of
//! wavedrom-cli's default skin).

use puzzle_diag::Diagnostics;
use puzzle_dsl_core::{
    Color, Fonts, Palette, Rendered, Request, Svg, WaveDromColors, diagnostic, diagnostic_at,
};

#[allow(
    dead_code,
    unused,
    missing_docs,
    mismatched_lifetime_syntaxes,
    clippy::all,
    clippy::pedantic,
    clippy::nursery
)]
#[path = "../vendor/wavedrom/src/lib.rs"]
mod wavedrom;

use std::collections::HashSet;

use wavedrom::signal::edges::EdgeDefinition;
use wavedrom::signal::options::{EdgeOptions, GroupIndicatorOptions, SignalOptions};
use wavedrom::wavejson::signal::{SignalGroupItem, SignalItem, SignalJson, SignalObject};
use wavedrom::{Figure, Font, Options};

/// Diagnostic codes of this renderer. `WaveDrom` has no codes of its own, so these are Puzzle's.
pub mod codes {
    /// The input is not valid JSON5, or not the shape of a `WaveDrom` signal diagram.
    pub const WD_E_PARSE: &str = "WD_E_PARSE";
    /// The renderer wrote something that is not an SVG (a bug).
    pub const WD_E_OUTPUT: &str = "WD_E_OUTPUT";
    /// The description has no signal lane.
    pub const WD_E_EMPTY: &str = "WD_E_EMPTY";
    /// A value is out of range (`config.hscale`, `period`, `phase`, `head.tick`, ...).
    pub const WD_E_VALUE: &str = "WD_E_VALUE";
    /// The diagram would be wider than 4096 cycles.
    pub const WD_E_LIMIT: &str = "WD_E_LIMIT";
    /// `config.skin` names a skin other than `default`; the Puzzle look is used.
    pub const WD_W_SKIN_IGNORED: &str = "WD_W_SKIN_IGNORED";
    /// An `edge` entry is malformed or names a node that no signal defines; it is not drawn.
    pub const WD_W_EDGE_IGNORED: &str = "WD_W_EDGE_IGNORED";
}

/// How a diagram is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// Colour roles. `Default` is wavedrom-cli's default skin.
    pub colors: WaveDromColors,
    /// CSS `font-family` value written into the SVG, as `Fonts::body_stack` builds it.
    pub font_family: String,
    /// Prefix of every `id` and of every reference to one; sanitised by `svg_id`. Empty: the
    /// library's own ids.
    pub id_prefix: String,
    /// The colour behind the diagram. It hides the wave under a gap and under edge labels, and is
    /// painted as a rectangle over the whole diagram when `paint_background` is set.
    pub background: Color,
    /// Paint `background` as a rectangle over the whole diagram. `false`: the page shows through.
    pub paint_background: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            colors: WaveDromColors::default(),
            font_family: "Helvetica".to_owned(),
            id_prefix: String::new(),
            background: Color::WHITE,
            paint_background: true,
        }
    }
}

impl Settings {
    /// The settings `puzzle-dsl` uses: the palette's `WaveDrom` roles, the body font stack and the
    /// request's `id` prefix; the palette's background hides lines but is not painted.
    pub fn for_document(palette: &Palette, fonts: &Fonts, id_prefix: &str) -> Settings {
        Settings {
            colors: palette.wavedrom_colors(),
            font_family: fonts.body_stack(),
            id_prefix: id_prefix.to_owned(),
            background: palette.bg,
            paint_background: false,
        }
    }
}

/// Render the `WaveDrom` description in `request.source` into one SVG.
pub fn render(request: &Request<'_>) -> Result<Rendered, Diagnostics> {
    let settings = Settings::for_document(
        &request.options.palette,
        &request.options.fonts,
        request.id_prefix,
    );
    render_json5(request.source, &settings)
}

/// Render the `WaveDrom` description `source` (JSON5) with `settings`.
pub fn render_json5(source: &str, settings: &Settings) -> Result<Rendered, Diagnostics> {
    let mut json = SignalJson::from_json5(source).map_err(parse_failure)?;
    let warnings = check(&mut json)?;

    let Figure::Signal(figure) = Figure::from(json);
    let options = options(settings);
    let assembled = figure.assemble_with_options(&options);
    if u64::from(assembled.num_cycles()) * u64::from(assembled.horizontal_scale()) > MAX_CYCLES {
        return Err(failure(
            codes::WD_E_LIMIT,
            format!("the diagram is wider than {MAX_CYCLES} cycles (`period` and `hscale` count)"),
        ));
    }
    let mut xml = Vec::new();
    assembled
        .write_svg_with_options(&mut xml, &options)
        .map_err(|error| failure(codes::WD_E_OUTPUT, format!("cannot write the SVG: {error}")))?;
    let xml = String::from_utf8(xml)
        .map_err(|_| failure(codes::WD_E_OUTPUT, "the SVG is not UTF-8".to_owned()))?;
    let svg = Svg::from_xml(xml, "")
        .ok_or_else(|| failure(codes::WD_E_OUTPUT, "the SVG has no size".to_owned()))?;

    let mut rendered = Rendered::new(puzzle_dsl_core::Output::Svg(vec![svg]));
    rendered.warnings = warnings;
    Ok(rendered)
}

/// The widest diagram, in cycles times `hscale`.
const MAX_CYCLES: u64 = 4096;
/// The largest `config.hscale`.
const MAX_HSCALE: u16 = 100;
/// The largest `period` and `phase` magnitude.
const MAX_NUMBER: f32 = 1024.0;
/// The largest `head` and `foot` counter value.
const MAX_COUNTER: u32 = 65535;

/// Look at the parsed description before it is drawn: reject values the renderer cannot place,
/// normalise `hscale: 0` to 1 (as wavedrom-cli does) and collect the warnings.
fn check(json: &mut SignalJson) -> Result<Diagnostics, Diagnostics> {
    let mut errors = Diagnostics::new();
    let mut warnings = Diagnostics::new();
    let mut value_error = |message: String| errors.push(diagnostic(codes::WD_E_VALUE, message));

    if let Some(config) = json.config.as_mut() {
        match config.hscale {
            Some(0) => config.hscale = Some(1),
            Some(scale) if scale > MAX_HSCALE => {
                value_error(format!(
                    "config.hscale must be at most {MAX_HSCALE}, not {scale}"
                ));
            }
            _ => {}
        }
        if let Some(skin) = config.skin.as_deref()
            && skin != "default"
        {
            warnings.push(diagnostic(
                codes::WD_W_SKIN_IGNORED,
                format!("config.skin \"{skin}\" is not available; the document's look is used"),
            ));
        }
    }
    let counters = [
        ("head.tick", json.head.as_ref().and_then(|head| head.tick)),
        ("head.every", json.head.as_ref().and_then(|head| head.every)),
        ("foot.tock", json.foot.as_ref().and_then(|foot| foot.tock)),
        ("foot.every", json.foot.as_ref().and_then(|foot| foot.every)),
    ];
    for (name, counter) in counters {
        if let Some(counter) = counter
            && counter > MAX_COUNTER
        {
            value_error(format!(
                "{name} must be at most {MAX_COUNTER}, not {counter}"
            ));
        }
    }

    let mut lanes = Vec::new();
    for item in &json.signal {
        collect_lanes(item, &mut lanes);
    }
    for (index, lane) in lanes.iter().enumerate() {
        let name = lane.name.as_deref().unwrap_or_default();
        let at = format!("signal \"{name}\" (lane {})", index + 1);
        if let Some(period) = lane.period
            && !(period.is_finite() && period <= MAX_NUMBER)
        {
            value_error(format!(
                "period of {at} must be a number up to {MAX_NUMBER}"
            ));
        }
        if let Some(phase) = lane.phase
            && !(phase.is_finite() && phase.abs() <= MAX_NUMBER)
        {
            value_error(format!(
                "phase of {at} must be a number between -{MAX_NUMBER} and {MAX_NUMBER}"
            ));
        }
    }
    if lanes.is_empty() {
        errors.push(diagnostic(codes::WD_E_EMPTY, "the diagram has no signal"));
    }
    if errors.has_errors() {
        return Err(errors);
    }

    let nodes: HashSet<char> = lanes
        .iter()
        .filter_map(|lane| lane.node.as_deref())
        .flat_map(str::chars)
        .filter(|&node| node != '.')
        .collect();
    for edge in json.edge.iter().flatten() {
        match edge.parse::<EdgeDefinition>() {
            Err(_) => warnings.push(diagnostic(
                codes::WD_W_EDGE_IGNORED,
                format!("edge \"{edge}\" is not `<node><arrow><node> [label]`"),
            )),
            Ok(definition) => {
                let (from, to) = definition.endpoints();
                if let Some(missing) = [from, to].into_iter().find(|node| !nodes.contains(node)) {
                    warnings.push(diagnostic(
                        codes::WD_W_EDGE_IGNORED,
                        format!("edge \"{edge}\" uses the node `{missing}` that no signal defines"),
                    ));
                }
            }
        }
    }
    Ok(warnings)
}

fn collect_lanes<'a>(item: &'a SignalItem, lanes: &mut Vec<&'a SignalObject>) {
    match item {
        SignalItem::Item(lane) => lanes.push(lane),
        SignalItem::Group(members) => {
            for member in members {
                if let SignalGroupItem::Item(inner) = member {
                    collect_lanes(inner, lanes);
                }
            }
        }
    }
}

fn failure(code: &'static str, message: String) -> Diagnostics {
    let mut diagnostics = Diagnostics::new();
    diagnostics.push(diagnostic(code, message));
    diagnostics
}

fn parse_failure(error: json5::Error) -> Diagnostics {
    let json5::Error::Message { msg, location } = error;
    let mut diagnostics = Diagnostics::new();
    diagnostics.push(match location {
        Some(at) => diagnostic_at(
            codes::WD_E_PARSE,
            msg,
            u32::try_from(at.line).unwrap_or(u32::MAX),
            u32::try_from(at.column).unwrap_or(u32::MAX),
        ),
        None => diagnostic(codes::WD_E_PARSE, msg),
    });
    diagnostics
}

fn color(color: puzzle_dsl_core::Color) -> wavedrom::Color {
    wavedrom::Color {
        red: color.r,
        green: color.g,
        blue: color.b,
    }
}

/// The renderer's options: its defaults (wavedrom-cli's default metrics) with the colour roles,
/// font and id prefix of `settings`.
fn options(settings: &Settings) -> Options {
    let colors = &settings.colors;
    let mut options = Options {
        font: Font::new(settings.font_family.clone()),
        id_prefix: settings.id_prefix.clone(),
        background: settings
            .paint_background
            .then(|| color(settings.background)),
        ..Options::default()
    };

    options.header.color = color(colors.text);
    options.header.cycle_marker_color = color(colors.muted);
    options.footer.color = color(colors.text);
    options.footer.cycle_marker_color = color(colors.muted);
    options.backgrounds = colors.backgrounds.map(color);

    let SignalOptions {
        group_indicator,
        edge,
        marker_color,
        name_color,
        gap_color,
        gap_background_color,
        path_color,
        hint_line_color,
        undefined_color,
        ..
    } = &mut options.signal;
    *marker_color = color(colors.text);
    *name_color = color(colors.text);
    *gap_color = color(colors.stroke);
    *gap_background_color = color(settings.background);
    *path_color = color(colors.stroke);
    *hint_line_color = color(colors.grid);
    *undefined_color = color(colors.stroke);

    let GroupIndicatorOptions {
        color: indicator,
        label_color,
        ..
    } = group_indicator;
    *indicator = color(colors.accent);
    *label_color = color(colors.text);

    let EdgeOptions {
        node_text_color,
        node_background_color,
        edge_text_color,
        edge_text_background_color,
        edge_color,
        edge_arrow_color,
        ..
    } = edge;
    *node_text_color = color(colors.text);
    *node_background_color = color(settings.background);
    *edge_text_background_color = color(settings.background);
    *edge_text_color = color(colors.text);
    *edge_color = color(colors.accent);
    *edge_arrow_color = color(colors.accent);

    options
}

#[cfg(test)]
mod tests {
    use super::wavedrom::Font;

    /// Pixels of `text` at 16 px with the default font.
    fn width(text: &str) -> u32 {
        Font::default().get_text_width(text, 16)
    }

    #[test]
    fn wide_characters_are_one_em() {
        for text in ["漢", "か", "カ", "한", "，", "Ａ", "　", "😀"] {
            assert_eq!(width(text), 16, "{text}");
        }
        assert_eq!(width("クロック"), 64);
        assert_eq!(width("日本語のラベル"), 7 * 16);
    }

    #[test]
    fn half_width_katakana_is_half_an_em() {
        assert_eq!(width("ｱｲｳｴ"), 32);
    }

    #[test]
    fn ascii_uses_the_scaled_helvetica_table() {
        // 'i' is 455 units (0.222 em), 'W' 1933 (0.944 em); both times 1.05.
        assert_eq!(width("i"), 4); // 3.82 px
        assert_eq!(width("W"), 16); // 15.85 px
        assert_eq!(width(""), 0);
        // Control characters take no room.
        assert_eq!(width("\u{1}\u{7f}"), 0);
    }

    #[test]
    fn other_characters_are_point_six_em_and_marks_are_free() {
        assert_eq!(width("é"), 10); // 0.6 em = 9.6 px
        assert_eq!(width("e\u{301}"), width("e"));
        assert_eq!(width("a\u{200b}b"), width("ab"));
    }

    #[test]
    fn width_scales_with_the_font_size_and_rounds_up() {
        let font = Font::default();
        assert_eq!(font.get_text_width("漢字", 15), 30);
        assert_eq!(font.get_text_width("漢", 14), 14);
        assert_eq!(font.get_text_width("i", 1), 1);
    }

    #[test]
    fn the_font_family_is_passed_through() {
        assert_eq!(
            Font::new("'Inter',sans-serif").get_font_family_name(),
            "'Inter',sans-serif"
        );
        assert_eq!(Font::default().get_font_family_name(), "Helvetica");
    }
}
