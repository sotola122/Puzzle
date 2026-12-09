# Getting started

This page creates a workspace, builds it, and adds a second document. It assumes `puzzle` is installed ([install.md](install.md)) and that Noto Sans CJK JP and Noto Sans Mono CJK JP are on the system.

## Create a workspace

A workspace is a directory with a `build-targets.toml` file. Each entry in it is a target: one document, built into one PDF and one HTML file.

```sh
mkdir my-docs
cd my-docs
puzzle init
```

`puzzle init` creates these files:

```text
my-docs/
├─ build-targets.toml            the list of documents
├─ config/
│  ├─ build-profile.toml         settings shared by all documents
│  └─ assets/logo.svg            the logo shown on the cover
├─ docs/                         the root of the target `docs`
│  ├─ src/index.md               the document
│  └─ assets/resources/
│     ├─ drawio/                 .drawio drawings
│     └─ wavedrom/json/          WaveDrom timing diagrams
└─ .gitignore                    ignores .puzzle/ and dist/
```

`build-targets.toml` names the target:

```toml
[[targets]]
id = "docs"
root = "docs"
```

`config/build-profile.toml` holds company name, theme, lint rules and the other settings. A fresh one is short; [Configuration](configuration.md) lists every key.

```toml
version = "2"

[document]
logo = "config/assets/logo.svg"
# company = "Example Inc."
# department = "Engineering"
# confidential = "Confidential"
# watermark = "Draft"

[lint]
presets = ["ja-spacing"]
```

The document starts at `<root>/src/index.md`. Long documents are split into several files that `index.md` pulls in with `[include](path)` lines; see [Writing documents](writing.md).

## Build

```sh
puzzle build --format all
```

```text
docs: dist/docs/docs.pdf (4 pages)
docs: dist/docs/docs.html
```

`--format` takes `pdf` (the default), `html` or `all`. Output goes to `dist/<id>/<id>.pdf` and `dist/<id>/<id>.html`. A target can choose another PDF path with `output` in `build-targets.toml`; the HTML file gets the same path with the extension `.html`.

Puzzle also leaves working files in `.puzzle/`:

| Path | Content |
| --- | --- |
| `.puzzle/<id>/assembled.md` | The document after includes are expanded |
| `.puzzle/<id>/main.typ` | The Typst source of the PDF |
| `.puzzle/<id>/diagrams/` | One SVG per rendered diagram |
| `.puzzle/cache/` | Cached diagram and draw.io results |

`puzzle clean` removes the outputs and `.puzzle/`.

While you write, run `puzzle watch`. It builds the PDF and the HTML, serves the HTML at `http://127.0.0.1:8000/` (the page reloads after each rebuild) and the PDF at `/pdf`, and rebuilds when a source file, an included file, an image or a configuration file changes. `--port` or `[preview] port` change the port.

## Add a second document

```sh
puzzle init --root handbook
```

```text
created handbook/src/index.md
created handbook/assets/resources/drawio/.gitkeep
created handbook/assets/resources/wavedrom/json/.gitkeep
updated build-targets.toml
```

`build-targets.toml` now has two targets, and `puzzle build` builds both:

```toml
[[targets]]
id = "docs"
root = "docs"

[[targets]]
id = "handbook"
root = "handbook"
```

```text
docs: dist/docs/docs.pdf (4 pages)
handbook: dist/handbook/handbook.pdf (4 pages)
```

The name after `--root` becomes both the `id` and the `root`, and may use lowercase letters, digits and `-`. To build one document, pass `--target handbook`; repeat the option for several.

All targets share `config/build-profile.toml`. A target can override parts of it with an overlay file; see [Configuration](configuration.md#overlays).

On a workspace that has no `build-targets.toml` yet, `puzzle init --root guide` creates the shared configuration and a `guide/` directory, without a `docs/` directory.

## Next steps

- [Writing documents](writing.md): front matter, figures, tables, alerts.
- [Diagrams](diagrams.md): the text formats the renderers read.
- [Configuration](configuration.md): company, cover, numbering, fonts.
- [Commands](commands.md): every subcommand.
