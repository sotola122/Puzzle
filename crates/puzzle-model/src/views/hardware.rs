//! The hardware views (spec section 8): `io-map`, `nets`, `bus-map`,
//! `connector`, `block-diagram`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use globset::Glob;
use puzzle_diag::{Diagnostics, codes};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{Cell, ColumnSpec, Diagram, Out, Row, View, column, fence, table};
use crate::domains::hardware::{
    KIND_BOARD, KIND_BUS, KIND_COMPONENT, KIND_DEVICE, KIND_NET, KIND_PIN,
};
use crate::model::{Element, Model};

pub(crate) static VIEWS: &[&dyn View] = &[
    &IoMapView,
    &NetsView,
    &BusMapView,
    &ConnectorView,
    &BlockDiagramView,
];

/// The body of an `io-map` fence.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct IoMapArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// The board id.
    board: String,
    /// The component ref on the board.
    component: String,
    /// Drop pins with neither a net nor an I/O entry; true when omitted.
    #[serde(default)]
    only_connected: Option<bool>,
    /// Only elements that apply to this variant.
    #[serde(default)]
    variant: Option<String>,
    /// The columns; `[number, name, net, direction, active, function, connected-to]` when omitted.
    #[serde(default)]
    columns: Option<Vec<ColumnSpec>>,
    /// `pdf-table` directives written before the table.
    #[serde(default)]
    table: Vec<String>,
}

/// The body of a `connector` fence.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct ConnectorArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// The board id.
    board: String,
    /// The component ref on the board.
    component: String,
    /// Only elements that apply to this variant.
    #[serde(default)]
    variant: Option<String>,
    /// The columns; `[number, name, net, connected-to, note]` when omitted.
    #[serde(default)]
    columns: Option<Vec<ColumnSpec>>,
    /// `pdf-table` directives written before the table.
    #[serde(default)]
    table: Vec<String>,
}

/// The body of a `nets` fence.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct NetsArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// The board id.
    board: String,
    /// Only elements that apply to this variant.
    #[serde(default)]
    variant: Option<String>,
    /// The columns; `[id, pins, active, title]` when omitted.
    #[serde(default)]
    columns: Option<Vec<ColumnSpec>>,
    /// `pdf-table` directives written before the table.
    #[serde(default)]
    table: Vec<String>,
}

/// The body of a `bus-map` fence.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct BusMapArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// The board id.
    board: String,
    /// Only this bus (a local bus id on the board).
    #[serde(default)]
    bus: Option<String>,
    /// Only elements that apply to this variant.
    #[serde(default)]
    variant: Option<String>,
    /// The columns; `[bus, protocol, frequency, ref, title, address]` when omitted.
    #[serde(default)]
    columns: Option<Vec<ColumnSpec>>,
    /// `pdf-table` directives written before the table.
    #[serde(default)]
    table: Vec<String>,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[allow(dead_code, reason = "schema enum")]
enum FlowDirection {
    #[serde(rename = "LR")]
    Lr,
    #[serde(rename = "TD")]
    Td,
}

/// The body of a `block-diagram` fence.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct BlockDiagramArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// The board id.
    board: String,
    /// The flow direction; `LR` when omitted.
    #[serde(default)]
    direction: Option<FlowDirection>,
    /// Draw net edges; true when omitted.
    #[serde(default)]
    nets: Option<bool>,
    /// Globs of net ids to leave out.
    #[serde(default)]
    exclude_nets: Vec<String>,
    /// The diagram caption (Mermaid diagrams have none).
    #[serde(default)]
    title: Option<String>,
    /// Only elements that apply to this variant.
    #[serde(default)]
    variant: Option<String>,
}

#[derive(Debug, Clone, Copy)]
struct IoMapView;

#[derive(Debug, Clone, Copy)]
struct ConnectorView;

#[derive(Debug, Clone, Copy)]
struct NetsView;

#[derive(Debug, Clone, Copy)]
struct BusMapView;

#[derive(Debug, Clone, Copy)]
struct BlockDiagramView;

