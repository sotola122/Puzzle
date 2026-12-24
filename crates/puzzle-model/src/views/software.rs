//! The software views (spec section 9): `components`, `component-diagram`,
//! `interfaces`, `tasks`, `state-diagram`, `state-table`.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use puzzle_diag::Diagnostics;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{Cell, ColumnSpec, Diagram, Out, Row, View, column, fence, nonempty, table};
use crate::domains::software::{
    KIND_COMPONENT, KIND_INTERFACE, KIND_STATE, KIND_STATE_MACHINE, KIND_TASK,
};
use crate::model::{Element, Model, Rel};

pub(crate) static VIEWS: &[&dyn View] = &[
    &ComponentsView,
    &ComponentDiagramView,
    &InterfacesView,
    &TasksView,
    &StateDiagramView,
    &StateTableView,
];

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct TableArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// Only elements that apply to this variant.
    #[serde(default)]
    variant: Option<String>,
    /// The columns; the view's own order when omitted.
    #[serde(default)]
    columns: Option<Vec<ColumnSpec>>,
    /// `pdf-table` directives written before the table.
    #[serde(default)]
    table: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct ComponentDiagramArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// Only components that apply to this variant.
    #[serde(default)]
    variant: Option<String>,
    /// The caption; Mermaid diagrams have no caption.
    #[serde(default)]
    title: Option<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct StateDiagramArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// The state machine id.
    machine: String,
    /// Only states and transitions that apply to this variant.
    #[serde(default)]
    variant: Option<String>,
    /// The caption; Mermaid diagrams have no caption.
    #[serde(default)]
    title: Option<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct StateTableArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// The state machine id.
    machine: String,
    /// Only transitions between states that apply to this variant.
    #[serde(default)]
    variant: Option<String>,
    /// The columns; `[from, event, guard, action, to]` when omitted.
    #[serde(default)]
    columns: Option<Vec<ColumnSpec>>,
    /// `pdf-table` directives written before the table.
    #[serde(default)]
    table: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
struct ComponentsView;

impl View for ComponentsView {
    fn name(&self) -> &'static str {
        "components"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<TableArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: TableArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let rows: Vec<&Element> = model
            .of_kind(KIND_COMPONENT)
            .filter(|element| super::in_variant(element, args.variant.as_deref()))
            .collect();
        let columns = [
            column("id", "ID", |e: &&Element| Cell::Text(e.id.clone())),
            column("title", "名前", |e: &&Element| {
                Cell::text(e.title.as_deref())
            }),
            column("layer", "層", |e: &&Element| Cell::attr(e, "layer")),
            column("depends-on", "依存", |e: &&Element| {
                Cell::List(links_of(e, Rel::DependsOn))
            }),
            column("description", "説明", |e: &&Element| {
                Cell::attr(e, "description")
            }),
        ];
        table(
            out,
            &columns,
            args.columns.as_deref(),
            &["id", "title", "layer", "depends-on", "description"],
            &rows,
            &args.table,
        )
    }
}

#[derive(Debug, Clone, Copy)]
struct ComponentDiagramView;

impl View for ComponentDiagramView {
    fn name(&self) -> &'static str {
        "component-diagram"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<ComponentDiagramArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: ComponentDiagramArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let components: Vec<&Element> = model
            .of_kind(KIND_COMPONENT)
            .filter(|element| super::in_variant(element, args.variant.as_deref()))
            .collect();
        nonempty(&components)?;

        let mut used = HashSet::new();
        let mut node_ids: HashMap<String, String> = HashMap::new();
        for component in &components {
            let id = unique_mermaid_id(&component.id, "c", &mut used);
            node_ids.insert(component.id.clone(), id);
        }

