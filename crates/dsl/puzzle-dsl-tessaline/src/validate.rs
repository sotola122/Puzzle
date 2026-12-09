// Ported from sotola122/Tessaline src/validator.ts, src/validator-helpers.ts,
// src/validator-address.ts, src/validator-ble.ts, src/validator-ble-helpers.ts
// (MIT, Copyright sotola122)
//
//! Spec validation. Findings carry the JSON-path-like location of the
//! original (`operations[0].address.value`) and its message text.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::value::{Value, js_trim};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// One validation finding (`ValidationIssue`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub severity: Severity,
    pub path: String,
    pub message: String,
}

type Schemas<'a> = Option<&'a Value>;

const SUPPORTED_INTERFACE_TYPES: [&str; 8] = [
    "api", "event", "stream", "rpc", "batch", "callback", "device", "profile",
];
const SUPPORTED_TRANSPORTS: [&str; 13] = [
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
    "ble-gatt",
];
const SUPPORTED_PATTERNS: [&str; 6] = [
    "requestResponse",
    "publishSubscribe",
    "stream",
    "callback",
    "batch",
    "attributeAccess",
];
const SUPPORTED_BLE_SERVICE_TYPES: [&str; 2] = ["primary", "secondary"];
const SUPPORTED_BLE_CHARACTERISTIC_PROPERTIES: [&str; 5] = [
    "read",
    "write",
    "writeWithoutResponse",
    "notify",
    "indicate",
];
const CCCD_UUID_CANONICAL: &str = "00002902-0000-1000-8000-00805f9b34fb";

static ADDRESS_PARAMETER_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| puzzle_dsl_core::static_regex(r"\{([^}]+)\}"));

static BLE_UUID_PATTERNS: LazyLock<[Regex; 3]> = LazyLock::new(|| {
    [
        puzzle_dsl_core::static_regex(r"^0x[0-9a-fA-F]{4}$"),
        puzzle_dsl_core::static_regex(r"^[0-9a-fA-F]{4}$"),
        puzzle_dsl_core::static_regex(
            r"^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$",
        ),
    ]
});

/// `validateSpec`.
pub fn validate_spec(spec: &Value) -> Vec<Issue> {
    let mut issues = Vec::new();
    let schemas = spec.get("components").and_then(|c| c.get("schemas"));

    let api_version = spec.get("apiVersion");
    require_non_empty_string(api_version, "apiVersion", &mut issues);
    if let Some(Value::Str(text)) = api_version
        && text != "interface-spec/v1"
    {
        push(
            &mut issues,
            Severity::Error,
            "apiVersion",
            "apiVersion must be interface-spec/v1.",
        );
    }

    match spec.get("info") {
        Some(info) if info.is_record() => {
            require_non_empty_string(info.get("id"), "info.id", &mut issues);
            require_non_empty_string(info.get("title"), "info.title", &mut issues);
            require_non_empty_string(info.get("version"), "info.version", &mut issues);
        }
        _ => push(&mut issues, Severity::Error, "info", "info is required."),
    }

    if let Some(Value::Map(entries)) = schemas {
        for (name, schema) in entries {
            validate_schema_object(
                Some(schema),
                &format!("components.schemas.{name}"),
                schemas,
                &mut issues,
            );
        }
    }

    let operations = match spec.get("operations") {
        Some(Value::Seq(items)) if !items.is_empty() => items,
        _ => {
            push(
                &mut issues,
                Severity::Error,
                "operations",
                "operations must be a non-empty array.",
            );
            return issues;
        }
    };

    let mut ids: HashSet<&str> = HashSet::new();
    for (index, operation) in operations.iter().enumerate() {
        let path = format!("operations[{index}]");
        validate_operation(operation, &path, schemas, &mut issues);
        validate_ble_gatt_operation(operation, &path, schemas, &mut issues);
        if let Some(Value::Str(id)) = operation.get("id")
            && !js_trim(id).is_empty()
        {
            if ids.contains(id.as_str()) {
                push(
                    &mut issues,
                    Severity::Error,
                    &format!("{path}.id"),
                    &format!("duplicate operation id: {id}"),
                );
            }
            ids.insert(id);
        }
    }
    issues
}