struct IoRow<'m> {
    pin: &'m Element,
    name: &'m str,
    net: Option<&'m str>,
    others: Vec<&'m str>,
    io: Option<&'m Value>,
}

/// The nets and the functions of a pin are the board's, so its row stands for
/// the component, not for the pin of the device.
impl Row for IoRow<'_> {}

struct BusRow<'m> {
    bus: &'m str,
    protocol: Option<&'m str>,
    frequency_hz: Option<u64>,
    reference: Option<&'m str>,
    component: Option<&'m Element>,
    address: Option<&'m str>,
}

impl Row for BusRow<'_> {
    fn element(&self) -> Option<&str> {
        self.component.map(|component| component.id.as_str())
    }
}

struct Node<'m> {
    component: &'m Element,
    local: &'m str,
    id: String,
}

fn local_id<'a>(board_id: &str, id: &'a str) -> &'a str {
    id.strip_prefix(board_id)
        .and_then(|rest| rest.strip_prefix('.'))
        .unwrap_or(id)
}

fn board_children<'m>(model: &'m Model, board_id: &str, kind: &str) -> Vec<&'m Element> {
    let prefix = format!("{board_id}.");
    model
        .of_kind(kind)
        .filter(|element| element.id.starts_with(&prefix))
        .collect()
}

fn io_cell(row: &IoRow<'_>, key: &str) -> Cell {
    Cell::of(row.io.and_then(|io| io.get(key)))
}

fn build_io_rows<'m>(
    model: &'m Model,
    board: &'m Element,
    component: &'m Element,
    variant: Option<&str>,
) -> Result<Vec<IoRow<'m>>, Diagnostics> {
    if !super::in_variant(board, variant) || !super::in_variant(component, variant) {
        return Ok(Vec::new());
    }
    let Some(device_id) = component.attrs.get("device").and_then(Value::as_str) else {
        return Err(super::error(
            codes::E_MODEL_VIEW_TARGET,
            format!("component `{}` has no device", component.id),
        ));
    };
    let device = super::target(model, device_id, KIND_DEVICE)?;
    let board_id = board.id.as_str();
    let nets = board_children(model, board_id, KIND_NET);
    let mut net_by_pin: BTreeMap<&str, &'m Element> = BTreeMap::new();
    for net in nets {
        if !super::in_variant(net, variant) {
            continue;
        }
        if let Some(pins) = net.attrs.get("pins").and_then(Value::as_array) {
            for pin in pins {
                if let Some(pin) = pin.as_str() {
                    net_by_pin.entry(pin).or_insert(net);
                }
            }
        }
    }
    let io_entries: Vec<&'m Value> = component
        .attrs
        .get("io")
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |entries| entries.iter().collect());
    let component_ref = local_id(board_id, &component.id);
    let mut rows: Vec<IoRow<'m>> = Vec::new();
    let Some(pins) = device.attrs.get("pins").and_then(Value::as_array) else {
        return Ok(rows);
    };
    for entry in pins {
        let Some(name) = entry.get("name").and_then(Value::as_str) else {
            continue;
        };
        let pin_id = format!("{device_id}.{name}");
        let Some(pin) = model
            .element(&pin_id)
            .filter(|element| element.kind == KIND_PIN && super::in_variant(element, variant))
        else {
            continue;
        };
        let full_pin = format!("{component_ref}.{name}");
        let net = net_by_pin.get(full_pin.as_str()).copied();
        let io = io_entries
            .iter()
            .copied()
            .find(|entry| entry.get("pin").and_then(Value::as_str) == Some(full_pin.as_str()));
        let others: Vec<&'m str> = net
            .and_then(|net| net.attrs.get("pins"))
            .and_then(Value::as_array)
            .map_or_else(Vec::new, |pins| {
                pins.iter()
                    .filter_map(Value::as_str)
                    .filter(|pin| *pin != full_pin.as_str())
                    .collect()
            });
        rows.push(IoRow {
            pin,
            name,
            net: net.map(|net| local_id(board_id, &net.id)),
            others,
            io,
        });
    }
    Ok(rows)
}

