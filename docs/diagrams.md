# Diagrams

Puzzle draws diagrams and tables from text, with renderers built into the binary. You write the source in a fenced code block, and the build replaces the block with a drawing. Two kinds of source live in files instead: WaveDrom timing diagrams and draw.io drawings.

| Language | Where | Draws |
| --- | --- | --- |
| `mermaid` | fence | Flowcharts, sequence, state, class, ER, XY chart and swimlane diagrams |
| `packet` | fence | Byte-oriented packet layouts |
| `registermap` or `register` | fence | Bit fields of a register |
| `memorymap` or `memory-map` | fence | Address regions |
| `dipsw` | fence | DIP switch settings as a table with a cell per switch |
| `apidoc` | fence | Interface specification tables from a YAML or JSON spec file |
| `model` | fence | Tables and diagrams generated from the design model; see [Design model](model.md) |
| WaveDrom | `assets/resources/wavedrom/json/*.json` | Timing diagrams |
| draw.io | `assets/resources/drawio/*.drawio` | Any drawing made in draw.io |

Every diagram from a fence, and every figure from an image line, is numbered per chapter (`図 2-1`). The caption is the `title:` line for `packet`, `registermap`, `memorymap` and `dipsw`, and the image's alternative text for WaveDrom and draw.io files. Mermaid diagrams are numbered without a caption. `apidoc` tables get neither. Drawings use the theme colours, and text uses the theme fonts, in PDF and HTML alike.

A fence that cannot be drawn stops the build of that document with `E_DSL_RENDER`. The message carries the renderer's own code (`PKT_E304`, `WG_E_REGISTER_RANGE` and so on), and the line inside the fence when there is one.

The examples below are shown as they appear in a document. They are fictional.

## Colours

Every drawing Puzzle makes follows the colour theme of the document: the front matter's `color-theme`, else `[theme] colors` in the profile, else the design's default ([Themes](themes.md)). That holds in the PDF and in the HTML:

| What | Follows the colour theme |
| --- | --- |
| `mermaid` | Every diagram type: strokes, fills, lanes, series of a chart |
| `packet`, `registermap`, `memorymap`, `dipsw` | Fields, rulers, details and connectors. The tones of a memory map region are tints of the palette: `accent` of the accent, `note` of the `tip` alert colour, `warn` and `error` of the `warning` and `caution` colours, `fixed` and `muted` of `mute` |
| `apidoc` | The tables, in SVG and in HTML. In HTML the status of a response and `Required` take the alert colours (`2xx` and `required` the `tip` colour, `3xx` and `optional` the `note` colour, `4xx` the `warning` colour, `5xx` the `caution` colour). The chip of each transport is a tint of one of the palette's colours. An example is shown on a wash of the `code` colour. The text uses the document's body and code fonts |
| WaveDrom | Signals, names, grid, markers and the fills of the data boxes (wave characters `2` to `9`), which are tints of the palette |

In the `mono` colour theme every colour of every drawing is a grey. A drawing from a draw.io file and an image file (PNG, SVG, ...) keep their own colours.

## Mermaid

The first line of the fence selects the diagram type:

| First line | Diagram |
| --- | --- |
| `flowchart` or `graph`, with a direction (`LR`, `TD`, ...) | Flowchart. Also the type when no other keyword matches |
| `stateDiagram` or `stateDiagram-v2` | State diagram |
| `sequenceDiagram` | Sequence diagram |
| `classDiagram` | Class diagram |
| `erDiagram` | Entity-relationship diagram |
| `xychart` or `xychart-beta` | Bar and line chart |
| `swimlane` | Flowchart split into lanes |

The syntax is Mermaid's, for the constructs these examples use. Diagram types and options that Mermaid has but that are not listed here are not supported. Blank lines and `%%` comment lines before the first line are skipped. A `mermaid` fence whose first line is `packet`, `packet-beta`, `register`, `registermap`, `memorymap`, `memory-map` or `memory_map` is drawn by the matching renderer below.

