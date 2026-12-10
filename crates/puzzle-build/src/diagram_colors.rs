//! The diagrams follow the colour theme, whatever the kind.
//!
//! One invented document holds every diagram kind, with every colour preset and several
//! transports and statuses. It is built with the real colour themes; the colours of every
//! drawing (SVG files, the apidoc HTML in the DSL cache, the apidoc stylesheet, the `WaveDrom`
//! files) are collected and checked:
//!
//! - in the `mono` theme every colour is a grey;
//! - two themes whose files share no colour role share no colour, except pure black and the
//!   faintest ink washes, near-white greys that round to the same value;
//! - a front matter `color-theme` colours everything, `WaveDrom` included, as the same theme in
//!   the profile does.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use puzzle_config::{Env, Workspace};

use crate::{BuildOptions, Formats, Silent, build};

const TRANSPORTS: [&str; 12] = [
    "http",
    "mqtt",
    "webhook",
    "websocket",
    "sse",
    "kafka",
    "amqp",
    "grpc",
    "graphql",
    "jsonrpc",
    "file",
    "cloudevents",
];

const FENCES: &str = "
## Mermaid

```mermaid
flowchart LR
  A[Sensor] --> B{Valid?}
  B -- yes --> C([Publish])
  B -. no .-> D[(Drop)]
  C ==> E{{Done}}
  subgraph Edge
    A
    B
  end
```

```mermaid
sequenceDiagram
  actor U as User
  participant G as Gateway
  participant N as Node
  U->>G: Start
  G->>N: Start request
  N-->>G: Accepted
  Note over G,N: handshake
  alt ok
    G->>U: Done
  else failed
    G--)U: Error
  end
  loop every chunk
    G->>N: Chunk
  end
```

```mermaid
stateDiagram-v2
  [*] --> Idle
  Idle --> Receiving : start
  state Receiving {
    [*] --> Chunk
    Chunk --> Chunk : next
  }
  Receiving --> Verifying : last chunk
  Verifying --> Idle : done
```

```mermaid
classDiagram
  class IBus {
    <<interface>>
    +read(addr, len) bytes
  }
  class SpiBus {
    +read(addr, len) bytes
  }
  IBus <|.. SpiBus
  SpiBus --> Clock
```

```mermaid
erDiagram
  DEVICE ||--o{ READING : emits
  DEVICE {
    uuid id PK
    string serial
  }
  READING {
    bigint ts PK
    uuid device_id FK
  }
```

```mermaid
xychart-beta
  title \"Throughput\"
  x-axis \"Stage\" [parse, layout, render]
  y-axis \"ms\" 0 --> 40
  bar [12, 30, 18]
  bar [8, 20, 14]
  line [10, 25, 20]
  line [5, 15, 30]
```

```mermaid
swimlane LR
lane Client
  Request
lane Server
  Validate
  Process
lane Database
  Query
Request -> Validate
Validate -> Query
Query -> Process
```

## Wireglyph

```packet
title: Every preset
meta: Opcode 0x1B, 8 bytes
cols: 8
wrap: 8
ruler: byte

B1: Accent @accent role=a1
B2: Data @data role=a2
B3: Muted @muted role=a3
B4: Fixed @fixed role=a4
B5: Note @note role=a5
B6: Warn @warn role=a6
B7: Error @error role=a7
  bitsView: grid
  bitsColumns: 4
  bits:
    b0: One = 1 @accent role=f1
    b1: Two = 0 @warn role=f2
    b2-7: Rest @muted role=f3
B8: Blank @blank role=a8
```

```registermap
title: Control register
meta: 16-bit control register
width: 16
offset: 0x40013000

[15:13] Reserved @muted role=rsvd
[12:10] BaudDiv = 3 @data role=baud
[9] LSBFirst = 0 @data role=rw
[8:4] Reserved @muted role=rsvd
[3] ERRIE = 0 @warn role=irq
[2] MSTR = 1 @accent role=rw
[1] CPOL = 0 @error role=rw
[0] CPHA = 0 @note role=rw
```

```memorymap
title: Flash layout
meta: 8 MiB NOR flash
cols: 16
0x000000-0x00FFFF: Boot @fixed role=boot
0x010000-0x1FFFFF: Slot A @accent role=slot0
0x200000-0x3FFFFF: Slot B @data role=slot1
0x400000-0x4FFFFF: Note @note role=n
0x500000-0x5FFFFF: Warn @warn role=w
0x600000-0x6FFFFF: Error @error role=e
0x800000-0x8FFFFF: Reserved @muted role=rsvd
```

```dipsw
title: Boot mode
width: 4
switch: SW1-SW4
columns: Mode | Pattern | Note
0b00xx Internal flash | Default
0b01xx UART loader | Prints boot messages
0b1100 Test mode | Not for field use
```

