//! The public API of `puzzle-build` on throwaway workspaces: HTML output,
//! assets with a fake draw.io, `clean`. HTML needs no fonts, so none of this
//! depends on the machine's font set.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]

use std::fs;
use std::path::PathBuf;

use puzzle_build::{BuildOptions, Formats, Silent, build, clean, review};
use puzzle_config::{Env, Workspace};
use puzzle_diag::codes;

const HTML_ONLY: Formats = Formats {
    pdf: false,
    html: true,
};

struct Fixture {
    dir: tempfile::TempDir,
}

impl Fixture {
    /// Two targets, `a` and `b`, each a one-section document. `profile` is
    /// appended to the shared profile.
    fn new(profile: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("config")).unwrap();
        fs::write(
            root.join("config/build-profile.toml"),
            format!("version = \"2\"\n{profile}"),
        )
        .unwrap();
        fs::write(
            root.join("build-targets.toml"),
            "[[targets]]\nid = \"a\"\nroot = \"a\"\n\n[[targets]]\nid = \"b\"\nroot = \"b\"\n",
        )
        .unwrap();
        let fixture = Fixture { dir };
        fixture.document("a", "# Title A\n\n## Section\n\nBody text.\n");
        fixture.document("b", "# Title B\n\n## Section\n\nBody text.\n");
        fixture
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.dir.path().join(relative)
    }

    fn write(&self, relative: &str, content: &str) {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn document(&self, target: &str, markdown: &str) {
        self.write(&format!("{target}/src/index.md"), markdown);
    }

    fn workspace(&self) -> Workspace {
        puzzle_config::load(self.dir.path(), &Env::default()).unwrap()
    }

    fn build_html(&self) -> puzzle_build::BuildReport {
        build(
            &self.workspace(),
            &[],
            HTML_ONLY,
            &BuildOptions::default(),
            &Silent,
        )
    }

    /// Points `[tools] drawio` at `program`.
    #[cfg(unix)]
    fn tool(&self, program: &std::path::Path) {
        self.write(
            "config/build-profile.toml",
            &format!(
                "version = \"2\"\n[tools]\ndrawio = [\"{}\"]\n",
                program.display()
            ),
        );
    }

    fn exists(&self, relative: &str) -> bool {
        self.path(relative).exists()
    }
}

fn codes_of(diagnostics: &puzzle_diag::Diagnostics) -> Vec<&'static str> {
    diagnostics.iter().map(|d| d.code).collect()
}

#[test]
fn html_is_written_at_the_target_path_and_reported() {
    let f = Fixture::new("");
    let report = f.build_html();
    assert!(!report.has_errors(), "{report:?}");
    assert_eq!(report.targets.len(), 2);
    let a = &report.targets[0];
    assert_eq!(a.html.as_deref(), Some(f.path("dist/a/a.html").as_path()));
    assert_eq!(a.pdf, None);
    assert_eq!(a.title, "Title A");
    let html = fs::read_to_string(f.path("dist/a/a.html")).unwrap();
    assert!(html.contains("Title A") && html.contains("Body text."));
    assert!(!html.contains("Title B"));
    assert!(f.exists("dist/b/b.html"));
    // No PDF was asked for.
    assert!(!f.exists("dist/a/a.pdf"));
}

#[test]
fn a_stylesheet_is_embedded_and_watched() {
    let f = Fixture::new("[html]\nstylesheets = [\"config/extra.css\"]\n");
    f.write("config/extra.css", ".marker-8c1f { color: red; }\n");
    let report = f.build_html();
    assert!(!report.has_errors(), "{report:?}");
    let html = fs::read_to_string(f.path("dist/a/a.html")).unwrap();
    assert!(html.contains(".marker-8c1f"));
    assert!(
        report.targets[0]
            .inputs
            .contains(&f.path("config/extra.css"))
    );
}