fn push(issues: &mut Vec<Issue>, severity: Severity, path: &str, message: &str) {
    issues.push(Issue {
        severity,
        path: path.to_owned(),
        message: message.to_owned(),
    });
}

fn require_non_empty_string(value: Option<&Value>, path: &str, issues: &mut Vec<Issue>) {
    match value {
        Some(Value::Str(text)) if !js_trim(text).is_empty() => {}
        _ => push(issues, Severity::Error, path, "must be a non-empty string."),
    }
}

fn require_supported_value(
    value: Option<&Value>,
    supported: &[&str],
    path: &str,
    label: &str,
    issues: &mut Vec<Issue>,
) {
    if let Some(Value::Str(text)) = value
        && !js_trim(text).is_empty()
        && !supported.contains(&text.as_str())
    {
        push(
            issues,
            Severity::Error,
            path,
            &format!("unsupported {label}: {text}"),
        );
    }
}

fn validate_operation(
    operation: &Value,
    path: &str,
    schemas: Schemas<'_>,
    issues: &mut Vec<Issue>,
) {
    for key in ["id", "title", "interfaceType", "transport", "pattern"] {
        require_non_empty_string(operation.get(key), &format!("{path}.{key}"), issues);
    }
    require_supported_value(
        operation.get("interfaceType"),
        &SUPPORTED_INTERFACE_TYPES,
        &format!("{path}.interfaceType"),
        "interfaceType",
        issues,
    );
    require_supported_value(
        operation.get("transport"),
        &SUPPORTED_TRANSPORTS,
        &format!("{path}.transport"),
        "transport",
        issues,
    );
    require_supported_value(
        operation.get("pattern"),
        &SUPPORTED_PATTERNS,
        &format!("{path}.pattern"),
        "pattern",
        issues,
    );

    validate_parameter_groups(
        operation.get("parameters"),
        &format!("{path}.parameters"),
        schemas,
        issues,
    );
    validate_address(operation, path, issues);
    validate_message(
        operation.get("request"),
        &format!("{path}.request"),
        schemas,
        issues,
    );
    validate_message(
        operation.get("response"),
        &format!("{path}.response"),
        schemas,
        issues,
    );
    validate_message(
        operation.get("message"),
        &format!("{path}.message"),
        schemas,
        issues,
    );
    if let Some(Value::Seq(messages)) = operation.get("messages") {
        for (index, message) in messages.iter().enumerate() {
            validate_message(
                Some(message),
                &format!("{path}.messages[{index}]"),
                schemas,
                issues,
            );
        }
    }
    if let Some(Value::Map(responses)) = operation.get("responses") {
        for (status, response) in responses {
            validate_response(
                response,
                &format!("{path}.responses.{status}"),
                schemas,
                issues,
            );
        }
    }
}

fn validate_schema_object(
    schema: Option<&Value>,
    path: &str,
    schemas: Schemas<'_>,
    issues: &mut Vec<Issue>,
) {
    let Some(schema) = schema.filter(|s| s.is_record()) else {
        push(
            issues,
            Severity::Error,
            path,
            "schema must be a string reference or object.",
        );
        return;
    };
    require_non_empty_string(schema.get("type"), &format!("{path}.type"), issues);
    if let Some(Value::Map(fields)) = schema.get("fields") {
        for (name, field) in fields {
            validate_schema_object(
                Some(field),
                &format!("{path}.fields.{name}"),
                schemas,
                issues,
            );
        }
    }
    if let Some(items) = schema.get("items") {
        validate_schema_reference(Some(items), &format!("{path}.items"), schemas, issues);
    }
}

fn validate_message(
    message: Option<&Value>,
    path: &str,
    schemas: Schemas<'_>,
    issues: &mut Vec<Issue>,
) {
    let Some(message) = message.filter(|m| m.is_record()) else {
        return;
    };
    match message.get("schema") {
        None => push(
            issues,
            Severity::Error,
            &format!("{path}.schema"),
            "schema is required.",
        ),
        schema => validate_schema_reference(schema, &format!("{path}.schema"), schemas, issues),
    }
}

fn validate_response(response: &Value, path: &str, schemas: Schemas<'_>, issues: &mut Vec<Issue>) {
    if let Some(schema) = response.get("schema") {
        validate_schema_reference(Some(schema), &format!("{path}.schema"), schemas, issues);
    }
}

