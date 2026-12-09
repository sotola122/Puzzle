//! Options of the renderer.

use puzzle_dsl_core::MermaidColors;

use crate::graph::layout::LayoutOptions;
use crate::theme::{SwimlaneTheme, Theme, default_font_stack, default_mono_stack};

/// `RenderOptions` of the original. `Default` is what `renderMermaidSVG(text)` uses.
#[derive(Debug, Clone)]
pub struct MermaidOptions {
    pub colors: MermaidColors,
    pub swimlane: SwimlaneTheme,
    /// CSS `font-family` value for all text (`'Inter', system-ui, sans-serif` by default).
    pub font: String,
    /// CSS `font-family` value of monospace text (class members, ER types).
    pub mono_font: String,
    pub padding: Option<f64>,
    pub node_spacing: Option<f64>,
    pub layer_spacing: Option<f64>,
    pub component_spacing: Option<f64>,
    /// No background style on the root `<svg>`.
    pub transparent: bool,
    /// Prefix of every SVG `id` and of the references to them; empty keeps the originals.
    pub id_prefix: String,
    /// Hover tooltips on XY chart points.
    pub interactive: bool,
}

impl Default for MermaidOptions {
    fn default() -> Self {
        MermaidOptions {
            colors: MermaidColors::default(),
            swimlane: SwimlaneTheme::default(),
            font: default_font_stack("Inter"),
            mono_font: default_mono_stack(),
            padding: None,
            node_spacing: None,
            layer_spacing: None,
            component_spacing: None,
            transparent: false,
            id_prefix: String::new(),
            interactive: false,
        }
    }
}

impl MermaidOptions {
    pub(crate) fn layout(&self) -> LayoutOptions {
        let d = LayoutOptions::default();
        LayoutOptions {
            padding: self.padding.unwrap_or(d.padding),
            node_spacing: self.node_spacing.unwrap_or(d.node_spacing),
            layer_spacing: self.layer_spacing.unwrap_or(d.layer_spacing),
        }
    }
}

/// What the renderers need to paint: resolved colours and the text settings.
#[derive(Debug, Clone)]
pub struct RenderStyle {
    pub theme: Theme,
    pub swimlane: SwimlaneTheme,
    pub font: String,
    pub mono_font: String,
    pub transparent: bool,
    pub id_prefix: String,
    pub interactive: bool,
}

impl RenderStyle {
    pub(crate) fn from_options(options: &MermaidOptions) -> RenderStyle {
        RenderStyle {
            theme: Theme::new(&options.colors),
            swimlane: options.swimlane.clone(),
            font: options.font.clone(),
            mono_font: options.mono_font.clone(),
            transparent: options.transparent,
            id_prefix: options.id_prefix.clone(),
            interactive: options.interactive,
        }
    }
}