#[test]
fn an_error_writes_no_output_and_keeps_the_old_file() {
    let f = Fixture::new("");
    assert!(!f.build_html().has_errors());
    let before = fs::read(f.path("dist/a/a.html")).unwrap();

    // `a` now names an image that does not exist; `b` is fine.
    f.document("a", "# Title A\n\n## Section\n\n![x](missing.png)\n");
    let report = f.build_html();
    assert!(report.has_errors());
    assert!(!report.targets[0].ok());
    assert!(report.targets[0].html.is_none());
    assert!(report.targets[1].ok());
    assert_eq!(fs::read(f.path("dist/a/a.html")).unwrap(), before);
}

#[test]
fn an_html_failure_writes_no_html() {
    // The stylesheet cannot be read: puzzle-html reports it.
    let f = Fixture::new("[html]\nstylesheets = [\"config/missing.css\"]\n");
    let report = f.build_html();
    assert!(report.has_errors());
    for target in &report.targets {
        assert!(codes_of(&target.diagnostics).contains(&codes::E_HTML_RENDER));
        assert!(target.html.is_none());
    }
    assert!(!f.exists("dist/a/a.html"));
    assert!(!f.exists("dist/b/b.html"));
}

#[cfg(unix)]
mod with_a_fake_drawio {
    use super::*;
    use puzzle_build::assets;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    const DRAWING: &str = "<mxfile><diagram id=\"d\" name=\"D\"/></mxfile>";

    /// A workspace whose `[tools] drawio` is a script that logs its calls and
    /// writes a small SVG with a draw.io style label to `--output`.
    fn with_drawing() -> (Fixture, PathBuf) {
        let f = Fixture::new("");
        let log = f.path("tools/calls.log");
        let script = f.path("tools/fake-drawio");
        f.write(
            "tools/fake-drawio",
            &format!(
                "#!/bin/sh\necho \"$@\" >> '{log}'\nwhile [ $# -gt 0 ]; do\n  \
                 if [ \"$1\" = \"--output\" ]; then out=\"$2\"; fi\n  shift\ndone\n\
                 cat > \"$out\" <<'SVG'\n\
                 <svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"20\" viewBox=\"0 0 40 20\">\
                 <switch><foreignObject><div>L</div></foreignObject><image width=\"40\" height=\"20\" href=\"data:image/png;base64,AA==\"/></switch></svg>\n\
                 SVG\n",
                log = log.display()
            ),
        );
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        f.tool(&script);
        f.write("a/assets/resources/drawio/d.drawio", DRAWING);
        f.document(
            "a",
            "# Title A\n\n## Section\n\n![The drawing](../assets/generated/drawio/d.svg)\n",
        );
        (f, log)
    }

    fn calls(log: &Path) -> usize {
        fs::read_to_string(log).map_or(0, |t| t.lines().count())
    }

    fn cached_files(f: &Fixture) -> usize {
        fs::read_dir(f.path(".puzzle/cache/drawio")).map_or(0, std::iter::Iterator::count)
    }

    #[test]
    fn a_build_exports_the_drawing_before_it_reads_the_document() {
        let (f, log) = with_drawing();
        let report = f.build_html();
        assert!(!report.has_errors(), "{report:?}");
        assert_eq!(calls(&log), 1);

        let svg = fs::read_to_string(f.path("a/assets/generated/drawio/d.svg")).unwrap();
        assert!(
            !svg.contains("foreignObject"),
            "the label comes from its fallback"
        );
        assert!(svg.contains("<image"));
        assert!(
            report.targets[0]
                .inputs
                .contains(&f.path("a/assets/resources/drawio/d.drawio"))
        );
        // The figure is in the page.
        let html = fs::read_to_string(f.path("dist/a/a.html")).unwrap();
        assert!(html.contains("The drawing"));
    }

    #[test]
    fn the_second_build_comes_from_the_cache() {
        let (f, log) = with_drawing();
        assert!(!f.build_html().has_errors());
        fs::remove_dir_all(f.path("a/assets/generated")).unwrap();
        assert!(!f.build_html().has_errors());
        assert_eq!(calls(&log), 1);
        assert_eq!(cached_files(&f), 1);
        assert!(f.exists("a/assets/generated/drawio/d.svg"));

        // A changed drawing is exported again.
        f.write(
            "a/assets/resources/drawio/d.drawio",
            "<mxfile><diagram id=\"e\"/></mxfile>",
        );
        assert!(!f.build_html().has_errors());
        assert_eq!(calls(&log), 2);
        assert_eq!(cached_files(&f), 2);
    }