fn validate_parameter_groups(
    parameters: Option<&Value>,
    path: &str,
    schemas: Schemas<'_>,
    issues: &mut Vec<Issue>,
) {
    let Some(Value::Map(groups)) = parameters else {
        return;
    };
    for (group_name, group) in groups {
        let Value::Map(fields) = group else {
            continue;
        };
        for (parameter_name, field) in fields {
            validate_schema_object(
                Some(field),
                &format!("{path}.{group_name}.{parameter_name}"),
                schemas,
                issues,
            );
        }
    }
}

fn validate_schema_reference(
    schema: Option<&Value>,
    path: &str,
    schemas: Schemas<'_>,
    issues: &mut Vec<Issue>,
) {
    if let Some(Value::Str(name)) = schema {
        let found = schemas.and_then(|s| s.get(name)).is_some_and(Value::truthy);
        if !found {
            push(
                issues,
                Severity::Error,
                path,
                &format!("schema reference not found: {name}"),
            );
        }
        return;
    }
    validate_schema_object(schema, path, schemas, issues);
}

// ─── Address ────────────────────────────────────────────────────────────────

fn validate_address(operation: &Value, path: &str, issues: &mut Vec<Issue>) {
    let Some(address) = operation.get("address").filter(|a| a.is_record()) else {
        return;
    };
    require_non_empty_string(address.get("kind"), &format!("{path}.address.kind"), issues);
    require_non_empty_string(
        address.get("value"),
        &format!("{path}.address.value"),
        issues,
    );
    let placeholders = extract_placeholders(address.get("value"));
    if placeholders.is_empty() {
        return;
    }

    let transport = operation.get("transport").and_then(Value::as_str);
    let kind = address.get("kind").and_then(Value::as_str);
    let parameters = operation.get("parameters");
    if transport == Some("http") && kind == Some("path") {
        require_address_parameters(
            &placeholders,
            &group_parameter_names(parameters, "path"),
            &format!("{path}.parameters.path"),
            "path",
            issues,
        );
        return;
    }
    if transport == Some("mqtt") && kind == Some("topic") {
        require_address_parameters(
            &placeholders,
            &group_parameter_names(parameters, "topic"),
            &format!("{path}.parameters.topic"),
            "topic",
            issues,
        );
        return;
    }

    let names = all_parameter_names(parameters);
    for name in &placeholders {
        if !names.contains(name.as_str()) {
            push(
                issues,
                Severity::Warning,
                &format!("{path}.parameters"),
                &format!(
                    "address parameter \"{name}\" is used in address.value but not defined in parameters."
                ),
            );
        }
    }
}

fn require_address_parameters(
    placeholders: &[String],
    parameter_names: &HashSet<&str>,
    path: &str,
    label: &str,
    issues: &mut Vec<Issue>,
) {
    for name in placeholders {
        if !parameter_names.contains(name.as_str()) {
            push(
                issues,
                Severity::Error,
                path,
                &format!(
                    "{label} parameter \"{name}\" is used in address.value but not defined under parameters.{label}."
                ),
            );
        }
    }
}

fn group_parameter_names<'a>(parameters: Option<&'a Value>, group: &str) -> HashSet<&'a str> {
    match parameters.and_then(|p| p.get(group)) {
        Some(Value::Map(fields)) => fields.keys().map(String::as_str).collect(),
        _ => HashSet::new(),
    }
}

fn all_parameter_names(parameters: Option<&Value>) -> HashSet<&str> {
    let mut names = HashSet::new();
    if let Some(Value::Map(groups)) = parameters {
        for group in groups.values() {
            if let Value::Map(fields) = group {
                names.extend(fields.keys().map(String::as_str));
            }
        }
    }
    names
}

/// Unique placeholder names in order of first appearance (a `Set`).
fn extract_placeholders(value: Option<&Value>) -> Vec<String> {
    let Some(Value::Str(text)) = value else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut names = Vec::new();
    for capture in ADDRESS_PARAMETER_PATTERN.captures_iter(text) {
        let name = capture[1].to_owned();
        if seen.insert(name.clone()) {
            names.push(name);
        }
    }
    names
}

// ─── BLE GATT ───────────────────────────────────────────────────────────────

