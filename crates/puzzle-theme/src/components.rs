//! Component styles: how headings, figure captions, alerts, quotes, lists, code blocks and tables
//! look. They are a third axis beside the design (`themes/<id>/`) and the colour theme: every
//! style works in every design and every palette, because a style is drawn from colour roles and
//! from the design's own sizes. `themes/_shared/typst/components/` and
//! `themes/_shared/html/components.css` draw them.

use puzzle_diag::{Diagnostic, Diagnostics, codes};

/// A family of styles: its name in messages and the styles in listing order.
trait Family: Copy + 'static {
    /// `alert`, `code` or `table`.
    const FAMILY: &'static str;
    const ALL: &'static [Self];
    fn name(self) -> &'static str;
}

macro_rules! family {
    ($(#[$meta:meta])* $type:ident, $family:literal, [$($variant:ident => $name:literal, $description:literal),+ $(,)?]) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum $type {
            $($variant),+
        }

        impl $type {
            /// Every style, in the order `puzzle theme list` shows them.
            pub const ALL: &'static [$type] = &[$($type::$variant),+];

            /// The name used in profiles and in the Typst template.
            pub fn name(self) -> &'static str {
                match self {
                    $($type::$variant => $name),+
                }
            }
            /// One line saying what the style looks like.
            pub fn description(self) -> &'static str {
                match self {
                    $($type::$variant => $description),+
                }
            }

            /// The style called `name`.
            pub fn parse(name: &str) -> Result<$type, Diagnostics> {
                parse::<$type>(name)
            }

            /// The names of every style, in the same order as [`Self::ALL`].
            pub fn names() -> Vec<&'static str> {
                Self::ALL.iter().map(|s| s.name()).collect()
            }
        }

        impl Family for $type {
            const FAMILY: &'static str = $family;
            const ALL: &'static [$type] = $type::ALL;
            fn name(self) -> &'static str {
                $type::name(self)
            }
        }
    };
}

family! {
    /// How a GFM alert (`> [!NOTE]`) is drawn.
    AlertStyle, "alert", [
        Bar => "bar", "a rule at the left, an icon and a label in the colour of the kind, no box",
        Box => "box", "a thin border; the kinds also differ by the border (solid, dashed, heavy, double)",
        Strip => "strip", "a box in the colour of the kind with a solid label strip across the top",
        Tint => "tint", "a faint tint with a bar at the left",
        Tab => "tab", "a box with the label in a tab at its top left, like a drawing note",
        Card => "card", "rounded, a hairline border, a solid label band, the body below",
        Minimal => "minimal", "an icon and a bold label run into the text, no box",
    ]
}

family! {
    /// How a fenced code block is drawn.
    CodeStyle, "code", [
        Box => "box", "a light fill with a hairline border",
        Bar => "bar", "a light fill with a bar in the accent colour at the left",
        Soft => "soft", "a light fill, no border",
        Plain => "plain", "no fill, a rule above and below",
        Header => "header", "a header strip with the name of the language above the light fill",
        Dark => "dark", "light text on a dark ground, in syntax colours made to read on it",
    ]
}

family! {
    /// How a table is drawn.
    TableStyle, "table", [
        Rule => "rule", "rules above and below, a medium rule under the header, hairlines between rows",
        Grid => "grid", "a full grid, a light shade behind the header row",
        Zebra => "zebra", "a header row in the accent colour, hairlines, a stripe on every other row",
        Band => "band", "a header row in ink with white text, hairlines between rows",
    ]
}

family! {
    /// How chapter and section headings are drawn.
    HeadingStyle, "heading", [
        Rule => "rule", "a heavy rule under the chapter title, a hairline under a section title, accent numbers",
        Underline => "underline", "a thin rule under the chapter title, a hairline under a section title, numbers in ink",
        Panel => "panel", "the chapter title in a tinted panel with an accent bar at its left, an accent rule under a section title",
        Number => "number", "a large chapter number over a short rule and the title, section numbers hung in the margin beside a thin rule",
        Chapter => "chapter", "第N章 over the chapter title between two rules, a bar at the left of a section title",
        Block => "block", "the chapter title in a solid accent block with white text, accent section numbers",
        Side => "side", "an accent bar at the left of every heading, thinner at each level",
        Plain => "plain", "size and weight only: no rule, no colour",
    ]
}

