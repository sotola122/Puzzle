# Migrating from profile version 1

Workspaces made for an older tool have `version = "1"` in `config/build-profile.toml`. Puzzle reads only version 2 and stops on version 1 with `E_CONFIG_VERSION`. `puzzle migrate` converts the configuration; the Markdown sources do not change. The Markdown dialect, the directory layout (`<root>/src/index.md`, `<root>/assets/...`) and `build-targets.toml` are the same, so documents build as they are.

## Run it

Preview first. `--dry-run` prints every file it would write, with its content, and the notes, and writes nothing:

```sh
puzzle migrate --dry-run
puzzle migrate
```

```text
wrote config/build-profile.v1.toml
wrote config/build-profile.toml
wrote config/profiles/default.v1.toml
wrote config/profiles/default.toml
wrote .gitignore
[W_CONFIG_UNUSED_FILE] config/styles/base.css: listed in render.themes, but workspace CSS does not apply to PDF output
[W_CONFIG_UNUSED_FILE] config/styles/print.css: listed in render.themes, but workspace CSS does not apply to PDF output
[W_CONFIG_UNUSED_FILE] .textlintrc.json: converted into [lint]; Puzzle no longer reads it
note: config/build-profile.toml: [html] stylesheets (config/themes/acme/theme.css) apply to HTML output only
note: config/build-profile.toml: ja-space-around-code, ja-space-around-link, ja-space-around-emphasis, ja-space-around-strong set to false in [lint.rules]: ...
```

Read the notes: they list what was dropped, what Puzzle now does differently, and which files nothing reads any more. Then run `puzzle build`.

## What it does

1. Reads `config/build-profile.toml`. If it is already version 2, it says so and exits with 0, writing nothing. A version that is neither 1 nor 2 is `E_CONFIG_VERSION`. A directory with neither `build-targets.toml` nor `docs/src/index.md` is `E_WORKSPACE_NOT_FOUND`.
2. Converts the profile, and each overlay file (the files named by `profile` in `build-targets.toml`, and `config/profiles/*.toml`). Only the keys an overlay contains are converted, with no defaults added. Overlay sections that version 2 does not allow in an overlay are dropped and noted.
3. Copies each original to a backup next to it: `config/build-profile.v1.toml`, `config/profiles/<name>.v1.toml`. If any backup name is already taken, it stops with `E_MIGRATE_CONFLICT` and writes nothing; move the old backup away and run it again.
4. Leaves `build-targets.toml` alone. A workspace with no `build-targets.toml` but with `docs/src/index.md` gets one, with the target `docs` and root `docs`; its PDF goes to `dist/docs/docs.pdf`.
5. Adds `.puzzle/` to `.gitignore` when it is missing.
6. Reads the textlint configuration file named by `[lint] configFile` (`.textlintrc.json` by default) and converts it to `[lint]`. It never deletes `.textlintrc.json`, `.prettierrc`, `package.json` or `config/styles/`; it lists the files that nothing reads any more.

Overlay paths in `build-targets.toml` must be inside `config/` (for example `config/profiles/public.toml`). An overlay outside it is not converted, and the note says to move it.

## How keys are converted

Version 1 keys are camelCase; version 2 keys are kebab-case.