fn render_io_table<'m>(
    out: &mut Out,
    rows: &[IoRow<'m>],
    column_specs: Option<&[ColumnSpec]>,
    defaults: &[&str],
    directives: &[String],
) -> Result<(), Diagnostics> {
    let columns = [
        column("number", "ピン", |row: &IoRow<'m>| {
            Cell::attr(row.pin, "number")
        }),
        column("name", "端子名", |row: &IoRow<'m>| {
            Cell::text(Some(row.name))
        }),
        column("net", "ネット", |row: &IoRow<'m>| Cell::text(row.net)),
        column("direction", "方向", |row: &IoRow<'m>| {
            io_cell(row, "direction")
        }),
        column("drive", "出力形式", |row: &IoRow<'m>| {
            io_cell(row, "drive")
        }),
        column("pull", "プル", |row: &IoRow<'m>| io_cell(row, "pull")),
        column("active", "有効", |row: &IoRow<'m>| io_cell(row, "active")),
        column("initial", "初期値", |row: &IoRow<'m>| {
            io_cell(row, "initial")
        }),
        column("interrupt", "割り込み", |row: &IoRow<'m>| {
            io_cell(row, "interrupt")
        }),
        column("function", "機能", |row: &IoRow<'m>| {
            io_cell(row, "function")
        }),
        column("connected-to", "接続先", |row: &IoRow<'m>| {
            Cell::List(row.others.iter().map(|pin| (*pin).to_owned()).collect())
        }),
        column("note", "備考", |row: &IoRow<'m>| io_cell(row, "note")),
    ];
    table(out, &columns, column_specs, defaults, rows, directives)
}

impl View for IoMapView {
    fn name(&self) -> &'static str {
        "io-map"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<IoMapArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: IoMapArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let board = super::target(model, &args.board, KIND_BOARD)?;
        let component_id = format!("{}.{}", board.id, args.component);
        let component = super::target(model, &component_id, KIND_COMPONENT)?;
        out.about(component);
        let only_connected = args.only_connected.unwrap_or(true);
        let rows: Vec<IoRow<'_>> = build_io_rows(model, board, component, args.variant.as_deref())?
            .into_iter()
            .filter(|row| !only_connected || row.net.is_some() || row.io.is_some())
            .collect();
        render_io_table(
            out,
            &rows,
            args.columns.as_deref(),
            &[
                "number",
                "name",
                "net",
                "direction",
                "active",
                "function",
                "connected-to",
            ],
            &args.table,
        )
    }
}

impl View for ConnectorView {
    fn name(&self) -> &'static str {
        "connector"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<ConnectorArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: ConnectorArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let board = super::target(model, &args.board, KIND_BOARD)?;
        let component_id = format!("{}.{}", board.id, args.component);
        let component = super::target(model, &component_id, KIND_COMPONENT)?;
        out.about(component);
        let rows = build_io_rows(model, board, component, args.variant.as_deref())?;
        render_io_table(
            out,
            &rows,
            args.columns.as_deref(),
            &["number", "name", "net", "connected-to", "note"],
            &args.table,
        )
    }
}

impl View for NetsView {
    fn name(&self) -> &'static str {
        "nets"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<NetsArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: NetsArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let board = super::target(model, &args.board, KIND_BOARD)?;
        out.about(board);
        let board_id = board.id.as_str();
        let rows: Vec<&Element> = if super::in_variant(board, args.variant.as_deref()) {
            board_children(model, board_id, KIND_NET)
                .into_iter()
                .filter(|element| super::in_variant(element, args.variant.as_deref()))
                .collect()
        } else {
            Vec::new()
        };
        let columns = [
            column("id", "ネット", |element: &&Element| {
                Cell::Text(local_id(board_id, &element.id).to_owned())
            }),
            column("pins", "端子", |element: &&Element| {
                Cell::attr(element, "pins")
            }),
            column("active", "有効", |element: &&Element| {
                Cell::attr(element, "active")
            }),
            column("title", "説明", |element: &&Element| {
                Cell::text(element.title.as_deref())
            }),
        ];
        table(
            out,
            &columns,
            args.columns.as_deref(),
            &["id", "pins", "active", "title"],
            &rows,
            &args.table,
        )
    }
}