    #[test]
    fn assets_alone_writes_only_the_generated_files() {
        let (f, log) = with_drawing();
        let diagnostics = assets(&f.workspace(), &[], &Silent);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(calls(&log), 1);
        assert!(f.exists("a/assets/generated/drawio/d.svg"));
        assert!(!f.exists("dist"));
        assert!(!f.exists(".puzzle/a"));
    }

    #[test]
    fn assets_for_an_unknown_target_is_an_error() {
        let (f, _) = with_drawing();
        let diagnostics = assets(&f.workspace(), &["nope".to_owned()], &Silent);
        assert_eq!(codes_of(&diagnostics), [codes::E_TARGET_UNKNOWN]);
    }

    #[test]
    fn a_missing_tool_fails_the_target_that_needs_it_and_writes_nothing() {
        let (f, _) = with_drawing();
        f.tool(Path::new("/nonexistent/drawio"));

        let report = f.build_html();
        let a = &report.targets[0];
        assert_eq!(codes_of(&a.diagnostics), [codes::E_TOOL_DRAWIO]);
        assert!(a.html.is_none());
        assert!(!f.exists("dist/a/a.html"));
        // `b` has no drawing and does not need the tool.
        assert!(report.targets[1].ok());
        assert!(f.exists("dist/b/b.html"));

        let diagnostics = assets(&f.workspace(), &[], &Silent);
        assert_eq!(codes_of(&diagnostics), [codes::E_TOOL_DRAWIO]);
    }

    #[test]
    fn a_failing_tool_is_an_error_with_its_message() {
        let (f, _) = with_drawing();
        let failing = f.path("failing");
        fs::write(
            &failing,
            "#!/bin/sh\necho 'cannot open display' >&2\nexit 1\n",
        )
        .unwrap();
        fs::set_permissions(&failing, fs::Permissions::from_mode(0o755)).unwrap();
        f.tool(&failing);
        let diagnostics = assets(&f.workspace(), &[], &Silent);
        let d = diagnostics.iter().next().unwrap();
        assert_eq!(d.code, codes::E_TOOL_DRAWIO);
        assert!(d.message.contains("cannot open display"), "{}", d.message);
        assert!(!f.exists("a/assets/generated/drawio/d.svg"));
    }

    #[test]
    fn clean_removes_one_target_and_keeps_the_rest() {
        let (f, _) = with_drawing();
        assert!(
            !build(
                &f.workspace(),
                &[],
                HTML_ONLY,
                &BuildOptions::default(),
                &Silent
            )
            .has_errors()
        );
        assert!(f.exists("a/assets/generated/drawio/d.svg"));

        let diagnostics = clean(&f.workspace(), Some(&["a".to_owned()]));
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert!(!f.exists("dist/a"), "the emptied output directory goes too");
        assert!(!f.exists(".puzzle/a"));
        assert!(!f.exists("a/assets/generated"));
        // The sources and the other target are untouched; the cache stays.
        assert!(f.exists("a/assets/resources/drawio/d.drawio"));
        assert!(f.exists("a/src/index.md"));
        assert!(f.exists("dist/b/b.html"));
        assert!(f.exists(".puzzle/b"));
        assert!(f.exists(".puzzle/cache/drawio"));
    }
}

#[test]
fn clean_of_the_whole_workspace_removes_the_cache_too() {
    let f = Fixture::new("");
    assert!(!f.build_html().has_errors());
    f.write(".puzzle/cache/dsl/x.json", "{}");
    f.write("a/assets/generated/drawio/old.svg", "<svg/>");
    f.write("dist/other.txt", "not ours");

    let diagnostics = clean(&f.workspace(), None);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert!(!f.exists(".puzzle"));
    assert!(!f.exists("a/assets/generated"));
    assert!(!f.exists("dist/a") && !f.exists("dist/b"));
    // A file nobody generated stays, and so does the document.
    assert!(f.exists("dist/other.txt"));
    assert!(f.exists("a/src/index.md"));
}