        let mut layers: Vec<(String, Vec<usize>)> = Vec::new();
        let mut ungrouped: Vec<usize> = Vec::new();
        for (index, component) in components.iter().enumerate() {
            match component.attrs.get("layer").and_then(Value::as_str) {
                Some(layer) if !layer.is_empty() => {
                    if let Some(position) = layers.iter().position(|(name, _)| name == layer) {
                        layers[position].1.push(index);
                    } else {
                        layers.push((layer.to_owned(), vec![index]));
                    }
                }
                _ => ungrouped.push(index),
            }
        }
        let mut layer_ids: Vec<String> = Vec::with_capacity(layers.len());
        for (layer, _) in &layers {
            layer_ids.push(unique_mermaid_id(layer, "layer", &mut used));
        }

        let mut body = String::from("flowchart LR\n");
        for (position, (layer, indices)) in layers.iter().enumerate() {
            let layer_id = &layer_ids[position];
            let _ = writeln!(body, "  subgraph {layer_id} [{}]", mermaid_label(layer));
            for &index in indices {
                let component = components[index];
                let node_id = &node_ids[&component.id];
                let label = component.title.as_deref().unwrap_or(component.id.as_str());
                let _ = writeln!(body, "    {node_id}[{}]", node_label(label));
            }
            body.push_str("  end\n");
        }
        for &index in &ungrouped {
            let component = components[index];
            let node_id = &node_ids[&component.id];
            let label = component.title.as_deref().unwrap_or(component.id.as_str());
            let _ = writeln!(body, "  {node_id}[{}]", node_label(label));
        }

        let mut seen_edges: HashSet<(String, String)> = HashSet::new();
        for component in &components {
            let from_id = &node_ids[&component.id];
            for link in &component.links {
                if link.rel != Rel::DependsOn {
                    continue;
                }
                let Some(to_id) = node_ids.get(&link.to) else {
                    continue;
                };
                if seen_edges.insert((from_id.clone(), to_id.clone())) {
                    let _ = writeln!(body, "  {from_id} --> {to_id}");
                }
            }
        }
        fence(out, Diagram::Mermaid, args.title.as_deref(), &body);
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct InterfacesView;

impl View for InterfacesView {
    fn name(&self) -> &'static str {
        "interfaces"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<TableArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: TableArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let rows: Vec<&Element> = model
            .of_kind(KIND_INTERFACE)
            .filter(|element| super::in_variant(element, args.variant.as_deref()))
            .collect();
        let columns = [
            column("id", "ID", |e: &&Element| Cell::Text(e.id.clone())),
            column("title", "名前", |e: &&Element| {
                Cell::text(e.title.as_deref())
            }),
            column("kind", "種類", |e: &&Element| Cell::attr(e, "kind")),
            column("provider", "提供元", |e: &&Element| {
                Cell::attr(e, "provider")
            }),
        ];
        table(
            out,
            &columns,
            args.columns.as_deref(),
            &["id", "title", "kind", "provider"],
            &rows,
            &args.table,
        )
    }
}

#[derive(Debug, Clone, Copy)]
struct TasksView;

impl View for TasksView {
    fn name(&self) -> &'static str {
        "tasks"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<TableArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: TableArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let rows: Vec<&Element> = model
            .of_kind(KIND_TASK)
            .filter(|element| super::in_variant(element, args.variant.as_deref()))
            .collect();
        let columns = [
            column("id", "ID", |e: &&Element| Cell::Text(e.id.clone())),
            column("title", "タスク", |e: &&Element| {
                Cell::text(e.title.as_deref())
            }),
            column("component", "部品", |e: &&Element| {
                Cell::attr(e, "component")
            }),
            column("priority", "優先度", |e: &&Element| {
                Cell::attr(e, "priority")
            }),
            column("stack-bytes", "スタック", |e: &&Element| {
                Cell::attr(e, "stack-bytes")
            }),
            column("core", "コア", |e: &&Element| Cell::attr(e, "core")),
            column("period-ms", "周期", |e: &&Element| {
                Cell::attr(e, "period-ms")
            }),
            column("trigger", "起動条件", |e: &&Element| {
                Cell::attr(e, "trigger")
            }),
        ];
        table(
            out,
            &columns,
            args.columns.as_deref(),
            &[
                "id",
                "title",
                "component",
                "priority",
                "stack-bytes",
                "core",
                "period-ms",
                "trigger",
            ],
            &rows,
            &args.table,
        )
    }
}