fn format_frequency(hz: u64) -> String {
    let (scale, width, unit) = if hz >= 1_000_000 {
        (1_000_000, 6, "MHz")
    } else if hz >= 1_000 {
        (1_000, 3, "kHz")
    } else {
        (1, 0, "Hz")
    };
    let whole = hz / scale;
    let remainder = hz % scale;
    if remainder == 0 {
        format!("{whole} {unit}")
    } else {
        let fraction = match width {
            6 => format!("{remainder:06}"),
            3 => format!("{remainder:03}"),
            _ => String::new(),
        };
        let fraction = fraction.trim_end_matches('0');
        format!("{whole}.{fraction} {unit}")
    }
}

fn render_bus_table<'m>(
    out: &mut Out,
    rows: &[BusRow<'m>],
    column_specs: Option<&[ColumnSpec]>,
    directives: &[String],
) -> Result<(), Diagnostics> {
    let columns = [
        column("bus", "バス", |row: &BusRow<'m>| {
            Cell::text(Some(row.bus))
        }),
        column("protocol", "方式", |row: &BusRow<'m>| {
            Cell::text(row.protocol)
        }),
        column("frequency", "速度", |row: &BusRow<'m>| {
            Cell::text(row.frequency_hz.map(format_frequency).as_deref())
        }),
        column("ref", "部品", |row: &BusRow<'m>| {
            Cell::text(row.reference)
        }),
        column("title", "名前", |row: &BusRow<'m>| {
            Cell::text(
                row.component
                    .and_then(|component| component.title.as_deref()),
            )
        }),
        column("address", "アドレス", |row: &BusRow<'m>| {
            Cell::text(row.address)
        }),
    ];
    table(
        out,
        &columns,
        column_specs,
        &["bus", "protocol", "frequency", "ref", "title", "address"],
        rows,
        directives,
    )
}

impl View for BusMapView {
    fn name(&self) -> &'static str {
        "bus-map"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<BusMapArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: BusMapArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let board = super::target(model, &args.board, KIND_BOARD)?;
        out.about(board);
        let board_id = board.id.as_str();
        let variant = args.variant.as_deref();
        let mut rows: Vec<BusRow<'_>> = Vec::new();
        if super::in_variant(board, variant) {
            for bus in board_children(model, board_id, KIND_BUS) {
                if !super::in_variant(bus, variant) {
                    continue;
                }
                let bus_local = local_id(board_id, &bus.id);
                if args
                    .bus
                    .as_deref()
                    .is_some_and(|filter| filter != bus_local)
                {
                    continue;
                }
                let protocol = bus.attrs.get("protocol").and_then(Value::as_str);
                let frequency_hz = bus.attrs.get("frequency-hz").and_then(Value::as_u64);
                let mut any = false;
                if let Some(devices) = bus.attrs.get("devices").and_then(Value::as_array) {
                    for device in devices {
                        let reference = device.get("ref").and_then(Value::as_str);
                        let component = reference.and_then(|reference| {
                            let id = format!("{board_id}.{reference}");
                            model
                                .element(&id)
                                .filter(|element| element.kind == KIND_COMPONENT)
                        });
                        if let Some(component) = component
                            && !super::in_variant(component, variant)
                        {
                            continue;
                        }
                        let address = device.get("address").and_then(Value::as_str);
                        rows.push(BusRow {
                            bus: bus_local,
                            protocol,
                            frequency_hz,
                            reference,
                            component,
                            address,
                        });
                        any = true;
                    }
                }
                if !any {
                    rows.push(BusRow {
                        bus: bus_local,
                        protocol,
                        frequency_hz,
                        reference: None,
                        component: None,
                        address: None,
                    });
                }
            }
        }
        render_bus_table(out, &rows, args.columns.as_deref(), &args.table)
    }
}

fn edge_label(text: &str) -> String {
    text.replace('|', "&#124;").replace(['\r', '\n'], " ")
}

