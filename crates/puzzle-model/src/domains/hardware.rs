//! `puzzle-hardware/v1` (spec section 8): devices with their pins, and boards
//! with components, nets, buses and I/O settings.

use std::collections::{BTreeMap, BTreeSet};

use puzzle_diag::codes;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{CheckCx, Domain, Draft, Links, LoadCx, format_is};
use crate::docs::DocIndex;
use crate::model::{Element, Model};
use crate::source::SourceFile;

pub(crate) const FORMAT: &str = "puzzle-hardware/v1";
pub(crate) const KIND_DEVICE: &str = "hardware.device";
pub(crate) const KIND_PIN: &str = "hardware.pin";
pub(crate) const KIND_BOARD: &str = "hardware.board";
pub(crate) const KIND_COMPONENT: &str = "hardware.component";
pub(crate) const KIND_NET: &str = "hardware.net";
pub(crate) const KIND_BUS: &str = "hardware.bus";

/// A `puzzle-hardware/v1` file.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct HardwareFile {
    /// `puzzle-hardware/v1`.
    #[allow(dead_code, reason = "checked by the schema's const")]
    format: String,
    #[serde(default)]
    devices: Vec<Device>,
    #[serde(default)]
    boards: Vec<Board>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
struct Device {
    id: String,
    #[serde(default)]
    title: Option<String>,
    kind: DeviceKind,
    #[serde(default)]
    pins: Vec<Pin>,
    #[serde(default)]
    variants: Option<Vec<String>>,
    #[serde(default)]
    links: Option<Links>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
struct Pin {
    name: String,
    /// The package pin number or ball (`"6"`, `"A1"`).
    number: String,
    #[serde(default)]
    functions: Vec<String>,
    /// The capabilities the device pin has; omitted means no limit.
    #[serde(default)]
    capabilities: Option<Vec<String>>,
    #[serde(default)]
    strap: Option<String>,
    #[serde(default)]
    variants: Option<Vec<String>>,
    #[serde(default)]
    links: Option<Links>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
struct Board {
    id: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    groups: Vec<Group>,
    #[serde(default)]
    components: Vec<Component>,
    #[serde(default)]
    nets: Vec<Net>,
    #[serde(default)]
    buses: Vec<Bus>,
    #[serde(default)]
    io: Vec<IoEntry>,
    #[serde(default)]
    variants: Option<Vec<String>>,
    #[serde(default)]
    links: Option<Links>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
struct Group {
    id: String,
    title: String,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
struct Component {
    #[serde(rename = "ref")]
    reference: String,
    device: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    group: Option<String>,
    #[serde(default)]
    variants: Option<Vec<String>>,
    #[serde(default)]
    links: Option<Links>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
struct Net {
    id: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    pins: Vec<String>,
    #[serde(default)]
    active: Option<Active>,
    #[serde(default)]
    variants: Option<Vec<String>>,
    #[serde(default)]
    links: Option<Links>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
struct Bus {
    id: String,
    #[serde(default)]
    title: Option<String>,
    protocol: Protocol,
    #[serde(default)]
    frequency_hz: Option<u64>,
    controller: String,
    #[serde(default)]
    nets: BTreeMap<String, String>,
    #[serde(default)]
    devices: Vec<BusDevice>,
    #[serde(default)]
    variants: Option<Vec<String>>,
    #[serde(default)]
    links: Option<Links>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
struct BusDevice {
    #[serde(rename = "ref")]
    reference: String,
    #[serde(default)]
    address: Option<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
struct IoEntry {
    pin: String,
    direction: Direction,
    #[serde(default)]
    drive: Option<Drive>,
    #[serde(default)]
    pull: Option<Pull>,
    #[serde(default)]
    active: Option<Active>,
    #[serde(default)]
    initial: Option<Initial>,
    #[serde(default)]
    interrupt: Option<Interrupt>,
    #[serde(default)]
    function: Option<String>,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[allow(dead_code, reason = "schema enum")]
enum DeviceKind {
    Mcu,
    Ic,
    Connector,
    Module,
    Passive,
    Other,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[allow(dead_code, reason = "schema enum")]
enum Active {
    High,
    Low,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[allow(dead_code, reason = "schema enum")]
enum Protocol {
    I2c,
    Spi,
    Uart,
    Can,
    Usb,
    Ethernet,
    Other,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[allow(dead_code, reason = "schema enum")]
enum Direction {
    In,
    Out,
    Inout,
    Analog,
    Power,
    Nc,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[allow(dead_code, reason = "schema enum")]
enum Drive {
    PushPull,
    OpenDrain,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[allow(dead_code, reason = "schema enum")]
enum Pull {
    Up,
    Down,
    None,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[allow(dead_code, reason = "schema enum")]
enum Initial {
    High,
    Low,
    HiZ,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[allow(dead_code, reason = "schema enum")]
enum Interrupt {
    Rising,
    Falling,
    Both,
    LevelLow,
    LevelHigh,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Hardware;

impl Domain for Hardware {
    fn name(&self) -> &'static str {
        "hardware"
    }