#[derive(Debug, Clone, Copy)]
struct StateDiagramView;

impl View for StateDiagramView {
    fn name(&self) -> &'static str {
        "state-diagram"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<StateDiagramArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: StateDiagramArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let machine = super::target(model, &args.machine, KIND_STATE_MACHINE)?;
        out.about(machine);
        let data = machine_data(model, machine, args.variant.as_deref());
        let visible: Vec<&StateInfo> = data.states.iter().filter(|state| state.applies).collect();
        nonempty(&visible)?;

        let mut used = HashSet::new();
        let mut ids: HashMap<String, String> = HashMap::new();
        for state in &visible {
            let id = unique_mermaid_id(&state.local_id, "s", &mut used);
            ids.insert(state.local_id.clone(), id);
        }

        let mut body = String::from("stateDiagram-v2\n");
        for state in &visible {
            let id = &ids[&state.local_id];
            let label = state.title.as_deref().unwrap_or(state.local_id.as_str());
            let _ = writeln!(body, "  {id} : {}", mermaid_label(label));
        }
        if let Some(initial) = data.initial.as_deref()
            && let Some(initial_id) = ids.get(initial)
        {
            let _ = writeln!(body, "  [*] --> {initial_id}");
        }
        for transition in &data.transitions {
            let (Some(from), Some(to)) = (
                ids.get(transition.from.as_str()),
                ids.get(transition.to.as_str()),
            ) else {
                continue;
            };
            let mut label = transition.event.clone();
            if let Some(guard) = transition.guard.as_deref()
                && !guard.is_empty()
            {
                let _ = write!(label, " [{guard}]");
            }
            if let Some(action) = transition.action.as_deref()
                && !action.is_empty()
            {
                let _ = write!(label, " / {action}");
            }
            if label.trim().is_empty() {
                let _ = writeln!(body, "  {from} --> {to}");
            } else {
                let _ = writeln!(body, "  {from} --> {to} : {}", mermaid_label(&label));
            }
        }
        fence(out, Diagram::Mermaid, args.title.as_deref(), &body);
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct StateTableView;

impl View for StateTableView {
    fn name(&self) -> &'static str {
        "state-table"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<StateTableArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: StateTableArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let machine = super::target(model, &args.machine, KIND_STATE_MACHINE)?;
        out.about(machine);
        let data = machine_data(model, machine, args.variant.as_deref());
        let included: HashSet<String> = data
            .states
            .iter()
            .filter(|state| state.applies)
            .map(|state| state.local_id.clone())
            .collect();
        let rows: Vec<StateRow> = data
            .transitions
            .iter()
            .filter(|transition| {
                included.contains(&transition.from) && included.contains(&transition.to)
            })
            .map(|transition| StateRow {
                from: transition.from.clone(),
                event: transition.event.clone(),
                guard: transition.guard.clone(),
                action: transition.action.clone(),
                to: transition.to.clone(),
            })
            .collect();
        let columns = [
            column("from", "遷移元", |r: &StateRow| {
                Cell::text(Some(r.from.as_str()))
            }),
            column("event", "イベント", |r: &StateRow| {
                Cell::text(Some(r.event.as_str()))
            }),
            column("guard", "条件", |r: &StateRow| {
                Cell::text(r.guard.as_deref())
            }),
            column("action", "動作", |r: &StateRow| {
                Cell::text(r.action.as_deref())
            }),
            column("to", "遷移先", |r: &StateRow| {
                Cell::text(Some(r.to.as_str()))
            }),
        ];
        table(
            out,
            &columns,
            args.columns.as_deref(),
            &["from", "event", "guard", "action", "to"],
            &rows,
            &args.table,
        )
    }
}

#[derive(Debug)]
struct StateInfo {
    local_id: String,
    title: Option<String>,
    applies: bool,
}

#[derive(Debug)]
struct TransitionInfo {
    from: String,
    to: String,
    event: String,
    guard: Option<String>,
    action: Option<String>,
}

