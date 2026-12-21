# Design model

The design model holds design data as YAML next to the documents: requirements, tests, hardware, software, memory, protocols, parameters, events, a glossary, hazards and records of your own kinds, plus the differences between product variants. Puzzle loads the files into one model and does three things with it:

- A `model` fence in a Markdown source is replaced with a table or a diagram generated from the model.
- `puzzle model export`, `show` and `schema` print the model and its schemas as JSON, for scripts and coding agents.
- `puzzle model check`, and every build that uses the model, validate each file and the links between them.

The YAML is the source of truth. Write tables and diagrams with `model` fences and do not copy them into Markdown. Examples on this page use a fictional product, "Sensor Gateway".

## Where the model lives

The entry point is `<workspace>/model/index.yaml`. There is no setting to move it. Without the file the model is empty, and a `model` fence in that case is `E_MODEL_NOT_FOUND`. A target that has no `model` fence does not read the model, so a broken model does not stop it. `puzzle model check` and `puzzle model export` also succeed on an empty model; `puzzle model show` has nothing to show and `puzzle model ids` changes nothing.

```yaml
format: puzzle-model/v1
id: sensor-gateway          # required
title: Sensor Gateway       # required
variants:                   # optional: the product variants
  - id: std
    title: Standard         # optional: shown in tables; the id when omitted
  - id: pro
    title: Professional
sources:                    # required: at least one glob, relative to model/, `../` allowed
  - requirements.yaml
  - hardware/*.yaml
  - test/*.yml
```

The `format`, `id`, `title` and `sources` keys are required, and unknown keys are rejected. A variant `id` declared twice is `E_MODEL_ID_DUPLICATE`.

`sources` are globs, relative to the directory of `index.yaml`. They are handled in the order written; the files one glob matches are sorted by path (with `/` separators); a file that matches twice, or that is `index.yaml` itself, is read once. A glob that matches nothing is `E_MODEL_SOURCE_NOT_FOUND`. A glob that cannot be compiled is `E_MODEL_SCHEMA`; an invalid glob's matches are skipped. Files may end in `.yaml`, `.yml` or `.json` (JSON is read as YAML): a glob skips other files, while a literal path to another kind of file is `E_MODEL_FORMAT`. A file that cannot be read is `E_IO`. A source is named relative to the workspace root with `/` separators, using `..` components when it lies outside the workspace.

The top-level key of a file decides its format:

| Key | Format | Domain |
| --- | --- | --- |
| `format: puzzle-requirements/v1` | Puzzle | Requirements |
| `format: puzzle-test/v1` | Puzzle | Tests: suites, items, cases |
| `format: puzzle-hardware/v1` | Puzzle | Devices, boards, nets, buses, I/O |
| `format: puzzle-software/v1` | Puzzle | Components, interfaces, tasks, state machines |
| `format: puzzle-memory/v1` | Puzzle | Address spaces, registers |
| `format: puzzle-parameters/v1` | Puzzle | Parameters |
| `format: puzzle-events/v1` | Puzzle | Events |
| `format: puzzle-glossary/v1` | Puzzle | Terms |
| `format: puzzle-hazards/v1` | Puzzle | Hazards (FMEA) |
| `format: puzzle-records/v1` | Puzzle | Records of kinds you define |
| `openapi: 3.0.x` or `3.1.x` | OpenAPI | Protocol |
| `asyncapi: 3.0.x` | AsyncAPI | Protocol |

A file that matches none of these is `E_MODEL_FORMAT` (on `/format` when it has a `format` key, else on the file). A YAML syntax error is `E_MODEL_PARSE`, with line and column. Duplicate keys are errors, `<<` is an ordinary key, and booleans are only `true` and `false`.