#[test]
fn clean_of_an_empty_list_is_the_whole_workspace() {
    let f = Fixture::new("");
    assert!(!f.build_html().has_errors());
    assert!(clean(&f.workspace(), Some(&[])).is_empty());
    assert!(!f.exists(".puzzle"));
}

#[test]
fn clean_without_anything_to_remove_succeeds_and_unknown_targets_fail() {
    let f = Fixture::new("");
    assert!(clean(&f.workspace(), None).is_empty());
    let diagnostics = clean(&f.workspace(), Some(&["nope".to_owned()]));
    assert_eq!(codes_of(&diagnostics), [codes::E_TARGET_UNKNOWN]);
}

#[test]
fn an_output_in_the_workspace_root_does_not_remove_the_root() {
    let f = Fixture::new("");
    f.write(
        "build-targets.toml",
        "[[targets]]\nid = \"a\"\nroot = \"a\"\noutput = \"out.pdf\"\n",
    );
    assert!(!f.build_html().has_errors());
    assert!(f.exists("out.html"));
    assert!(clean(&f.workspace(), None).is_empty());
    assert!(!f.exists("out.html"));
    assert!(f.exists("build-targets.toml"));
}

mod dsl_fences {
    use super::*;

    const SPEC: &str = "apiVersion: interface-spec/v1\ninfo:\n  id: demo\n  title: Demo\n  version: 1.0.0\noperations:\n  - id: ping\n    title: Ping\n    interfaceType: api\n    transport: http\n    pattern: requestResponse\n    address:\n      kind: path\n      method: GET\n      value: /ping\n";

    const DOCUMENT: &str = "# Title A

## Frames

```packet
title: Frame
cols: 2

B1: Start = 0xAA @accent role=header
B2: Length @data role=len
```

```registermap
register
title: Control
width: 8

[7:4] MODE
[3:0] RESERVED
```

```memorymap
memorymap
title: Flash
cols: 16

0x0000-0x0FFF: Boot @fixed role=boot
0x1000-0x1FFF: App @accent role=app
```

```mermaid
graph TD
  A[Start] --> B[End]
```

```apidoc
source: specs/api.yml
```

![Clock](../assets/generated/wavedrom/clk.svg)
";

    fn fixture() -> Fixture {
        let f = Fixture::new("");
        f.document("a", DOCUMENT);
        f.write("a/src/specs/api.yml", SPEC);
        f.write(
            "a/assets/resources/wavedrom/json/clk.json",
            "{ signal: [{ name: 'clk', wave: 'p....' }, { name: 'd', wave: 'x.345x', data: 'a b c' }] }",
        );
        f
    }

    fn cache_entries(f: &Fixture) -> Vec<PathBuf> {
        let dir = f.path(".puzzle/cache/dsl");
        let mut entries: Vec<PathBuf> =
            fs::read_dir(dir).map_or_default(|rd| rd.map(|e| e.unwrap().path()).collect());
        entries.sort();
        entries
    }

    #[test]
    fn every_kind_is_drawn_and_placed() {
        let f = fixture();
        let report = f.build_html();
        let a = &report.targets[0];
        assert!(a.ok(), "{:?}", codes_of(&a.diagnostics));
        assert!(!codes_of(&a.diagnostics).contains(&codes::W_DSL_UNAVAILABLE));

        // One SVG per drawn fence, named by the fence's index (packet 0,
        // registermap 1, memorymap 2, mermaid 3); the apidoc is HTML and has
        // no file.
        for name in ["0-1", "1-1", "2-1", "3-1"] {
            let svg = fs::read_to_string(f.path(&format!(".puzzle/a/diagrams/{name}.svg")))
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(svg.starts_with("<svg"), "{name}");
        }
        assert!(!f.exists(".puzzle/a/diagrams/4-1.svg"));
        // The ids of each figure carry the fence's prefix.
        let packet = fs::read_to_string(f.path(".puzzle/a/diagrams/0-1.svg")).unwrap();
        let memory = fs::read_to_string(f.path(".puzzle/a/diagrams/2-1.svg")).unwrap();
        assert!(packet.contains("f0-") && memory.contains("f2-"));

        // The WaveDrom asset is generated and the figure that names it finds it.
        assert!(f.exists("a/assets/generated/wavedrom/clk.svg"));

        let html = fs::read_to_string(f.path("dist/a/a.html")).unwrap();
        assert!(html.contains("Ping"), "the apidoc table is in the page");
        assert!(
            html.contains("--if-accent"),
            "the renderer's CSS is embedded with the fragments"
        );
        // The spec file is watched.
        assert!(a.inputs.contains(&f.path("a/src/specs/api.yml")));
    }