    fn detects(&self, root: &Value) -> bool {
        format_is(root, FORMAT)
    }

    fn schema(&self) -> Value {
        crate::schema::file_schema::<HardwareFile>(FORMAT, "Puzzle hardware (puzzle-hardware/v1)")
    }

    fn load(&self, file: &SourceFile, cx: &mut LoadCx) {
        let doc: HardwareFile = match file.parse() {
            Ok(doc) => doc,
            Err(diagnostic) => return cx.push(diagnostic),
        };
        for (device_index, device) in doc.devices.iter().enumerate() {
            let device_ptr = format!("/devices/{device_index}");
            cx.add(
                file,
                Draft::new(&device_ptr, &device.id, KIND_DEVICE)
                    .title(device.title.clone())
                    .attrs(file.attrs(&device_ptr, &["id", "variants", "links"]))
                    .variants(device.variants.clone())
                    .links(device.links.as_ref()),
            );
            for (pin_index, pin) in device.pins.iter().enumerate() {
                let pin_ptr = format!("{device_ptr}/pins/{pin_index}");
                cx.add(
                    file,
                    Draft::new(&pin_ptr, format!("{}.{}", device.id, pin.name), KIND_PIN)
                        .attrs(file.attrs(&pin_ptr, &["variants", "links"]))
                        .variants(pin.variants.clone())
                        .links(pin.links.as_ref()),
                );
            }
        }
        for (board_index, board) in doc.boards.iter().enumerate() {
            let board_ptr = format!("/boards/{board_index}");
            cx.add(
                file,
                Draft::new(&board_ptr, &board.id, KIND_BOARD)
                    .title(board.title.clone())
                    .attrs(file.attrs(&board_ptr, &["id", "variants", "links", "io"]))
                    .variants(board.variants.clone())
                    .links(board.links.as_ref()),
            );

            let mut io_by_component: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
            for io_index in 0..board.io.len() {
                let io_ptr = format!("{board_ptr}/io/{io_index}");
                let pin = file
                    .get(&io_ptr)
                    .and_then(|entry| entry.get("pin"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let Some((component_ref, _)) = pin.split_once('.') else {
                    cx.error(
                        file,
                        &format!("{io_ptr}/pin"),
                        codes::E_MODEL_REF_UNKNOWN,
                        format!("pin `{pin}` does not name a component pin (`<ref>.<pin>`)"),
                    );
                    continue;
                };
                if !board
                    .components
                    .iter()
                    .any(|component| component.reference == component_ref)
                {
                    cx.error(
                        file,
                        &format!("{io_ptr}/pin"),
                        codes::E_MODEL_REF_UNKNOWN,
                        format!("unknown component `{component_ref}` in pin `{pin}`"),
                    );
                    continue;
                }
                let entry = file.get(&io_ptr).cloned().unwrap_or(Value::Null);
                io_by_component
                    .entry(component_ref)
                    .or_default()
                    .push(entry);
            }

            for (component_index, component) in board.components.iter().enumerate() {
                let component_ptr = format!("{board_ptr}/components/{component_index}");
                let mut attrs = file.attrs(&component_ptr, &["variants", "links"]);
                let io = io_by_component
                    .remove(component.reference.as_str())
                    .unwrap_or_default();
                if let Value::Object(map) = &mut attrs {
                    map.insert("io".to_owned(), Value::Array(io));
                }
                cx.add(
                    file,
                    Draft::new(
                        &component_ptr,
                        format!("{}.{}", board.id, component.reference),
                        KIND_COMPONENT,
                    )
                    .title(component.title.clone())
                    .attrs(attrs)
                    .variants(component.variants.clone())
                    .links(component.links.as_ref()),
                );
            }
            for (net_index, net) in board.nets.iter().enumerate() {
                let net_ptr = format!("{board_ptr}/nets/{net_index}");
                cx.add(
                    file,
                    Draft::new(&net_ptr, format!("{}.{}", board.id, net.id), KIND_NET)
                        .title(net.title.clone())
                        .attrs(file.attrs(&net_ptr, &["id", "variants", "links"]))
                        .variants(net.variants.clone())
                        .links(net.links.as_ref()),
                );
            }
            for (bus_index, bus) in board.buses.iter().enumerate() {
                let bus_ptr = format!("{board_ptr}/buses/{bus_index}");
                cx.add(
                    file,
                    Draft::new(&bus_ptr, format!("{}.{}", board.id, bus.id), KIND_BUS)
                        .title(bus.title.clone())
                        .attrs(file.attrs(&bus_ptr, &["id", "variants", "links"]))
                        .variants(bus.variants.clone())
                        .links(bus.links.as_ref()),
                );
            }
        }
    }

    fn check(&self, model: &Model, _docs: &dyn DocIndex, cx: &mut CheckCx<'_>) {
        for board in model.of_kind(KIND_BOARD) {
            let board_id = board.id.as_str();
            let prefix = format!("{board_id}.");
            let components: Vec<&Element> = model
                .of_kind(KIND_COMPONENT)
                .filter(|element| element.id.starts_with(&prefix))
                .collect();
            let nets: Vec<&Element> = model
                .of_kind(KIND_NET)
                .filter(|element| element.id.starts_with(&prefix))
                .collect();
            let buses: Vec<&Element> = model
                .of_kind(KIND_BUS)
                .filter(|element| element.id.starts_with(&prefix))
                .collect();
            let components_by_ref: BTreeMap<&str, &Element> = components
                .iter()
                .map(|component| (local_id(board_id, &component.id), *component))
                .collect();
            let group_ids: Vec<&str> = board
                .attrs
                .get("groups")
                .and_then(Value::as_array)
                .map_or_else(Vec::new, |groups| {
                    groups
                        .iter()
                        .filter_map(|group| group.get("id").and_then(Value::as_str))
                        .collect()
                });

            for component in &components {
                let device_id = component.attrs.get("device").and_then(Value::as_str);
                if let Some(device_id) = device_id
                    && !device_known(model, component)
                {
                    cx.error(
                        &component.id,
                        "/device",
                        codes::E_MODEL_REF_UNKNOWN,
                        format!("unknown device `{device_id}`"),
                    );
                }
                if let Some(group) = component.attrs.get("group").and_then(Value::as_str)
                    && !group_ids.contains(&group)
                {
                    cx.error(
                        &component.id,
                        "/group",
                        codes::E_MODEL_REF_UNKNOWN,
                        format!("unknown group `{group}` on board `{board_id}`"),
                    );
                }
            }

            let mut net_pins: Vec<(String, String)> = Vec::new();
            for net in &nets {
                let net_local = local_id(board_id, &net.id);
                let Some(pins) = net.attrs.get("pins").and_then(Value::as_array) else {
                    continue;
                };
                for (index, pin) in pins.iter().enumerate() {
                    let Some(pin) = pin.as_str() else {
                        continue;
                    };
                    let pointer = format!("/pins/{index}");
                    let Some((component_ref, pin_name)) = pin.split_once('.') else {
                        cx.error(
                            &net.id,
                            &pointer,
                            codes::E_MODEL_REF_UNKNOWN,
                            format!("pin `{pin}` does not name a component pin (`<ref>.<pin>`)"),
                        );
                        continue;
                    };
                    let Some(component) = components_by_ref.get(component_ref).copied() else {
                        cx.error(
                            &net.id,
                            &pointer,
                            codes::E_MODEL_REF_UNKNOWN,
                            format!("unknown component `{component_ref}` in pin `{pin}`"),
                        );
                        continue;
                    };
                    if !device_known(model, component) {
                        continue;
                    }
                    if pin_element(model, component, pin_name).is_none() {
                        cx.error(
                            &net.id,
                            &pointer,
                            codes::E_MODEL_REF_UNKNOWN,
                            format!("unknown pin `{pin}` on board `{board_id}`"),
                        );
                        continue;
                    }
                    if let Some((_, previous)) =
                        net_pins.iter().find(|(seen, _)| seen.as_str() == pin)
                        && previous.as_str() != net_local
                    {
                        cx.error(
                            &net.id,
                            &pointer,
                            codes::E_MODEL_HW_PIN_NETS,
                            format!("pin `{pin}` is already in net `{previous}`"),
                        );
                    }
                    if !net_pins
                        .iter()
                        .any(|(seen, seen_net)| seen.as_str() == pin && seen_net == net_local)
                    {
                        net_pins.push((pin.to_owned(), net_local.to_owned()));
                    }
                }
            }

            let net_ids: BTreeSet<&str> =
                nets.iter().map(|net| local_id(board_id, &net.id)).collect();
            for bus in &buses {
                let bus_local = local_id(board_id, &bus.id);
                if let Some(controller) = bus.attrs.get("controller").and_then(Value::as_str)
                    && !components_by_ref.contains_key(controller)
                {
                    cx.error(
                        &bus.id,
                        "/controller",
                        codes::E_MODEL_REF_UNKNOWN,
                        format!("unknown component `{controller}` on board `{board_id}`"),
                    );
                }
                let mut addresses: BTreeSet<&str> = BTreeSet::new();
                if let Some(devices) = bus.attrs.get("devices").and_then(Value::as_array) {
                    for (index, device) in devices.iter().enumerate() {
                        if let Some(reference) = device.get("ref").and_then(Value::as_str)
                            && !components_by_ref.contains_key(reference)
                        {
                            cx.error(
                                &bus.id,
                                &format!("/devices/{index}/ref"),
                                codes::E_MODEL_REF_UNKNOWN,
                                format!("unknown component `{reference}` on board `{board_id}`"),
                            );
                        }
                        if let Some(address) = device.get("address").and_then(Value::as_str)
                            && !addresses.insert(address)
                        {
                            cx.error(
                                &bus.id,
                                &format!("/devices/{index}/address"),
                                codes::E_MODEL_HW_ADDRESS,
                                format!(
                                    "bus `{bus_local}` already has a device at address `{address}`"
                                ),
                            );
                        }
                    }
                }
                if let Some(net_map) = bus.attrs.get("nets").and_then(Value::as_object) {
                    for (role, value) in net_map {
                        if let Some(net_id) = value.as_str()
                            && !net_ids.contains(net_id)
                        {
                            let pointer = crate::yaml::child("/nets", role);
                            cx.error(
                                &bus.id,
                                &pointer,
                                codes::E_MODEL_REF_UNKNOWN,
                                format!("unknown net `{net_id}` on board `{board_id}`"),
                            );
                        }
                    }
                }
            }

            for component in &components {
                if !device_known(model, component) {
                    continue;
                }
                let component_local = local_id(board_id, &component.id);
                let Some(entries) = component.attrs.get("io").and_then(Value::as_array) else {
                    continue;
                };
                for (index, entry) in entries.iter().enumerate() {
                    let Some(pin) = entry.get("pin").and_then(Value::as_str) else {
                        continue;
                    };
                    let Some((component_ref, pin_name)) = pin.split_once('.') else {
                        cx.error(
                            &component.id,
                            &format!("/io/{index}/pin"),
                            codes::E_MODEL_REF_UNKNOWN,
                            format!("pin `{pin}` does not name a component pin (`<ref>.<pin>`)"),
                        );
                        continue;
                    };
                    if component_ref != component_local {
                        continue;
                    }
                    let Some(pin_element) = pin_element(model, component, pin_name) else {
                        cx.error(
                            &component.id,
                            &format!("/io/{index}/pin"),
                            codes::E_MODEL_REF_UNKNOWN,
                            format!("unknown pin `{pin}` on board `{board_id}`"),
                        );
                        continue;
                    };
                    let Some(capabilities) = pin_element
                        .attrs
                        .get("capabilities")
                        .and_then(Value::as_array)
                    else {
                        continue;
                    };
                    let allowed: Vec<&str> =
                        capabilities.iter().filter_map(Value::as_str).collect();
                    let direction = entry.get("direction").and_then(Value::as_str);
                    let drive = entry.get("drive").and_then(Value::as_str);
                    let mut required: Vec<&str> = Vec::new();
                    match direction {
                        Some("out" | "inout") => required.push("output"),
                        Some("in") => required.push("input"),
                        Some("analog") => required.push("analog"),
                        _ => {}
                    }
                    if drive == Some("open-drain") {
                        required.push("open-drain");
                    }
                    if entry.get("interrupt").is_some_and(|value| !value.is_null()) {
                        required.push("interrupt");
                    }
                    required.sort_unstable();
                    required.dedup();
                    let missing: Vec<&str> = required
                        .into_iter()
                        .filter(|capability| !allowed.contains(capability))
                        .collect();
                    if !missing.is_empty() {
                        cx.error(
                            &component.id,
                            &format!("/io/{index}"),
                            codes::E_MODEL_HW_CAPABILITY,
                            format!(
                                "pin `{pin}` uses a setting its capabilities do not allow: missing {}",
                                missing.join(", ")
                            ),
                        );
                    }
                }
            }

            let mut io_by_pin: BTreeMap<&str, &Value> = BTreeMap::new();
            for component in &components {
                if let Some(entries) = component.attrs.get("io").and_then(Value::as_array) {
                    for entry in entries {
                        if let Some(pin) = entry.get("pin").and_then(Value::as_str) {
                            io_by_pin.entry(pin).or_insert(entry);
                        }
                    }
                }
            }
            for net in &nets {
                let net_local = local_id(board_id, &net.id);
                let Some(pins) = net.attrs.get("pins").and_then(Value::as_array) else {
                    continue;
                };
                let mut outputs: Vec<(&str, usize)> = Vec::new();
                for (index, pin) in pins.iter().enumerate() {
                    let Some(pin) = pin.as_str() else {
                        continue;
                    };
                    let Some(io) = io_by_pin.get(pin) else {
                        continue;
                    };
                    if io.get("direction").and_then(Value::as_str) == Some("out")
                        && io.get("drive").and_then(Value::as_str) == Some("push-pull")
                    {
                        outputs.push((pin, index));
                    }
                }
                if outputs.len() > 1 {
                    let (first_pin, _) = outputs[0];
                    let (_, conflict_index) = outputs[1];
                    let all: Vec<&str> = outputs.iter().map(|(pin, _)| *pin).collect();
                    let diagnostic = cx
                        .diag(
                            &net.id,
                            &format!("/pins/{conflict_index}"),
                            codes::E_MODEL_HW_DRIVE,
                            format!(
                                "net `{net_local}` has more than one push-pull output: {}",
                                all.join(", ")
                            ),
                        )
                        .with_hint(format!("`{first_pin}` is also a push-pull output"));
                    cx.push(diagnostic);
                }
            }
        }
    }
}

/// The part of an id after its board prefix (`main.U1` → `U1`).
fn local_id<'a>(board_id: &str, id: &'a str) -> &'a str {
    id.strip_prefix(board_id)
        .and_then(|rest| rest.strip_prefix('.'))
        .unwrap_or(id)
}

fn device_known(model: &Model, component: &Element) -> bool {
    component
        .attrs
        .get("device")
        .and_then(Value::as_str)
        .and_then(|id| model.element(id))
        .is_some_and(|device| device.kind == KIND_DEVICE)
}

fn pin_element<'m>(model: &'m Model, component: &Element, pin_name: &str) -> Option<&'m Element> {
    let device_id = component.attrs.get("device").and_then(Value::as_str)?;
    model
        .element(device_id)
        .filter(|device| device.kind == KIND_DEVICE)?;
    let id = format!("{device_id}.{pin_name}");
    model
        .element(&id)
        .filter(|element| element.kind == KIND_PIN)
}

#[cfg(test)]
mod tests {
    use crate::testing::{Ws, codes_and_lines};
    use puzzle_diag::codes;

