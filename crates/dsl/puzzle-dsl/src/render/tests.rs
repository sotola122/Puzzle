use std::sync::Mutex;

use puzzle_diag::{Diagnostics, Severity};
use puzzle_dsl_core::{Fonts, Palette, Svg, diagnostic, diagnostic_at};

use super::*;
use crate::kinds::KindRenderer;

type Handler = Box<dyn Fn(&Request<'_>) -> Result<Rendered, Diagnostics> + Sync>;

struct Fake {
    handler: Handler,
    seen: Mutex<Vec<(String, String, Want, usize)>>,
}

impl Fake {
    fn new(
        handler: impl Fn(&Request<'_>) -> Result<Rendered, Diagnostics> + Sync + 'static,
    ) -> Self {
        Self {
            handler: Box::new(handler),
            seen: Mutex::new(Vec::new()),
        }
    }
}

impl KindRenderer for Fake {
    fn render(&self, request: &Request<'_>) -> Result<Rendered, Diagnostics> {
        self.seen.lock().unwrap().push((
            request.source.to_owned(),
            request.id_prefix.to_owned(),
            request.want,
            request.files.len(),
        ));
        (self.handler)(request)
    }
}

struct Fakes {
    renderers: Vec<(Kind, Fake)>,
}

impl KindRegistry for Fakes {
    fn get(&self, kind: Kind) -> &dyn KindRenderer {
        self.renderers.iter().find(|(k, _)| *k == kind).map_or_else(
            || panic!("no fake for {kind}"),
            |(_, fake)| fake as &dyn KindRenderer,
        )
    }
}

fn svg(xml: &str) -> Svg {
    Svg {
        xml: xml.to_owned(),
        width: 10.0,
        height: 5.0,
        alt: String::new(),
    }
}

fn ok_svg(xml: &'static str) -> Fake {
    Fake::new(move |_| Ok(Rendered::new(Output::Svg(vec![svg(xml)]))))
}

fn route_error(message: &'static str) -> Fake {
    Fake::new(move |_| Err(diagnostic(kinds::BM_E_ROUTE_WIREGYPH, message).into()))
}

fn run(fakes: &Fakes, kind: Kind, want: Want) -> Result<Rendered, Diagnostics> {
    render_in(fakes, &Input::new(kind, "src"), &Options::default(), want)
}

const PACKET: &str =
    "title: Frame\ncols: 2\n\nB1: Start = 0xAA @accent role=header\nB2: Length @data role=len\n";
const REGISTER: &str = "register\ntitle: Control\nwidth: 8\n\n[7:4] MODE\n[3:0] RESERVED\n";
const MEMORY: &str = "memorymap\ntitle: Flash\ncols: 16\n\n0x0000-0x0FFF: Boot @fixed role=boot\n0x1000-0x1FFF: App @accent role=app\n";
const DIPSW: &str = "dipsw\ntitle: Selector\nwidth: 2\n\n0b01 Low | Note\n0b1x High\n";
const WAVE: &str =
    "{ signal: [{ name: 'clk', wave: 'p....' }, { name: 'data', wave: 'x.345x', data: 'a b c' }] }";
const SPEC: &str = "apiVersion: interface-spec/v1\ninfo:\n  id: demo\n  title: Demo\n  version: 1.0.0\noperations:\n  - id: ping\n    title: Ping\n    interfaceType: api\n    transport: http\n    pattern: requestResponse\n    address:\n      kind: path\n      method: GET\n      value: /ping\n";

fn render_real(kind: Kind, source: &str, files: &[(String, String)], want: Want) -> Rendered {
    let input = Input {
        kind,
        source,
        files,
        id_prefix: "f3-",
    };
    render_with_warnings(&input, &Options::default(), want)
        .unwrap_or_else(|e| panic!("{kind}: {:?}", e.iter().collect::<Vec<_>>()))
}

fn svgs(rendered: Rendered) -> Vec<Svg> {
    match rendered.output {
        Output::Svg(svgs) => svgs,
        Output::Html(_) => panic!("HTML where SVG was expected"),
    }
}

#[test]
fn wireglyph_kinds_render_svg_with_the_title_as_alt() {
    for (kind, source) in [
        (Kind::Packet, PACKET),
        (Kind::RegisterMap, REGISTER),
        (Kind::MemoryMap, MEMORY),
        (Kind::Dipsw, DIPSW),
    ] {
        let svgs = svgs(render_real(kind, source, &[], Want::Svg));
        assert!(!svgs.is_empty(), "{kind}");
        assert!(svgs[0].xml.starts_with("<svg"), "{kind}");
        assert!(!svgs[0].alt.is_empty(), "{kind} has a title: line");
        assert!(svgs[0].xml.contains("f3-"), "{kind}: id_prefix is applied");
    }
}

#[test]
fn a_packet_header_in_a_mermaid_fence_classifies_as_packet() {
    use crate::{Classified, classify};
    let source = format!("packet-beta\n{PACKET}");
    assert!(matches!(
        classify("mermaid", &source),
        Classified::Dsl(Kind::Packet)
    ));
}

#[test]
fn mermaid_renders_one_svg() {
    let svgs = svgs(render_real(
        Kind::Mermaid,
        "graph TD\n  A[Start] --> B[End]\n",
        &[],
        Want::Svg,
    ));
    assert_eq!(svgs.len(), 1);
    assert!(svgs[0].xml.contains("f3-"));
}

#[test]
fn a_mermaid_fence_holding_a_packet_is_rerouted_to_wireglyph() {
    // The classifier would call this a packet already; the renderer's own
    // router must agree when it is asked as mermaid.
    let source = format!("packet-beta\n{PACKET}");
    let rendered = render_real(Kind::Mermaid, &source, &[], Want::Svg);
    assert_eq!(svgs(rendered)[0].alt, "Frame");
}

#[test]
fn wavedrom_renders_one_svg() {
    let svgs = svgs(render_real(Kind::WaveDrom, WAVE, &[], Want::Svg));
    assert_eq!(svgs.len(), 1);
    assert!(svgs[0].xml.contains("f3-"));
}

#[test]
fn apidoc_renders_html_or_svg_by_what_is_wanted() {
    let fence = "source: spec.yml\n";
    let files = vec![("spec.yml".to_owned(), SPEC.to_owned())];
    assert_eq!(references(Kind::ApiDoc, fence), vec!["spec.yml"]);
    let html = render_real(Kind::ApiDoc, fence, &files, Want::Html);
    assert!(matches!(&html.output, Output::Html(h) if !h.trim().is_empty()));
    let svg = svgs(render_real(Kind::ApiDoc, fence, &files, Want::Svg));
    assert_eq!(svg.len(), 1);
    let forced = render_real(
        Kind::ApiDoc,
        "source: spec.yml\nrenderer: svg\n",
        &files,
        Want::Html,
    );
    assert!(
        matches!(forced.output, Output::Svg(_)),
        "renderer: svg wins"
    );
}

#[test]
fn an_apidoc_without_its_file_is_a_file_not_found_error() {
    let err = render(
        &Input::new(Kind::ApiDoc, "source: missing.yml\n"),
        &Options::default(),
        Want::Html,
    )
    .unwrap_err();
    assert!(err.iter().any(|d| d.code == "E_DSL_FILE_NOT_FOUND"));
}

#[test]
fn a_broken_packet_reports_the_renderers_own_code_with_a_position() {
    let err = render(
        &Input::new(Kind::Packet, "title: x\ncols: 8\n\nnot a field\n"),
        &Options::default(),
        Want::Svg,
    )
    .unwrap_err();
    let first = err.iter().next().unwrap();
    assert!(first.code.starts_with("PKT_E"), "{}", first.code);
    assert!(first.span.is_some());
}

#[test]
fn the_html_stylesheet_follows_the_palette() {
    let options = Options {
        palette: Palette::blueprint(),
        fonts: Fonts {
            body: vec!["Inter".to_owned(), "Noto Sans CJK JP".to_owned()],
            mono: vec!["Intel One Mono".to_owned()],
        },
        ..Options::default()
    };
    let css = html_stylesheet(&options);
    assert!(css.contains("#2b5797"), "accent from the palette");
    assert!(css.contains("--if-font: 'Inter','Noto Sans CJK JP',sans-serif;"));
    assert!(css.contains("--if-mono: 'Intel One Mono',monospace;"));
}

#[test]
fn the_request_reaches_the_renderer_unchanged() {
    let files = vec![("spec.yml".to_owned(), "x".to_owned())];
    let fakes = Fakes {
        renderers: vec![(Kind::WaveDrom, ok_svg("<svg/>"))],
    };
    let input = Input {
        kind: Kind::WaveDrom,
        source: "{signal: []}",
        files: &files,
        id_prefix: "f3-",
    };
    render_in(&fakes, &input, &Options::default(), Want::Html).unwrap();
    let seen = fakes.renderers[0].1.seen.lock().unwrap();
    assert_eq!(
        *seen,
        vec![("{signal: []}".to_owned(), "f3-".to_owned(), Want::Html, 1)]
    );
}

#[test]
fn pages_of_a_packet_come_through_in_order() {
    let fakes = Fakes {
        renderers: vec![(
            Kind::Packet,
            Fake::new(|_| {
                Ok(Rendered::new(Output::Svg(vec![
                    svg("<svg id=\"p1\"/>"),
                    svg("<svg id=\"p2\"/>"),
                ])))
            }),
        )],
    };
    let Output::Svg(pages) = run(&fakes, Kind::Packet, Want::Svg).unwrap().output else {
        panic!("svg expected");
    };
    assert_eq!(pages.len(), 2);
    assert!(pages[0].xml.contains("p1") && pages[1].xml.contains("p2"));
}

#[test]
fn a_mermaid_source_that_belongs_to_wireglyph_is_rerouted() {
    let cases = [
        (
            "packet diagrams are rendered by @sotola122/wireglyph",
            Kind::Packet,
        ),
        (
            "packet-beta diagrams are rendered by @sotola122/wireglyph",
            Kind::Packet,
        ),
        (
            "registermap diagrams are rendered by @sotola122/wireglyph",
            Kind::RegisterMap,
        ),
        (
            "memorymap diagrams are rendered by @sotola122/wireglyph",
            Kind::MemoryMap,
        ),
    ];
    for (message, target) in cases {
        let fakes = Fakes {
            renderers: vec![
                (Kind::Mermaid, route_error(message)),
                (target, ok_svg("<svg id=\"wireglyph\"/>")),
            ],
        };
        let rendered = run(&fakes, Kind::Mermaid, Want::Svg).unwrap();
        let Output::Svg(svgs) = rendered.output else {
            panic!()
        };
        assert!(svgs[0].xml.contains("wireglyph"), "{message}");
        // The target got the same request.
        let seen = fakes.renderers[1].1.seen.lock().unwrap();
        assert_eq!(seen[0].0, "src");
    }
}

#[test]
fn an_unknown_route_target_keeps_the_original_error() {
    let fakes = Fakes {
        renderers: vec![(
            Kind::Mermaid,
            route_error("sparkline diagrams are rendered by @x/y"),
        )],
    };
    let err = run(&fakes, Kind::Mermaid, Want::Svg).unwrap_err();
    assert_eq!(err.iter().next().unwrap().code, "BM_E_ROUTE_WIREGYPH");
}

#[test]
fn other_mermaid_errors_are_not_rerouted() {
    let fakes = Fakes {
        renderers: vec![(
            Kind::Mermaid,
            Fake::new(|_| Err(diagnostic_at("BM_E_NONFINITE_GEOMETRY", "nan", 3, 1).into())),
        )],
    };
    let err = run(&fakes, Kind::Mermaid, Want::Svg).unwrap_err();
    let d = err.iter().next().unwrap();
    assert_eq!(d.code, "BM_E_NONFINITE_GEOMETRY");
    assert_eq!(d.span.as_ref().unwrap().line, 3);
}

#[test]
fn a_route_error_from_another_kind_is_not_rerouted() {
    let fakes = Fakes {
        renderers: vec![(
            Kind::WaveDrom,
            route_error("packet diagrams are rendered by @x/y"),
        )],
    };
    assert!(run(&fakes, Kind::WaveDrom, Want::Svg).is_err());
}

#[test]
fn warnings_survive_render_with_warnings_and_are_dropped_by_render() {
    let fakes = Fakes {
        renderers: vec![(
            Kind::Packet,
            Fake::new(|_| {
                let mut rendered = Rendered::new(Output::Svg(vec![svg("<svg/>")]));
                rendered.warnings.push(diagnostic("PKT_W101", "careful"));
                Ok(rendered)
            }),
        )],
    };
    let rendered = run(&fakes, Kind::Packet, Want::Svg).unwrap();
    let warnings: Vec<_> = rendered.warnings.iter().collect();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].severity, Severity::Warning);
}