    #[test]
    fn a_second_build_serves_the_drawings_from_the_cache() {
        let f = fixture();
        assert!(!f.build_html().has_errors());
        let entries = cache_entries(&f);
        // packet, registermap, memorymap, mermaid, apidoc as HTML, wavedrom.
        assert_eq!(entries.len(), 6, "{entries:?}");

        // Mark the packet's entry; a hit shows the mark in the diagram file.
        let packet = entries
            .iter()
            .find(|path| {
                fs::read_to_string(path)
                    .unwrap()
                    .contains("\"alt\":\"Frame\"")
            })
            .expect("the packet's entry");
        let text = fs::read_to_string(packet).unwrap();
        fs::write(packet, text.replace("<svg", "<svg data-from-cache='1'")).unwrap();

        assert!(!f.build_html().has_errors());
        let svg = fs::read_to_string(f.path(".puzzle/a/diagrams/0-1.svg")).unwrap();
        assert!(svg.contains("data-from-cache"));
        assert_eq!(cache_entries(&f), entries, "no entry was added");
    }

    #[test]
    fn a_changed_description_is_drawn_again() {
        let f = fixture();
        assert!(!f.build_html().has_errors());
        let before = cache_entries(&f).len();
        f.document("a", &DOCUMENT.replace("title: Frame", "title: Other frame"));
        assert!(!f.build_html().has_errors());
        assert_eq!(cache_entries(&f).len(), before + 1);
        let svg = fs::read_to_string(f.path(".puzzle/a/diagrams/0-1.svg")).unwrap();
        assert!(!svg.contains("data-from-cache"));
    }

    #[test]
    fn a_missing_apidoc_source_fails_the_target_at_the_fence() {
        let f = fixture();
        fs::remove_file(f.path("a/src/specs/api.yml")).unwrap();
        let report = f.build_html();
        assert!(!report.targets[0].ok());
        let missing = report.targets[0]
            .diagnostics
            .iter()
            .find(|d| d.code == codes::E_DSL_FILE_NOT_FOUND)
            .expect("E_DSL_FILE_NOT_FOUND");
        let span = missing.span.as_ref().expect("a position");
        assert!(span.file.ends_with("a/src/index.md"), "{span:?}");
        assert_eq!(span.line, 36, "the apidoc fence opens on line 36");
        assert!(!f.exists("dist/a/a.html"));
        // The other target is not affected.
        assert!(report.targets[1].ok());
        assert!(f.exists("dist/b/b.html"));
    }

    #[test]
    fn a_renderer_error_fails_the_target_and_keeps_the_old_output() {
        let f = fixture();
        assert!(!f.build_html().has_errors());
        let before = fs::read(f.path("dist/a/a.html")).unwrap();

        f.document(
            "a",
            &DOCUMENT.replace("B2: Length @data role=len", "not a field"),
        );
        let report = f.build_html();
        let a = &report.targets[0];
        assert!(!a.ok());
        let found = codes_of(&a.diagnostics);
        assert!(found.iter().any(|c| c.starts_with("PKT_E")), "{found:?}");
        assert!(found.contains(&codes::E_DSL_RENDER), "{found:?}");
        let own = a
            .diagnostics
            .iter()
            .find(|d| d.code.starts_with("PKT_E"))
            .unwrap();
        let span = own.span.as_ref().expect("a position in the Markdown file");
        assert!(span.file.ends_with("a/src/index.md"), "{span:?}");
        assert!(a.html.is_none());
        assert_eq!(fs::read(f.path("dist/a/a.html")).unwrap(), before);
    }