    fn load(yaml: &str) -> Result<crate::Loaded, puzzle_diag::Diagnostics> {
        Ws::new(&["hardware.yaml"])
            .file("model/hardware.yaml", yaml)
            .load()
    }

    #[test]
    fn elements_are_created_with_ids_and_io_attrs() {
        let loaded = load(
            "\
format: puzzle-hardware/v1
devices:
  - id: mcu
    title: MCU
    kind: mcu
    pins:
      - {name: IO0, number: \"1\"}
boards:
  - id: main
    groups: [{id: g, title: G}]
    components:
      - {ref: U1, device: mcu, group: g}
    nets:
      - {id: N1, pins: [U1.IO0]}
    buses:
      - {id: b0, protocol: i2c, controller: U1}
    io:
      - {pin: U1.IO0, direction: in}
",
        )
        .unwrap();
        let listed: Vec<(&str, &str)> = loaded
            .model
            .elements()
            .iter()
            .map(|element| (element.id.as_str(), element.kind.as_str()))
            .collect();
        assert_eq!(
            listed,
            [
                ("mcu", "hardware.device"),
                ("mcu.IO0", "hardware.pin"),
                ("main", "hardware.board"),
                ("main.U1", "hardware.component"),
                ("main.N1", "hardware.net"),
                ("main.b0", "hardware.bus"),
            ]
        );
        let device = loaded.model.element("mcu").unwrap();
        assert_eq!(device.title.as_deref(), Some("MCU"));
        let pin = loaded.model.element("mcu.IO0").unwrap();
        assert_eq!(pin.attrs["number"], "1");
        let component = loaded.model.element("main.U1").unwrap();
        assert_eq!(component.attrs["io"][0]["pin"], "U1.IO0");
        assert_eq!(component.attrs["io"][0]["direction"], "in");
        let board = loaded.model.element("main").unwrap();
        assert!(board.attrs.get("io").is_none());
    }

    #[test]
    fn unknown_references_are_reported() {
        let errors = load(
            "\
format: puzzle-hardware/v1
devices:
  - id: mcu
    kind: mcu
    pins:
      - {name: IO0, number: \"1\"}
boards:
  - id: main
    groups: [{id: g, title: G}]
    components:
      - {ref: U1, device: nope, group: nope}
",
        )
        .unwrap_err();
        assert_eq!(
            codes_and_lines(&errors),
            [
                (codes::E_MODEL_REF_UNKNOWN, 11),
                (codes::E_MODEL_REF_UNKNOWN, 11),
            ]
        );
    }

    #[test]
    fn a_pin_in_two_nets_is_reported() {
        let errors = load(
            "\
format: puzzle-hardware/v1
devices:
  - id: mcu
    kind: mcu
    pins:
      - {name: IO0, number: \"1\"}
boards:
  - id: main
    components:
      - {ref: U1, device: mcu}
    nets:
      - {id: N1, pins: [U1.IO0]}
      - {id: N2, pins: [U1.IO0]}
",
        )
        .unwrap_err();
        assert_eq!(codes_and_lines(&errors), [(codes::E_MODEL_HW_PIN_NETS, 13)]);
    }

    #[test]
    fn an_io_setting_outside_capabilities_is_reported() {
        let errors = load(
            "\
format: puzzle-hardware/v1
devices:
  - id: mcu
    kind: mcu
    pins:
      - {name: IO0, number: \"1\", capabilities: [input]}
boards:
  - id: main
    components:
      - {ref: U1, device: mcu}
    io:
      - {pin: U1.IO0, direction: out}
",
        )
        .unwrap_err();
        assert_eq!(
            codes_and_lines(&errors),
            [(codes::E_MODEL_HW_CAPABILITY, 10)]
        );
    }

    #[test]
    fn two_push_pull_outputs_on_a_net_are_reported() {
        let errors = load(
            "\
format: puzzle-hardware/v1
devices:
  - id: mcu
    kind: mcu
    pins:
      - {name: IO0, number: \"1\", capabilities: [output]}
      - {name: IO1, number: \"2\", capabilities: [output]}
boards:
  - id: main
    components:
      - {ref: U1, device: mcu}
    nets:
      - {id: N, pins: [U1.IO0, U1.IO1]}
    io:
      - {pin: U1.IO0, direction: out, drive: push-pull}
      - {pin: U1.IO1, direction: out, drive: push-pull}
",
        )
        .unwrap_err();
        assert_eq!(codes_and_lines(&errors), [(codes::E_MODEL_HW_DRIVE, 13)]);
    }

    #[test]
    fn a_repeated_bus_address_is_reported() {
        let errors = load(
            "\
format: puzzle-hardware/v1
devices:
  - id: ic
    kind: ic
boards:
  - id: main
    components:
      - {ref: U1, device: ic}
      - {ref: U2, device: ic}
    buses:
      - {id: i2c0, protocol: i2c, controller: U1, devices: [{ref: U1, address: \"0x20\"}, {ref: U2, address: \"0x20\"}]}
",
        )
        .unwrap_err();
        assert_eq!(codes_and_lines(&errors), [(codes::E_MODEL_HW_ADDRESS, 11)]);
    }
}
