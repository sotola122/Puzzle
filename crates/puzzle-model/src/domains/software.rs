//! `puzzle-software/v1` (spec section 9): components, interfaces, tasks and
//! state machines.

use std::collections::{HashMap, HashSet};

use puzzle_diag::codes;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{CheckCx, Domain, Draft, Links, LoadCx, format_is};
use crate::docs::DocIndex;
use crate::model::{Element, Model, Rel};
use crate::source::SourceFile;

pub(crate) const FORMAT: &str = "puzzle-software/v1";
pub(crate) const KIND_COMPONENT: &str = "software.component";
pub(crate) const KIND_INTERFACE: &str = "software.interface";
pub(crate) const KIND_TASK: &str = "software.task";
pub(crate) const KIND_STATE_MACHINE: &str = "software.state-machine";
pub(crate) const KIND_STATE: &str = "software.state";

/// A `puzzle-software/v1` file.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct SoftwareFile {
    /// `puzzle-software/v1`.
    #[allow(dead_code, reason = "checked by the schema's const")]
    format: String,
    #[serde(default)]
    components: Vec<Component>,
    #[serde(default)]
    interfaces: Vec<Interface>,
    #[serde(default)]
    tasks: Vec<Task>,
    #[serde(default)]
    state_machines: Vec<StateMachine>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
struct Component {
    id: String,
    #[serde(default)]
    title: Option<String>,
    /// Any string; the subgraph of this component in diagrams.
    #[serde(default)]
    layer: Option<String>,
    #[serde(default)]
    description: Option<String>,
    /// Other components this one depends on (`depends-on` links).
    #[serde(default)]
    depends_on: Vec<String>,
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
struct Interface {
    id: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    kind: Option<InterfaceKind>,
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    variants: Option<Vec<String>>,
    #[serde(default)]
    links: Option<Links>,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[allow(dead_code, reason = "the struct defines the schema")]
enum InterfaceKind {
    Function,
    Queue,
    Event,
    Callback,
    SharedMemory,
    Other,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
struct Task {
    id: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    component: Option<String>,
    #[serde(default)]
    priority: Option<i64>,
    #[serde(default)]
    stack_bytes: Option<u64>,
    #[serde(default)]
    core: Option<Core>,
    #[serde(default)]
    period_ms: Option<u64>,
    #[serde(default)]
    trigger: Option<String>,
    #[serde(default)]
    variants: Option<Vec<String>>,
    #[serde(default)]
    links: Option<Links>,
}

/// A core number or `"any"`.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
#[allow(dead_code, reason = "the struct defines the schema")]
enum Core {
    Number(i64),
    Any(AnyCore),
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[allow(dead_code, reason = "the struct defines the schema")]
enum AnyCore {
    Any,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
struct StateMachine {
    id: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    component: Option<String>,
    #[serde(default)]
    initial: Option<String>,
    #[serde(default)]
    states: Vec<State>,
    #[serde(default)]
    transitions: Vec<Transition>,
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
struct State {
    id: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    entry: Option<String>,
    #[serde(default)]
    exit: Option<String>,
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
struct Transition {
    from: String,
    to: String,
    event: String,
    #[serde(default)]
    guard: Option<String>,
    #[serde(default)]
    action: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Software;

impl Domain for Software {
    fn name(&self) -> &'static str {
        "software"
    }

    fn detects(&self, root: &Value) -> bool {
        format_is(root, FORMAT)
    }

    fn schema(&self) -> Value {
        crate::schema::file_schema::<SoftwareFile>(FORMAT, "Puzzle software (puzzle-software/v1)")
    }