fn node_label(local: &str, title: Option<&str>) -> String {
    let label = match title.filter(|title| !title.trim().is_empty()) {
        Some(title) => format!("{local}: {title}"),
        None => local.to_owned(),
    };
    // The Mermaid rectangle pattern stops at the first `]`, so it is encoded.
    label.replace(']', "&#93;")
}

fn mermaid_id(raw: &str, used: &mut BTreeSet<String>) -> String {
    let base: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let base = if base.is_empty() {
        "_".to_owned()
    } else {
        base
    };
    let mut candidate = base.clone();
    let mut number = 2;
    while !used.insert(candidate.clone()) {
        candidate = format!("{base}_{number}");
        number += 1;
    }
    candidate
}

impl View for BlockDiagramView {
    fn name(&self) -> &'static str {
        "block-diagram"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<BlockDiagramArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: BlockDiagramArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let board = super::target(model, &args.board, KIND_BOARD)?;
        out.about(board);
        let board_id = board.id.as_str();
        let variant = args.variant.as_deref();
        let mut matchers = Vec::new();
        for pattern in &args.exclude_nets {
            let glob = Glob::new(pattern).map_err(|error| {
                super::error(
                    codes::E_MODEL_VIEW,
                    format!("invalid exclude-nets pattern `{pattern}`: {error}"),
                )
            })?;
            matchers.push(glob.compile_matcher());
        }
        let components: Vec<&Element> = if super::in_variant(board, variant) {
            board_children(model, board_id, KIND_COMPONENT)
                .into_iter()
                .filter(|component| super::in_variant(component, variant))
                .collect()
        } else {
            Vec::new()
        };
        super::nonempty(&components)?;

        let mut used: BTreeSet<String> = BTreeSet::new();
        let mut nodes: Vec<Node<'_>> = Vec::new();
        let mut node_ids: BTreeMap<&str, String> = BTreeMap::new();
        for component in components {
            let local = local_id(board_id, &component.id);
            let id = mermaid_id(local, &mut used);
            node_ids.insert(local, id.clone());
            nodes.push(Node {
                component,
                local,
                id,
            });
        }
        let mut groups: Vec<(&str, Option<&str>)> = Vec::new();
        if let Some(list) = board.attrs.get("groups").and_then(Value::as_array) {
            for group in list {
                let Some(id) = group.get("id").and_then(Value::as_str) else {
                    continue;
                };
                if groups.iter().any(|(existing, _)| *existing == id) {
                    continue;
                }
                groups.push((id, group.get("title").and_then(Value::as_str)));
            }
        }
        let direction = match args.direction.unwrap_or(FlowDirection::Lr) {
            FlowDirection::Lr => "LR",
            FlowDirection::Td => "TD",
        };
        let mut body = format!("flowchart {direction}\n");
        let mut placed: BTreeSet<&str> = BTreeSet::new();
        for &(group_id, group_title) in &groups {
            let members: Vec<&Node<'_>> = nodes
                .iter()
                .filter(|node| {
                    node.component.attrs.get("group").and_then(Value::as_str) == Some(group_id)
                })
                .collect();
            if members.is_empty() {
                continue;
            }
            let subgraph_id = mermaid_id(group_id, &mut used);
            let label = group_title.unwrap_or(group_id);
            let _ = writeln!(
                body,
                "  subgraph {subgraph_id}[\"{}\"]",
                super::mermaid_text(label)
            );
            for node in members {
                placed.insert(node.local);
                let label = node_label(node.local, node.component.title.as_deref());
                let _ = writeln!(body, "    {}[\"{}\"]", node.id, super::mermaid_text(&label));
            }
            body.push_str("  end\n");
        }
        for node in &nodes {
            if placed.contains(node.local) {
                continue;
            }
            let label = node_label(node.local, node.component.title.as_deref());
            let _ = writeln!(body, "  {}[\"{}\"]", node.id, super::mermaid_text(&label));
        }