#[test]
fn contract_violations_become_render_errors() {
    let bad: Vec<(&str, Kind, Want, Rendered)> = vec![
        (
            "no SVG",
            Kind::Mermaid,
            Want::Svg,
            Rendered::new(Output::Svg(vec![])),
        ),
        (
            "without a positive size",
            Kind::Mermaid,
            Want::Svg,
            Rendered::new(Output::Svg(vec![Svg {
                width: 0.0,
                ..svg("<svg/>")
            }])),
        ),
        (
            "without a positive size",
            Kind::Mermaid,
            Want::Svg,
            Rendered::new(Output::Svg(vec![Svg {
                height: f64::NAN,
                ..svg("<svg/>")
            }])),
        ),
        (
            "does not start with <svg",
            Kind::Mermaid,
            Want::Svg,
            Rendered::new(Output::Svg(vec![svg("<div/>")])),
        ),
        (
            "HTML where SVG was requested",
            Kind::ApiDoc,
            Want::Svg,
            Rendered::new(Output::Html("<p/>".into())),
        ),
        (
            "HTML where SVG was requested",
            Kind::Packet,
            Want::Html,
            Rendered::new(Output::Html("<p/>".into())),
        ),
        (
            "empty HTML",
            Kind::ApiDoc,
            Want::Html,
            Rendered::new(Output::Html(" ".into())),
        ),
    ];
    for (needle, kind, want, rendered) in bad {
        let fakes = Fakes {
            renderers: vec![(kind, Fake::new(move |_| Ok(rendered.clone())))],
        };
        let err = run(&fakes, kind, want).unwrap_err();
        let d = err.iter().next().unwrap();
        assert_eq!(d.code, "E_DSL_RENDER");
        assert!(d.message.contains(needle), "{}: {}", needle, d.message);
        assert!(d.message.contains(&format!("renderer for {kind}")));
    }
}