    fn load(&self, file: &SourceFile, cx: &mut LoadCx) {
        let doc: SoftwareFile = match file.parse() {
            Ok(doc) => doc,
            Err(diagnostic) => return cx.push(diagnostic),
        };
        for (index, component) in doc.components.iter().enumerate() {
            let pointer = format!("/components/{index}");
            let mut draft = Draft::new(&pointer, &component.id, KIND_COMPONENT)
                .title(component.title.clone())
                .attrs(file.attrs(&pointer, &["id", "variants", "links"]))
                .variants(component.variants.clone());
            for (target_index, target) in component.depends_on.iter().enumerate() {
                draft = draft.link(
                    Rel::DependsOn,
                    target,
                    format!("{pointer}/depends-on/{target_index}"),
                );
            }
            cx.add(file, draft.links(component.links.as_ref()));
        }
        for (index, interface) in doc.interfaces.iter().enumerate() {
            let pointer = format!("/interfaces/{index}");
            cx.add(
                file,
                Draft::new(&pointer, &interface.id, KIND_INTERFACE)
                    .title(interface.title.clone())
                    .attrs(file.attrs(&pointer, &["id", "variants", "links"]))
                    .variants(interface.variants.clone())
                    .links(interface.links.as_ref()),
            );
        }
        for (index, task) in doc.tasks.iter().enumerate() {
            let pointer = format!("/tasks/{index}");
            cx.add(
                file,
                Draft::new(&pointer, &task.id, KIND_TASK)
                    .title(task.title.clone())
                    .attrs(file.attrs(&pointer, &["id", "variants", "links"]))
                    .variants(task.variants.clone())
                    .links(task.links.as_ref()),
            );
        }
        for (index, machine) in doc.state_machines.iter().enumerate() {
            let pointer = format!("/state-machines/{index}");
            cx.add(
                file,
                Draft::new(&pointer, &machine.id, KIND_STATE_MACHINE)
                    .title(machine.title.clone())
                    .attrs(file.attrs(&pointer, &["id", "variants", "links"]))
                    .variants(machine.variants.clone())
                    .links(machine.links.as_ref()),
            );
            for (state_index, state) in machine.states.iter().enumerate() {
                let state_pointer = format!("{pointer}/states/{state_index}");
                let state_id = format!("{}.{}", machine.id, state.id);
                cx.add(
                    file,
                    Draft::new(&state_pointer, state_id, KIND_STATE)
                        .title(state.title.clone())
                        .attrs(file.attrs(&state_pointer, &["id", "variants", "links"]))
                        .variants(state.variants.clone())
                        .links(state.links.as_ref()),
                );
            }
        }
    }