Flowchart:

````markdown
```mermaid
flowchart LR
  A[Sensor] --> B{Valid?}
  B -- yes --> C[Publish]
  B -- no --> D[Drop]
```
````

Node shapes: `A[text]` rectangle, `A(text)` rounded, `A([text])` stadium, `A{text}` diamond, `A{{text}}` hexagon, `A[(text)]` cylinder, `A[[text]]` subroutine, `A>text]` flag. Links: `-->`, `-.->`, `==>`, with a label as `-- text -->` or `-->|text|`. `subgraph` blocks, `classDef`, `class` and `linkStyle` work.

Sequence diagram:

````markdown
```mermaid
sequenceDiagram
  participant G as Gateway
  participant N as Node
  G->>N: Start request
  N-->>G: Accepted
  loop every chunk
    G->>N: Chunk
    N-->>G: Ack
  end
```
````

`participant` and `actor`, the arrows `->>`, `-->>`, `-)`, `--)`, activation with `+` and `-`, `Note left of`, `Note right of`, `Note over`, and the blocks `loop`, `alt`/`else`, `opt` and `par`/`and`.

State diagram:

````markdown
```mermaid
stateDiagram-v2
  [*] --> Idle
  Idle --> Receiving : start
  Receiving --> Verifying : last chunk
  Verifying --> Idle : done
```
````

Composite states are written as `state Name { ... }`.

Class diagram:

````markdown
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
```
````

ER diagram:

````markdown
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
````

XY chart:

````markdown
```mermaid
xychart-beta
  title "Throughput"
  x-axis "Stage" [parse, layout, render]
  y-axis "ms" 0 --> 40
  bar [12, 30, 18]
  line [10, 25, 20]
```
````

Swimlane. Each `lane` line starts a lane, optionally with a quoted label. The nodes under it, indented, belong to that lane. `-->` connects nodes and `->` links across lanes:

````markdown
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
````

## Packet

A `packet` fence describes a message as bytes. The first lines are keys; then one field per line.

````markdown
```packet
title: Sensor notification
cols: 12
wrap: 8
ruler: byte

B1: Opcode = 0x1B @accent role=hdr
B2-3: Handle = 0x002E @note role=handle
B4: Flags = 0x07 @warn role=flags
  bitsView: grid
  bitsColumns: 4
  bits:
    b0: TempPresent = 1 @accent role=flag
    b1: HumidPresent = 1 @accent role=flag
    b2: BattPresent = 0 @data role=flag
    b3-7: Reserved @muted role=rsvd
B5-8: Timestamp @data role=time
B9-10: Value @data role=val
B11-12: CRC16 @fixed role=crc
```
````

Top-level keys:

| Key | Meaning |
| --- | --- |
| `title` | Required. The figure caption |
| `meta` | Accepted and ignored: nothing is drawn from it. Put the text in the caption or in the Markdown around the figure |
| `cols` | Required. The number of bytes in the packet. The fields must cover `B1` to `B<cols>` without gaps or overlaps |
| `wrap` | Bytes per row: `8`, `16`, `32` or `none` |
| `ruler` | Numbering above the fields: `field`, `byte` or `none` |

A field line is `B<first>[-<last>]: Label [= value] [@tone] [role=name]`. `Byte1` is accepted for `B1`. The tone sets the colour: `accent`, `data`, `muted`, `fixed`, `note`, `warn`, `error` or `blank`. The role is required, for fields and for bit entries: a name of 1 to 16 letters and digits. A line starting with `//` or `#` is a comment.

Indented lines under a field refine it:

| Key | Meaning |
| --- | --- |
| `bitsView` | How the bits are drawn: `compact`, `detail`, `stack`, `grid` or `none` |
| `bitsColumns` | Columns of the bit detail |
| `bitOrder` | `lsb0` lists bit 0 first; anything else lists bit 7 first |
| `connector` | Line from the field to its detail: `solid`, `dotted`, `dashed` or `none` |
| `detailPlacement` | `below` |
| `detailRange` | Bytes the detail box spans, for example `B1-4` |
| `bits:` | Followed by one line per bit entry, indented further: `b3: Name = value @tone role=name`, a range `b3-7`, or `bit[5-0]` |