## WaveDrom

![Clock](../assets/generated/wavedrom/clk.svg)
";

const WAVEDROM: &str = "{
  signal: [
    { name: 'clk', wave: 'p.........' },
    { name: 'bus', wave: 'x.2345678.9=x', data: ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i'] },
    { name: 'ctl', wave: '0.1.zxudHL', node: '.a.b' },
    ['group', { name: 'g1', wave: '01.0' }],
  ],
  edge: ['a~>b wait'],
  head: { text: 'Timing', tick: 0 },
  foot: { text: 'Every data fill', tock: 0 },
}";

/// The document: the fences above, then the interface specification once per transport as the
/// document's HTML would carry it (the PDF gets an SVG of the single operation), and once as SVG.
fn document() -> String {
    let mut text = format!("# Colours\n{FENCES}\n## Interface\n\n");
    for transport in TRANSPORTS {
        write!(
            text,
            "```apidoc\nsource: specs/all.yml\noperation: op-{transport}\n```\n\n"
        )
        .unwrap();
    }
    text.push_str("```apidoc\nsource: specs/all.yml\nrenderer: svg\noperation: op-http\n```\n");
    text
}

/// One operation per transport (not `ble-gatt`, whose operations have a shape of their own; its chip
/// colours are in the stylesheet), with every status class, a required and an optional parameter and
/// both kinds of retry.
fn spec() -> String {
    let mut text = String::from(
        "apiVersion: interface-spec/v1\ninfo:\n  id: demo\n  title: Demo\n  version: 1.0.0\noperations:\n",
    );
    for transport in TRANSPORTS {
        write!(
            text,
            "  - id: op-{transport}
    title: Operation over {transport}
    interfaceType: api
    transport: {transport}
    pattern: requestResponse
    tags: [demo]
    address:
      kind: path
      method: GET
      value: /demo/{transport}
    parameters:
      query:
        limit:
          type: integer
          required: true
          description: Page size
        cursor:
          type: string
          description: Start after this item
    responses:
      \"200\":
        description: Done
      \"301\":
        description: Moved
      \"404\":
        description: Not found
      \"500\":
        description: Failed
      default:
        description: Anything else
    errors:
      - code: GONE
        status: 404
        retryable: false
        description: It is gone.
      - code: BUSY
        status: 500
        retryable: true
        description: Try again.
    examples:
      - title: Request
        role: request
        value: \"GET /demo/{transport}?limit=2\"
"
        )
        .unwrap();
    }
    text
}

struct Fixture {
    dir: tempfile::TempDir,
}

impl Fixture {
    /// A workspace with one target `a` that holds the invented document. `profile` is appended to the
    /// profile; `front_matter` is put before the document.
    fn new(profile: &str, front_matter: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let this = Self { dir };
        this.write(
            "config/build-profile.toml",
            &format!("version = \"2\"\n{profile}"),
        );
        this.write(
            "build-targets.toml",
            "[[targets]]\nid = \"a\"\nroot = \"a\"\n",
        );
        this.write("a/src/index.md", &format!("{front_matter}{}", document()));
        this.write("a/src/specs/all.yml", &spec());
        this.write("a/assets/resources/wavedrom/json/clk.json", WAVEDROM);
        this
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.dir.path().join(relative)
    }

    fn write(&self, relative: &str, content: &str) {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn workspace(&self) -> Workspace {
        puzzle_config::load(self.dir.path(), &Env::default()).unwrap()
    }

    fn build(&self) {
        let report = build(
            &self.workspace(),
            &[],
            Formats {
                pdf: false,
                html: true,
            },
            &BuildOptions::default(),
            &Silent,
        );
        assert!(
            !report.has_errors(),
            "{:?}",
            report.targets[0]
                .diagnostics
                .iter()
                .map(|d| format!("{} {}", d.code, d.message))
                .collect::<Vec<_>>()
        );
    }

    fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.path(relative)).unwrap()
    }

    /// Every file that carries a drawing: the SVGs of the build, the `WaveDrom` files, the cache
    /// (every drawing as the renderer returned it, the apidoc HTML included) and the stylesheet of
    /// the apidoc fragments.
    fn drawings(&self) -> Vec<(String, String)> {
        let mut found = Vec::new();
        for root in [
            ".puzzle/a/diagrams",
            ".puzzle/cache/dsl",
            "a/assets/generated/wavedrom",
        ] {
            collect(&self.path(root), &mut found);
        }
        let css = self.path(".puzzle/a/dsl.css");
        found.push((slashed(&css), fs::read_to_string(css).unwrap()));
        found
    }

    /// The colours of [`Fixture::drawings`].
    fn colors(&self) -> BTreeSet<String> {
        self.drawings()
            .iter()
            .flat_map(|(_, text)| hex_colors(text))
            .collect()
    }
}