    fn check(&self, model: &Model, _docs: &dyn DocIndex, cx: &mut CheckCx<'_>) {
        for element in model.elements() {
            match element.kind.as_str() {
                KIND_INTERFACE => {
                    if let Some(provider) = string_attr(element, "provider")
                        && !is_component(model, provider)
                    {
                        cx.error(
                            &element.id,
                            "/provider",
                            codes::E_MODEL_REF_UNKNOWN,
                            format!("unknown software component `{provider}`"),
                        );
                    }
                }
                KIND_TASK => {
                    if let Some(component) = string_attr(element, "component")
                        && !is_component(model, component)
                    {
                        cx.error(
                            &element.id,
                            "/component",
                            codes::E_MODEL_REF_UNKNOWN,
                            format!("unknown software component `{component}`"),
                        );
                    }
                }
                KIND_STATE_MACHINE => check_state_machine(model, element, cx),
                _ => {}
            }
        }
        check_cycles(model, cx);
    }
}

fn string_attr<'a>(element: &'a Element, key: &str) -> Option<&'a str> {
    element.attrs.get(key).and_then(Value::as_str)
}

fn is_component(model: &Model, id: &str) -> bool {
    model
        .element(id)
        .is_some_and(|element| element.kind == KIND_COMPONENT)
}

fn check_state_machine(model: &Model, machine: &Element, cx: &mut CheckCx<'_>) {
    if let Some(component) = string_attr(machine, "component")
        && !is_component(model, component)
    {
        cx.error(
            &machine.id,
            "/component",
            codes::E_MODEL_REF_UNKNOWN,
            format!("unknown software component `{component}`"),
        );
    }
    let empty: Vec<Value> = Vec::new();
    let states = machine
        .attrs
        .get("states")
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    let state_ids: Vec<&str> = states
        .iter()
        .filter_map(|state| state.get("id").and_then(Value::as_str))
        .collect();
    let initial = string_attr(machine, "initial");
    if let Some(initial) = initial
        && !state_ids.contains(&initial)
    {
        cx.error(
            &machine.id,
            "/initial",
            codes::E_MODEL_REF_UNKNOWN,
            format!("unknown initial state `{initial}`"),
        );
    }

    let transitions = machine
        .attrs
        .get("transitions")
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    let mut seen: HashSet<(&str, &str, Option<&str>)> = HashSet::new();
    let mut edges: Vec<(&str, &str)> = Vec::new();
    for (index, transition) in transitions.iter().enumerate() {
        let from = transition.get("from").and_then(Value::as_str).unwrap_or("");
        let to = transition.get("to").and_then(Value::as_str).unwrap_or("");
        let event = transition
            .get("event")
            .and_then(Value::as_str)
            .unwrap_or("");
        let guard = transition.get("guard").and_then(Value::as_str);
        let from_known = state_ids.contains(&from);
        let to_known = state_ids.contains(&to);
        if !from_known {
            cx.error(
                &machine.id,
                &format!("/transitions/{index}/from"),
                codes::E_MODEL_REF_UNKNOWN,
                format!("unknown state `{from}`"),
            );
        }
        if !to_known {
            cx.error(
                &machine.id,
                &format!("/transitions/{index}/to"),
                codes::E_MODEL_REF_UNKNOWN,
                format!("unknown state `{to}`"),
            );
        }
        if !seen.insert((from, event, guard)) {
            let guard_text =
                guard.map_or_else(String::new, |guard| format!(" with guard `{guard}`"));
            cx.error(
                &machine.id,
                &format!("/transitions/{index}"),
                codes::E_MODEL_SW_NONDETERMINISTIC,
                format!("a transition from `{from}` on `{event}`{guard_text} is defined twice"),
            );
        }
        if from_known && to_known {
            edges.push((from, to));
        }
    }

    if let Some(initial) = initial
        && state_ids.contains(&initial)
    {
        let mut reachable: HashSet<&str> = HashSet::new();
        reachable.insert(initial);
        loop {
            let mut changed = false;
            for &(from, to) in &edges {
                if reachable.contains(from) && reachable.insert(to) {
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        for (index, state) in states.iter().enumerate() {
            if let Some(id) = state.get("id").and_then(Value::as_str)
                && !reachable.contains(id)
            {
                cx.error(
                    &machine.id,
                    &format!("/states/{index}"),
                    codes::W_MODEL_SW_UNREACHABLE,
                    format!("state `{id}` is not reachable from initial state `{initial}`"),
                );
            }
        }
    }
}

fn check_cycles(model: &Model, cx: &mut CheckCx<'_>) {
    let components: Vec<&Element> = model.of_kind(KIND_COMPONENT).collect();
    if components.is_empty() {
        return;
    }
    let positions: HashMap<&str, usize> = components
        .iter()
        .enumerate()
        .map(|(index, component)| (component.id.as_str(), index))
        .collect();
    let edges: Vec<Vec<usize>> = components
        .iter()
        .map(|component| {
            component
                .links
                .iter()
                .filter(|link| link.rel == Rel::DependsOn)
                .filter_map(|link| positions.get(link.to.as_str()).copied())
                .collect()
        })
        .collect();
    let mut color = vec![0u8; components.len()];
    let mut stack = Vec::new();
    for index in 0..components.len() {
        if color[index] == 0 {
            visit_cycle(index, &components, &edges, &mut color, &mut stack, cx);
        }
    }
}

fn visit_cycle(
    index: usize,
    components: &[&Element],
    edges: &[Vec<usize>],
    color: &mut [u8],
    stack: &mut Vec<usize>,
    cx: &mut CheckCx<'_>,
) {
    color[index] = 1;
    stack.push(index);
    for &next in &edges[index] {
        match color[next] {
            0 => visit_cycle(next, components, edges, color, stack, cx),
            1 => {
                let start = stack.iter().position(|&node| node == next).unwrap_or(0);
                let mut names: Vec<&str> = stack[start..]
                    .iter()
                    .map(|&node| components[node].id.as_str())
                    .collect();
                names.push(components[next].id.as_str());
                cx.error(
                    &components[index].id,
                    "",
                    codes::W_MODEL_SW_CYCLE,
                    format!("dependency cycle: {}", names.join(" -> ")),
                );
            }
            _ => {}
        }
    }
    stack.pop();
    color[index] = 2;
}

#[cfg(test)]
mod tests {
    use crate::model::Rel;
    use crate::testing::{Ws, codes_and_lines};
    use puzzle_diag::codes;

    #[test]
    fn elements_links_and_state_ids_are_built() {
        let loaded = Ws::new(&["software.yaml"])
            .file(
                "model/software.yaml",
                "\
format: puzzle-software/v1
components:
  - id: comm
    title: Communication
    depends-on: [driver]
  - id: driver
    title: Driver
state-machines:
  - id: mode
    component: comm
    initial: idle
    states:
      - {id: idle, title: Idle}
",
            )
            .load()
            .unwrap();
        let model = loaded.model;
        let comm = model.element("comm").unwrap();
        assert_eq!(comm.kind, "software.component");
        assert_eq!(comm.title.as_deref(), Some("Communication"));
        assert!(
            comm.links
                .iter()
                .any(|link| link.rel == Rel::DependsOn && link.to == "driver")
        );
        assert_eq!(
            model.element("mode").unwrap().kind,
            "software.state-machine"
        );
        let idle = model.element("mode.idle").unwrap();
        assert_eq!(idle.kind, "software.state");
        assert_eq!(idle.title.as_deref(), Some("Idle"));
    }

    #[test]
    fn references_are_checked() {
        let errors = Ws::new(&["software.yaml"])
            .file(
                "model/software.yaml",
                "\
format: puzzle-software/v1
components:
  - id: app
interfaces:
  - id: app.read
    kind: function
    provider: ghost
tasks:
  - id: app-task
    component: ghost
state-machines:
  - id: mode
    component: ghost
    initial: missing
    states:
      - id: idle
    transitions:
      - {from: idle, to: nowhere, event: tick}
",
            )
            .load()
            .unwrap_err();
        assert_eq!(
            codes_and_lines(&errors),
            [
                (codes::E_MODEL_REF_UNKNOWN, 7),
                (codes::E_MODEL_REF_UNKNOWN, 10),
                (codes::E_MODEL_REF_UNKNOWN, 13),
                (codes::E_MODEL_REF_UNKNOWN, 14),
                (codes::E_MODEL_REF_UNKNOWN, 18),
            ]
        );
    }

    #[test]
    fn dependency_cycles_warn() {
        let loaded = Ws::new(&["software.yaml"])
            .file(
                "model/software.yaml",
                "\
format: puzzle-software/v1
components:
  - id: a
    depends-on: [b]
  - id: b
    depends-on: [a]
",
            )
            .load()
            .unwrap();
        assert_eq!(
            codes_and_lines(&loaded.diagnostics),
            [(codes::W_MODEL_SW_CYCLE, 5)]
        );
    }

    #[test]
    fn unreachable_states_warn() {
        let loaded = Ws::new(&["software.yaml"])
            .file(
                "model/software.yaml",
                "\
format: puzzle-software/v1
components:
  - id: app
state-machines:
  - id: mode
    component: app
    initial: idle
    states:
      - id: idle
      - id: run
      - id: lost
    transitions:
      - {from: idle, to: run, event: start}
",
            )
            .load()
            .unwrap();
        assert_eq!(
            codes_and_lines(&loaded.diagnostics),
            [(codes::W_MODEL_SW_UNREACHABLE, 11)]
        );
    }

    #[test]
    fn nondeterministic_transitions_error() {
        let errors = Ws::new(&["software.yaml"])
            .file(
                "model/software.yaml",
                "\
format: puzzle-software/v1
components:
  - id: app
state-machines:
  - id: mode
    component: app
    initial: idle
    states:
      - {id: idle}
      - {id: run}
    transitions:
      - {from: idle, to: run, event: start}
      - {from: idle, to: idle, event: start}
",
            )
            .load()
            .unwrap_err();
        assert_eq!(
            codes_and_lines(&errors),
            [(codes::E_MODEL_SW_NONDETERMINISTIC, 13)]
        );
    }
}