#[test]
fn apidoc_may_return_html_when_html_is_wanted() {
    let fakes = Fakes {
        renderers: vec![(
            Kind::ApiDoc,
            Fake::new(|_| {
                Ok(Rendered::new(Output::Html(
                    "<div class=\"if-spec\"/>".into(),
                )))
            }),
        )],
    };
    assert!(run(&fakes, Kind::ApiDoc, Want::Html).is_ok());
}

#[test]
fn references_of_apidoc_is_its_source_path() {
    let cases = [
        (
            "source: ../specs/ble.yml\nrenderer: html\n",
            vec!["../specs/ble.yml"],
        ),
        (
            "source: \"specs/a b.yml\"\ninclude:\n  tags: [x]\n",
            vec!["specs/a b.yml"],
        ),
        (
            "{\"source\": \"api.json\", \"operation\": \"get\"}",
            vec!["api.json"],
        ),
        ("source: '  spaced.yml  '", vec!["spaced.yml"]),
        ("renderer: svg\n", vec![]),
        ("source: ''\n", vec![]),
        ("source: [a, b]\n", vec![]),
        ("not: [valid", vec![]),
        ("", vec![]),
    ];
    for (source, want) in cases {
        assert_eq!(references(Kind::ApiDoc, source), want, "{source:?}");
    }
}

#[test]
fn other_kinds_read_no_files() {
    for kind in [
        Kind::Mermaid,
        Kind::Packet,
        Kind::RegisterMap,
        Kind::MemoryMap,
        Kind::Dipsw,
        Kind::WaveDrom,
    ] {
        assert!(references(kind, "source: x.yml").is_empty(), "{kind}");
    }
}

#[test]
fn the_renderer_version_is_a_nonempty_token() {
    assert_ne!(RENDERER_VERSION, "");
    assert!(
        RENDERER_VERSION
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    );
}