/// A path written with `/`, on every platform, for comparing and matching.
fn slashed(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

fn collect(dir: &Path, found: &mut Vec<(String, String)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.map(|e| e.unwrap().path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect(&path, found);
        } else if let Ok(text) = fs::read_to_string(&path) {
            found.push((slashed(&path), text));
        }
    }
}

/// The `#rgb` and `#rrggbb` colours in `text`, as `#rrggbb` in lower case. An id reference
/// (`url(#id)`, `href="#id"`) and an anchor name are not colours.
fn hex_colors(text: &str) -> BTreeSet<String> {
    let bytes = text.as_bytes();
    let mut colors = BTreeSet::new();
    for (at, byte) in bytes.iter().enumerate() {
        if *byte != b'#' {
            continue;
        }
        let before = &text[..at];
        if before.ends_with("url(") || before.ends_with("href=\"") || before.ends_with("href=\\\"")
        {
            continue;
        }
        let digits: String = text[at + 1..]
            .chars()
            .take_while(char::is_ascii_hexdigit)
            .collect();
        let after = text[at + 1 + digits.len()..].chars().next();
        if after.is_some_and(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            continue;
        }
        match digits.len() {
            6 => {
                colors.insert(format!("#{}", digits.to_ascii_lowercase()));
            }
            3 => {
                let wide: String = digits.chars().flat_map(|c| [c, c]).collect();
                colors.insert(format!("#{}", wide.to_ascii_lowercase()));
            }
            _ => {}
        }
    }
    colors
}

/// Colour spellings the renderers must not use: a function, or a name.
fn foreign_spellings(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for needle in [
        "rgb(",
        "rgba(",
        "hsl(",
        "hsla(",
        "color-mix(",
        "oklch(",
        "var(--c",
    ] {
        if text.contains(needle) {
            found.push(needle.to_owned());
        }
    }
    // A named colour in a paint attribute: `fill="red"`.
    for attribute in ["fill", "stroke", "stop-color", "flood-color"] {
        let mut rest = text;
        let pattern = format!("{attribute}=\"");
        while let Some(at) = rest.find(&pattern) {
            rest = &rest[at + pattern.len()..];
            let value: String = rest.chars().take_while(|c| *c != '"').collect();
            let paint = value.starts_with('#')
                || value.starts_with("url(")
                || matches!(value.as_str(), "none" | "currentColor" | "transparent");
            if !paint {
                found.push(format!("{attribute}=\"{value}\""));
            }
        }
    }
    found
}

fn grey(color: &str) -> bool {
    color[1..3] == color[3..5] && color[3..5] == color[5..7]
}

/// What two themes may share: pure black, and an ink wash: a near-white that is grey to within a few
/// steps (a lane of a swimlane is the ink at 4 percent over white, `#f6f6f6` for every theme whose ink
/// is near black, whatever its hue; the washes of two such inks round to the same value now and then).
fn may_be_shared(color: &str) -> bool {
    let channel = |at: usize| u8::from_str_radix(&color[at..at + 2], 16).unwrap();
    let (r, g, b) = (channel(1), channel(3), channel(5));
    let (low, high) = (r.min(g).min(b), r.max(g).max(b));
    color == "#000000" || (low >= 0xe0 && high - low <= 3)
}

fn theme(name: &str) -> Fixture {
    Fixture::new(&format!("[theme]\ncolors = \"{name}\"\n"), "")
}

#[test]
fn every_diagram_kind_is_drawn_and_the_colours_are_found() {
    let w = theme("blue");
    w.build();
    let colors = w.colors();
    assert!(colors.len() > 40, "{}: {colors:?}", colors.len());
    let drawings = w.drawings();
    // Every kind left a drawing: the mermaid, packet, register map, memory map and DIP switch
    // SVGs, the apidoc as SVG and as HTML, the WaveDrom file and its copy for the document.
    let svgs = drawings
        .iter()
        .filter(|(name, _)| {
            name.contains(".puzzle/a/diagrams/")
                && Path::new(name).extension().is_some_and(|e| e == "svg")
        })
        .count();
    assert_eq!(svgs, 7 + 1 + 1 + 1 + 1 + 1 + 1, "{drawings:?}");
    assert!(
        drawings
            .iter()
            .any(|(name, text)| name.contains("cache/dsl") && text.contains("if-chip--cloudevents"))
    );
    assert!(w.path("a/assets/generated/wavedrom/clk.svg").is_file());
    assert!(w.path(".puzzle/a/diagrams/wavedrom/clk.svg").is_file());
    for (name, text) in drawings {
        assert_eq!(foreign_spellings(&text), Vec::<String>::new(), "{name}");
    }
}