family! {
    /// How the caption of a figure is drawn.
    CaptionStyle, "caption", [
        Label => "label", "the number in bold, in the design's caption colour, then the title",
        Plain => "plain", "the number in bold and the title, both in ink",
        Left => "left", "the label look, flush left whatever the design's alignment",
        Strip => "strip", "the caption in a tinted strip with an accent bar at its left",
    ]
}

family! {
    /// How a plain block quote is drawn (an alert is not a quote).
    QuoteStyle, "quote", [
        Native => "native", "the design's own: indented in the PDF, a muted left rule in the HTML",
        Bar => "bar", "a left rule in the accent colour, muted text",
        Indent => "indent", "indented on both sides, muted text, no rule",
        Mark => "mark", "a large opening quotation mark in the accent colour, muted text",
        Box => "box", "a faint fill with a hairline border",
    ]
}

family! {
    /// How bullet and numbered lists are drawn.
    ListStyle, "list", [
        Native => "native", "the design's own markers, as set before list styles existed",
        Dot => "dot", "muted bullets (• ◦ ▪), accent numbers (1. a. i.)",
        Dash => "dash", "en-dash markers in the accent colour, accent numbers with a bracket (1) a) i))",
        Square => "square", "accent squares (■ □ ▪), bold accent numbers",
        Plain => "plain", "ink bullets, ink numbers (1. a. i.)",
    ]
}

/// Where the caption of a figure sits.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CaptionPosition {
    #[default]
    Below,
    Above,
}

impl CaptionPosition {
    /// The names a profile may write, in listing order.
    pub const NAMES: [&'static str; 2] = ["below", "above"];

    /// The name used in profiles and in the Typst template.
    pub fn name(self) -> &'static str {
        match self {
            CaptionPosition::Below => "below",
            CaptionPosition::Above => "above",
        }
    }

    /// The position called `name`.
    pub fn parse(name: &str) -> Result<CaptionPosition, Diagnostics> {
        match name {
            "below" => Ok(CaptionPosition::Below),
            "above" => Ok(CaptionPosition::Above),
            _ => Err(Diagnostics::from(
                Diagnostic::new(
                    codes::E_THEME_STYLE_UNKNOWN,
                    format!("unknown caption position {name:?} in [theme.caption] position"),
                )
                .with_hint(format!(
                    "available caption positions: {}",
                    Self::NAMES.join(", ")
                )),
            )),
        }
    }
}

/// A name that is written: an empty one counts as not written.
fn named(name: Option<&str>) -> Option<&str> {
    name.filter(|n| !n.is_empty())
}

fn parse<S: Family>(name: &str) -> Result<S, Diagnostics> {
    S::ALL
        .iter()
        .copied()
        .find(|s| s.name() == name)
        .ok_or_else(|| {
            let available = S::ALL
                .iter()
                .map(|s| s.name())
                .collect::<Vec<_>>()
                .join(", ");
            Diagnostics::from(
                Diagnostic::new(
                    codes::E_THEME_STYLE_UNKNOWN,
                    format!(
                        "unknown {} style {name:?} in [theme.{}] style",
                        S::FAMILY,
                        S::FAMILY
                    ),
                )
                .with_hint(format!("available {} styles: {available}", S::FAMILY)),
            )
        })
}

/// Whether code blocks carry line numbers, by back end.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct LineNumbers {
    pub pdf: bool,
    pub html: bool,
}

/// The styles of one document.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ComponentStyles {
    pub alert: AlertStyle,
    pub code: CodeStyle,
    pub table: TableStyle,
    pub heading: HeadingStyle,
    /// Whether a chapter starts a new page (in the PDF, and when the HTML is printed).
    pub chapter_break: bool,
    pub caption: CaptionStyle,
    pub caption_position: CaptionPosition,
    pub quote: QuoteStyle,
    pub list: ListStyle,
    pub line_numbers: LineNumbers,
    /// Show the language of a code block (when it has one) in a corner of the block. The
    /// `header` code style always shows it, in its header strip.
    pub language_label: bool,
}