fn validate_ble_gatt_operation(
    operation: &Value,
    path: &str,
    schemas: Schemas<'_>,
    issues: &mut Vec<Issue>,
) {
    if operation.get("transport").and_then(Value::as_str) != Some("ble-gatt") {
        return;
    }
    require_ble_literal(
        operation.get("interfaceType"),
        "device",
        &format!("{path}.interfaceType"),
        "ble-gatt operations must use interfaceType: device.",
        issues,
    );
    require_ble_literal(
        operation.get("pattern"),
        "attributeAccess",
        &format!("{path}.pattern"),
        "ble-gatt operations must use pattern: attributeAccess.",
        issues,
    );
    validate_ble_address(operation.get("address"), &format!("{path}.address"), issues);

    let binding = operation
        .get("bindings")
        .and_then(|b| b.get("ble-gatt"))
        .filter(|b| b.is_record());
    let Some(binding) = binding else {
        push(
            issues,
            Severity::Error,
            &format!("{path}.bindings.ble-gatt"),
            "ble-gatt binding is required.",
        );
        return;
    };
    validate_ble_binding(
        binding,
        &format!("{path}.bindings.ble-gatt"),
        schemas,
        issues,
    );
}

fn validate_ble_address(address: Option<&Value>, path: &str, issues: &mut Vec<Issue>) {
    let Some(address) = address.filter(|a| a.is_record()) else {
        push(
            issues,
            Severity::Error,
            &format!("{path}.kind"),
            "ble-gatt operations must use address.kind: gattService.",
        );
        push(
            issues,
            Severity::Error,
            &format!("{path}.value"),
            "must be a non-empty string.",
        );
        return;
    };
    require_ble_literal(
        address.get("kind"),
        "gattService",
        &format!("{path}.kind"),
        "ble-gatt operations must use address.kind: gattService.",
        issues,
    );
    require_non_empty_string(address.get("value"), &format!("{path}.value"), issues);
    if let Some(Value::Str(text)) = address.get("value")
        && !js_trim(text).is_empty()
    {
        validate_ble_uuid(text, &format!("{path}.value"), issues);
    }
}

fn validate_ble_binding(
    binding: &Value,
    path: &str,
    schemas: Schemas<'_>,
    issues: &mut Vec<Issue>,
) {
    match binding.get("service").filter(|s| s.is_record()) {
        None => push(
            issues,
            Severity::Error,
            &format!("{path}.service"),
            "service is required.",
        ),
        Some(service) => {
            require_non_empty_string(service.get("uuid"), &format!("{path}.service.uuid"), issues);
            if let Some(Value::Str(uuid)) = service.get("uuid")
                && !js_trim(uuid).is_empty()
            {
                validate_ble_uuid(uuid, &format!("{path}.service.uuid"), issues);
            }
            require_supported_ble_service_type(
                service.get("type"),
                &format!("{path}.service.type"),
                issues,
            );
        }
    }

    let Some(Value::Seq(characteristics)) = binding.get("characteristics") else {
        return;
    };
    for (index, characteristic) in characteristics.iter().enumerate() {
        let characteristic_path = format!("{path}.characteristics[{index}]");
        if !characteristic.is_record() {
            push(
                issues,
                Severity::Error,
                &characteristic_path,
                "characteristic must be an object.",
            );
            continue;
        }

        require_non_empty_string(
            characteristic.get("uuid"),
            &format!("{characteristic_path}.uuid"),
            issues,
        );
        if let Some(Value::Str(uuid)) = characteristic.get("uuid")
            && !js_trim(uuid).is_empty()
        {
            validate_ble_uuid(uuid, &format!("{characteristic_path}.uuid"), issues);
        }

        validate_characteristic_properties(
            characteristic.get("properties"),
            &format!("{characteristic_path}.properties"),
            issues,
        );
        validate_ble_value(
            characteristic.get("value"),
            &format!("{characteristic_path}.value"),
            schemas,
            issues,
        );

        let descriptors = validate_descriptors(
            characteristic.get("descriptors"),
            &format!("{characteristic_path}.descriptors"),
            schemas,
            issues,
        );
        warn_if_missing_cccd(
            characteristic.get("properties"),
            &descriptors,
            &characteristic_path,
            issues,
        );
    }
}