    #[test]
    fn a_wavedrom_error_names_the_json_file() {
        let f = fixture();
        f.write("a/assets/resources/wavedrom/json/bad.json", "{ signal: [ ");
        let report = f.build_html();
        let a = &report.targets[0];
        assert!(!a.ok());
        let d = a.diagnostics.iter().find(|d| d.span.is_some()).unwrap();
        assert!(
            d.span
                .as_ref()
                .unwrap()
                .file
                .ends_with("wavedrom/json/bad.json")
        );
        assert!(!f.exists("dist/a/a.html"));
    }
}

/// The design model in a build, on a copy of `fixtures/model`.
mod model {
    use super::*;

    /// The workspace the tests copy, from the crate directory.
    const FIXTURE: &str = "../../fixtures/model";
    /// A target of the fixture whose document has `model` fences, including the
    /// `io-map` view.
    // The orchestrator fills the constants below from `fixtures/model`.
    const MODEL_TARGET: &str = "spec";
    /// Two cells of one row of that `io-map` table: the pin's name and its net.
    const IO_MAP_PIN_NAME: &str = "IO4";
    const IO_MAP_NET: &str = "I2C0_SDA";
    /// A model file that holds hardware data, relative to the workspace.
    const HARDWARE_FILE: &str = "model/hardware.yaml";
    /// A model file that holds requirements data, relative to the workspace.
    const REQUIREMENTS_FILE: &str = "model/requirements.yaml";
    /// A target added by the tests; its document has no `model` fence.
    const PLAIN_TARGET: &str = "plain";