The figure is sized to the theme's text area (160 mm wide for the bundled theme) and broken into rows by `wrap`. It is not split across pages, so keep a long packet within one page by choosing `wrap: 16` or `32`. `[dsl.packet] width` and `font-sizes` in the profile tune the size ([Configuration](configuration.md)).

`packet-beta` works as a first line inside a `mermaid` fence:

````markdown
```mermaid
packet-beta
title: Header
cols: 8
wrap: none

B1-4: Source @data role=src
B5-8: Target @data role=dst
```
````

## Register map

A `registermap` fence (also `register`) draws the bit fields of one register, highest bit on the left. Fields are given as `[high:low]` or `[bit]`, followed by the name, an optional `= reset value`, a tone and a role. Bits you leave out are drawn as `Reserved`.

````markdown
```registermap
title: SPI control register
width: 16

[15:13] Reserved @muted role=rsvd
[12:10] BaudDiv = 3 @data role=baud
[9] LSBFirst = 0 @data role=rw
[8:4] Reserved @muted role=rsvd
[3] ERRIE = 0 @warn role=irq
[2] MSTR = 1 @accent role=rw
[1] CPOL = 0 @data role=rw
[0] CPHA = 0 @data role=rw
```
````

| Key | Meaning |
| --- | --- |
| `title` | The figure caption. Default `Register` |
| `meta`, `offset` | Accepted and ignored: nothing is drawn from them. Put the address in the caption or in the Markdown around the figure |
| `width` | Register width in bits. Default `32` |

A bit range that exceeds `width` is the error `WG_E_REGISTER_RANGE`. The default tone is `data`.

## Memory map

A `memorymap` fence (also `memory-map`) draws address regions side by side. Their widths follow their sizes, and every region keeps at least one column of the `cols` available.

````markdown
```memorymap
title: Flash layout
cols: 16
0x000000-0x00FFFF: Bootloader @fixed role=boot
0x010000-0x41FFFF: Slot A @accent role=slot0
0x420000-0x81FFFF: Slot B @data role=slot1
0x820000-0xFFFFFF: Reserved @muted role=rsvd
```
````

A region line is `start-end: Label [@tone] [role=name]`, or `[start-end] Label ...`. Addresses are hexadecimal with `0x` or decimal; `end` is inclusive. The size (`16 KiB`, `2 MiB`) is computed and shown. `cols` is the number of columns to share, `16` by default. Keys: `title` (default `Memory Map`), `cols`. `meta` is accepted and ignored, as in the other renderers.

## DIP switch

A `dipsw` fence draws the settings of a bank of DIP switches as a table: one row per setting, one column per switch, and the meaning of the setting. A switch that is on shows `ON` in a shaded cell, a switch that is off shows `OFF`, and a switch that does not matter shows a dash.

````markdown
```dipsw
title: Boot mode
width: 4
switch: SW1-SW4
columns: Mode | Pattern | Note
0b00xx Internal flash | Default
0b01xx UART loader | Prints boot messages on the debug port
0b10xx USB DFU
0b1100 Test mode | Not for field use
```
````

Directive lines can stand anywhere in the fence. Every other line is a setting: `0b<pattern> <meaning>`, optionally followed by ` | <note>`.

| Key | Meaning |
| --- | --- |
| `title` | The figure caption. Without it the figure has a number only |
| `width` | Number of switches, 1 to 12. Default `8` |
| `switch` | The switch labels, left to right, as `<prefix><n>-<prefix><n>`. Default `SW1-SW<width>`. `SW4-SW1` puts SW4 on the left |
| `columns` | The headings of the three text columns, as `Setting \| Value \| Note`, which are the defaults. The first is for the text after the pattern, left of the switch cells; the second for the pattern, right of them; the third for the text after `\|`. In the example above, `Mode` heads `Internal flash`, `Pattern` heads `0b00xx` and `Note` heads `Default` |

