# Commands

```text
puzzle [OPTIONS] <COMMAND>
puzzle --skill [TOPIC]
```

| Command | Purpose |
| --- | --- |
| [`init`](#puzzle-init) | Create a workspace, or add a document to one |
| [`migrate`](#puzzle-migrate) | Convert a profile version 1 workspace |
| [`build`](#puzzle-build) | Build PDF and HTML documents |
| [`assets`](#puzzle-assets) | Export draw.io and WaveDrom sources to SVG only |
| [`clean`](#puzzle-clean) | Remove generated files |
| [`watch`](#puzzle-watch) | Rebuild on change and serve a preview |
| [`review`](#puzzle-review) | Read a document in the browser and comment on it |
| [`verify`](#puzzle-verify) | Build the PDF and check it |
| [`format`](#puzzle-format) | Format the Markdown sources |
| [`unnumber`](#puzzle-unnumber) | Remove paragraph numbers from the sources |
| [`lint`](#puzzle-lint) | Check the prose and the links of the sources |
| [`theme`](#puzzle-theme) | List, show and switch themes |
| [`model`](#puzzle-model) | Check, export and query the design model |
| [`schema`](#puzzle-schema) | Print the JSON Schema of a configuration file |
| [`update`](#puzzle-update) | Replace this `puzzle` with the latest release |

## Common options

Every command accepts these:

| Option | Meaning |
| --- | --- |
| `--cwd <DIR>` | Run as if started in this directory. The workspace is this directory; parents are not searched |
| `--color <WHEN>` | `auto` (default), `always` or `never`. `auto` colours diagnostics when the output is a terminal and `NO_COLOR` is not set |
| `-v`, `--verbose` | Print progress for each target. Repeat for more |
| `-q`, `--quiet` | Print errors only |
| `-h`, `--help` | Print help |
| `-V`, `--version` | Print the version (on `puzzle` itself) |

Commands that work on documents take `--target <ID>`. Repeat it to name several targets. Without it, every enabled target is used. An id that is not an enabled target is `E_TARGET_UNKNOWN`, and the message lists the enabled ones.

## Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Success |
| `1` | Failure: an error diagnostic, or a check that found something (`format --check`, `lint`, `verify`, `update --check`) |
| `2` | Usage error: unknown option or command, options that cannot be combined, a missing required argument |

Diagnostics are printed as `[CODE] message`, with `file:line:column` in front when the position is known, and an indented `hint:` line when there is one. Errors go to standard error. When a target has an error, its output is not written; other targets still build.

## puzzle init

```text
puzzle init [--force] [--root <NAME>]
```

Without `--root`, creates `build-targets.toml` with the target `docs`, `config/build-profile.toml`, `config/assets/logo.svg`, `docs/src/index.md`, the two asset directories and `.gitignore`. If any of these exists, nothing is written and the command fails with `E_INIT_CONFLICT`; `--force` overwrites them.

`--root <NAME>` adds the document `NAME` (lowercase letters, digits and `-`, used as both id and root). In a directory that is not a workspace yet, it creates the shared configuration and `NAME/` but no `docs/`. In a workspace, it leaves the configuration and the other documents alone, creates `NAME/` and appends a `[[targets]]` block to `build-targets.toml`. A duplicate id, or a `NAME/` directory that already has content, is `E_INIT_CONFLICT` even with `--force`.

See [Getting started](getting-started.md).

## puzzle migrate

```text
puzzle migrate [--dry-run]
```

Converts a workspace written for profile version 1. See [Migrating](migrating.md).

## puzzle build

```text
puzzle build [--target <ID>]... [--format pdf|html|all]
```

Builds each target. `--format` defaults to `pdf`; `html` writes only the HTML file; `all` writes both. The output is `dist/<id>/<id>.pdf` and `.html`, or the target's `output` path. Draw.io and WaveDrom files are exported first. Targets build in parallel. Output is written to a temporary file and moved into place, so a failed build never leaves half a file.

```text
$ puzzle build --format all
docs: dist/docs/docs.pdf (4 pages)
docs: dist/docs/docs.html
```

## puzzle assets

```text
puzzle assets [--target <ID>]...
```

Exports `<root>/assets/resources/drawio/*.drawio` and `<root>/assets/resources/wavedrom/json/*.json` to SVG files in `<root>/assets/generated/`, and does nothing else. Useful to check a drawing without building the document.

## puzzle clean

```text
puzzle clean [--target <ID>]...
```

With `--target`, removes that target's `.puzzle/<id>/`, its PDF and HTML, and `<root>/assets/generated/`. Without it, does the same for every enabled target and also removes everything in `.puzzle/`, including the caches, except the [review](review.md) comments in `.puzzle/_review/`. Run it after updating draw.io, because the draw.io cache is keyed on the drawing and not on the draw.io version.

## puzzle watch

```text
puzzle watch [--target <ID>] [--port <N>]
```

Builds the PDF and the HTML, then serves them and rebuilds when something changes. `--target` can be left out when the workspace has exactly one enabled target; otherwise the command fails with `E_USAGE`. The server listens on `127.0.0.1` only:

| URL | Content |
| --- | --- |
| `/` | The HTML document. The page reloads after each rebuild |
| `/pdf` | The PDF |

The port is `--port`, then `[preview] port`, which defaults to 8000. The watcher follows the files the last build read: the sources, included files, images, files read by diagrams, and the configuration files. Changes within 300 ms are merged into one rebuild. Editing the configuration reloads it. A broken edit shows its diagnostics in the browser, and the preview recovers when you fix it. Stop with Ctrl-C.

## puzzle review

```text
puzzle review [--target <ID>] [--port <N>] [--no-open]
puzzle review list [--target <ID>]... [--all] [--json]
puzzle review reply <ID> <TEXT>
puzzle review wait [--target <ID>]... [--timeout <SECONDS>] [--json]
```

`review` serves the HTML of a document on `127.0.0.1`, takes comments on its text, and builds again when a source changes ([Reviewing](review.md)). The other three are for the agent that handles the comments; they work with and without a running server.

- `review` prints the URL and opens the browser; `--no-open` leaves the browser alone. `--target` can be left out when the workspace has exactly one enabled target. Without `--port`, the port is `[preview] port`, or a free one when that is in use. Stop with Ctrl-C.
- `list` prints the comments that were sent and are not resolved; `--all` adds the resolved ones. `--json` prints [JSON](review.md#the-comments-as-json).
- `reply` answers the comment `<target>/<number>`. The text `-` is read from standard input. A comment that does not exist or is resolved is `E_REVIEW_COMMENT`.
- `wait` prints the comments that need an answer from the agent as soon as there is one. After `--timeout` seconds (60 by default) it prints an empty list, with exit code 0.

## puzzle verify

```text
puzzle verify [--target <ID>]...
```

Builds the PDF of each target, then checks it. With `[verify] lint = true` the lint runs first. The checks:

| Check | Passes when |
| --- | --- |
| `file` | The PDF was written |
| `parse` | The PDF can be parsed |
| `pages` | It has at least two pages |
| `outline` | It has bookmarks |
| `fonts` | Every font is embedded |
| `text` | The text contains the document title |
| `text-encoding` | The text has no U+FFFD replacement characters |

A failed check is `E_VERIFY_FAILURE` and exit code 1.

## puzzle format

```text
puzzle format [--target <ID>]... [--check | --dry-run] [--section-numbers add|update|remove]
```

Formats the Markdown sources in place. It keeps line breaks as written, and sets bulleted lists to the `[format] list-marker`, renumbers numbered lists and writes section numbers. Running it twice gives the same result as running it once.

| Option | Meaning |
| --- | --- |
| `--check` | Write nothing. Exit with 1 and `E_FORMAT_CHECK` when a file would change |
| `--dry-run` | Write nothing. List the files that would change and exit with 0 |
| `--section-numbers <MODE>` | `add` writes numbers in the headings that lack them, `update` fixes numbers that are wrong, `remove` deletes them |

`--check` and `--dry-run` cannot be combined (`E_USAGE`). Without `--section-numbers`, the numbers are added when `[numbering] enabled` is true, and left alone when it is false. The numbers have the shape `1.` for H2, `1.2.` for H3 and so on, or without the final dot with `[numbering] style = "1"`. Numbers in the other style are treated as part of the title. To change the style, run `--section-numbers remove` before changing the setting.

Sections are numbered in the order of the document the build makes: the entry file `<root>/src/index.md` and the files it includes (`[include](…)`), with the counters carried from one file into the next. A section file that follows another in the index goes on from the last number of the file before it, not from 1. A file that is included in several places keeps the numbers of its first place. A file that a target's root holds is numbered by that target, even when another target includes it; a file that no document includes is numbered on its own. `--section-numbers remove` takes the same walk, so an H1 after the document's title is a chapter and loses its number even in an included file; only the document's own title (the first top-level H1 of the assembled document, which can come from an included file) is left alone. A file that no document includes is handled alone, and its first H1 is taken as a title. When an include is missing or circular, includes are nested more than 64 files deep, or the document has more sections than a section number can count, `format` reports `E_DOC_INCLUDE_NOT_FOUND`, `E_DOC_INCLUDE_CYCLE` or `E_DOC_PARSE` and writes none of that document's files, nor any file that its includes reach, whichever target holds that file. `--check` and `--dry-run` compare against these numbers.

```text
$ puzzle format --check
would change docs/src/index.md
1 file, 1 would change
[E_FORMAT_CHECK] 1 file needs formatting
```

The files are `[format] patterns`, by default `<root>/src/**/*.md` of the selected targets. When `[format] enabled` is false, the command prints a message and does nothing.

## puzzle unnumber

```text
puzzle unnumber [--target <ID>]... [--check | --dry-run]
```

Removes leading numbers such as `1.2.3 ` from body paragraphs, in place. Option meanings are as for `format`; `--check` fails with `E_UNNUMBER_CHECK`.

## puzzle lint

```text
puzzle lint [--target <ID>]... [--fix] [--json] [--external]
```

Checks the prose and the links of the sources with the rules set in `[lint]` ([Linting](lint.md)). The report has the same layout as textlint's `stylish` output. A finding that is an error gives `E_LINT_FAILURE` and exit code 1; warnings alone leave the exit code 0. When `[lint] enabled` is false, the command prints a message and does nothing.

- `--fix` writes the repairs that rules can make and reports what remains.
- `--json` prints the findings as [JSON](lint.md#json-output) on standard output. Diagnostics still go to standard error.
- `--external` asks with `curl` whether the `http` and `https` URLs in the sources answer. Without `curl` it stops with `E_TOOL_CURL`.

## puzzle theme

```text
puzzle theme list
puzzle theme show <ID | COLOUR THEME>
puzzle theme use [<ID>] [--cover <NAME>] [--colors <NAME>] [--alert <NAME>] [--code <NAME>] [--table <NAME>]
                 [--heading <NAME>] [--caption <NAME>] [--quote <NAME>] [--list <NAME>]
```

`list` prints the five bundled designs (`@puzzle/blueprint`, `@puzzle/formal`, `@puzzle/datasheet`, `@puzzle/report`, `@puzzle/classic`) with their cover themes and default colour theme, and then the eight colour themes (`blue`, `navy`, `teal`, `green`, `orange`, `charcoal`, `burgundy`, `mono`), under separate headings, and then each family of component styles (alert, code, table, heading, caption, quote and list) under a heading that names its profile key and its `theme use` flag (`heading styles ([theme.heading] style, --heading)`), with every style and what it looks like. `show <ID>` prints a design's cover themes, page area and fonts, and the roles of its default colour theme. `show <COLOUR THEME>` prints the colour of every role of a colour theme. A design is `@puzzle/<id>`, or just `<id>`; a colour theme is its bare name.

`use` edits `config/build-profile.toml`, keeping its comments and layout:

| Call | Effect |
| --- | --- |
| `use <ID>` | Sets `[theme] id`. `[cover] theme` is kept, and the command fails with `E_COVER_UNKNOWN` when the new design has no cover theme of that name. Without a `[cover] theme` in the profile, the id alone switches the design |
| `use <ID> --cover <NAME>` | Sets both |
| `use --cover <NAME>` | Sets the cover theme within the current design |
| `use --colors <NAME>` | Sets `[theme] colors`. It can be combined with an id and `--cover`. An unknown name is `E_THEME_COLORS_UNKNOWN` and nothing is written |
| `use --alert <NAME>`, `--code <NAME>`, `--table <NAME>`, `--heading <NAME>`, `--caption <NAME>`, `--quote <NAME>`, `--list <NAME>` | Set `[theme.alert] style`, `[theme.code] style`, `[theme.table] style`, `[theme.heading] style`, `[theme.caption] style`, `[theme.quote] style` and `[theme.list] style`; they can be combined with each other and with the options above. An unknown name is `E_THEME_STYLE_UNKNOWN` and nothing is written |
| `use` | Asks for a design, a cover theme, a colour theme and the seven component styles in a terminal; without a terminal it is `E_USAGE` |

See [Themes](themes.md).

## puzzle model

```text
puzzle model check
puzzle model export [--out <PATH>]
puzzle model show <ID> [--depth <N>] [--json]
puzzle model ids [--suite <ID>]
puzzle model schema <KIND>
```

Works on the design model in `model/` ([Design model](model.md)). `check`, `export`, `show` and `ids` read `model/index.yaml` and the files it lists; `schema` needs no workspace; none of them writes a document.

| Subcommand | Purpose |
| --- | --- |
| `check` | Loads the model and checks every file and the links between them. Prints errors and warnings to standard error. Exit code 1 with an error, 0 otherwise; warnings alone give 0 |
| `export` | Prints the model as JSON to standard output, or to `--out <PATH>` (its parent directory is created). With an error, exit code 1 and nothing is written |
| `show <ID>` | Prints one element, its links and the links to it, as readable text. `--json` prints JSON instead. `--depth` is how many links to follow, 1 by default. An unknown id is exit code 1 |
| `ids` | Gives an id to each test item that has none and rewrites the files. `--suite <ID>` limits it to one suite. Prints `file:line id` for each |
| `schema <KIND>` | Prints a JSON Schema. `KIND` is `model`, `requirements`, `test`, `hardware`, `software`, `memory`, `parameters`, `events`, `glossary`, `hazards`, `records`, `frame`, `view` or `export` |

```text
$ puzzle model check
model/hardware.yaml:108:32 [E_MODEL_HW_PIN_NETS] pin `U1.IO4` is already in net `I2C0_SDA`
```

Diagnostics use the layout of the other commands. `E_MODEL_*` errors stop the build of a target that has a `model` fence.

## puzzle schema

```text
puzzle schema [profile|targets]
```

Prints the JSON Schema of `config/build-profile.toml` (the default) or `build-targets.toml` to standard output. See [Configuration](configuration.md#json-schema).

## puzzle update

```text
puzzle update [--check]
```

Installs the latest [release](https://github.com/sotola122/Puzzle/releases) in place of this `puzzle`, or says that this is the latest version. It needs no workspace. It gets the installer script of that release with `curl`, lets it put the new program in a temporary directory next to this one, and swaps the two. `PATH` is not changed.

- `--check` says whether there is a newer release and changes nothing. The exit code is 1 when there is one.
- Only a `puzzle` that an [installer script](install.md#installer-scripts) installed is replaced. Any other is `E_UPDATE_UNMANAGED`: update it with the tool that installed it, for example `mise upgrade github:sotola122/Puzzle`.
- A failed download or installer is `E_UPDATE_FAILURE`, and this `puzzle` stays as it was.
- On Windows the old program stays next to the new one as `.puzzle-update-<number>.old`, because a running program cannot be removed. The next update removes it.
- `PUZZLE_CLI_INSTALLER_GITHUB_BASE_URL` replaces `https://github.com` for a mirror.

A repository that pins a version, for example in its CI, is not changed.

## puzzle --skill

```text
puzzle --skill [TOPIC]
```

Prints a skill for coding agents: a `SKILL.md` that says how to work in a Puzzle workspace. It works in any directory and needs no workspace. The text carries the version of the binary that wrote it, so a saved copy shows when it is out of date:

```sh
mkdir -p .agents/skills/puzzle
puzzle --skill > .agents/skills/puzzle/SKILL.md
```

The skill is short. It lists the workspace layout, the work loop, the mistakes that no command reveals, and where to look things up, and it points to the reference pages by topic. `puzzle --skill <TOPIC>` prints one of those pages: the pages of this documentation, with links to other pages rewritten as pointers to `puzzle --skill <topic>` and images reduced to their descriptions.

| Topic | Page |
| --- | --- |
| `getting-started` | [Getting started](getting-started.md) |
| `writing` | [Writing documents](writing.md) |
| `diagrams` | [Diagrams](diagrams.md) |
| `configuration` | [Configuration](configuration.md) |
| `commands` | This page |
| `themes` | [Themes](themes.md) |
| `lint` | [Linting](lint.md) |
| `review` | [Reviewing](review.md) |
| `model` | [Design model](model.md) |
| `migrating` | [Migrating](migrating.md) |

An unknown topic is `E_USAGE`, with exit code 2, and the message lists the topics. The word after `--skill` is always read as a topic, so `puzzle --skill build` reports an unknown topic, and `puzzle --skill lint` prints the lint page and does not lint. `--skill` and a subcommand together are a usage error: `puzzle build --skill` (`--skill` is not an option of `build`) and `puzzle --skill diagrams build` (the topic is taken first, then the subcommand conflicts).