        let mut edges: Vec<String> = Vec::new();
        let buses = board_children(model, board_id, KIND_BUS);
        let mut bus_nets: BTreeSet<&str> = BTreeSet::new();
        for bus in &buses {
            if let Some(map) = bus.attrs.get("nets").and_then(Value::as_object) {
                for value in map.values() {
                    if let Some(net_id) = value.as_str() {
                        bus_nets.insert(net_id);
                    }
                }
            }
        }
        for bus in &buses {
            if !super::in_variant(bus, variant) {
                continue;
            }
            let bus_local = local_id(board_id, &bus.id);
            let Some(controller) = bus.attrs.get("controller").and_then(Value::as_str) else {
                continue;
            };
            let Some(source) = node_ids.get(controller) else {
                continue;
            };
            let Some(devices) = bus.attrs.get("devices").and_then(Value::as_array) else {
                continue;
            };
            for device in devices {
                let Some(reference) = device.get("ref").and_then(Value::as_str) else {
                    continue;
                };
                let Some(target) = node_ids.get(reference) else {
                    continue;
                };
                if source == target {
                    continue;
                }
                edges.push(format!(
                    "  {source} -->|{}| {target}",
                    edge_label(bus_local)
                ));
            }
        }
        if args.nets.unwrap_or(true) {
            for net in board_children(model, board_id, KIND_NET) {
                if !super::in_variant(net, variant) {
                    continue;
                }
                let net_local = local_id(board_id, &net.id);
                if bus_nets.contains(net_local) {
                    continue;
                }
                if matchers.iter().any(|matcher| matcher.is_match(net_local)) {
                    continue;
                }
                let Some(pins) = net.attrs.get("pins").and_then(Value::as_array) else {
                    continue;
                };
                let mut seen: BTreeSet<&str> = BTreeSet::new();
                let mut visible: Vec<&str> = Vec::new();
                for pin in pins {
                    let Some(reference) = pin
                        .as_str()
                        .and_then(|pin| pin.split_once('.').map(|(reference, _)| reference))
                    else {
                        continue;
                    };
                    let Some(node) = node_ids.get(reference) else {
                        continue;
                    };
                    let node = node.as_str();
                    if seen.insert(node) {
                        visible.push(node);
                    }
                }
                let Some((&source, rest)) = visible.split_first() else {
                    continue;
                };
                if rest.is_empty() {
                    continue;
                }
                for &target in rest {
                    edges.push(format!(
                        "  {source} -->|{}| {target}",
                        edge_label(net_local)
                    ));
                }
            }
        }
        for edge in edges {
            body.push_str(&edge);
            body.push('\n');
        }
        fence(out, Diagram::Mermaid, args.title.as_deref(), &body);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{Ws, first_code, view};
    use puzzle_diag::codes;