In a pattern, `0` is off, `1` is on and `x` is don't-care. `_` is ignored, so `0b0101_xx10` is the same as `0b0101xx10`. The leftmost digit is the leftmost switch and the most significant bit. The table shows the pattern in the Value column, written with `_` after every four digits from the right, and the bit number under each switch label. The Note column appears only when some setting has a note.

The errors are `WG_E_DIPSW_WIDTH`, `WG_E_DIPSW_SWITCH` and `WG_E_DIPSW_COLUMNS` for the directive lines, `WG_E_DIPSW_PATTERN` for a setting that does not parse or has a different number of digits than `width`, `WG_E_DIPSW_LINE` for any other line, `WG_E_DIPSW_EMPTY` for a table without settings and `WG_E_DIPSW_TOO_WIDE` when the switch columns leave no room for the text. A `dipsw` description inside a `mermaid` fence is not drawn as a table.

## apidoc

An `apidoc` fence draws tables from an interface specification: for each operation its address, parameters, messages, responses, errors and examples. The fence holds YAML (or JSON) that says which file to read and what to draw:

````markdown
```apidoc
source: specs/hub.yml
operation: sensors.list
include:
  tables: [address, parameters, responses, errors]
```
````

| Key | Meaning |
| --- | --- |
| `source` | Required. The spec file, relative to `<root>/src/` |
| `renderer` | `html` (default) or `svg`. With `html`, the HTML output gets HTML tables and the PDF gets SVG; `svg` gives SVG in both |
| `operation` | Draw only the operation with this `id` |
| `include.transport` | Only operations with this transport (`http`, `mqtt`, `webhook`, `websocket`, `sse`, `kafka`, `amqp`, `grpc`, `graphql`, `jsonrpc`, `file`, `cloudevents`, `ble-gatt`) |
| `include.interfaceType` | Only this type: `api`, `event`, `stream`, `rpc`, `batch`, `callback`, `device` or `profile` |
| `include.pattern` | Only this pattern: `requestResponse`, `publishSubscribe`, `stream`, `callback`, `batch` or `attributeAccess` |
| `include.tags` | Only operations that have these tags |
| `include.tables` | The tables to draw, in the order given. Without it, every table of the operation is drawn |

The table ids for `include.tables` are `overview`, `address`, `metadata`, `bindings`, `delivery`, `retry`, `parameters` (or `parameters.<group>`, for example `parameters.path`), `request`, `response`, `message`, `messages` (or `messages.<n>`), `responses`, `errors`, `examples`, and for BLE GATT interfaces `gatt-service`, `gatt-characteristics`, `gatt-descriptors`, `gatt-procedures`, `characteristic-value` and `descriptor-value`. An id for a table the operation does not have draws nothing.

Puzzle draws no title or heading around the tables. Write the heading in Markdown before the fence.

The spec file is YAML or JSON. A minimal one, `src/specs/hub.yml`:

```yaml
apiVersion: interface-spec/v1
info:
  id: garden-hub
  title: Garden Hub REST API
  version: 1.0.0
operations:
  - id: sensors.list
    title: List sensors
    summary: Returns the sensors of one garden.
    interfaceType: api
    transport: http
    pattern: requestResponse
    tags: [sensor]
    address:
      kind: path
      method: GET
      value: /v1/gardens/{gardenId}/sensors
    parameters:
      path:
        gardenId:
          type: string
          required: true
          description: Garden identifier
      query:
        limit:
          type: integer
          description: Page size
    responses:
      "200":
        description: Sensor page
        contentType: application/json
      "404":
        description: Garden not found
    errors:
      - code: GARDEN_UNKNOWN
        status: 404
        retryable: false
        description: The garden does not exist.
    examples:
      - title: Request
        role: request
        value: "GET /v1/gardens/g-1/sensors?limit=2"
```