fn require_ble_literal(
    value: Option<&Value>,
    expected: &str,
    path: &str,
    message: &str,
    issues: &mut Vec<Issue>,
) {
    if value.and_then(Value::as_str) == Some(expected) {
        return;
    }
    push(issues, Severity::Error, path, message);
}

fn require_supported_ble_service_type(value: Option<&Value>, path: &str, issues: &mut Vec<Issue>) {
    let Some(Value::Str(text)) = value else {
        return;
    };
    if SUPPORTED_BLE_SERVICE_TYPES.contains(&text.as_str()) {
        return;
    }
    if !js_trim(text).is_empty() {
        push(
            issues,
            Severity::Error,
            path,
            &format!("unsupported BLE service type: {text}"),
        );
    }
}

fn validate_characteristic_properties(
    properties: Option<&Value>,
    path: &str,
    issues: &mut Vec<Issue>,
) {
    let Some(Value::Seq(items)) = properties.filter(|p| p.as_seq().is_some_and(|s| !s.is_empty()))
    else {
        push(
            issues,
            Severity::Error,
            path,
            "properties must be a non-empty array.",
        );
        return;
    };
    for (index, property) in items.iter().enumerate() {
        let property_path = format!("{path}[{index}]");
        require_non_empty_string(Some(property), &property_path, issues);
        if let Value::Str(text) = property
            && !js_trim(text).is_empty()
            && !SUPPORTED_BLE_CHARACTERISTIC_PROPERTIES.contains(&text.as_str())
        {
            push(
                issues,
                Severity::Error,
                &property_path,
                &format!("unsupported BLE characteristic property: {text}"),
            );
        }
    }
}

fn validate_ble_value(
    value: Option<&Value>,
    path: &str,
    schemas: Schemas<'_>,
    issues: &mut Vec<Issue>,
) {
    let Some(value) = value.filter(|v| v.is_record()) else {
        return;
    };
    match value.get("schema") {
        None => push(
            issues,
            Severity::Error,
            &format!("{path}.schema"),
            "schema is required.",
        ),
        schema => validate_schema_reference(schema, &format!("{path}.schema"), schemas, issues),
    }
}

fn validate_descriptors(
    descriptors: Option<&Value>,
    path: &str,
    schemas: Schemas<'_>,
    issues: &mut Vec<Issue>,
) -> HashSet<String> {
    let mut uuids = HashSet::new();
    let Some(Value::Seq(items)) = descriptors else {
        return uuids;
    };
    for (index, descriptor) in items.iter().enumerate() {
        let descriptor_path = format!("{path}[{index}]");
        if !descriptor.is_record() {
            push(
                issues,
                Severity::Error,
                &descriptor_path,
                "descriptor must be an object.",
            );
            continue;
        }
        require_non_empty_string(
            descriptor.get("uuid"),
            &format!("{descriptor_path}.uuid"),
            issues,
        );
        if let Some(Value::Str(uuid)) = descriptor.get("uuid")
            && !js_trim(uuid).is_empty()
        {
            validate_ble_uuid(uuid, &format!("{descriptor_path}.uuid"), issues);
            uuids.insert(uuid.to_lowercase());
        }
        validate_ble_value(
            descriptor.get("value"),
            &format!("{descriptor_path}.value"),
            schemas,
            issues,
        );
    }
    uuids
}

fn warn_if_missing_cccd(
    properties: Option<&Value>,
    descriptor_uuids: &HashSet<String>,
    characteristic_path: &str,
    issues: &mut Vec<Issue>,
) {
    let Some(Value::Seq(items)) = properties else {
        return;
    };
    let notifies = items
        .iter()
        .any(|p| matches!(p.as_str(), Some("notify" | "indicate")));
    let has_cccd = ["0x2902", "2902", CCCD_UUID_CANONICAL]
        .iter()
        .any(|uuid| descriptor_uuids.contains(*uuid));
    if !notifies || has_cccd {
        return;
    }
    push(
        issues,
        Severity::Warning,
        &format!("{characteristic_path}.descriptors"),
        "notify/indicate characteristics should define a CCCD descriptor (0x2902).",
    );
}