    const HARDWARE: &str = "\
format: puzzle-hardware/v1
devices:
  - id: mcu
    title: MCU
    kind: mcu
    pins:
      - {name: IO0, number: \"1\", capabilities: [input, output, interrupt]}
      - {name: IO1, number: \"2\", capabilities: [input, output, interrupt]}
      - {name: IO2, number: \"3\", capabilities: [input, output, open-drain]}
      - {name: IO3, number: \"4\", capabilities: [input]}
  - id: sensor
    title: Sensor
    kind: ic
    pins:
      - {name: SDA, number: \"A1\", capabilities: [input, output, open-drain]}
      - {name: INT, number: \"A2\", capabilities: [output, open-drain]}
boards:
  - id: main
    title: Main board
    groups:
      - {id: control, title: Control}
      - {id: sensing, title: Sensing}
    components:
      - {ref: U1, device: mcu, title: Main MCU, group: control}
      - {ref: U2, device: sensor, title: Temperature sensor, group: sensing}
    nets:
      - {id: BUS_SDA, title: I2C data, pins: [U1.IO2, U2.SDA], active: high}
      - {id: ALERT, title: Alert, pins: [U2.INT, U1.IO1], active: low}
    buses:
      - id: i2c0
        protocol: i2c
        frequency-hz: 400000
        controller: U1
        nets: {sda: BUS_SDA}
        devices: [{ref: U2, address: \"0x44\"}]
    io:
      - {pin: U1.IO0, direction: in, pull: up, function: Boot mode}
      - {pin: U1.IO1, direction: in, interrupt: falling, function: Alert}
      - {pin: U1.IO2, direction: inout, drive: open-drain, function: I2C data}
      - {pin: U2.SDA, direction: inout, drive: open-drain, function: I2C data}
      - {pin: U2.INT, direction: out, drive: open-drain, active: low, function: Alert output, note: Open drain}
  - id: bare
    title: Bare board
";

    fn model() -> crate::Model {
        Ws::new(&["hardware.yaml"])
            .file("model/hardware.yaml", HARDWARE)
            .model()
    }

    #[test]
    fn io_map_writes_the_default_columns() {
        let out = view(&model(), "view: io-map\nboard: main\ncomponent: U1\n").unwrap();
        assert_eq!(
            out,
            "\
| ピン | 端子名 | ネット | 方向 | 有効 | 機能 | 接続先 |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | IO0 | - | in | - | Boot mode | - |
| 2 | IO1 | ALERT | in | - | Alert | U2.INT |
| 3 | IO2 | BUS_SDA | inout | - | I2C data | U2.SDA |
"
        );
    }

    #[test]
    fn io_map_honours_only_connected_and_columns() {
        let out = view(
            &model(),
            "\
view: io-map
board: main
component: U1
only-connected: false
columns: [name, drive, pull, initial, interrupt, note]
",
        )
        .unwrap();
        assert_eq!(
            out,
            "\
| 端子名 | 出力形式 | プル | 初期値 | 割り込み | 備考 |
| --- | --- | --- | --- | --- | --- |
| IO0 | - | up | - | - | - |
| IO1 | - | - | - | falling | - |
| IO2 | open-drain | - | - | - | - |
| IO3 | - | - | - | - | - |
"
        );
    }

    #[test]
    fn connector_writes_its_default_columns() {
        let out = view(&model(), "view: connector\nboard: main\ncomponent: U2\n").unwrap();
        assert_eq!(
            out,
            "\
| ピン | 端子名 | ネット | 接続先 | 備考 |
| --- | --- | --- | --- | --- |
| A1 | SDA | BUS_SDA | U1.IO2 | - |
| A2 | INT | ALERT | U1.IO1 | Open drain |
"
        );
    }

    #[test]
    fn nets_writes_the_default_columns() {
        let out = view(&model(), "view: nets\nboard: main\n").unwrap();
        assert_eq!(
            out,
            "\
| ネット | 端子 | 有効 | 説明 |
| --- | --- | --- | --- |
| BUS_SDA | U1.IO2、U2.SDA | high | I2C data |
| ALERT | U2.INT、U1.IO1 | low | Alert |
"
        );
    }

    #[test]
    fn bus_map_writes_the_default_columns() {
        let out = view(&model(), "view: bus-map\nboard: main\n").unwrap();
        assert_eq!(
            out,
            "\
| バス | 方式 | 速度 | 部品 | 名前 | アドレス |
| --- | --- | --- | --- | --- | --- |
| i2c0 | i2c | 400 kHz | U2 | Temperature sensor | 0x44 |
"
        );
    }

    #[test]
    fn block_diagram_groups_components_and_draws_edges() {
        let out = view(
            &model(),
            "view: block-diagram\nboard: main\ntitle: Ignored\n",
        )
        .unwrap();
        assert_eq!(
            out,
            "\
```mermaid
flowchart LR
  subgraph control[\"Control\"]
    U1[\"U1: Main MCU\"]
  end
  subgraph sensing[\"Sensing\"]
    U2[\"U2: Temperature sensor\"]
  end
  U1 -->|i2c0| U2
  U2 -->|ALERT| U1
```
"
        );
    }

    #[test]
    fn block_diagram_direction_nets_and_exclude_nets() {
        let model = model();
        let without_nets = view(
            &model,
            "view: block-diagram\nboard: main\ndirection: TD\nnets: false\n",
        )
        .unwrap();
        assert_eq!(
            without_nets,
            "\
```mermaid
flowchart TD
  subgraph control[\"Control\"]
    U1[\"U1: Main MCU\"]
  end
  subgraph sensing[\"Sensing\"]
    U2[\"U2: Temperature sensor\"]
  end
  U1 -->|i2c0| U2
```
"
        );
        let excluded = view(
            &model,
            "view: block-diagram\nboard: main\nexclude-nets: [ALERT]\n",
        )
        .unwrap();
        assert_eq!(
            excluded,
            "\
```mermaid
flowchart LR
  subgraph control[\"Control\"]
    U1[\"U1: Main MCU\"]
  end
  subgraph sensing[\"Sensing\"]
    U2[\"U2: Temperature sensor\"]
  end
  U1 -->|i2c0| U2
```
"
        );
    }

    #[test]
    fn errors_name_targets_columns_and_empty_selections() {
        let model = model();
        assert_eq!(
            first_code(view(&model, "view: io-map\nboard: nope\ncomponent: U1\n")),
            codes::E_MODEL_VIEW_TARGET
        );
        assert_eq!(
            first_code(view(
                &model,
                "view: io-map\nboard: main\ncomponent: U1\ncolumns: [id]\n"
            )),
            codes::E_MODEL_VIEW
        );
        assert_eq!(
            first_code(view(&model, "view: nets\nboard: bare\n")),
            codes::E_MODEL_VIEW_EMPTY
        );
        assert_eq!(
            first_code(view(&model, "view: nets\nboard: main\nvariant: lite\n")),
            codes::E_MODEL_VIEW_TARGET
        );
        assert_eq!(
            first_code(view(&model, "view: bus-map\nboard: main\nbus: spi9\n")),
            codes::E_MODEL_VIEW_EMPTY
        );
        assert_eq!(
            first_code(view(
                &model,
                "view: connector\nboard: main\ncomponent: U1\ncolour: red\n"
            )),
            codes::E_MODEL_VIEW
        );
        assert_eq!(
            first_code(view(
                &model,
                "view: block-diagram\nboard: main\nexclude-nets: [\n"
            )),
            codes::E_MODEL_VIEW
        );
    }

    #[test]
    fn block_diagram_escapes_brackets_in_node_labels() {
        let body = "\
format: puzzle-hardware/v1
devices:
  - id: mcu
    title: MCU
    kind: mcu
boards:
  - id: main
    components:
      - {ref: U1, device: mcu, title: \"MCU [rev]\"}
";
        let model = Ws::new(&["hardware.yaml"])
            .file("model/hardware.yaml", body)
            .model();
        let out = view(&model, "view: block-diagram\nboard: main\n").unwrap();
        assert_eq!(
            out,
            "\
```mermaid
flowchart LR
  U1[\"U1: MCU [rev&#93;\"]
```
"
        );
    }

    #[test]
    fn block_diagram_uses_the_first_visible_net_pin() {
        let body = "\
format: puzzle-hardware/v1
devices:
  - id: part
    title: Part
    kind: ic
    pins:
      - {name: IO0, number: \"1\"}
      - {name: IO1, number: \"2\"}
      - {name: IN, number: \"3\"}
      - {name: OUT, number: \"4\"}
      - {name: NC, number: \"5\"}
boards:
  - id: main
    components:
      - {ref: U1, device: part, title: Hidden, variants: [std]}
      - {ref: U2, device: part, title: Sensor}
      - {ref: U3, device: part, title: Alert}
    nets:
      - {id: N1, pins: [U1.IO0, U2.IN, U3.OUT]}
      - {id: N2, pins: [U1.IO1, U2.NC]}
";
        let model = Ws::new(&["hardware.yaml"])
            .variants(&["std", "lite"])
            .file("model/hardware.yaml", body)
            .model();
        let out = view(&model, "view: block-diagram\nboard: main\nvariant: lite\n").unwrap();
        assert_eq!(
            out,
            "\
```mermaid
flowchart LR
  U2[\"U2: Sensor\"]
  U3[\"U3: Alert\"]
  U2 -->|N1| U3
```
"
        );
    }
}