Message bodies are described with `request`, `response` or `messages`, whose `schema` is either an inline `type: object` with `fields`, or the name of an entry under `components.schemas`. A missing spec file is `E_DSL_FILE_NOT_FOUND`.

## WaveDrom

Put a WaveJSON file in `<root>/assets/resources/wavedrom/json/`. `puzzle build` (and `puzzle assets`) draws each file to `<root>/assets/generated/wavedrom/<name>.svg`. The file is read as JSON5, so comments and unquoted keys are fine. `spi-write.json`:

```json
{
  "signal": [
    { "name": "clk",  "wave": "p......." },
    { "name": "cs_n", "wave": "10......1" },
    { "name": "mosi", "wave": "x.=.=.=.x", "data": ["0x02", "0x10", "0xFF"] },
    { "name": "miso", "wave": "z........" }
  ],
  "head": { "text": "SPI write", "tick": 0 },
  "foot": { "text": "Mode 0, MSB first" }
}
```

Reference the SVG as an image on its own line, relative to the Markdown file. From `src/index.md`:

````markdown
![SPI write timing](../assets/generated/wavedrom/spi-write.svg)
````

The alternative text becomes the caption.

The WaveDrom SVG a document shows is drawn in the colours of that document, also when its front matter sets `color-theme`. The file `assets/generated/wavedrom/<name>.svg` is drawn in the colours of the profile, as `puzzle assets` makes it, and is only there so that the image line finds a file; a build draws the copy the document uses into `.puzzle/<id>/diagrams/wavedrom/` and points the document at it. The two are the same unless the front matter chooses another colour theme.

What the renderer reads:

| Key | Meaning |
| --- | --- |
| `signal` | A list of signals. A nested list is a group, with its name first: `["bus", {...}, {...}]`. `{}` is a blank row |
| `name`, `wave` | Signal name and its wave string |
| `data` | Labels for the `=` and `2` to `9` cells, as a list or a space-separated string |
| `period`, `phase` | Per-signal cycle length and shift |
| `node`, `edge` | Markers on a wave and the arrows between them: `"a->b rise"`, `"a<->c span"`, `"a+e"` |
| `head`, `foot` | `text`, and `tick` or `tock` for cycle numbers; `every` sets the step |
| `config` | `hscale` widens the cycles |

Wave characters: `p`, `n`, `P`, `N` clocks; `0`, `1` levels; `h`, `l`, `H`, `L` levels with an edge marker; `x` unknown; `z` high impedance; `=` and `2` to `9` data boxes; `u`, `d` pull-up and pull-down; `.` repeats the previous cell; `|` a gap.

## draw.io

Put `.drawio` files in `<root>/assets/resources/drawio/`. `puzzle build` (and `puzzle assets`) exports each one with the draw.io desktop application and writes `<root>/assets/generated/drawio/<name>.svg`. A file with several pages gives `<name>.svg` for page 1 and `<name>-2.svg`, `<name>-3.svg`, and so on.

Reference the SVG like any image:

````markdown
![Network overview](../assets/generated/drawio/network.svg)
````

draw.io drawings keep the colours they were drawn in. They do not follow the colour theme.

Puzzle starts `drawio` from `PATH`. Set `[tools] drawio` in the profile to another executable, with any arguments that must come before the export flags:

```toml
[tools]
drawio = ["/opt/drawio/drawio"]
```

On Linux without a display, the export goes through `xvfb-run -a` when that is installed, and `--no-sandbox` is added when running as root. An export that takes longer than two minutes is stopped. Results are cached in `.puzzle/cache/drawio/` by file content, so an unchanged drawing is not exported again; run `puzzle clean` after updating draw.io itself. A failure is `E_TOOL_DRAWIO` and includes draw.io's exit status and last output lines. Tested with draw.io 26.2.15 and 32.8.0.