    fn copy(from: &std::path::Path, to: &std::path::Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy(&entry.path(), &target);
            } else {
                fs::copy(entry.path(), target).unwrap();
            }
        }
    }

    /// A temporary copy of the fixture with the extra target `plain`.
    fn workspace() -> Fixture {
        use std::fmt::Write as _;
        let dir = tempfile::tempdir().unwrap();
        copy(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(FIXTURE),
            dir.path(),
        );
        let f = Fixture { dir };
        let mut targets = fs::read_to_string(f.path("build-targets.toml")).unwrap();
        let _ = writeln!(
            targets,
            "\n[[targets]]\nid = \"{PLAIN_TARGET}\"\nroot = \"{PLAIN_TARGET}\""
        );
        f.write("build-targets.toml", &targets);
        f.document(PLAIN_TARGET, "# Plain\n\n## Section\n\nNo model here.\n");
        f
    }

    fn build_one(f: &Fixture, target: &str) -> puzzle_build::TargetReport {
        let mut report = build(
            &f.workspace(),
            &[target.to_owned()],
            HTML_ONLY,
            &BuildOptions::default(),
            &Silent,
        );
        assert_eq!(report.targets.len(), 1);
        report.targets.remove(0)
    }

    fn break_hardware(f: &Fixture) {
        f.write(HARDWARE_FILE, "format: puzzle-hardware/v1\ndevices: [\n");
    }

    /// Two schema violations, at two different lines of the requirements file.
    fn break_requirements(f: &Fixture) {
        f.write(
            REQUIREMENTS_FILE,
            "format: puzzle-requirements/v1\nrequirements:\n  - id: REQ-GW-001\n    \
             text: one\n    status: nonsense\n  - id: REQ-GW-002\n    text: two\n    \
             status: nonsense\n",
        );
    }

    #[test]
    fn a_model_fence_becomes_a_table_in_the_html() {
        let f = workspace();
        let report = build_one(&f, MODEL_TARGET);
        assert!(report.ok(), "{:?}", report.diagnostics);
        let html = fs::read_to_string(report.html.as_ref().unwrap()).unwrap();
        assert!(html.contains(IO_MAP_PIN_NAME), "{IO_MAP_PIN_NAME}");
        assert!(html.contains(IO_MAP_NET), "{IO_MAP_NET}");
        assert!(html.contains("<table"), "a generated table");
    }

    #[test]
    fn a_broken_model_fails_a_target_that_uses_it() {
        let f = workspace();
        break_hardware(&f);
        let report = build_one(&f, MODEL_TARGET);
        assert!(!report.ok());
        let found = codes_of(&report.diagnostics);
        assert!(found.iter().any(|c| c.starts_with("E_MODEL_")), "{found:?}");
        assert!(report.html.is_none());
        assert!(!f.exists(&format!("dist/{MODEL_TARGET}/{MODEL_TARGET}.html")));
    }

    #[test]
    fn a_model_load_error_is_reported_in_full_once_across_fences() {
        const SHORT: &str = "the model failed to load; run `puzzle model check`";
        let f = workspace();
        break_requirements(&f);
        f.document(
            MODEL_TARGET,
            "# Model\n\n## First\n\n```model\nview: requirements\n```\n\n## Second\n\n\
             ```model\nview: requirements\n```\n",
        );
        let report = build_one(&f, MODEL_TARGET);
        assert!(!report.ok());

        let full: Vec<&puzzle_diag::Diagnostic> = report
            .diagnostics
            .iter()
            .filter(|d| d.message != SHORT)
            .collect();
        let mut errors: Vec<(&str, &str)> =
            full.iter().map(|d| (d.code, d.message.as_str())).collect();
        errors.sort_unstable();
        assert!(errors.len() >= 2, "{errors:?}");
        for pair in errors.windows(2) {
            assert_ne!(pair[0], pair[1], "a load error repeated: {errors:?}");
        }

        let short: Vec<&puzzle_diag::Diagnostic> = report
            .diagnostics
            .iter()
            .filter(|d| d.message == SHORT)
            .collect();
        assert_eq!(short.len(), 1, "{:?}", report.diagnostics);
        assert_eq!(short[0].code, full[0].code);
        assert_eq!(short[0].severity, puzzle_diag::Severity::Error);
    }

    #[test]
    fn the_model_files_are_inputs_when_the_model_fails_to_load() {
        let f = workspace();
        break_requirements(&f);
        let report = build_one(&f, MODEL_TARGET);
        assert!(!report.ok());
        for file in ["model/index.yaml", REQUIREMENTS_FILE, HARDWARE_FILE] {
            assert!(
                report.inputs.iter().any(|p| p.ends_with(file)),
                "{file} in {:?}",
                report.inputs
            );
        }
    }

    #[test]
    fn a_target_without_model_fences_never_reads_the_model() {
        let f = workspace();
        break_hardware(&f);
        let report = build_one(&f, PLAIN_TARGET);
        assert!(report.ok(), "{:?}", report.diagnostics);
        assert!(report.html.is_some());
    }

    #[test]
    fn the_model_files_are_inputs_of_the_target() {
        let f = workspace();
        let report = build_one(&f, MODEL_TARGET);
        assert!(report.ok(), "{:?}", report.diagnostics);
        for file in ["model/index.yaml", HARDWARE_FILE] {
            assert!(
                report.inputs.iter().any(|p| p.ends_with(file)),
                "{file} in {:?}",
                report.inputs
            );
        }
    }

    #[test]
    fn a_build_reports_model_warnings_nowhere() {
        let f = workspace();
        let report = build_one(&f, MODEL_TARGET);
        assert!(
            report
                .diagnostics
                .iter()
                .all(|d| !d.code.starts_with("W_MODEL_")),
            "{:?}",
            report.diagnostics
        );
    }
}

/// A copy of `fixtures/<name>` without what earlier builds left in it.
fn fixture_copy(name: &str) -> (tempfile::TempDir, Workspace) {
    let from = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    let dir = tempfile::tempdir().unwrap();
    let mut folders = vec![PathBuf::new()];
    while let Some(folder) = folders.pop() {
        fs::create_dir_all(dir.path().join(&folder)).unwrap();
        for entry in fs::read_dir(from.join(&folder)).unwrap() {
            let path = folder.join(entry.unwrap().file_name());
            if path.ends_with(".puzzle") || path.ends_with("dist") {
                continue;
            }
            if from.join(&path).is_dir() {
                folders.push(path);
            } else {
                fs::copy(from.join(&path), dir.path().join(&path)).unwrap();
            }
        }
    }
    let workspace = puzzle_config::load(dir.path(), &Env::default()).unwrap();
    (dir, workspace)
}