A file is processed in this order: syntax; then keys that start with `x-` are taken out at every depth (see [Extensions](#extensions)); then the JSON Schema of its format is checked (every violation is `E_MODEL_SCHEMA`, with the instance path); a file that passes is loaded by its domain. OpenAPI and AsyncAPI files are only checked to be mappings by that schema; their `$ref`s and `x-puzzle-*` keys are checked as described under [Protocol](#protocol). After every file is loaded, element ids, link targets and kinds, and variants are checked; then the rules of each domain run, and the attributes they compute are added. Unknown keys in a Puzzle-format file are schema violations. A file whose schema check fails is not loaded and its domain rules do not see it. `puzzle model schema <kind>` prints the schemas.

In `index.yaml` and in every file of a Puzzle format, every string value (mapping keys are not checked) must not contain CJK radical characters (U+2E80 to U+2EFF and U+2F00 to U+2FDF), which look like ordinary kanji and break search (`E_MODEL_RADICAL`; one diagnostic per string names its distinct radicals and, where one is known, hints the ordinary character), and must not contain `TODO(` (`E_MODEL_TODO`). OpenAPI and AsyncAPI files are exempt. Text hygiene is collected while the files are read and its diagnostics are reported after the other diagnostics.

## Elements, ids and links

Everything the model loads is an element with an `id`, a `kind` of the form `<domain>.<type>` (`hardware.net`), a `title`, `variants`, its source file and line, `attrs` (the fields of its kind under their YAML names; the sections and [export](#export) below say what is added, computed or moved), `links` and `extensions`.

Ids are unique in the whole model. A repeated id is `E_MODEL_ID_DUPLICATE`, reported at the second place with a hint giving the first place (`first defined at <file>:<line>`). A child gets `<parent id>.<local name>`: `main.U1` for component `U1` of board `main`, `esp32-c5.IO0` for a pin, `ctrl.MODE.EN` for a field. A hardware device, board, component or pin has the id written in the file (`esp32-c5`, `main`, `main.U1`, `esp32-c5.IO0`). A software task or interface has the id written; a state is `<machine>.<state id>`. A memory space, register block or register has the id written; a region is `<space>.<region>` and a field is `<register>.<field>`. Test suites have the id of `suite`; test environments, procedures and characteristics are `<suite>/<id>`; test items are `<suite>/<id>` (`sys/PWR-001`), and inside the same suite an item is written `PWR-001` in `after` and matrix ids. Test cases are model-wide and keep their id (`TC-PWR-001`). Protocol elements are `<api>.<name>` except the API itself. Records keep their id and their kind is `records.<kind>`.

### Links

Every element of a Puzzle format may have `links`, a map from a relation to a list of ids (a `test.suite` has none), and protocol operations, channels, messages and schemas may have `x-puzzle-links`:

```yaml
- id: REQ-PWR-002
  text: The gateway shall switch to the backup supply within 50 ms.
  links:
    refines: [REQ-PWR-001]
```

| Relation | Meaning |
| --- | --- |
| `verifies` | A test verifies a requirement |
| `satisfies` | Something satisfies a requirement |
| `refines` | Adds detail to, or derives from, the target |
| `implements` | Implements the target |
| `depends-on` | Needs the target |
| `allocated-to` | Is assigned to the target (a task to a component) |
| `mitigated-by` | A hazard is mitigated by the target |
| `relates-to` | Any other relation |

A target that does not exist is `E_MODEL_LINK_UNKNOWN`. The target of `verifies` and `satisfies` must be a `requirements.requirement`, or the link is `E_MODEL_LINK_KIND`. An unknown relation name fails the schema (`E_MODEL_SCHEMA`). Fields that name another element also make links:

- a test item's `requirements` → `verifies` (not for a retired item, which verifies nothing, though its requirements are still validated), its `case` → `refines`, and a test case's `requirements` → `verifies`;
- an event's `source` → `relates-to`;
- a hazard's `mitigations` → `mitigated-by`;
- a software component's `depends-on` → `depends-on`;
- a record's `ref` field → `relates-to`.

The sections below give the checks on those fields. A test item's `case` target must be a `test.case` (`E_MODEL_LINK_KIND` when it is another kind), and a record `ref` with a `ref-kind` must be of that kind (`E_MODEL_LINK_KIND`). An event's `source` must be a `software.component` or `hardware.component`; a wrong kind is `E_MODEL_LINK_UNKNOWN`. The reverse of every link is available as `linked-from` in `export`, `show` and the `table` view.

A reference inside one domain whose target does not exist (a pin of a component, an `area` of a test) is `E_MODEL_REF_UNKNOWN`.

### Variants

Every element of a Puzzle format may have `variants: [<id>, ...]`, except `test.suite`, which has none. Without it the element applies to every variant. An id that `index.yaml` does not list is `E_MODEL_VARIANT_UNKNOWN`. OpenAPI and AsyncAPI operations, channels, messages and schemas use `x-puzzle-variants`; the protocol API element has none. A view's `variant:` keeps the elements that have no `variants` or whose `variants` contain that id; a view that names a variant `index.yaml` does not declare is `E_MODEL_VIEW_TARGET`.

### Extensions

A key that starts with `x-`, at any depth of any file, is taken out before the schema check and is not checked by the format schema. The keys on an element's own node are kept in its `extensions`, as is a key nested below it under a relative pointer (`storage/x-note` for an `x-note` under `storage`); an `x-` mapping above no element is dropped. Extensions are shown in `export` and `show`, and the generic `table` view can show an element's own `x-…` keys as a column (`x-owner`). Because the rule applies at every depth, a key starting with `x-` cannot be used as your own key inside `matrix` or `marks` (or any other mapping). In OpenAPI and AsyncAPI files the `x-` keys are kept the same way; Puzzle reads its own options from `x-puzzle-id`, `x-puzzle-variants`, `x-puzzle-links` and `x-puzzle-frame` there, and other `x-` keys remain as extension data.

## Views

A `model` fence is replaced by the generated Markdown. The images of the view examples on this page are generated from `fixtures/model` by `scripts/doc-images.py`. The body is YAML:

````markdown
```model
view: io-map            # required
board: main
component: U1
variant: std            # optional
columns: [number, name, net, direction]
table: [compact]        # optional
```
````

| Key | Meaning |
| --- | --- |
| `view` | The view name (required, a string) |
| `variant` | Keep only elements that apply to this variant (every view except `test-coverage`) |
| `columns` | The columns, for table views. Defaults depend on the view |
| `table` | Table options, a list of strings. `[compact]` puts `<!-- pdf-table: compact -->` before the table |
| `title` | The caption, for diagram views only |

The rest of the keys are the arguments of the view, listed below. The body must be a YAML mapping with a string `view`; a syntax error or a body that is not a mapping is `E_MODEL_VIEW`, as is an argument of the wrong type. A key the view does not know is `E_MODEL_VIEW`, on the key's line; it is not ignored. `table` is not accepted by diagram views, and `columns` is not accepted by diagram views or `operation`. An unknown `view` is `E_MODEL_VIEW_UNKNOWN`, and the message lists the view names. An element the view names that does not exist, or is of another kind, is `E_MODEL_VIEW_TARGET`; so is a `table` or `trace` kind the model has no element of, a suite or register a view names, and a view `variant` not declared in `index.yaml`. A filter that leaves no rows (including a named element that does not apply to `variant`, unless the view's section says `E_MODEL_VIEW_TARGET`) is `E_MODEL_VIEW_EMPTY`.

In a build, a diagnostic inside a fence body is placed at the fence's opening line plus the body line (a diagnostic without a position is at the opening line). A model that fails to load for a build has its diagnostics filtered to errors; the location of each in its model file is written into the message (`model/file.yaml:12:3: …`), and the error is placed at the opening line of the fence. A `model` fence without a closing line is `E_MODEL_VIEW` (`model fence is not closed`). The build reports errors only; warnings (`W_MODEL_*`) show up only in `puzzle model check`.

A `columns` entry is a column name, or a map: `{field: <column name>, title: <heading>, separator: <separator>}`. `separator` joins a value that has several parts and defaults to `、`. An unknown column name is `E_MODEL_VIEW`, and the message lists the valid ones; an empty `columns` list is `E_MODEL_VIEW`. Each section gives the headings of its columns; the generic `table` view and any column not given a heading use the column name. Tables are GFM tables: `|` in a cell is written `\|`, a newline is `<br>`, and an empty value is `-`. A cell holding a list joins its items with the column's separator; a cell holding a mapping writes `key: value` pairs joined with `; `.

A diagram view writes a fence of the existing kind (`mermaid` `flowchart` or `stateDiagram-v2`, `memorymap`, `registermap`, `packet`) and gives it the caption described in [Diagrams](diagrams.md) where that kind has one. Mermaid diagram views accept `title` but Mermaid has no caption, so it is dropped.

### Generic views

`table` works for every kind, `records` included:

````markdown
```model
view: table
kind: hardware.net
where: {active: low}
sort: id
columns: [id, title, active, x-owner, links.verifies, linked-from.satisfies]
```
````

| Key | Meaning |
| --- | --- |
| `kind` | The element kind (required) |
| `where` | `{<attr>: <value>}`; exact match, all must hold; a missing value matches `null` |
| `sort` | An attribute to sort by; numbers compare as numbers, other values as text, and missing or `null` values sort last; without it rows stay in load order |
| `variant` | Only elements that apply to this variant |
| `columns` | Required. `id`, `title`, `variants`, any key of the attributes, an own `x-…` key, `links.<relation>`, `linked-from.<relation>` |
| `table` | PDF table directives written before the table |

A `where` or `sort` field, or a column, that is not one of the fields for that kind is `E_MODEL_VIEW` listing the fields. A missing kind is `E_MODEL_VIEW_TARGET` listing the kinds of the model. The `variants` column shows the titles of the variants the element applies to (every declared variant when it names none); `links.<relation>` shows the target ids and `linked-from.<relation>` the source ids.

`trace` is a matrix of two kinds; a cell has `●` when the link exists in either direction, and `-` otherwise:

````markdown
```model
view: trace
rows: requirements.requirement
columns: test.item
rel: verifies
```
````

![Trace matrix of requirements to test items](images/examples/trace.png)

| Key | Meaning |
| --- | --- |
| `rows` | The kind of the rows |
| `columns` | The kind of the columns |
| `rel` | The link relation that puts a `●` in a cell |
| `variant` | Only elements of both kinds that apply to this variant |
| `table` | PDF table directives written before the table |

The first header is `ID`, then the id of each column element; each row starts with the row element's id. A kind that has no element is `E_MODEL_VIEW_TARGET`, and an empty row or column list after the variant filter is `E_MODEL_VIEW_EMPTY`.

## Requirements

```yaml
format: puzzle-requirements/v1
id-pattern: 'REQ-[A-Z]+-\d{3}|OUT-[A-Z]+-\d{3}'   # optional, must match the whole id
groups:                     # optional
  - id: PWR
    title: Power
requirements:
  - id: REQ-PWR-001
    group: PWR
    text: The gateway shall run from a 12 V supply.   # inline Markdown allowed
    status: approved        # approved (default) | draft | open | tbd | out-of-scope
    priority: must          # any string
    rationale: …            # optional
    resolution: …           # optional: what settles an open item
    disposition: …          # optional: how a tbd or out-of-scope item is handled
    variants: [std, pro]
    links: {refines: [REQ-PWR-000]}
```

Kind `requirements.requirement`; its `title` is `text`, and its `attrs` hold the fields as written except `id`, `variants` and `links`, with `status` always present (`approved` when omitted). `id-pattern` and `groups` belong to that requirements file; a group is only known in its own file, and its id and title are required. An invalid `id-pattern` is `E_MODEL_SCHEMA`. An id that does not match the file's `id-pattern` (as a whole) is `E_MODEL_ID_FORMAT`. An unknown `group` is `E_MODEL_REF_UNKNOWN`; a group id defined twice in one file is `E_MODEL_ID_DUPLICATE`. `puzzle model check` warns with `W_MODEL_REQ_UNVERIFIED` about an `approved` requirement that has no incoming `verifies` link; there is no warning when the model has no `test.*` element. A retired test item creates no `verifies` link.

View `requirements`: arguments `group` and `status` (each one value or a list), `variant`, `columns`, `table`. Default columns `[id, text, variants]`. Rows stay in load order; a filter that matches nothing is `E_MODEL_VIEW_EMPTY`.

````markdown
```model
view: requirements
group: NET
columns: [id, text, status, priority, verified-by]
```
````

![Requirements table for the network group](images/examples/requirements.png)

| Column | Heading |
| --- | --- |
| `id` | ID |
| `text` | 要件 |
| `variants` | 対象 (the variants' titles joined by the separator; every variant when omitted) |
| `status` | 状態 |
| `priority` | 優先度 |
| `rationale` | 根拠 |
| `resolution` | 解消条件 |
| `disposition` | 扱い |
| `verified-by` | 検証 (ids of elements that link to it with `verifies`) |
| `satisfied-by` | 実現 (ids of elements that link to it with `satisfies`) |

## Tests

A `puzzle-test/v1` file combines these top-level keys freely. A file that has only `cases` (besides `format` and an optional `suite`) needs no `suite`; any file with another block or a definition key and no `suite` is `E_MODEL_SCHEMA` (`suite is required unless the file holds only cases`). The suite is defined in exactly one file, the one with `title`; a missing definition is `E_MODEL_TEST_SUITE`, and a second one is `E_MODEL_TEST_SUITE` on the second `title`. The suite-definition keys other than `title` (`product`, `purpose`, `documents`, `scope`, `categories`, `areas`, `methods`, `classes`, `exclusions`, `profiles`, `unlinked-label`, `id-pattern`) may appear only in the defining file; elsewhere each is `E_MODEL_SCHEMA`. A suite definition has no `variants` or `links`. An invalid `id-pattern` expression is `E_MODEL_SCHEMA`. Shape errors in stage 1 and suite-definition errors in stage 2 stop the remaining test rules.

```yaml
format: puzzle-test/v1
suite: sys                        # the suite id
# --- the definition of the suite
title: Sensor Gateway system tests
product: Sensor Gateway
purpose: …
documents: [spec]                 # target ids that basis and reference may name
scope:                            # the range that must be covered
  - doc: spec
    sections: ['7.']
categories: [{id: functional, tab: Functional, description: …}]
areas: [{id: PWR, label: Power}]  # id matches ^[A-Z][A-Z0-9]{1,9}$
methods: [{id: manual, label: Manual}]
classes: [{id: normal}, {id: abnormal}]   # the vocabulary of an item's class
exclusions: [{tag: pro-only, reason: …}]
profiles: [{id: v1, label: Release 1, exclusions: [{tag: pro-only, reason: …}]}]
unlinked-label: Reference         # label of items without a requirement
id-pattern: '{area}-\d{3}'        # default; {area} is the item's area
# --- allowed in any file of the suite
defaults: {area: PWR, category: functional, environment: bench, method: manual}
environments:
  - id: bench
    title: Bench
    extends: base                 # optional
    tables: [{title: …, header: […], rows: [[…]]}]
    preconditions: {header: […], rows: [[…]]}
    reference: spec#Test setup
procedures:                       # id matches ^P-[A-Z0-9-]+$
  - {id: P-BOOT, title: Boot the unit, steps: […], reference: …}
coverage:
  - {basis: 'spec#Power > Brown-out', status: excluded, reason: …}   # excluded | elsewhere
quality:
  marks: [{id: ◎, meaning: …}, {id: ○, meaning: …}, {id: ー, meaning: n/a, none: true}]
  axes: [{id: boot, group: Startup, title: Boot time}]
  characteristics: [{id: C1, check: …, marks: {PWR: ◎}}]
items:
  - id: PWR-001
    group: Supply
    title: 12 V input
    class: normal
    summary: …
    steps: [Apply 12 V, Read the supply rail]
    expected: [3.3 V ± 5 %]
    requirements: [REQ-PWR-001]
cases:                            # test design; does not belong to a suite
  - id: TC-PWR-001
    level: system
    category: functional
    input: …
    expected: …
    requirements: [REQ-PWR-001]
    priority: high
```

The details of the blocks:

- `categories` entries need `id`, `tab` and `description`; `areas` entries need `id` (matching the pattern above) and `label`; `methods` entries need `id` and `label`; `classes` entries need `id`; `exclusions` entries need `tag` and `reason`; `profiles` entries need `id` (matching `^[A-Za-z0-9][A-Za-z0-9._-]*$`), `label` and optional `exclusions` (default empty). A repeated id within any of `profiles`, `categories`, `areas`, `methods` or `classes` is `E_MODEL_ID_DUPLICATE`.
- `documents` lists build target ids. Every listed target must exist and its headings must be readable, and every `scope[].doc` must be listed and readable; a failure is `E_MODEL_BASIS_DOC`. `scope` entries have `doc` and a non-empty `sections` list of non-empty strings.
- `defaults` supplies `area`, `category`, `environment` and `method` to items of the same file that do not set them; an item's own value wins. `area`, `category` and `method` must resolve on the item or its defaults to a definition of the suite (`E_MODEL_REF_UNKNOWN` at the item or at `defaults`). `class` is required and must be a `classes` id; an `environment` if present must be an environment of the suite; every `{procedure: <id>}` in `preconditions` must name a procedure of the suite; each of these is `E_MODEL_REF_UNKNOWN`.
- `environments` entries need `id` and `title`, and may have `extends`, `tables` (each `{title?, header, rows}`), `preconditions` (`{header?, rows}`), `reference`, `variants` and `links`. An `extends` target that is not an environment of the suite is `E_MODEL_REF_UNKNOWN`; a cycle of `extends` is `E_MODEL_TEST_ENV_CYCLE`. A `reference` follows the basis rules below. Duplicate environment ids collide as elements (`<suite>/<id>`) and are `E_MODEL_ID_DUPLICATE`.
- `procedures` entries need `id` (matching `^P-[A-Z0-9-]+$`), `title` and non-empty `steps`, and may have `reference`, `variants` and `links`. A `reference` follows the basis rules below. Duplicate procedure ids are `E_MODEL_ID_DUPLICATE`.
- `coverage` entries need `basis` (following the basis rules below), `status` (`excluded` or `elsewhere`) and `reason`, and may have `items` (a list of strings). When several entries name the same heading in a suite, the first in load order wins.
- `quality` entries may appear in several files of the suite; their `marks`, `axes` and `characteristics` are concatenated in load order. A mark needs `id` and `meaning` and has `none` (default `false`); an axis needs `id`, `group` and `title`; a characteristic needs `id` (an axis id), `check`, and optional `marks` (area id → mark id), `variants` and `links`. The checks are described below.

Item keys: `id` (optional here, but an item without one is `E_MODEL_TEST_ID_MISSING`), `area`, `category`, `environment`, `method`, `group`\*, `title`\*, `class`\*, `summary`\*, `preconditions` (a list of strings and/or `{procedure: <id>}`), `after`, `steps`\* (non-empty list), `expected`\* (non-empty list), `basis` (list of references), `requirements` (list of requirement ids), `case`, `quality` (list of axis ids), `counterpart`, `tags` (list of strings), `remark`, `legacy` (a string or a list of strings), `matrix` (a map of string to non-empty list of strings), `retired` (a string), `variants`, `links` (\* required by the schema).

Kinds: `test.suite` (id = the suite id; `title` and the definition keys as written in the defining file), `test.item` (`<suite>/<id>`; `title` is the item title), `test.case` (id = the case id; no title), `test.environment` (`<suite>/<id>`; `title`), `test.procedure` (`<suite>/<id>`; `title`), `test.characteristic` (`<suite>/<id>`; no title, `attrs` has `suite`, `check`, `marks` and the other keys as written). An item's `attrs` is its keys after `defaults` are applied plus `suite`; a retired item still has an element but no `verifies` link. Links: an item's `requirements` are `verifies` links and its `case` is `refines` (to a `test.case`); a case's `requirements` are `verifies` links. A retired item produces no `verifies` link from its `requirements`, but every item's `requirements` and `case` are still validated once per source item, including retired items, items without an element (missing or repeated id) and matrix items (whose rows share one source item). A missing target is `E_MODEL_LINK_UNKNOWN`, a wrong target kind is `E_MODEL_LINK_KIND`, and a missing or repeated id is `E_MODEL_ID_DUPLICATE` (duplicate ids are reported by the test rules with the first as a hint).

A `matrix` item expands into one item per combination of its values, in the order of the YAML keys (the first key turns slowest), at the place of the original. The ids are `<suite>/<id>-<value>-<value>` (values in key order), and `attrs` has no `matrix` and has `matrix-of: <original id>`. A value must be non-empty ASCII letters and digits. Placeholders `{name}` (where `name` has no `{`, `}` or whitespace) are scanned and substituted in `group`, `title`, `summary`, `counterpart`, `remark`, `steps`, `expected` and the text entries of `preconditions`; a `{k}` in those fields with no matrix key `k` is `E_MODEL_TEST_MATRIX`, even on an item without a matrix, and every matrix key must be used as a placeholder. An item without an id produces no element and no rows, and its missing id is `E_MODEL_TEST_ID_MISSING` with the hint to run `puzzle model ids`. The item's base `id` is checked against the suite's `id-pattern` (default `{area}-\d{3}`, with `{area}` replaced by the escaped area) when its area is a defined area; a failure is `E_MODEL_ID_FORMAT`. A repeated base id or expanded row id is `E_MODEL_ID_DUPLICATE`. An `after` that names no item id of the suite (base id or expanded row id) is `E_MODEL_REF_UNKNOWN`.

A `basis`, `reference` or `coverage[].basis` is `<target>#<heading>`: the text is split at the first `#`, then the path after it is split at ` > ` and each piece is trimmed. The target, path and every piece must be non-empty (`E_MODEL_BASIS_FORMAT`). The target must be listed in the suite's `documents` and be a readable build target (`E_MODEL_BASIS_DOC`). Headings are compared after NFKC normalisation and trimming, against the document's headings (numbered by the target's numbering settings); the earlier pieces of the written chain must be an ordered subsequence of the heading's ancestors, so levels may be skipped. When several headings match, the one whose whole ancestor chain and text equal the written chain wins; with no such single heading the error is `E_MODEL_BASIS_AMBIGUOUS` and the message lists the candidates; no match is `E_MODEL_BASIS_NOT_FOUND`.

`scope` lists the sections that tests must cover; a section string (trimmed) selects every heading with a non-empty number starting with it. The coverage rows are in scope-entry order, then section order, then document order; a heading in two places appears once. A heading's status, in priority order: `item` when a non-retired item's resolved `basis` names it (the row's `items` are those item ids in row order, each once); otherwise the status of the first `coverage` entry on it or on its nearest ancestor with one (its `items` default to empty and its `reason`); otherwise it is covered when it has in-scope numbered children and every one is covered (status `item` if any child is `item`, else the first child's status and reason; `items` are the children's items without duplicates); otherwise it is missing and `E_MODEL_TEST_COVERAGE` is reported, only when the whole model load has no other error. `export` puts the result (without missing rows) in the suite's `coverage-rows`.

With `quality`, the checks are: every axis id and mark id defined in a suite's `quality` blocks must be unique, and a characteristic must name a defined axis, appear once per axis, have a non-empty `check`, and only use defined areas and defined marks (`E_MODEL_TEST_QUALITY`); every axis must have a characteristic (`E_MODEL_TEST_QUALITY`); an item's `quality` entry must name a defined axis (`E_MODEL_TEST_QUALITY`, checked for retired items too, and even when the suite has no `quality` block). When the suite has a `quality` block, each non-retired item must have a `quality` list (`E_MODEL_TEST_QUALITY`). For the cell of an axis and a defined area, the mark is the characteristic's mark for that area, or the first mark with `none: true` when the area has no explicit mark; a cell is considered when that mark exists and is not `none`. A considered cell with no non-retired item of that area carrying the axis is `W_MODEL_TEST_QUALITY_GAP` (warning). An item of that area carrying the axis in a cell that is not considered (a `none: true` mark, or no mark at all) is `E_MODEL_TEST_QUALITY`. An item in an undefined area is not counted.

Views:

| View | Arguments | Default columns |
| --- | --- | --- |
| `test-items` | `suite`, `area`, `category` (each one value or a list), `variant` | `[id, title, summary, expected]` |
| `test-cases` | `variant` | `[id, level, category, input, expected, requirements, priority]` |
| `test-coverage` | `suite` (required), `columns`, `table` (no `variant`) | `[doc, number, heading, status, items, reason]` |

````markdown
```model
view: test-items
suite: sys
area: PWR
columns: [id, title, class, summary]
```
````

![Test items table for the power area](images/examples/test-items.png)

All three accept `columns` and `table` (and `test-items` and `test-cases` accept `variant`). `test-items` leaves retired items out, checks that each named `suite` is a `test.suite` element, and needs at least one `test.item` in the model (`E_MODEL_VIEW_TARGET` when the model has none). Its `id` column is the item id inside the suite (`PWR-001` of `sys/PWR-001`), and `steps` numbers the steps from 1 and joins them with `<br>` (each step is escaped). `test-cases` needs at least one `test.case` in the model and shows their ids as written. `test-coverage` names a `test.suite` and shows its computed `coverage-rows`; a missing suite is `E_MODEL_VIEW_TARGET`, and no rows is `E_MODEL_VIEW_EMPTY`.

| `test-items` column | Heading | `test-cases` column | Heading |
| --- | --- | --- | --- |
| `id` | 番号 | `id` | ID |
| `group` | 中項目 | `level` | レベル |
| `title` | 小項目 | `category` | 分類 |
| `class` | 区分 | `input` | 手順/入力 |
| `summary` | 概要 | `expected` | 期待結果 |
| `steps` | 手順 | `requirements` | 関連要件 |
| `expected` | 期待結果 | `priority` | 優先度 |
| `requirements` | 要件 | | |
| `basis` | 根拠 | | |

The columns of `test-coverage` are `doc` (文書), `number` (番号), `heading` (見出し; the heading text), `status` (状態), `items` (項目) and `reason` (理由).

## Hardware

```yaml
format: puzzle-hardware/v1
devices:
  - id: esp32-c5
    title: ESP32-C5          # optional
    kind: mcu                # required: mcu | ic | connector | module | passive | other
    pins:
      - name: IO0            # element id <device>.<name>
        number: "6"          # required, a string; "A1" is allowed
        functions: [gpio, adc1.ch0]
        capabilities: [input, output, open-drain, analog, interrupt]   # omitted: no limit
        strap: "boot mode"   # optional
boards:
  - id: main
    title: Main board        # optional
    groups: [{id: control, title: Control}]
    components:
      - {ref: U1, device: esp32-c5, title: Main MCU, group: control}   # id main.U1
    nets:
      - id: I2C0_SDA         # id main.I2C0_SDA
        title: I2C data      # optional
        pins: [U1.IO4, U2.SDA]
        active: high         # optional: high | low
    buses:
      - id: i2c0             # id main.i2c0
        protocol: i2c        # required: i2c | spi | uart | can | usb | ethernet | other
        frequency-hz: 400000
        controller: U1       # required: a component ref on the board
        nets: {sda: I2C0_SDA, scl: I2C0_SCL}
        devices: [{ref: U2, address: "0x20"}]
    io:
      - pin: U1.IO0
        direction: in        # required: in | out | inout | analog | power | nc
        drive: push-pull     # push-pull | open-drain
        pull: up             # up | down | none
        active: low
        initial: high        # high | low | hi-z
        interrupt: falling   # rising | falling | both | level-low | level-high
        function: …          # what the pin is for
        note: …
```

Kinds: `hardware.device`, `hardware.pin`, `hardware.board`, `hardware.component`, `hardware.net`, `hardware.bus`. `attrs` of a device includes its `pins` list, a board `attrs` excludes `io`, and `io` entries are stored in the `io` attribute of their component. A pin's `id` is `<device>.<name>`, a component's `<board>.<ref>`, a net's `<board>.<id>`, and a bus's `<board>.<id>`.

Rules: a reference to a device or component that does not exist (or is of the wrong kind) is `E_MODEL_REF_UNKNOWN`; this covers a component's `device`, a component's `group` (must be one of the board's `groups`), a container's pin references, a bus's `controller`, `devices[].ref` and `nets` values (local net ids on the board). A malformed board-level `io` pin (`<ref>.<pin>`) or one naming an unknown component on the board is `E_MODEL_REF_UNKNOWN` when the file is loaded and that entry is dropped. A net pin is `<ref>.<pin>`; a malformed reference, an unknown component, an unknown pin or a device that is not a `hardware.device` is `E_MODEL_REF_UNKNOWN`. A pin in two different nets is `E_MODEL_HW_PIN_NETS` (the same pin repeated within one net is allowed). An I/O setting the pin's `capabilities` do not allow is `E_MODEL_HW_CAPABILITY`: the check only runs when the pin has `capabilities` (omitted means no limit): `out` and `inout` need `output`, `in` needs `input`, `analog` needs `analog`, `drive: open-drain` needs `open-drain`, and any non-null `interrupt` needs `interrupt`. A net with two or more pins whose I/O entry has `direction: out` and an explicit `drive: push-pull` is `E_MODEL_HW_DRIVE` (one diagnostic, at the second such pin, with a hint naming the first). A repeated `address` on one bus is `E_MODEL_HW_ADDRESS` (devices without an address are ignored).

| View | Arguments |
| --- | --- |
| `io-map` | `board`, `component` (required); `only-connected` (default true: drop pins with neither a net nor an I/O entry); `variant`, `columns`, `table` |
| `nets` | `board` (required); `variant`, `columns`, `table` |
| `bus-map` | `board` (required), `bus` (optional, a local bus id); `variant`, `columns`, `table` |
| `connector` | `board`, `component` (required); `variant`, `columns`, `table` |
| `block-diagram` | `board` (required); `direction` (`LR` default, or `TD`); `nets` (default true); `exclude-nets` (list of globs, for `GND` and the like); `variant`, `title` (dropped by Mermaid) |

`io-map` lists the pins of the component in the device's pin order, keeping only pins and nets that apply to `variant`. `board` names a `hardware.board` and `component` is a ref on that board; the component is looked up as `<board>.<component>`, and a missing or wrong-kind board or component is `E_MODEL_VIEW_TARGET`, as is a component whose device is missing. `connected-to` lists the other pins of the net as written there (`U2.SDA`), joined by the separator. `connector` takes the same rows and columns as `io-map` but has no `only-connected` option. Both are `E_MODEL_VIEW_EMPTY` when no row remains.

| `io-map` and `connector` column | Heading |
| --- | --- |
| `number` | ピン |
| `name` | 端子名 |
| `net` | ネット |
| `direction` | 方向 |
| `drive` | 出力形式 |
| `pull` | プル |
| `active` | 有効 |
| `initial` | 初期値 |
| `interrupt` | 割り込み |
| `function` | 機能 |
| `connected-to` | 接続先 |
| `note` | 備考 |

Default columns: `io-map` `[number, name, net, direction, active, function, connected-to]`; `connector` `[number, name, net, connected-to, note]`.

`nets` lists the board's nets in load order (filtered by variant); `id` is the local net id and `title` is the net's title. Default columns are `[id, pins, active, title]`. `bus-map` has one row per device of each bus (filtered by variant; a device whose component does not apply to the variant is left out); a bus with no device rows gets one row with only `bus`, `protocol` and `frequency` (the other cells are `-`). `bus` selects one bus by local id. `frequency` is formatted as `400 kHz`, `1 MHz` or `500 Hz`, with trailing fractions trimmed. Default columns are `[bus, protocol, frequency, ref, title, address]`.

| View | Column | Heading |
| --- | --- | --- |
| `nets` | `id` | ネット |
| | `pins` | 端子 |
| | `active` | 有効 |
| | `title` | 説明 |
| `bus-map` | `bus` | バス |
| | `protocol` | 方式 |
| | `frequency` | 速度 |
| | `ref` | 部品 |
| | `title` | 名前 (the component's title) |
| | `address` | アドレス |

`block-diagram` writes a `mermaid` `flowchart` (`LR`, or `TD` with `direction`). The board's components in the variant must not be empty (`E_MODEL_VIEW_EMPTY`). Components are nodes labelled `<ref>: <title>` (or `<ref>` without a title), grouped in a `subgraph` per `groups` entry of the board (in their order; groups with no member are skipped; a component whose group is not listed is drawn as a plain node), with the group title (or id) as the subgraph label. Each bus in the variant adds an edge from its controller to each device (not to itself), labelled with the bus's local id. With `nets: true`, each net in the variant that no bus on the board lists in `nets`, and that no `exclude-nets` glob matches (globs are matched against the local net id; an invalid glob is `E_MODEL_VIEW`), adds edges from the component of its first pin to each other component in the net, once per target and not to itself, labelled with the net id; a net whose first pin is malformed or has no component is skipped. Pipes in edge labels are written `&#124;` and line breaks become spaces.

````markdown
```model
view: io-map
board: main
component: U1
```
````

![I/O map table of the main MCU pins](images/examples/io-map.png)

````markdown
```model
view: connector
board: main
component: J1
```
````

![Connector table for the USB-C receptacle](images/examples/connector.png)

````markdown
```model
view: block-diagram
board: main
exclude-nets: [GND]
```
````

![Block diagram of the main board components](images/examples/block-diagram.png)

````markdown
```model
view: bus-map
board: main
```
````

![Bus map table of the main board](images/examples/bus-map.png)

````markdown
```model
view: nets
board: main
```
````

![Nets table of the main board](images/examples/nets.png)

## Software

```yaml
format: puzzle-software/v1
components:
  - id: comm
    title: Communication      # optional
    layer: service            # optional, any string; a subgraph in diagrams
    description: …            # optional
    depends-on: [driver.uart] # depends-on links; optional
interfaces:
  - id: comm.tx-queue
    title: Transmit queue
    kind: queue               # optional: function | queue | event | callback | shared-memory | other
    provider: comm            # optional, must be a software.component
tasks:
  - id: comm-task
    title: Communication task
    component: comm           # optional, must be a software.component
    priority: 5
    stack-bytes: 4096
    core: 0                   # an integer or "any"
    period-ms: 10             # optional
    trigger: …                # optional
    links: {allocated-to: [main.U1]}
state-machines:
  - id: mode
    title: Operating mode
    component: comm           # optional, must be a software.component
    initial: idle             # optional; must be a state id
    states: [{id: idle, title: Idle, entry: …, exit: …}]   # id mode.idle
    transitions: [{from: idle, to: run, event: start, guard: …, action: …}]
```

Kinds: `software.component`, `software.interface`, `software.task`, `software.state-machine`, `software.state`. A component's `attrs` includes `depends-on` as written; a state's id is `<machine>.<state id>`. A transition needs `from`, `to` and `event`; `guard` and `action` are optional.

Rules: a `provider` of an interface, a `component` of a task or state machine, an `initial` state, or a transition's `from`/`to` that does not name a software component or a state of the machine is `E_MODEL_REF_UNKNOWN` (the `provider`/`component` fields are optional; when present they are checked). A `depends-on` target that does not exist is `E_MODEL_LINK_UNKNOWN` (it is a link). A cycle of `depends-on` between components is `W_MODEL_SW_CYCLE` (a link to a non-component is not part of a cycle). When `initial` is present and names a state, a state that cannot be reached from it through transitions between known states is `W_MODEL_SW_UNREACHABLE`. Two transitions with the same `from`, `event` and `guard` (whatever their `to`) are `E_MODEL_SW_NONDETERMINISTIC`.

All six table views accept `columns`, `table` and `variant`; the two diagram views accept `variant` and `title` (dropped by Mermaid).

| View | Arguments | Columns (heading) |
| --- | --- | --- |
| `components` | none | `id` (ID), `title` (名前), `layer` (層), `depends-on` (依存; the `depends-on` link targets), `description` (説明) |
| `component-diagram` | none | `flowchart`: a subgraph per `layer`, an edge per `depends-on` |
| `interfaces` | none | `id` (ID), `title` (名前), `kind` (種類), `provider` (提供元) |
| `tasks` | none | `id` (ID), `title` (タスク), `component` (部品), `priority` (優先度), `stack-bytes` (スタック), `core` (コア), `period-ms` (周期), `trigger` (起動条件) |
| `state-diagram` | `machine` (required) | `stateDiagram-v2`; a transition is labelled `event [guard] / action` |
| `state-table` | `machine` (required) | `from` (遷移元), `event` (イベント), `guard` (条件), `action` (動作), `to` (遷移先) |

Every table view defaults to all its columns in the order shown. `component-diagram` draws `flowchart LR` with a subgraph per non-empty `layer` in first-appearance order (node label is the component title or id), unlayered components outside, and one `depends-on` edge per distinct pair (no label); no components is `E_MODEL_VIEW_EMPTY`. `state-diagram` and `state-table` name a `software.state-machine` (`E_MODEL_VIEW_TARGET` otherwise). Their states are those of `states` that apply to `variant` (checked against the `software.state` element `<machine>.<state>` when it exists); a transition is shown when both ends are visible. In `state-diagram`, the initial arrow `[*] --> <state>` is written when `initial` is visible, state labels are the state title or local id, and a transition label adds ` [guard]` when `guard` is non-empty and ` / action` when `action` is non-empty; no visible state is `E_MODEL_VIEW_EMPTY`.

````markdown
```model
view: component-diagram
```
````

![Component diagram of the software layers](images/examples/component-diagram.png)

````markdown
```model
view: state-diagram
machine: mode
```
````

![State diagram of the operating mode machine](images/examples/state-diagram.png)

````markdown
```model
view: state-table
machine: mode
```
````

![State transition table of the operating mode machine](images/examples/state-table.png)

## Memory

```yaml
format: puzzle-memory/v1
spaces:
  - id: flash
    title: Flash
    base: 0x0
    size: 0x400000                  # an integer or a "0x…" string, everywhere
    regions:
      - id: boot                    # id flash.boot
        title: Bootloader
        start: 0x0
        size: 0x10000               # exactly one of size and end (inclusive)
        kind: partition             # flash | ram | rom | peripheral | partition | reserved | other (default other)
        tone: fixed                 # optional: accent | data | muted | fixed | note | warn | error
        access: rx                  # r | rw | rx | rwx
        description: …              # optional
register-blocks:
  - id: ctrl
    title: Control registers
    base: 0x40000000
        width: 32                       # default 32; a value below 1 is treated as 1
    registers:
      - id: MODE                    # id ctrl.MODE
        offset: 0x00
        access: rw
        reset: 0x0
        fields:
          - id: EN                  # id ctrl.MODE.EN
            bits: "0"               # "<hi>:<lo>" or "<bit>"
            access: rw
            reset: 0
            values: [{value: 0, meaning: Disabled}, {value: 1, meaning: Enabled}]
```

Kinds: `memory.space`, `memory.region`, `memory.register-block`, `memory.register`, `memory.field`. Every address (`base`, `size`, `start`, `end`, `offset`, `reset`, field `values[].value`) is a non-negative integer or a string matching `^0[xX][0-9a-fA-F]+$`. `bits` matches `^[0-9]+(:[0-9]+)?$`; a reversed range is read as its two endpoints in order (`hi >= lo`). A region needs exactly one of `size` and `end`; both or neither is `E_MODEL_SCHEMA` (an untagged `oneOf`).

Rules: a region whose range is invalid (`size` is 0, or `end` is before `start`) or lies outside its space (inclusive, from `base` to `base + size - 1`) is `E_MODEL_MEM_BOUNDS`; overlapping regions of a space (inclusive) are `E_MODEL_MEM_OVERLAP`. A register with a repeated `offset` in its block is `E_MODEL_MEM_OVERLAP`. A register `reset` that does not fit the block width is `E_MODEL_MEM_RESET`. A field whose high bit is not below the block width is `E_MODEL_MEM_BOUNDS`, overlapping fields are `E_MODEL_MEM_OVERLAP`, and a field `reset` that does not fit its own bit count, or (when the field has a `reset`, the register has one that fits, and the field lies in the width) differs from the register `reset` at those bits, is `E_MODEL_MEM_RESET`.

The colour of a region in `memory-map` is its `tone`, or by `kind`: `partition` and `flash` → `accent`, `ram` → `data`, `rom` → `fixed`, `peripheral` → `note`, `reserved` → `muted`, `other` → `data`.

| View | Arguments | Output |
| --- | --- | --- |
| `memory-map` | `space` (required), `title` (caption), `cols` (positive integer; 0 is `E_MODEL_VIEW`), `variant` | a `memorymap` diagram |
| `regions` | `space` (required), `variant`, `columns`, `table` | table: `id` (ID), `title` (名前), `start` (開始), `end` (終了), `size` (大きさ), `kind` (種類), `access` (アクセス) |
| `register-map` | `register` (required, as `ctrl.MODE`), `title` (caption), `variant` | a `registermap` diagram |
| `registers` | `block` (required), `register` (optional, local or full id), `variant`, `columns`, `table` | table: `register` (レジスタ), `offset` (オフセット), `address` (アドレス), `bits` (ビット), `field` (フィールド), `access` (アクセス), `reset` (初期値), `values` (値の意味), `description` (説明) |

`memory-map` needs a `memory.space` for `space` that applies to `variant` (otherwise `E_MODEL_VIEW_TARGET`), and its regions (filtered by variant) must not be empty (`E_MODEL_VIEW_EMPTY`). It writes `cols: <N>` only when `cols` is given; each region is a line `<start>-<end>: <label> @<tone>` with inclusive addresses padded to the space's highest address, and `<label>` is the region title (or local id when it has none), with line breaks folded to spaces. An invalid region range is `E_MODEL_VIEW`. `title` is the `title:` line of the diagram.

`regions` writes `id` as the full region id (`flash.boot`), `start` and `end` inclusive as padded hex addresses (width of the highest address of the space, `base + size - 1`, or `base` when `size` is 0), `size` as bytes (`64 B`, `64 KiB`, `1 MiB`; only exact multiples of KiB and MiB use those units), `kind` as written or `other`, and `access`. Its default columns are all seven in the order above. The space must apply to `variant` (`E_MODEL_VIEW_TARGET`), and no rows is `E_MODEL_VIEW_EMPTY`.

`register-map` names a `memory.register` (`ctrl.MODE`), which must apply to `variant`; it writes `width: <block width>` (the parent block's width, default 32), then one line per visible field in load order: `[<hi>:<lo>] <name> = <reset>` (or `[<bit>] <name> = <reset>` for a single bit), or `[<hi>:<lo>] <name>` (or `[<bit>] <name>`) when the field has no `reset`; `<reset>` is the value as written. No visible fields is `E_MODEL_VIEW_EMPTY`; `title` is the `title:` line.

`registers` needs a `memory.register-block` for `block` that applies to `variant`; `register` (if given) matches a register of the block by local id or full id, and no match is `E_MODEL_VIEW_TARGET`. Rows are in register order, filtered by `variant`. A register with no visible field produces one row with the register's local id, offset, address, no `bits` or `field`, and the register's `access`, `reset` and `description`; a register with fields produces one row per field with the register's local id, offset and address, and the field's `bits` (as written), local `field` id, `access`, `reset` (as written), `values` (`value: meaning`, joined by the separator) and `description`. `address` is `base + offset`; addresses are upper-case hex with `0x`, offsets padded to the block's highest offset with at least two digits, and addresses padded to the width of the highest address of the block (`base + highest offset + width bytes - 1`). Default columns are all nine in the order above.

````markdown
```model
view: memory-map
space: flash
title: Flash layout
```
````

![Memory map of the flash address space](images/examples/memory-map.png)

````markdown
```model
view: regions
space: flash
```
````

![Regions table of the flash address space](images/examples/regions.png)

````markdown
```model
view: register-map
register: ctrl.MODE
title: Mode register
```
````

![Register map of the mode register](images/examples/register-map.png)

````markdown
```model
view: registers
block: ctrl
```
````

![Registers table of the control register block](images/examples/registers.png)

## Protocol

Protocols are standard OpenAPI 3.0/3.1 and AsyncAPI 3.0 documents, so other tools can read them. Puzzle checks their `$ref`s and the `x-puzzle-*` keys below; their format schema otherwise only requires a mapping. `openapi` must start with `3.0.` or `3.1.` and `asyncapi` with `3.0.` to be recognized (otherwise `E_MODEL_FORMAT`).

`info.x-puzzle-id` is required and must be a non-empty string: it is the id of the API and the prefix of its elements (`E_MODEL_PROTO_ID` when missing). No element of a file is made when it is missing, but its `$ref`s are still checked. Every string `$ref` in the file must start with `#`: local references (`#` or `#/…`) must point at an existing node in the same file, and external references are rejected with `E_MODEL_PROTO_REF` (also for a non-string or malformed `$ref`).

| Format | Kinds, ids and attrs |
| --- | --- |
| OpenAPI | `protocol.api` (`<x-puzzle-id>`, attrs are `info` including its `title` as title); `protocol.operation` (`<api>.<operationId>` for each HTTP method `get`, `put`, `post`, `delete`, `options`, `head`, `patch`, `trace` under `paths`; a missing or empty `operationId` is `E_MODEL_PROTO_ID` and no operation is made; title is `summary`; attrs are the operation with `parameters` from the path item then the operation (each object `$ref` resolved), `requestBody` and each response `$ref` resolved, plus `api`, `method` (upper case) and `address` (the path)); `protocol.schema` (`components.schemas.<Name>` as `<api>.<Name>`; title is the schema title; attrs are the schema plus `api`) |
| AsyncAPI 3.0 | `protocol.api`; `protocol.channel` (`channels.<key>` as `<api>.<key>`; title is channel `title` or `address`; attrs are the channel plus `api`); `protocol.operation` (`operations.<key>` as `<api>.<key>`; title is `summary`; attrs are the operation plus `api`; a `channel` that is a local `$ref` to `#/channels/<key>` is stored as its element id `<api>.<key>` and, when the channel has a string `address`, that address is stored as `address`); `protocol.message` (`components.messages.<key>` as `<api>.<key>`; title is `title` or `name`; attrs are the message plus `api`); `protocol.schema` (`components.schemas.<key>` as `<api>.<key>`, and an AsyncAPI message's inline `payload` (one without `$ref`) as `<api>.<messageKey>.payload` with title from the payload `title` or `<messageKey> payload`, both with attrs plus `api`) |

An operation, channel, message or schema may have `x-puzzle-variants: [<id>, ...]` (a list of strings, else `E_MODEL_SCHEMA`) and `x-puzzle-links: {<relation>: [<id>, ...]}` (a mapping of known relation names to lists of strings; a malformed value, unknown relation or non-string target is `E_MODEL_SCHEMA`). The links are validated like every other link (`E_MODEL_LINK_UNKNOWN`, `E_MODEL_LINK_KIND`). All `x-` keys in the file are kept in its elements' `extensions` (including the `x-puzzle-*` keys), and `load` does not create elements for other keys.

### Frames

A binary frame is described with `x-puzzle-frame` on a component schema (`protocol.schema`), or on an AsyncAPI message's inline `payload` schema (one without `$ref`, which becomes a `protocol.schema` element with id `<api>.<messageKey>.payload`):

```yaml
x-puzzle-frame:
  byte-order: big                # required: big | little
  length: 8                      # optional: total bytes (the minimum with a variable field)
  fields:                        # required
    - name: header               # required; must match a property name when the schema has properties
      bytes: 1                   # required: a positive integer, or variable
      value: "0xE1"              # optional: an integer or a string
      bits:                      # optional: bits inside the byte
        - {name: ack, bits: "7"}
        - {name: seq, bits: "3:0"}
    - name: payload
      bytes: variable
      length-from: len           # the field that holds the length of a variable field
    - name: crc
      bytes: 2
      checksum: crc16-ccitt      # optional, any string
```

The shape of `x-puzzle-frame` is validated against the frame schema: a violation (unknown key, wrong type, a `byte-order` other than `big` or `little`, etc.) is `E_MODEL_SCHEMA` at the frame, and no consistency checks run. The consistency checks are `E_MODEL_PROTO_FRAME`: a fixed field of 0 bytes; a bit range that cannot be parsed (it must be `<bit>` or `<hi>:<lo>` with `hi >= lo`), has a high bit at or beyond `8 × bytes` (a variable field counts as 1 byte), or overlaps another bit range; a `length-from` that names no field; a `length` that is not the sum of the fixed field bytes; and, when the schema has `properties`, a set of frame field names different from the set of property names. `puzzle model schema frame` prints the schema of the frame.

| View | Arguments | Output |
| --- | --- | --- |
| `operations` | `api` (required), `variant`, `columns`, `table` | table: `id` (ID), `method` (メソッド), `address` (パスかチャンネル), `summary` (概要), `action` (送受信); default all five. `api` must be a `protocol.api` element (`E_MODEL_VIEW_TARGET`); rows are its operations in load order |
| `operation` | `id` (required), `tables` (optional, a list from `parameters`, `request`, `responses`, `messages`; all four in that order when omitted), `variant`, `table` | one GFM table per selected table that has rows, separated by a blank line; no `columns`; `tables: []` is `E_MODEL_VIEW`; no rendered table is `E_MODEL_VIEW_EMPTY`; an operation that does not apply to `variant` is `E_MODEL_VIEW_EMPTY` |
| `messages` | `api` (required), `variant`, `columns`, `table` | table: `id` (ID), `name` (名前), `title` (タイトル), `payload` (ペイロード), `summary` (概要), `description` (説明); default `[id, title, payload]` |
| `schema` | `id` (required), `variant`, `columns`, `table` | a schema as a flat table: `name` (名前), `type` (型), `required` (必須), `description` (説明), `example` (例); default all five |
| `frame` | `id` (required; a schema with a frame), `title` (caption; default the schema title, else its id), `variant` | a `packet` diagram; a variable field is drawn as one byte labelled `<name> (variable)` |
| `frame-table` | `id` (required; a schema with a frame), `variant`, `columns`, `table` | table: `offset` (オフセット), `size` (バイト数), `name` (名前), `bits` (ビット), `value` (値), `description` (説明); default all six |

`operation` tables: `parameters` has columns `name` (名前), `in` (場所), `type` (型), `required` (必須; `yes` for a required parameter or one in `path`), `description` (説明), `example` (例); `request` has the schema columns `name` (名前), `type` (型), `required` (必須), `description` (説明), `example` (例); `responses` has `status` (ステータス), then the schema columns, one row for each response description followed by its schema rows; `messages` has `message` (メッセージ), then the schema columns, a row per message (its payload type) followed by its payload schema rows. The request body schema is the schema of `application/json` or the first media type in `content`; each parameter, request body and response object `$ref` is resolved inside the file. The `table` directives are written before each table.

`messages` lists the messages of the API (`protocol.message` elements whose `api` is `api`), filtered by variant. `title` is the message title (falling back to its name); `payload` is `<api>.<Name>` when the payload is a `$ref` to `#/components/schemas/<Name>`, the reference as written for another `$ref`, otherwise the id of the inline payload schema (`<api>.<messageKey>.payload`). `operation` resolves message ids the same way from the operation's `messages` references or from its channel's `messages`.

`schema` flattens the schema of a `protocol.schema` element (`E_MODEL_VIEW_TARGET` when missing or of another kind; `E_MODEL_VIEW_EMPTY` when it does not apply to `variant`; no properties gives `E_MODEL_VIEW_EMPTY`). It follows `$ref` inside the same file; `allOf` entries and `items` are flattened at the same depth; nested object properties are indented with `└ ` repeated once per level; a reference that would recurse produces a row with type `(recursive)` and no children. A property's type is its `type` (a union joined with ` | `), or inferred as `object`/`array` from `properties`/`additionalProperties`/`items`; `required` is `yes` when the property is required by the enclosing schema; `description` and `example` come from the property or the resolved schema (a single `examples` item is used, several are joined with `, `).

`frame` needs a schema with `x-puzzle-frame` (`E_MODEL_VIEW_TARGET` when it has none, `E_MODEL_VIEW` when the stored frame cannot be parsed) that applies to `variant` (a schema that does not apply is `E_MODEL_VIEW_EMPTY`); a frame with no fields is `E_MODEL_VIEW_EMPTY`. It writes a `packet` diagram with `title:` and `cols: <sum of drawn bytes>`, and one line `B<start>[-<end>]: <name>[ (variable)][ = <value>] @data role=f<N>` per field in wire order, with a variable field drawn as 1 byte.

`frame-table` needs the same schema; a schema that does not apply to `variant` is `E_MODEL_VIEW_EMPTY`, and each row has `offset` (decimal start byte, from 0 while all previous fields are fixed, and `-` for fields after the first variable field), `size` (the fixed byte count or `variable`), `name`, `bits` (each `<bits>: <name>`, for example `7: ack`, from the field's bit list, joined by the separator), `value` (the fixed value as written or as a decimal integer), and `description` (the `description` of the property of that name in the schema's `properties`, when present). No fields is `E_MODEL_VIEW_EMPTY`.

````markdown
```model
view: operation
id: gw-api.listReadings
tables: [parameters, responses]
```
````

![Operation tables for listing readings](images/examples/operation.png)

````markdown
```model
view: frame
id: mqtt-gw.ReadingFrame
title: Reading frame
```
````

![Frame diagram of a reading message](images/examples/frame.png)

````markdown
```model
view: frame-table
id: mqtt-gw.ReadingFrame
```
````

![Frame field table of a reading message](images/examples/frame-table.png)

The existing `apidoc` fence is separate and unchanged ([Diagrams](diagrams.md)).

## Parameters, events, glossary, hazards

### Parameters

```yaml
format: puzzle-parameters/v1
parameters:
  - id: report-interval
    title: Report interval
    type: uint             # bool | int | uint | float | string | enum | bytes
    unit: s                # optional
    default: 60            # optional
    min: 1                 # optional
    max: 3600              # optional
    values: [{value: 0, meaning: …}]   # optional; for enum, each needs value and meaning
    storage: {kind: nvs, namespace: gw, key: rep_int}   # optional: nvs | flash | eeprom | ram | const | other; namespace and key are strings
    access: rw             # optional: r | rw
    applies: reboot        # optional: immediate | reboot | factory-reset
    description: …         # optional
```

Kind `parameters.parameter`; `title` is `title`. A `default` outside numeric `min` and `max`, or an enum `default` that is not exactly one of `values[].value`, is `E_MODEL_PARAM_VALUE`. A repeated `key` within one storage `kind` and `namespace` (across the whole model) is `E_MODEL_PARAM_KEY`, and so is an `nvs` key longer than 15 characters (counted in characters, the ESP-IDF limit).

View `parameters` accepts `variant`, `columns`, `table` and defaults to all eleven columns in this order: `id` (ID), `title` (名前), `type` (型), `unit` (単位), `default` (既定値), `range` (範囲), `values` (値の意味), `storage` (保存先), `access` (アクセス), `applies` (反映), `description` (説明). `range` is `min〜max`, `min〜` when only `min` is given, `〜max` when only `max` is given, and `-` when neither; `values` joins `value: meaning` entries with the separator; `storage` is `kind:namespace/key`.

````markdown
```model
view: parameters
```
````

![Parameters table](images/examples/parameters.png)

### Events

```yaml
format: puzzle-events/v1
events:
  - id: EVT-LINK-LOST
    code: 0x0101           # a non-negative integer or a "0x…" string
    title: Uplink lost
    severity: warning      # info | warning | error | fatal
    source: comm           # a software.component or hardware.component id
    cause: …               # optional
    action: …              # optional
    indications: [{kind: led, value: "red blink"}]   # led | log | notify | display | buzzer; value optional
    description: …         # optional
```

Kind `events.event`; `title` is `title`. A repeated numeric `code` (a `"0x10"` string and `16` are the same code) is `E_MODEL_EVENT_CODE`. `source` must be a `software.component` or `hardware.component`: a missing target is `E_MODEL_LINK_UNKNOWN` and so is an existing element of another kind; a valid source also makes a `relates-to` link.

View `events` accepts `variant`, `columns`, `table` and defaults to all eight columns in this order: `code` (コード), `id` (ID), `title` (名前), `severity` (重大度), `source` (発生元), `cause` (原因), `action` (対処), `indications` (表示). An integer `code` is shown as upper-case hex with `0x` (`0x10`), and a written `"0x…"` string as written; `indications` joins `kind: value` (or `kind` without a value) entries with the separator.

### Glossary

```yaml
format: puzzle-glossary/v1
terms:
  - id: gateway
    term: ゲートウェイ
    reading: げーとうぇい  # optional
    aliases: [GW]          # optional
    avoid: [ゲートウエイ]  # optional
    definition: …          # optional
```

Kind `glossary.term`; `title` is `term`. A `term` or alias that two terms share (exact string comparison across the model; the same term's own alias is not a duplicate) is `E_MODEL_GLOSSARY_DUPLICATE`, on the second term or alias, with the first term's id in the message.

View `glossary` accepts `variant`, `columns`, `table` and defaults to all four columns in this order: `term` (用語), `reading` (読み), `aliases` (別名), `definition` (定義). Rows are sorted by `reading` (terms with a non-blank reading first, in string order), then `term`, then id; a term without a reading comes after every term with one, ordered by `term` then id.

`puzzle lint` reads the `avoid` words as a prh dictionary; see [Glossary and lint](#glossary-and-lint).

### Hazards

```yaml
format: puzzle-hazards/v1
hazards:
  - id: HAZ-001
    title: Supply brown-out
    cause: …
    effect: …
    severity: 8            # severity, occurrence and detection are integers 1 to 10
    occurrence: 3
    detection: 4
    mitigations: [REQ-PWR-002]       # mitigated-by links; optional
    residual: {severity: 8, occurrence: 2, detection: 2}   # optional
    status: open           # optional, any string
```

Kind `hazards.hazard`; `title` is `title`, and `attrs` gets `rpn` (severity × occurrence × detection) and, when `residual` is present, `residual-rpn`. Each mitigation becomes a `mitigated-by` link. A hazard with no `mitigated-by` link (from `mitigations` or an explicit `links` entry) is `W_MODEL_HAZARD_UNMITIGATED`.

View `fmea` accepts `variant`, `columns`, `table` and defaults to all eleven columns in the order `id` (ID), `title` (故障モード), `cause` (原因), `effect` (影響), `severity` (S), `occurrence` (O), `detection` (D), `rpn` (RPN), `mitigations` (対策; the `mitigated-by` link targets), `residual-rpn` (対策後 RPN), `status` (状態). Rows are sorted by `rpn`, highest first; equal RPNs stay in load order.

````markdown
```model
view: fmea
```
````

![FMEA table of the hazards](images/examples/fmea.png)

## Records

Records let you add kinds of your own without writing code. A file defines the kinds and holds the records:

```yaml
format: puzzle-records/v1
kinds:
  - id: timer                       # the element kind is records.timer
    title: Timer                    # optional; not an element
    fields:                         # optional
      - {id: channel, type: string, required: true}
      - {id: mode, type: enum, values: [oneshot, periodic]}
      - {id: owner, type: ref, ref-kind: software.task}
      - {id: period-us, type: integer}
      - {id: labels, type: list, items: string}
records:
  - {kind: timer, id: TMR0, title: Comm tick, channel: "0", mode: periodic, owner: comm-task}
```

A field needs `id` and `type`; `required` defaults to `false`; `values` is an optional list for `enum`; `ref-kind` is an optional element kind for `ref`; `items` is the item type of a `list`. A field `type` is `string`, `integer`, `number`, `boolean`, `enum`, `ref` or `list`. A kind may be defined in any records file; a repeated kind id is `E_MODEL_ID_DUPLICATE` with the first file and line as a hint. A record needs `kind` and `id`; `title`, `variants` and `links` are optional, and every other key is a field. Its element attrs hold only the fields (not `kind`, `id`, `title`, `variants` or `links`).

An unknown kind, a field the kind does not define, a missing required field, a value of the wrong type (a string, an integer, a number, a boolean, a list, or a string for a reference), a value outside an enum's `values` (an enum with no `values` allows none), or a list with no `items` type is `E_MODEL_RECORD`. A `ref` whose target does not exist is `E_MODEL_LINK_UNKNOWN`; one whose target is not `ref-kind` (when set) is `E_MODEL_LINK_KIND`; a string `ref` also makes a `relates-to` link. Show records with the generic `table` view and `kind: records.<kind>`.

## Command line

Every `puzzle model` command takes the [common options](commands.md#common-options). Diagnostics are printed as `file:line:column [CODE] message`, like the rest of Puzzle, with a `hint:` line when there is one; errors and warnings go to standard error and results to standard output (`--quiet` drops warnings and results). Every subcommand except `schema` loads the workspace configuration; `check`, `export` and `show` load the model, and `ids` reads `model/index.yaml` and its source files itself without validating the rest of the model.

| Command | Does | Exit |
| --- | --- | --- |
| `puzzle model check` | Loads the model and runs every check; errors and warnings go to standard error | `1` with an error, `0` otherwise (warnings alone are `0`) |
| `puzzle model export [--out <path>]` | Prints the model as JSON (2-space indent, trailing newline), to standard output or to `--out` (relative to the current directory, with its parent directory created) | `1` with an error, and nothing is written |
| `puzzle model show <ID> [--depth <N>] [--json]` | Prints an element: `id`, `kind`, `title` (when present), `source: <file>:<line>`, `variants` (when present, separated by `, `), `attrs` and `extensions` as YAML when not empty, `links` and `linked-from` sections of `rel: id` lines, then a `related:` list (`id  kind  title`) of the other elements in the result. With `--json`, the object below. `--depth` defaults to 1 and may be 0 (the element alone) | `1` when the id does not exist (`E_MODEL_LINK_UNKNOWN`) |
| `puzzle model ids [--suite <id>]` | Gives an id to each test item that has none, rewrites the files, and prints `file:line id` to standard output for each inserted id | `1` on an error; `E_MODEL_TEST_ID_FLOW` leaves a flow-mapping or non-block-mapping item untouched while other files are still rewritten and every inserted id is still printed; a file that cannot be read or parsed writes nothing |
| `puzzle model schema <kind>` | Prints a JSON Schema (2-space indent, trailing newline). `<kind>` is `model` (the `model/index.yaml` schema), `requirements`, `test`, `hardware`, `software`, `memory`, `parameters`, `events`, `glossary`, `hazards`, `records`, `frame`, `view` or `export`. Needs no workspace | `0`; an unknown kind is a usage error (`2`) |

The build gives only errors. Warnings (`W_MODEL_*`) show up only in `puzzle model check`.

### export

```json
{
  "format": "puzzle-model-export/v1",
  "puzzle": "0.2.0",
  "model": {"id": "sensor-gateway", "title": "Sensor Gateway", "variants": [{"id": "std", "title": "Standard"}]},
  "documents": [{"id": "spec", "title": "…", "headings": [{"index": 0, "level": 2, "number": "7.", "text": "…", "parent": null}]}],
  "elements": [{"id": "REQ-PWR-001", "kind": "requirements.requirement", "title": "…", "variants": null,
                "source": {"file": "model/requirements.yaml", "line": 3},
                "attrs": {}, "links": [{"rel": "verifies", "to": "…"}],
                "linked-from": [{"rel": "verifies", "from": "…"}], "extensions": {}}]
}
```

`puzzle` is the version of the binary that wrote the export. `model.variants` lists the variants declared in `index.yaml` with their titles. `documents` holds only the targets the model refers to in a resolved `basis`, `reference`, `coverage[].basis` or available `scope[].doc` (a declared but unreferenced target is not listed), in first-reference order. A document's `headings` are its headings after the title (H2 to H6; a later H1 is treated as level 2) in document order: `index` is the position in `headings`, `level`, `number` is the printed number (`7.4.1.` or `7.4.1` as the target's numbering, empty when unnumbered or beyond its depth), `text` is the heading without its source number, and `parent` is the index of the nearest shallower heading before it (`null` for none).

`elements` are in load order. `variants` is `null` for every variant, otherwise the ids. `source.file` is relative to the workspace root with `/` separators (as given when outside the workspace) and `source.line` is the 1-based line of the element in its file (a matrix row maps to its original item). `links` and `linked-from` list every outgoing and incoming link in the model (not only those inside the requested depth). `attrs` is a JSON object; its additions and computed values are:

- `requirements.requirement`: the keys as written except `id`, `variants`, `links`; `status` is always present (`approved` when omitted); `title` is `text`.
- `test.suite`: `title` and each definition key present in the defining file as written; `coverage-rows`: an array of `{doc, heading, number, text, status, items, reason}` in coverage-row order, where `heading` is an index into that document's `headings`, `number` and `text` are copied from it, `status` is `item`, `excluded` or `elsewhere`, `items` are the row ids and `reason` is the reason (empty for `item`); and, when any file of the suite has a `quality` block, `quality: {marks: [...], axes: [...]}` with the blocks concatenated in load order (a mark writes `none: true` only when true).
- `test.item`: the item keys after the suite's `defaults` are applied to `area`, `category`, `environment` and `method`, plus `suite`; a matrix row has substituted fields, no `matrix`, and `matrix-of` set to the original item id (without the suite prefix); `basis-resolved` is always present as an array of `{doc, heading}` (heading index; empty when no basis resolved); `requirements` keeps the ids as written, and `after` is a suite-local item id as written. A retired item has no `verifies` link; its `requirements` are still validated (deliberately), as are every item's `requirements` and `case` once per source item (including items without an element and matrix items). `links` holds `verifies` (non-retired requirements), `refines` (`case`) and explicit links; `variants` are element variants, not attrs.
- `test.environment` and `test.procedure`: the keys as written except `id`, `variants`, `links`, plus `suite`; `reference-resolved` is a single object `{"doc": ..., "heading": <index>}` when a `reference` resolved and is absent otherwise.
- `test.characteristic`: `suite` plus its keys except `id`, `variants` and `links` (`check`, `marks`, ...); no title. `test.case`: its keys except `id`, `variants`, `links`; `variants` are element variants and `links` holds `verifies` plus explicit links.
- `hazards.hazard`: the keys as written plus `rpn` and, with `residual`, `residual-rpn`; `mitigations` stays in attrs and also gives `mitigated-by` links. `events.event`: keys as written; `source` also gives a `relates-to` link.
- `hardware.component`: `ref`, `device`, `title`, `group` as written plus `io` (an array of the board's `io` entries for that component); a `hardware.device` keeps its `pins` list in attrs, and a `hardware.board` has no `io`.
- `protocol.api`: the `info` mapping (without `x-` keys). An OpenAPI `protocol.operation`: the operation mapping plus merged `parameters`, resolved `requestBody`/`responses`, `api`, `method` (upper case) and `address` (the path); an AsyncAPI operation additionally has `channel` resolved to its element id and `address` when the channel has one. Channels, messages and schemas have their mapping plus `api`. Every element's `extensions` holds its `x-` keys (for protocol elements including `x-puzzle-*`). `protocol.schema` carries `x-puzzle-frame` in its extensions when written.
- `records.*`: only the record's fields (see [Records](#records)).
- Other domains have their keys as written except `id`, `variants` and `links` (with child lists retained where the section describes them).

`puzzle model schema export` describes the whole shape. A model with an error is not exported.

`show` prints `{"root": "<id>", "elements": [...]}` with elements in the shape of `export`: the element, and every element reachable from it within `--depth` steps by following outgoing or incoming links in either direction, in load order; each element includes its full `links` and `linked-from`. `--depth 0` gives the element alone. An id that is not in the model is an error (`E_MODEL_LINK_UNKNOWN`, exit 1).

### ids

`puzzle model ids` reads the model's test files (skipping files of other formats after parsing them), does not run the other model checks, and only rewrites files that change. When a source file cannot be read or parsed, every error is returned and no file is written. For each suite and each area, the number is the largest number among existing item ids of the form `<area>-<digits>` (retired items and matrix base ids included; other id forms are ignored) plus one, formatted with at least three digits. An item's area is its own `area` or its file's `defaults.area`; an item with neither is skipped silently. `--suite <id>` restricts the work (and the numbering) to that suite. The line `id: <ID>` is inserted before the first key of the item's block mapping, with its indentation: when the first key is on the dash line (`- group: x`), that line becomes `- id: <ID>` and the key moves to the next line at the key's old text with the dash replaced by spaces (`    group: x`); when the first key is on a later line (a bare `-`), `id: <ID>` is inserted right before it at its indentation. The line endings of the file are kept. An item written as a flow mapping (`{…}`) or not as a block mapping is left alone and reported as `E_MODEL_TEST_ID_FLOW`; the other files are still rewritten, every inserted id is still printed, the diagnostics go to standard error, and the command exits 1. Unreadable sources, YAML syntax errors and unmatched source globs write nothing and exit 1. It prints one `file:line id` line to standard output per inserted id, where `line` is the inserted line in the rewritten file.

### Glossary and lint

When the model has glossary terms with non-blank `avoid` words, `puzzle lint` writes `.puzzle/model/glossary.prh.yml` (when its content changed) and appends it last to the configured `prh` dictionaries. The dictionary has `version: 1` and, for each term with `avoid` words in source order, a rule `{expected: <the term field>, patterns: <the avoid words>}`; blank avoid words are dropped and a term with no avoid words gives no rule. When there are no rules, no file is written and nothing is added. Only `model/index.yaml` and files whose format is `puzzle-glossary/v1` contribute rules and errors; other source files are skipped, and their YAML parse errors are ignored (unless the text contains `puzzle-glossary/v1`), so an error in another domain's file does not stop the lint. An unmatched source glob in `index.yaml` does not stop this hook either. An error in a glossary file (parse, text hygiene, schema, a duplicated term or alias) is returned as lint diagnostics and the lint exits `1`; an error in `index.yaml` (parse or schema) also fails the lint.

## Diagnostic codes

Errors fail the build of the targets that use the model, and `puzzle model check`. Warnings appear only in `puzzle model check`. Reading or writing a model file can also fail with the shared `E_IO`.

| Code | Meaning |
| --- | --- |
| `E_MODEL_NOT_FOUND` | A `model` fence, but no `model/index.yaml` |
| `E_MODEL_SOURCE_NOT_FOUND` | A `sources` glob matches no file |
| `E_MODEL_FORMAT` | The file's format cannot be told from its top-level key, an OpenAPI/AsyncAPI version is not recognized, or a literal source is not `.yaml`, `.yml` or `.json` |
| `E_MODEL_PARSE` | YAML syntax error, or a duplicate key |
| `E_MODEL_SCHEMA` | A file does not match its schema; also the test shape errors (`suite` missing unless cases-only, a definition key outside the definition file, an invalid `id-pattern`), a malformed protocol extension or frame, or an unknown link relation |
| `E_MODEL_RADICAL` | A CJK radical character in a string value |
| `E_MODEL_TODO` | `TODO(` in a string value |
| `E_MODEL_ID_DUPLICATE` | An id is used twice (elements, index variants, requirement groups, test definition lists, or record kinds); a test item duplicate after matrix expansion included |
| `E_MODEL_ID_FORMAT` | A requirement id or a test item base id does not match its file's/suite's `id-pattern` |
| `E_MODEL_REF_UNKNOWN` | A reference inside one domain has no target (requirement group; hardware device, group, component, net, pin, bus target; software provider/component/state; test area, category, method, class, environment, procedure, `extends`, `after`, precondition procedure) |
| `E_MODEL_LINK_UNKNOWN` | A link's target does not exist, or an event `source` is of the wrong kind; also `puzzle model show` with an unknown id |
| `E_MODEL_LINK_KIND` | A link's target is of the wrong kind (`verifies`/`satisfies` not a requirement, item `case` not a `test.case`, record `ref` not its `ref-kind`) |
| `E_MODEL_VARIANT_UNKNOWN` | An element's variant is not listed in `index.yaml` (a view's unknown `variant` is `E_MODEL_VIEW_TARGET`) |
| `E_MODEL_VIEW` | A `model` fence is malformed: syntax error, not a mapping, missing `view`, unknown key or column, empty `columns`/`tables`, bad view argument, `cols: 0`, invalid `exclude-nets` glob, or not closed |
| `E_MODEL_VIEW_UNKNOWN` | The `view` name is unknown |
| `E_MODEL_VIEW_TARGET` | The element, kind, variant, suite or register a view names does not exist or is of the wrong kind (a memory element that does not apply to the view's variant is also this in `memory-map`, `regions`, `register-map` and `registers`) |
| `E_MODEL_VIEW_EMPTY` | The filters of a view leave no rows (or a diagram/table has no drawable content) |
| `E_MODEL_TEST_SUITE` | A suite has no definition, or two |
| `E_MODEL_TEST_ID_MISSING` | A test item has no `id` |
| `E_MODEL_TEST_ID_FLOW` | `puzzle model ids` cannot edit an item that is not a block mapping |
| `E_MODEL_TEST_MATRIX` | A bad matrix value, an unknown `{k}`, or an unused key |
| `E_MODEL_TEST_ENV_CYCLE` | `extends` of environments is circular |
| `E_MODEL_TEST_COVERAGE` | A heading in `scope` is not covered by an item or a coverage entry (only when the model has no other error) |
| `E_MODEL_TEST_QUALITY` | A quality definition or item entry is wrong (duplicate axis/mark, unknown axis, duplicate/empty characteristic, unknown area/mark, axis without characteristic, missing item quality, an axis used in a not-considered cell) |
| `E_MODEL_BASIS_FORMAT` | A `basis`, `reference` or `coverage[].basis` is not `<target>#<heading>` |
| `E_MODEL_BASIS_DOC` | The target is unknown, not listed in `documents`, or its headings cannot be read |
| `E_MODEL_BASIS_NOT_FOUND` | No heading matches |
| `E_MODEL_BASIS_AMBIGUOUS` | Several headings match and no single full chain matches exactly |
| `E_MODEL_HW_PIN_NETS` | A pin is in two different nets |
| `E_MODEL_HW_CAPABILITY` | An I/O setting the pin's `capabilities` do not allow |
| `E_MODEL_HW_DRIVE` | Two or more push-pull output pins on one net |
| `E_MODEL_HW_ADDRESS` | Two devices with one address on a bus |
| `E_MODEL_SW_NONDETERMINISTIC` | Two transitions with the same `from`, `event` and `guard` |
| `E_MODEL_MEM_BOUNDS` | A region or field is outside its space or register, or a region range is invalid |
| `E_MODEL_MEM_OVERLAP` | Overlapping regions, repeated register offsets or overlapping fields |
| `E_MODEL_MEM_RESET` | A reset value that does not fit, or a register and field reset that disagree |
| `E_MODEL_PROTO_ID` | `info.x-puzzle-id` or `operationId` is missing or empty |
| `E_MODEL_PROTO_REF` | An external, malformed or unresolvable `$ref` |
| `E_MODEL_PROTO_FRAME` | An inconsistent `x-puzzle-frame` (a malformed frame shape is `E_MODEL_SCHEMA`) |
| `E_MODEL_PARAM_VALUE` | A default outside its range or enum values |
| `E_MODEL_PARAM_KEY` | A repeated storage key, or an `nvs` key over 15 characters |
| `E_MODEL_EVENT_CODE` | A repeated event code |
| `E_MODEL_GLOSSARY_DUPLICATE` | Two terms share a term or alias |
| `E_MODEL_RECORD` | A record does not match its kind (unknown kind or field, type, enum, required, missing list items type) |
| `E_IO` | A model source cannot be read, or a file cannot be written (shared code) |
| `W_MODEL_REQ_UNVERIFIED` | An approved requirement that no test verifies (only when the model has a test element) |
| `W_MODEL_TEST_QUALITY_GAP` | A considered quality cell with a mark and no item of that area carrying the axis |
| `W_MODEL_SW_CYCLE` | A cycle of `depends-on` between components |
| `W_MODEL_SW_UNREACHABLE` | A state that cannot be reached from `initial` |
| `W_MODEL_HAZARD_UNMITIGATED` | A hazard with no mitigation |

## Regenerating the images

The example images on this page and in [Diagrams](diagrams.md) are generated from `fixtures/model` and the examples in the docs by `python3 scripts/doc-images.py`. It needs Python 3 with Pillow and poppler's `pdftoppm`.