fn validate_ble_uuid(value: &str, path: &str, issues: &mut Vec<Issue>) {
    if BLE_UUID_PATTERNS
        .iter()
        .any(|pattern| pattern.is_match(value))
    {
        return;
    }
    push(
        issues,
        Severity::Error,
        path,
        &format!("invalid BLE UUID format: {value}"),
    );
}

/// The operations of a spec, empty when `operations` is not an array.
pub(crate) fn operations(spec: &Value) -> &[Value] {
    spec.get("operations")
        .and_then(Value::as_seq)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn issues(text: &str) -> Vec<(Severity, String, String)> {
        let spec = crate::parser::parse_spec(text, "t").unwrap();
        validate_spec(&spec)
            .into_iter()
            .map(|i| (i.severity, i.path, i.message))
            .collect()
    }

    fn messages(text: &str) -> Vec<String> {
        issues(text)
            .into_iter()
            .map(|(_, path, message)| format!("{path}: {message}"))
            .collect()
    }

    const HEAD: &str = "apiVersion: interface-spec/v1\ninfo: {id: a, title: A, version: '1'}\n";

    fn op(body: &str) -> String {
        format!(
            "{HEAD}operations:\n  - id: x\n    title: X\n    interfaceType: api\n    transport: http\n    pattern: requestResponse\n{body}"
        )
    }

    #[test]
    fn the_root_is_checked() {
        assert_eq!(
            messages("apiVersion: v2\ninfo: x\n"),
            [
                "apiVersion: apiVersion must be interface-spec/v1.",
                "info: info is required.",
                "operations: operations must be a non-empty array.",
            ]
        );
        assert_eq!(
            messages(&format!("{HEAD}operations: []")),
            ["operations: operations must be a non-empty array."]
        );
        assert_eq!(
            messages("info: {id: ' ', title: 1}\noperations: [{}]\n")[..4],
            [
                "apiVersion: must be a non-empty string.",
                "info.id: must be a non-empty string.",
                "info.title: must be a non-empty string.",
                "info.version: must be a non-empty string.",
            ]
        );
    }

    #[test]
    fn operations_are_checked() {
        let text = format!(
            "{HEAD}operations:\n  - {{id: x, title: X, interfaceType: soap, transport: pigeon, pattern: p}}\n  - {{id: x, title: Y, interfaceType: api, transport: http, pattern: stream}}\n  - {{}}\n"
        );
        assert_eq!(
            messages(&text),
            [
                "operations[0].interfaceType: unsupported interfaceType: soap",
                "operations[0].transport: unsupported transport: pigeon",
                "operations[0].pattern: unsupported pattern: p",
                "operations[1].id: duplicate operation id: x",
                "operations[2].id: must be a non-empty string.",
                "operations[2].title: must be a non-empty string.",
                "operations[2].interfaceType: must be a non-empty string.",
                "operations[2].transport: must be a non-empty string.",
                "operations[2].pattern: must be a non-empty string.",
            ]
        );
    }

    #[test]
    fn schema_references_must_resolve() {
        let text = op(
            "    request: {schema: Missing}\n    response: {title: r}\n    responses:\n      '200': {schema: {type: ''}}\n      '404': {schema: 7}\n    parameters:\n      query:\n        q: {type: array, items: Nope}\n        r: bad\n",
        );
        assert_eq!(
            messages(&text),
            [
                "operations[0].parameters.query.q.items: schema reference not found: Nope",
                "operations[0].parameters.query.r: schema must be a string reference or object.",
                "operations[0].request.schema: schema reference not found: Missing",
                "operations[0].response.schema: schema is required.",
                "operations[0].responses.200.schema.type: must be a non-empty string.",
                "operations[0].responses.404.schema: schema must be a string reference or object.",
            ]
        );
        let ok = format!(
            "{HEAD}components: {{schemas: {{Item: {{type: object, fields: {{n: {{type: string}}}}}}}}}}\noperations:\n  - {{id: x, title: X, interfaceType: api, transport: http, pattern: stream, request: {{schema: Item}}}}\n"
        );
        assert_eq!(messages(&ok), [] as [std::string::String; 0]);
        let bad_component =
            format!("{HEAD}components: {{schemas: {{Item: 3}}}}\noperations: [{{}}]\n");
        assert_eq!(
            messages(&bad_component)[0],
            "components.schemas.Item: schema must be a string reference or object."
        );
    }

    #[test]
    fn address_placeholders_must_be_defined() {
        let http = op(
            "    address: {kind: path, value: '/a/{id}/{id}/{name}'}\n    parameters: {path: {id: {type: string}}}\n",
        );
        assert_eq!(
            issues(&http),
            [(
                Severity::Error,
                "operations[0].parameters.path".to_owned(),
                "path parameter \"name\" is used in address.value but not defined under parameters.path.".to_owned()
            )]
        );
        let mqtt = op("    address: {kind: topic, value: 'a/{id}'}\n")
            .replace("transport: http", "transport: mqtt");
        assert_eq!(
            messages(&mqtt),
            [
                "operations[0].parameters.topic: topic parameter \"id\" is used in address.value but not defined under parameters.topic."
            ]
        );
        let other = op("    address: {kind: url, value: 'x/{id}'}\n");
        assert_eq!(
            issues(&other),
            [(
                Severity::Warning,
                "operations[0].parameters".to_owned(),
                "address parameter \"id\" is used in address.value but not defined in parameters."
                    .to_owned()
            )]
        );
        let kind = op("    address: {kind: '', value: 3}\n");
        assert_eq!(
            messages(&kind),
            [
                "operations[0].address.kind: must be a non-empty string.",
                "operations[0].address.value: must be a non-empty string.",
            ]
        );
    }

    fn ble(binding: &str) -> String {
        format!(
            "{HEAD}operations:\n  - id: x\n    title: X\n    interfaceType: device\n    transport: ble-gatt\n    pattern: attributeAccess\n    address: {{kind: gattService, value: '181A'}}\n    bindings:\n      ble-gatt:\n{binding}"
        )
    }

    #[test]
    fn ble_gatt_operations_are_checked() {
        let good = ble(
            "        service: {uuid: '0x181A', type: primary}\n        characteristics:\n          - uuid: '00002a6e-0000-1000-8000-00805f9b34fb'\n            properties: [read, notify]\n            descriptors: [{uuid: '2902'}]\n            value: {schema: {type: integer}}\n",
        );
        assert!(issues(&good).is_empty(), "{:?}", issues(&good));

        let bad = ble(
            "        service: {uuid: 'zz', type: tertiary}\n        characteristics:\n          - uuid: '2A6E'\n            properties: [read, shout, '']\n            value: {contentType: x}\n            descriptors: [7, {uuid: '12'}]\n          - 5\n          - {uuid: '2A6F', properties: [indicate]}\n",
        );
        assert_eq!(
            messages(&bad),
            [
                "operations[0].bindings.ble-gatt.service.uuid: invalid BLE UUID format: zz",
                "operations[0].bindings.ble-gatt.service.type: unsupported BLE service type: tertiary",
                "operations[0].bindings.ble-gatt.characteristics[0].properties[1]: unsupported BLE characteristic property: shout",
                "operations[0].bindings.ble-gatt.characteristics[0].properties[2]: must be a non-empty string.",
                "operations[0].bindings.ble-gatt.characteristics[0].value.schema: schema is required.",
                "operations[0].bindings.ble-gatt.characteristics[0].descriptors[0]: descriptor must be an object.",
                "operations[0].bindings.ble-gatt.characteristics[0].descriptors[1].uuid: invalid BLE UUID format: 12",
                "operations[0].bindings.ble-gatt.characteristics[1]: characteristic must be an object.",
                "operations[0].bindings.ble-gatt.characteristics[2].descriptors: notify/indicate characteristics should define a CCCD descriptor (0x2902).",
            ]
        );
    }

    #[test]
    fn ble_gatt_fixes_interface_pattern_address_and_binding() {
        let text = format!(
            "{HEAD}operations:\n  - {{id: x, title: X, interfaceType: api, transport: ble-gatt, pattern: stream}}\n"
        );
        assert_eq!(
            messages(&text),
            [
                "operations[0].interfaceType: ble-gatt operations must use interfaceType: device.",
                "operations[0].pattern: ble-gatt operations must use pattern: attributeAccess.",
                "operations[0].address.kind: ble-gatt operations must use address.kind: gattService.",
                "operations[0].address.value: must be a non-empty string.",
                "operations[0].bindings.ble-gatt: ble-gatt binding is required.",
            ]
        );
    }
}