/// The page of the review has the text of the normal HTML, writes nothing to `dist/`, and
/// names lines that hold the text of the block.
#[test]
fn the_review_page_has_the_text_of_the_html_and_its_sources() {
    for name in ["sample", "model"] {
        let (dir, workspace) = fixture_copy(name);
        for target in &workspace.targets {
            let report = review(&workspace, &target.id);
            assert!(!report.has_errors(), "{name}: {report:?}");
            assert!(!dir.path().join("dist").exists(), "{name}");
            let path = report.targets[0].html.clone().unwrap();
            assert_eq!(
                path,
                dir.path()
                    .join(".puzzle")
                    .join(&target.id)
                    .join("review.html")
            );
            let located = puzzle_html::page_text(&fs::read_to_string(path).unwrap()).unwrap();

            let ids = [target.id.clone()];
            let report = build(
                &workspace,
                &ids,
                HTML_ONLY,
                &BuildOptions::default(),
                &Silent,
            );
            let html = fs::read_to_string(report.targets[0].html.as_ref().unwrap()).unwrap();
            assert!(!html.contains("data-src="), "{name}");
            let plain = puzzle_html::page_text(&html).unwrap();
            assert_eq!(plain.text, located.text, "{name}");
            assert_eq!(plain.headings, located.headings, "{name}");
            fs::remove_dir_all(dir.path().join("dist")).unwrap();

            assert!(
                located.blocks.len() > 20,
                "{name}: {}",
                located.blocks.len()
            );
            for (at, heading) in &located.headings {
                let block = located
                    .blocks
                    .iter()
                    .find(|b| b.start == *at)
                    .unwrap_or_else(|| panic!("{name}: no source for {heading}"));
                let (file, lines) = block.source.rsplit_once(':').unwrap();
                let first: usize = lines.split_once('-').unwrap().0.parse().unwrap();
                let source = fs::read_to_string(dir.path().join(file)).unwrap();
                let line = source.lines().nth(first - 1).unwrap();
                let words = heading.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
                assert!(
                    line.starts_with('#') && line.contains(words.trim()),
                    "{name}: {heading}: {line}"
                );
            }
        }
    }
}

#[test]
fn rows_and_diagrams_of_model_views_name_their_element() {
    let (dir, workspace) = fixture_copy("model");
    let report = review(&workspace, &workspace.targets[0].id);
    assert!(!report.has_errors(), "{report:?}");
    let html = fs::read_to_string(dir.path().join(".puzzle/spec/review.html")).unwrap();
    let page = puzzle_html::page_text(&html).unwrap();
    let element = |needle: &str| -> Vec<(String, String)> {
        page.blocks
            .iter()
            .filter(|b| String::from_utf16_lossy(&page.text[b.start..b.end]).contains(needle))
            .filter_map(|b| b.element.clone())
            .collect()
    };
    // The I/O map of U1: the row of a pin stands for the component.
    let of_pin = element("IO4");
    assert!(
        of_pin
            .iter()
            .any(|(id, source)| id == "main.U1" && source.starts_with("model/hardware.yaml:")),
        "{of_pin:?}"
    );
    // The block diagram is a figure without text.
    assert!(html.contains("<figure"));
    assert!(
        page.blocks
            .iter()
            .any(|b| b.element.as_ref().is_some_and(|(id, _)| id == "main")),
    );
}

#[test]
fn clean_without_targets_keeps_the_review_comments() {
    let f = Fixture::new("");
    f.build_html();
    f.write(".puzzle/_review/a.json", "{}");
    assert!(clean(&f.workspace(), None).is_empty());
    assert!(f.exists(".puzzle/_review/a.json"));
    assert!(!f.exists(".puzzle/a"));
    assert!(!f.exists(".puzzle/cache"));
}