#[derive(Debug)]
struct MachineData {
    states: Vec<StateInfo>,
    transitions: Vec<TransitionInfo>,
    initial: Option<String>,
}

#[derive(Debug)]
struct StateRow {
    from: String,
    event: String,
    guard: Option<String>,
    action: Option<String>,
    to: String,
}

impl Row for StateRow {}

fn machine_data(model: &Model, machine: &Element, variant: Option<&str>) -> MachineData {
    let states = machine
        .attrs
        .get("states")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let mut state_infos = Vec::new();
    for state in states {
        let Some(local_id) = state.get("id").and_then(Value::as_str) else {
            continue;
        };
        let full_id = format!("{}.{local_id}", machine.id);
        let applies = match model.element(&full_id) {
            Some(element) if element.kind == KIND_STATE => super::in_variant(element, variant),
            _ => true,
        };
        state_infos.push(StateInfo {
            local_id: local_id.to_owned(),
            title: state
                .get("title")
                .and_then(Value::as_str)
                .map(str::to_owned),
            applies,
        });
    }
    let transitions = machine
        .attrs
        .get("transitions")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let mut transition_infos = Vec::new();
    for transition in transitions {
        let Some(from) = transition.get("from").and_then(Value::as_str) else {
            continue;
        };
        let Some(to) = transition.get("to").and_then(Value::as_str) else {
            continue;
        };
        transition_infos.push(TransitionInfo {
            from: from.to_owned(),
            to: to.to_owned(),
            event: transition
                .get("event")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            guard: transition
                .get("guard")
                .and_then(Value::as_str)
                .map(str::to_owned),
            action: transition
                .get("action")
                .and_then(Value::as_str)
                .map(str::to_owned),
        });
    }
    MachineData {
        states: state_infos,
        transitions: transition_infos,
        initial: machine
            .attrs
            .get("initial")
            .and_then(Value::as_str)
            .map(str::to_owned),
    }
}

fn links_of(element: &Element, rel: Rel) -> Vec<String> {
    element
        .links
        .iter()
        .filter(|link| link.rel == rel)
        .map(|link| link.to.clone())
        .collect()
}

fn unique_mermaid_id(base: &str, fallback: &str, used: &mut HashSet<String>) -> String {
    let mut id: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if id.is_empty() {
        id.push_str(fallback);
    }
    let mut candidate = id.clone();
    let mut suffix = 2;
    while used.contains(&candidate) {
        candidate = format!("{id}_{suffix}");
        suffix += 1;
    }
    used.insert(candidate.clone());
    candidate
}

fn mermaid_label(text: &str) -> String {
    super::mermaid_text(text)
}

/// Inside `id[label]`, the node parser stops at the first `]`, so it is encoded.
fn node_label(text: &str) -> String {
    mermaid_label(text).replace(']', "&#93;")
}

#[cfg(test)]
mod tests {
    use crate::testing::{Ws, first_code, view};
    use puzzle_diag::codes;

    const SOFTWARE: &str = "\
format: puzzle-software/v1
components:
  - id: app
    title: Application
    layer: application
    description: Runs the loop.
    depends-on: [comm.uart]
  - id: comm.uart
    title: UART driver
    layer: driver
interfaces:
  - id: app.queue
    title: Event queue
    kind: queue
    provider: app
tasks:
  - id: app-task
    title: Main task
    component: app
    priority: 5
    stack-bytes: 4096
    core: any
    trigger: Boot done
  - id: uart-task
    title: UART task
    component: comm.uart
    priority: 3
    stack-bytes: 2048
    core: 1
    period-ms: 20
state-machines:
  - id: mode
    title: Mode
    component: comm.uart
    initial: idle
    states:
      - {id: idle, title: Idle}
      - {id: run, title: Running}
      - {id: fault, title: Fault}
    transitions:
      - {from: idle, to: run, event: start}
      - {from: run, to: fault, event: error, guard: fatal, action: stop}
      - {from: fault, to: idle, event: reset}
";