#[test]
fn the_mono_theme_draws_every_diagram_in_greys() {
    let w = theme("mono");
    w.build();
    let colored: Vec<String> = w.colors().into_iter().filter(|c| !grey(c)).collect();
    assert_eq!(colored, Vec::<String>::new());
    for (name, text) in w.drawings() {
        assert_eq!(foreign_spellings(&text), Vec::<String>::new(), "{name}");
    }
}

/// The colours a theme file gives the diagrams: the tokens and the alert roles. (The fill of code only
/// enters as a mix.)
fn roles_of(id: &str) -> BTreeSet<(u8, u8, u8)> {
    let theme = puzzle_theme::resolve_colors(id).unwrap();
    theme
        .roles
        .named()
        .into_iter()
        .filter(|(name, _)| {
            matches!(*name, "ink" | "mute" | "faint" | "accent" | "accent2")
                || name.starts_with("alert-")
        })
        .map(|(_, rgb)| (rgb.0, rgb.1, rgb.2))
        .collect()
}

/// Two colour themes whose files give the diagrams no colour in common draw no colour in common.
/// (Some theme files share a colour on purpose, such as the green of `tip` in `blue` and `teal`; the
/// drawings of those two share the tints of it.)
#[test]
fn two_themes_share_no_colour() {
    let ids = puzzle_theme::color_theme_ids();
    let colors: Vec<(&str, BTreeSet<String>)> = ids
        .iter()
        .map(|id| {
            let w = theme(id);
            w.build();
            (*id, w.colors())
        })
        .collect();
    let mut checked = 0;
    for (i, (a, first)) in colors.iter().enumerate() {
        for (b, second) in &colors[i + 1..] {
            if !roles_of(a).is_disjoint(&roles_of(b)) {
                continue;
            }
            checked += 1;
            let shared: BTreeSet<_> = first.intersection(second).cloned().collect();
            let unexpected: Vec<_> = shared.iter().filter(|c| !may_be_shared(c)).collect();
            assert!(unexpected.is_empty(), "{a} and {b} share {unexpected:?}");
        }
    }
    assert!(checked >= 10, "{checked} pairs of themes were compared");
}

#[test]
fn a_front_matter_colour_theme_colours_every_diagram_like_the_profile_does() {
    let in_front_matter = Fixture::new(
        "[theme]\ncolors = \"blue\"\n",
        "---\ncolor-theme: burgundy\n---\n",
    );
    in_front_matter.build();
    let in_profile = theme("burgundy");
    in_profile.build();
    let blue = theme("blue");
    blue.build();

    // The drawings of the document are those of the same theme in the profile.
    let mut compared = 0;
    for (name, text) in in_front_matter.drawings() {
        // The file under `assets/generated/` is the profile's, drawn before the document is read.
        if name.contains("a/assets/generated/") {
            continue;
        }
        let relative = name.strip_prefix(&slashed(in_front_matter.dir.path()));
        let relative = relative.unwrap_or(&name).trim_start_matches('/');
        if relative.contains("cache/dsl") {
            continue;
        }
        let same = in_profile.read(relative);
        assert_eq!(text, same, "{relative}");
        compared += 1;
    }
    assert!(compared >= 10, "{compared}");

    // WaveDrom: the copy the document uses is burgundy; the file under `assets/generated/` keeps the
    // blue of the profile, as `puzzle assets` draws it.
    let copy = in_front_matter.read(".puzzle/a/diagrams/wavedrom/clk.svg");
    assert_eq!(copy, in_profile.read("a/assets/generated/wavedrom/clk.svg"));
    assert_eq!(
        in_front_matter.read("a/assets/generated/wavedrom/clk.svg"),
        blue.read("a/assets/generated/wavedrom/clk.svg")
    );
    assert_ne!(copy, blue.read("a/assets/generated/wavedrom/clk.svg"));

    // No colour of the blue theme is left in what the document uses.
    let used = |w: &Fixture| -> BTreeSet<String> {
        w.drawings()
            .iter()
            .filter(|(name, _)| {
                !name.contains("a/assets/generated/") && !name.contains("cache/dsl")
            })
            .flat_map(|(_, text)| hex_colors(text))
            .collect()
    };
    let shared: Vec<String> = used(&in_front_matter)
        .intersection(&used(&blue))
        .filter(|c| !may_be_shared(c))
        .cloned()
        .collect();
    assert_eq!(shared, Vec::<String>::new());

    // The pages are the same too.
    assert_eq!(
        in_front_matter.read("dist/a/a.html"),
        in_profile.read("dist/a/a.html")
    );
}