| Version 1 | Version 2 |
| --- | --- |
| `version` | `version = "2"` |
| `runtime.watchPort` | `[preview] port` |
| `runtime.drawioPath` | `[tools] drawio`, as a one-item list |
| `runtime.defaultRuntime`, `composeCommand`, `serviceName`, `drawioServiceName`, `workspaceDir` | Dropped. Puzzle runs no containers |
| `fonts.*` | Not copied. The theme's fonts apply; the note shows the old values |
| `render.themes`: a bundled `@<scope>/technical-blue` entry (any scope but `local`) | `[theme] id = "@puzzle/blueprint"`; the note says the bundled technical-blue theme is now `@puzzle/blueprint` |
| `render.themes`: any other `@<scope>/<id>` entry outside `local` | Not copied; the note names only the id and says to pick a theme with `[theme] id` |
| `render.themes`: `config/styles/base.css`, `config/styles/print.css` | Not copied. `W_CONFIG_UNUSED_FILE`, because workspace CSS does not apply to PDF |
| `render.themes`: other CSS files and `@local/<id>` themes | `[html] stylesheets`, noted as HTML-only |
| `render.injectToc`, `render.markdownTocDepth` | `[toc] enabled`, `[toc] depth` (one less than the old value, counted from H2) |
| `render.pdfTocDepth`, `render.injectHeader`, `mainTitle`, `mainEntry`, `mainOutput`, `[[samples]]` | Dropped |
| `render.template.watermark = false`, `confidential = false` | `[document] watermark = ""` and `confidential = ""` |
| `render.template.copyright`, `pageNumber`, `footerBand` | Dropped. The copyright line and page numbers are always shown |
| `template.watermarkText`, `companyName`, `copyrightYear`, `confidentialText` | `[document] watermark`, `company`, `copyright-year`, `confidential` |
| `template.footerBandLight`, `footerBandDark` | Dropped |
| `config/assets/logo.svg` exists | `[document] logo = "config/assets/logo.svg"` |
| `tables.defaultBreakMode`, `allowCommentDirectives`, `wideColumnThreshold`, `longCellThreshold`, `multilineCellThreshold` | `[tables] break`, `directives`, `wide-columns`, `long-cell`, `multiline-cell` |
| `tables.splitEnabled`, `splitRowCount`, `supportedDirectives` | Dropped. Typst splits tables and repeats header rows |
| `format.enabled`, `listMarker` | `[format] enabled`, `list-marker` |
| `format.prettier`, `listEditing`, `headingDecoration` | Dropped |
| `format.targetPatterns`, `lint.targetPatterns` | `[format] patterns`, `[lint] patterns`; not written when equal to the old default `docs/src/**/*.md` |
| `format.sectionNumbers` | `[numbering] enabled`, `depth`, `style`. `depth` is the deepest level in `levels` minus one |
| `lint.enabled` | `[lint] enabled` |
| `lint.configFile` | A textlint configuration is converted as described below |
| `lint.prhFile` | Added to `[lint] prh` |
| `verify.lintBeforeBuild` | `[verify] lint` |
| `packetDsl.width` | `[dsl.packet] width` |
| `packetDsl.fontSizes` | `[dsl.packet.font-sizes]`, with `detailTitle` as `detail-title` and so on. `title`, `meta` and `packetDsl.fontFamily` are dropped |

The textlint configuration file is converted this way:

- `preset-ja-spacing` and `preset-ja-technical-writing`, when `true` or a table, become `presets = ["ja-spacing"]` and `"ja-technical-writing"`. Rule options inside the table are copied to `[lint.rules]` under the same ids.
- `prh` with `rulePaths` becomes `[lint] prh`.
- `no-unmatched-pair`, including `@textlint-rule/no-unmatched-pair`, is copied to `[lint.rules]`.
- Other rules, `filters` and `plugins` are not copied; the notes name them.
- Because the older preset did not run `ja-space-around-code`, `-link`, `-emphasis` and `-strong` and Puzzle's version does, `migrate` writes them as `false` so that the same text passes. Delete those lines to turn the rules on.

## After migrating

- Run `puzzle build --format all` and compare the PDF with the old one. Layout comes from the theme, so spacing, fonts and the cover differ; figure numbers are now per chapter (`図 2-1`).
- Run `puzzle lint` and check that the findings are the ones you expect from the old setup.
- Delete the old tool's files (`.textlintrc.json`, `.prettierrc`, `config/styles/`, `package.json`) when you no longer need them, and keep or delete the `*.v1.toml` backups.
- `puzzle format` is not the formatter the older tool used, so its first run may change many lines. Run it once and commit that change separately.