    fn model() -> crate::Model {
        Ws::new(&["software.yaml"])
            .file("model/software.yaml", SOFTWARE)
            .model()
    }

    #[test]
    fn components_table() {
        let out = view(&model(), "view: components\n").unwrap();
        assert_eq!(
            out,
            "\
| ID | 名前 | 層 | 依存 | 説明 |
| --- | --- | --- | --- | --- |
| app | Application | application | comm.uart | Runs the loop. |
| comm.uart | UART driver | driver | - | - |
"
        );
    }

    #[test]
    fn component_diagram() {
        let out = view(&model(), "view: component-diagram\n").unwrap();
        assert_eq!(
            out,
            "\
```mermaid
flowchart LR
  subgraph application [application]
    app[Application]
  end
  subgraph driver [driver]
    comm_uart[UART driver]
  end
  app --> comm_uart
```
"
        );
    }

    #[test]
    fn interfaces_table() {
        let out = view(&model(), "view: interfaces\n").unwrap();
        assert_eq!(
            out,
            "\
| ID | 名前 | 種類 | 提供元 |
| --- | --- | --- | --- |
| app.queue | Event queue | queue | app |
"
        );
    }

    #[test]
    fn tasks_table() {
        let out = view(&model(), "view: tasks\n").unwrap();
        assert_eq!(
            out,
            "\
| ID | タスク | 部品 | 優先度 | スタック | コア | 周期 | 起動条件 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| app-task | Main task | app | 5 | 4096 | any | - | Boot done |
| uart-task | UART task | comm.uart | 3 | 2048 | 1 | 20 | - |
"
        );
    }

    #[test]
    fn machine_diagram() {
        let out = view(&model(), "view: state-diagram\nmachine: mode\n").unwrap();
        assert_eq!(
            out,
            "\
```mermaid
stateDiagram-v2
  idle : Idle
  run : Running
  fault : Fault
  [*] --> idle
  idle --> run : start
  run --> fault : error [fatal] / stop
  fault --> idle : reset
```
"
        );
    }

    #[test]
    fn state_table() {
        let out = view(&model(), "view: state-table\nmachine: mode\n").unwrap();
        assert_eq!(
            out,
            "\
| 遷移元 | イベント | 条件 | 動作 | 遷移先 |
| --- | --- | --- | --- | --- |
| idle | start | - | - | run |
| run | error | fatal | stop | fault |
| fault | reset | - | - | idle |
"
        );
    }

    #[test]
    fn errors() {
        let model = model();
        assert_eq!(
            first_code(view(&model, "view: state-diagram\n")),
            codes::E_MODEL_VIEW
        );
        assert_eq!(
            first_code(view(&model, "view: state-table\nmachine: nope\n")),
            codes::E_MODEL_VIEW_TARGET
        );
        assert_eq!(
            first_code(view(
                &model,
                "view: state-table\nmachine: mode\ncolumns: [from, colour]\n"
            )),
            codes::E_MODEL_VIEW
        );
        assert_eq!(
            first_code(view(&model, "view: components\nvariant: lite\n")),
            codes::E_MODEL_VIEW_TARGET
        );
    }

    #[test]
    fn state_diagram_omits_a_blank_transition_label() {
        let body = "\
format: puzzle-software/v1
state-machines:
  - id: mode
    initial: idle
    states:
      - {id: idle, title: Idle}
      - {id: run, title: Run}
      - {id: fault, title: Fault}
    transitions:
      - {from: idle, to: run, event: \"\"}
      - {from: run, to: fault, event: \"   \"}
      - {from: fault, to: idle, event: go}
";
        let model = Ws::new(&["software.yaml"])
            .file("model/software.yaml", body)
            .model();
        let out = view(&model, "view: state-diagram\nmachine: mode\n").unwrap();
        assert_eq!(
            out,
            "\
```mermaid
stateDiagram-v2
  idle : Idle
  run : Run
  fault : Fault
  [*] --> idle
  idle --> run
  run --> fault
  fault --> idle : go
```
"
        );
    }
}