/// What a profile writes under `[theme.alert]`, `[theme.code]`, `[theme.table]`,
/// `[theme.heading]`, `[theme.caption]`, `[theme.quote]` and `[theme.list]`. A `None` takes the
/// design's default.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ComponentChoice<'a> {
    pub alert: Option<&'a str>,
    pub code: Option<&'a str>,
    pub table: Option<&'a str>,
    pub heading: Option<&'a str>,
    pub chapter_break: Option<bool>,
    pub caption: Option<&'a str>,
    pub caption_position: Option<&'a str>,
    pub quote: Option<&'a str>,
    pub list: Option<&'a str>,
    pub line_numbers: Option<bool>,
    pub language_label: Option<bool>,
}

impl ComponentStyles {
    /// The styles with the choice applied. An empty name counts as not written. Every unknown
    /// name is its own `E_THEME_STYLE_UNKNOWN`.
    pub(crate) fn choose(
        mut self,
        choice: &ComponentChoice,
    ) -> Result<ComponentStyles, Diagnostics> {
        let mut found = Diagnostics::new();
        if let Some(name) = named(choice.alert) {
            match AlertStyle::parse(name) {
                Ok(style) => self.alert = style,
                Err(d) => found.extend(d),
            }
        }
        if let Some(name) = named(choice.code) {
            match CodeStyle::parse(name) {
                Ok(style) => self.code = style,
                Err(d) => found.extend(d),
            }
        }
        if let Some(name) = named(choice.table) {
            match TableStyle::parse(name) {
                Ok(style) => self.table = style,
                Err(d) => found.extend(d),
            }
        }
        if let Some(name) = named(choice.heading) {
            match HeadingStyle::parse(name) {
                Ok(style) => self.heading = style,
                Err(d) => found.extend(d),
            }
        }
        if let Some(name) = named(choice.caption) {
            match CaptionStyle::parse(name) {
                Ok(style) => self.caption = style,
                Err(d) => found.extend(d),
            }
        }
        if let Some(name) = named(choice.caption_position) {
            match CaptionPosition::parse(name) {
                Ok(position) => self.caption_position = position,
                Err(d) => found.extend(d),
            }
        }
        if let Some(name) = named(choice.quote) {
            match QuoteStyle::parse(name) {
                Ok(style) => self.quote = style,
                Err(d) => found.extend(d),
            }
        }
        if let Some(name) = named(choice.list) {
            match ListStyle::parse(name) {
                Ok(style) => self.list = style,
                Err(d) => found.extend(d),
            }
        }
        if !found.is_empty() {
            return Err(found);
        }
        if let Some(on) = choice.chapter_break {
            self.chapter_break = on;
        }
        if let Some(on) = choice.line_numbers {
            self.line_numbers = LineNumbers { pdf: on, html: on };
        }
        if let Some(on) = choice.language_label {
            self.language_label = on;
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defaults() -> ComponentStyles {
        ComponentStyles {
            alert: AlertStyle::Bar,
            code: CodeStyle::Box,
            table: TableStyle::Rule,
            heading: HeadingStyle::Rule,
            chapter_break: true,
            caption: CaptionStyle::Label,
            caption_position: CaptionPosition::Below,
            quote: QuoteStyle::Native,
            list: ListStyle::Native,
            line_numbers: LineNumbers {
                pdf: true,
                html: false,
            },
            language_label: false,
        }
    }

    #[test]
    fn names_round_trip_and_are_unique() {
        for style in AlertStyle::ALL {
            assert_eq!(AlertStyle::parse(style.name()).unwrap(), *style);
        }
        for style in CodeStyle::ALL {
            assert_eq!(CodeStyle::parse(style.name()).unwrap(), *style);
        }
        for style in TableStyle::ALL {
            assert_eq!(TableStyle::parse(style.name()).unwrap(), *style);
        }
        for style in HeadingStyle::ALL {
            assert_eq!(HeadingStyle::parse(style.name()).unwrap(), *style);
        }
        for style in CaptionStyle::ALL {
            assert_eq!(CaptionStyle::parse(style.name()).unwrap(), *style);
        }
        for style in QuoteStyle::ALL {
            assert_eq!(QuoteStyle::parse(style.name()).unwrap(), *style);
        }
        for style in ListStyle::ALL {
            assert_eq!(ListStyle::parse(style.name()).unwrap(), *style);
        }
        for position in CaptionPosition::NAMES {
            assert_eq!(CaptionPosition::parse(position).unwrap().name(), position);
        }
        for names in [
            AlertStyle::names(),
            CodeStyle::names(),
            TableStyle::names(),
            HeadingStyle::names(),
            CaptionStyle::names(),
            QuoteStyle::names(),
            ListStyle::names(),
        ] {
            let mut sorted = names.clone();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted.len(), names.len());
        }
    }

    #[test]
    fn an_unknown_style_names_the_family_and_lists_the_valid_ones() {
        let err = AlertStyle::parse("fancy").unwrap_err();
        let d = err.iter().next().unwrap();
        assert_eq!(d.code, codes::E_THEME_STYLE_UNKNOWN);
        assert!(d.message.contains("alert style \"fancy\""), "{}", d.message);
        let hint = d.hint.as_ref().unwrap();
        for name in AlertStyle::names() {
            assert!(hint.contains(name), "{hint}");
        }
        // The names are case-sensitive, like every other name in a profile.
        assert!(CodeStyle::parse("Dark").is_err());
        assert!(TableStyle::parse("").is_err());
    }

    #[test]
    fn a_choice_replaces_only_what_it_names() {
        let base = defaults();
        let none = base.choose(&ComponentChoice::default()).unwrap();
        assert_eq!(none, base);
        let empty = base
            .choose(&ComponentChoice {
                alert: Some(""),
                ..ComponentChoice::default()
            })
            .unwrap();
        assert_eq!(empty, base);

        let code = base
            .choose(&ComponentChoice {
                code: Some("dark"),
                language_label: Some(true),
                ..ComponentChoice::default()
            })
            .unwrap();
        assert_eq!(code.code, CodeStyle::Dark);
        assert!(code.language_label);
        assert_eq!((code.alert, code.table), (base.alert, base.table));
        assert_eq!(code.line_numbers, base.line_numbers);

        // One style changes only that component.
        let heading = base
            .choose(&ComponentChoice {
                heading: Some("block"),
                chapter_break: Some(false),
                ..ComponentChoice::default()
            })
            .unwrap();
        assert_eq!(heading.heading, HeadingStyle::Block);
        assert!(!heading.chapter_break);
        let caption = base
            .choose(&ComponentChoice {
                caption: Some("strip"),
                caption_position: Some("above"),
                ..ComponentChoice::default()
            })
            .unwrap();
        assert_eq!(
            ComponentStyles {
                caption: base.caption,
                caption_position: base.caption_position,
                ..caption
            },
            base
        );
        assert_eq!(caption.caption_position, CaptionPosition::Above);
        let quote = base
            .choose(&ComponentChoice {
                quote: Some("mark"),
                list: Some("dash"),
                ..ComponentChoice::default()
            })
            .unwrap();
        assert_eq!(
            (quote.quote, quote.list),
            (QuoteStyle::Mark, ListStyle::Dash)
        );
        assert_eq!(quote.heading, base.heading);

        // An explicit `line-numbers` is the same in both back ends.
        let off = base
            .choose(&ComponentChoice {
                line_numbers: Some(false),
                ..ComponentChoice::default()
            })
            .unwrap();
        assert_eq!(off.line_numbers, LineNumbers::default());
    }

    #[test]
    fn every_unknown_name_is_reported() {
        let err = defaults()
            .choose(&ComponentChoice {
                alert: Some("a"),
                code: Some("b"),
                table: Some("rule"),
                list: Some("c"),
                caption_position: Some("beside"),
                ..ComponentChoice::default()
            })
            .unwrap_err();
        assert_eq!(err.iter().count(), 4);
    }
}
