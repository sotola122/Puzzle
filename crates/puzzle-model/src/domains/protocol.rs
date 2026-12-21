//! `OpenAPI` 3.0/3.1 and `AsyncAPI` 3.0 with `x-puzzle-*` (spec section 11).
//!
//! The loader removes every `x-` key before the schema check and `load`; the
//! protocol-specific extensions (`x-puzzle-id`, `x-puzzle-links`,
//! `x-puzzle-variants`, `x-puzzle-frame`) are read through
//! `SourceFile::ext(pointer)` and validated here.

use std::collections::BTreeSet;

use puzzle_diag::{Diagnostic, Span, codes};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{Domain, Draft, LoadCx};
use crate::model::Rel;
use crate::source::SourceFile;

pub(crate) const API_KIND: &str = "protocol.api";
pub(crate) const OPERATION_KIND: &str = "protocol.operation";
pub(crate) const CHANNEL_KIND: &str = "protocol.channel";
pub(crate) const MESSAGE_KIND: &str = "protocol.message";
pub(crate) const SCHEMA_KIND: &str = "protocol.schema";

#[derive(Debug, Clone, Copy)]
pub(crate) struct Protocol;

/// `openapi: 3.0.x` or `3.1.x`.
fn is_openapi(root: &Value) -> bool {
    root.get("openapi")
        .and_then(Value::as_str)
        .is_some_and(|version| version.starts_with("3.0.") || version.starts_with("3.1."))
}

/// `asyncapi: 3.0.x`.
fn is_asyncapi(root: &Value) -> bool {
    root.get("asyncapi")
        .and_then(Value::as_str)
        .is_some_and(|version| version.starts_with("3.0."))
}

impl Domain for Protocol {
    fn name(&self) -> &'static str {
        "protocol"
    }

    fn detects(&self, root: &Value) -> bool {
        is_openapi(root) || is_asyncapi(root)
    }

    fn schema(&self) -> Value {
        json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "title": "OpenAPI 3.0/3.1 or AsyncAPI 3.0 document",
            "type": "object"
        })
    }

    fn load(&self, file: &SourceFile, cx: &mut LoadCx) {
        let Some(root) = file.get("") else {
            return;
        };
        let api_id = file
            .ext("/info")
            .and_then(|extensions| extensions.get("x-puzzle-id"))
            .and_then(Value::as_str)
            .filter(|id| !id.trim().is_empty())
            .map(str::to_owned);
        if api_id.is_none() {
            cx.error(
                file,
                "/info/x-puzzle-id",
                codes::E_MODEL_PROTO_ID,
                "`info.x-puzzle-id` is required and must be a non-empty string",
            );
        }
        check_refs(file, cx);
        let Some(api_id) = api_id else {
            return;
        };
        let info_pointer = "/info";
        let title = file
            .get(info_pointer)
            .and_then(|info| info.get("title"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        cx.add(
            file,
            Draft::new(info_pointer, api_id.as_str(), API_KIND)
                .title(title)
                .attrs(file.attrs(info_pointer, &[])),
        );
        if is_asyncapi(root) {
            load_channels(file, &api_id, cx);
            load_asyncapi_operations(file, &api_id, cx);
            load_messages(file, &api_id, cx);
            load_schemas(file, &api_id, cx);
        } else {
            load_openapi_operations(file, &api_id, cx);
            load_schemas(file, &api_id, cx);
        }
    }

    fn text_checked(&self) -> bool {
        false
    }
}

/// A `x-puzzle-frame` binary layout.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct Frame {
    /// Byte order of multi-byte values.
    #[allow(dead_code, reason = "defined by the frame schema")]
    pub(crate) byte_order: ByteOrder,
    /// Total bytes (the minimum when a field is variable).
    #[serde(default)]
    pub(crate) length: Option<u64>,
    /// The fields in wire order.
    pub(crate) fields: Vec<FrameField>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ByteOrder {
    Big,
    Little,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct FrameField {
    /// The field name.
    pub(crate) name: String,
    /// Bytes of the field, or `variable`.
    pub(crate) bytes: FieldBytes,
    /// A fixed value, written as a string (`0xE1`) or an integer.
    #[serde(default)]
    pub(crate) value: Option<FrameValue>,
    /// Bit assignments inside the field.
    #[serde(default)]
    pub(crate) bits: Option<Vec<FrameBit>>,
    /// The field whose value gives this field's length.
    #[serde(default)]
    pub(crate) length_from: Option<String>,
    /// The checksum algorithm.
    #[serde(default)]
    #[allow(dead_code, reason = "defined by the frame schema")]
    pub(crate) checksum: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(untagged)]
pub(crate) enum FrameValue {
    Int(i64),
    Str(String),
}

impl FrameValue {
    pub(crate) fn text(&self) -> String {
        match self {
            FrameValue::Int(number) => number.to_string(),
            FrameValue::Str(text) => text.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(untagged)]
pub(crate) enum FieldBytes {
    Fixed(u64),
    Variable(VariableKeyword),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum VariableKeyword {
    Variable,
}

impl FieldBytes {
    pub(crate) fn fixed(&self) -> Option<u64> {
        match self {
            FieldBytes::Fixed(bytes) => Some(*bytes),
            FieldBytes::Variable(_) => None,
        }
    }

    pub(crate) fn is_variable(&self) -> bool {
        matches!(self, FieldBytes::Variable(_))
    }

    pub(crate) fn drawn_bytes(&self) -> u64 {
        self.fixed().unwrap_or(1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub(crate) struct FrameBit {
    /// The bit name.
    pub(crate) name: String,
    /// `<hi>:<lo>` or `<bit>`.
    pub(crate) bits: String,
}

pub(crate) fn parse_frame(value: &Value) -> Result<Frame, serde_json::Error> {
    serde_json::from_value(value.clone())
}

/// The JSON Schema of `x-puzzle-frame` (`puzzle model schema frame`).
pub(crate) fn frame_schema() -> Value {
    let mut schema = crate::schema::to_value(schemars::schema_for!(Frame));
    schema["$schema"] = json!("https://json-schema.org/draft/2020-12/schema");
    schema["title"] = json!("x-puzzle-frame");
    schema
}

/// `#/…` -> `/…`; `#` -> `""`. `None` for anything else.
pub(crate) fn local_pointer(reference: &str) -> Option<&str> {
    match reference {
        "#" => Some(""),
        _ => reference.strip_prefix("#/").map(|_| &reference[1..]),
    }
}

/// Decodes one JSON Pointer token (`~1` -> `/`, `~0` -> `~`).
pub(crate) fn unescape_token(token: &str) -> String {
    token.replace("~1", "/").replace("~0", "~")
}

fn mapping_keys(file: &SourceFile, pointer: &str) -> Vec<String> {
    let Some(Value::Object(map)) = file.get(pointer) else {
        return Vec::new();
    };
    let ordered = file.keys_in_order(pointer);
    let mut keys: Vec<String> = ordered
        .iter()
        .filter(|key| map.contains_key(key.as_str()))
        .cloned()
        .collect();
    if keys.is_empty() && !map.is_empty() {
        keys = map.keys().cloned().collect();
    }
    keys
}

struct Extensions {
    variants: Option<Vec<String>>,
    variants_pointer: String,
    links: Vec<(Rel, String, String)>,
}

fn read_extensions(file: &SourceFile, node_pointer: &str, cx: &mut LoadCx) -> Extensions {
    let variants_pointer = yaml_child(node_pointer, "x-puzzle-variants");
    let mut variants = None;
    let mut links = Vec::new();
    let Some(map) = file.ext(node_pointer) else {
        return Extensions {
            variants,
            variants_pointer,
            links,
        };
    };
    if let Some(value) = map.get("x-puzzle-variants") {
        if let Some(items) = value.as_array() {
            let mut list = Vec::with_capacity(items.len());
            for (index, item) in items.iter().enumerate() {
                if let Some(id) = item.as_str() {
                    list.push(id.to_owned());
                } else {
                    cx.error(
                        file,
                        &format!("{variants_pointer}/{index}"),
                        codes::E_MODEL_SCHEMA,
                        "variant id must be a string",
                    );
                }
            }
            variants = Some(list);
        } else {
            cx.error(
                file,
                &variants_pointer,
                codes::E_MODEL_SCHEMA,
                "x-puzzle-variants must be a list of variant ids",
            );
        }
    }
    if let Some(value) = map.get("x-puzzle-links") {
        let links_pointer = yaml_child(node_pointer, "x-puzzle-links");
        if let Some(link_map) = value.as_object() {
            let ordered = file.keys_in_order(&links_pointer);
            let keys: Vec<String> = if ordered.is_empty() {
                link_map.keys().cloned().collect()
            } else {
                ordered
                    .iter()
                    .filter(|key| link_map.contains_key(key.as_str()))
                    .cloned()
                    .collect()
            };
            for key in keys {
                let kind_pointer = yaml_child(&links_pointer, &key);
                let Some(rel) = Rel::from_name(&key) else {
                    let names: Vec<&str> = Rel::ALL.iter().map(|rel| rel.as_str()).collect();
                    key_error(
                        file,
                        &kind_pointer,
                        codes::E_MODEL_SCHEMA,
                        format!("unknown link kind `{key}`; kinds: {}", names.join(", ")),
                        cx,
                    );
                    continue;
                };
                let Some(targets) = link_map.get(&key).and_then(Value::as_array) else {
                    cx.error(
                        file,
                        &kind_pointer,
                        codes::E_MODEL_SCHEMA,
                        format!("links `{key}` must be a list of element ids"),
                    );
                    continue;
                };
                for (index, target) in targets.iter().enumerate() {
                    let target_pointer = format!("{kind_pointer}/{index}");
                    if let Some(id) = target.as_str() {
                        links.push((rel, id.to_owned(), target_pointer));
                    } else {
                        cx.error(
                            file,
                            &target_pointer,
                            codes::E_MODEL_SCHEMA,
                            "link target must be a string",
                        );
                    }
                }
            }
        } else {
            cx.error(
                file,
                &links_pointer,
                codes::E_MODEL_SCHEMA,
                "x-puzzle-links must be a mapping of link kinds to element ids",
            );
        }
    }
    Extensions {
        variants,
        variants_pointer,
        links,
    }
}

fn yaml_child(pointer: &str, key: &str) -> String {
    crate::yaml::child(pointer, key)
}

fn key_error(
    file: &SourceFile,
    pointer: &str,
    code: &'static str,
    message: impl Into<String>,
    cx: &mut LoadCx,
) {
    let pos = file
        .positions
        .key(pointer)
        .unwrap_or_else(|| file.positions.nearest(pointer));
    cx.push(Diagnostic::new(code, message).with_span(Span {
        file: file.rel.clone(),
        line: pos.line,
        column: pos.column,
    }));
}

fn check_refs(file: &SourceFile, cx: &mut LoadCx) {
    if let Some(root) = file.get("") {
        walk_refs(file, root, "", cx);
    }
}

fn walk_refs(file: &SourceFile, value: &Value, pointer: &str, cx: &mut LoadCx) {
    match value {
        Value::Object(map) => {
            if let Some(reference) = map.get("$ref") {
                let ref_pointer = yaml_child(pointer, "$ref");
                match reference.as_str() {
                    Some(text) if text.starts_with('#') => match local_pointer(text) {
                        Some(local) if local.is_empty() || file.get(local).is_some() => {}
                        Some(_) => cx.error(
                            file,
                            &ref_pointer,
                            codes::E_MODEL_PROTO_REF,
                            format!("unresolved $ref `{text}`"),
                        ),
                        None => cx.error(
                            file,
                            &ref_pointer,
                            codes::E_MODEL_PROTO_REF,
                            format!("invalid $ref `{text}`"),
                        ),
                    },
                    Some(_) => cx.error(
                        file,
                        &ref_pointer,
                        codes::E_MODEL_PROTO_REF,
                        "external $ref is not supported",
                    ),
                    None => cx.error(
                        file,
                        &ref_pointer,
                        codes::E_MODEL_PROTO_REF,
                        "$ref must be a string",
                    ),
                }
            }
            for (key, item) in map {
                let child = yaml_child(pointer, key);
                walk_refs(file, item, &child, cx);
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                walk_refs(file, item, &format!("{pointer}/{index}"), cx);
            }
        }
        _ => {}
    }
}

fn resolve_object_ref(file: &SourceFile, value: &Value) -> Value {
    resolve_object_ref_inner(file, value, &mut Vec::new())
}

fn resolve_object_ref_inner(file: &SourceFile, value: &Value, seen: &mut Vec<String>) -> Value {
    let Some(object) = value.as_object() else {
        return value.clone();
    };
    let Some(reference) = object.get("$ref").and_then(Value::as_str) else {
        return value.clone();
    };
    let Some(pointer) = local_pointer(reference) else {
        return value.clone();
    };
    if seen.iter().any(|entry| entry.as_str() == pointer) {
        // Stop one level before the cycle: keep the `$ref` and its siblings so
        // tables and export still see the node (schemas show `(recursive)`).
        return value.clone();
    }
    let Some(target) = file.get(pointer) else {
        return value.clone();
    };
    seen.push(pointer.to_owned());
    let resolved = resolve_object_ref_inner(file, target, seen);
    seen.pop();
    resolved
}

fn resolve_channel(
    file: &SourceFile,
    api_id: &str,
    channel: &Value,
) -> Option<(String, Option<String>)> {
    let reference = channel.get("$ref").and_then(Value::as_str)?;
    let pointer = local_pointer(reference)?;
    let rest = pointer.strip_prefix("/channels/")?;
    if rest.contains('/') {
        return None;
    }
    let key = unescape_token(rest);
    let address = file
        .get(pointer)
        .and_then(|target| target.get("address"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    Some((format!("{api_id}.{key}"), address))
}

fn is_http_method(method: &str) -> bool {
    matches!(
        method,
        "get" | "put" | "post" | "delete" | "options" | "head" | "patch" | "trace"
    )
}

fn load_openapi_operations(file: &SourceFile, api_id: &str, cx: &mut LoadCx) {
    for path_key in mapping_keys(file, "/paths") {
        let path_pointer = yaml_child("/paths", &path_key);
        let Some(path_item) = file.get(&path_pointer) else {
            continue;
        };
        if !path_item.is_object() {
            continue;
        }
        for method in mapping_keys(file, &path_pointer) {
            if !is_http_method(&method) {
                continue;
            }
            let operation_pointer = yaml_child(&path_pointer, &method);
            let Some(operation) = file.get(&operation_pointer) else {
                continue;
            };
            if !operation.is_object() {
                continue;
            }
            let operation_id = operation
                .get("operationId")
                .and_then(Value::as_str)
                .filter(|id| !id.trim().is_empty());
            let Some(operation_id) = operation_id else {
                cx.error(
                    file,
                    &yaml_child(&operation_pointer, "operationId"),
                    codes::E_MODEL_PROTO_ID,
                    format!("operation `{method} {path_key}` has no operationId"),
                );
                continue;
            };
            let id = format!("{api_id}.{operation_id}");
            let mut attrs = operation.clone();
            if let Some(object) = attrs.as_object_mut() {
                let mut parameters = Vec::new();
                for source in [path_item, operation] {
                    if let Some(list) = source.get("parameters").and_then(Value::as_array) {
                        for parameter in list {
                            parameters.push(resolve_object_ref(file, parameter));
                        }
                    }
                }
                if parameters.is_empty() {
                    object.remove("parameters");
                } else {
                    object.insert("parameters".to_owned(), Value::Array(parameters));
                }
                if let Some(body) = operation.get("requestBody") {
                    object.insert("requestBody".to_owned(), resolve_object_ref(file, body));
                }
                if let Some(responses) = operation.get("responses").and_then(Value::as_object) {
                    let mut resolved = Map::new();
                    for (status, response) in responses {
                        resolved.insert(status.clone(), resolve_object_ref(file, response));
                    }
                    object.insert("responses".to_owned(), Value::Object(resolved));
                }
                object.insert("api".to_owned(), Value::from(api_id));
                object.insert("method".to_owned(), Value::from(method.to_uppercase()));
                object.insert("address".to_owned(), Value::from(path_key.as_str()));
            }
            let extensions = read_extensions(file, &operation_pointer, cx);
            let title = operation
                .get("summary")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let mut draft = Draft::new(&operation_pointer, id, OPERATION_KIND)
                .title(title)
                .attrs(attrs)
                .variants_at(extensions.variants, extensions.variants_pointer);
            for (rel, to, pointer) in extensions.links {
                draft = draft.link(rel, to, pointer);
            }
            cx.add(file, draft);
        }
    }
}

fn load_channels(file: &SourceFile, api_id: &str, cx: &mut LoadCx) {
    let base = "/channels";
    for key in mapping_keys(file, base) {
        let pointer = yaml_child(base, &key);
        let Some(channel) = file.get(&pointer) else {
            continue;
        };
        if !channel.is_object() {
            continue;
        }
        let mut attrs = channel.clone();
        if let Some(object) = attrs.as_object_mut() {
            object.insert("api".to_owned(), Value::from(api_id));
        }
        let extensions = read_extensions(file, &pointer, cx);
        let title = channel
            .get("title")
            .and_then(Value::as_str)
            .or_else(|| channel.get("address").and_then(Value::as_str))
            .map(str::to_owned);
        let links = extensions.links;
        let mut draft = Draft::new(&pointer, format!("{api_id}.{key}"), CHANNEL_KIND)
            .title(title)
            .attrs(attrs)
            .variants_at(extensions.variants, extensions.variants_pointer);
        for (rel, to, target) in links {
            draft = draft.link(rel, to, target);
        }
        cx.add(file, draft);
    }
}

fn load_asyncapi_operations(file: &SourceFile, api_id: &str, cx: &mut LoadCx) {
    let base = "/operations";
    for key in mapping_keys(file, base) {
        let pointer = yaml_child(base, &key);
        let Some(operation) = file.get(&pointer) else {
            continue;
        };
        if !operation.is_object() {
            continue;
        }
        let mut attrs = operation.clone();
        if let Some(object) = attrs.as_object_mut() {
            object.insert("api".to_owned(), Value::from(api_id));
            if let Some(channel) = operation.get("channel")
                && let Some((channel_id, address)) = resolve_channel(file, api_id, channel)
            {
                object.insert("channel".to_owned(), Value::from(channel_id));
                if let Some(address) = address {
                    object.insert("address".to_owned(), Value::from(address));
                }
            }
        }
        let extensions = read_extensions(file, &pointer, cx);
        let title = operation
            .get("summary")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let links = extensions.links;
        let mut draft = Draft::new(&pointer, format!("{api_id}.{key}"), OPERATION_KIND)
            .title(title)
            .attrs(attrs)
            .variants_at(extensions.variants, extensions.variants_pointer);
        for (rel, to, target) in links {
            draft = draft.link(rel, to, target);
        }
        cx.add(file, draft);
    }
}

fn load_messages(file: &SourceFile, api_id: &str, cx: &mut LoadCx) {
    let base = "/components/messages";
    for key in mapping_keys(file, base) {
        let pointer = yaml_child(base, &key);
        let Some(message) = file.get(&pointer) else {
            continue;
        };
        let payload_pointer = yaml_child(&pointer, "payload");
        let payload = file.get(&payload_pointer);
        if let Some(node_extensions) = file.ext(&payload_pointer)
            && let Some(frame_value) = node_extensions.get("x-puzzle-frame")
        {
            validate_frame(file, &payload_pointer, payload, frame_value, cx);
        }
        let mut attrs = message.clone();
        if let Some(object) = attrs.as_object_mut() {
            object.insert("api".to_owned(), Value::from(api_id));
        }
        let extensions = read_extensions(file, &pointer, cx);
        let title = message
            .get("title")
            .and_then(Value::as_str)
            .or_else(|| message.get("name").and_then(Value::as_str))
            .map(str::to_owned);
        let links = extensions.links;
        let mut draft = Draft::new(&pointer, format!("{api_id}.{key}"), MESSAGE_KIND)
            .title(title)
            .attrs(attrs)
            .variants_at(extensions.variants, extensions.variants_pointer);
        for (rel, to, target) in links {
            draft = draft.link(rel, to, target);
        }
        cx.add(file, draft);
        if let Some(payload) = payload
            && payload.get("$ref").is_none()
        {
            load_payload_schema(file, api_id, &key, &payload_pointer, payload, cx);
        }
    }
}

fn load_payload_schema(
    file: &SourceFile,
    api_id: &str,
    message_key: &str,
    payload_pointer: &str,
    payload: &Value,
    cx: &mut LoadCx,
) {
    let mut attrs = payload.clone();
    if let Some(object) = attrs.as_object_mut() {
        object.insert("api".to_owned(), Value::from(api_id));
    }
    let extensions = read_extensions(file, payload_pointer, cx);
    let title = payload
        .get("title")
        .and_then(Value::as_str)
        .map_or_else(|| format!("{message_key} payload"), str::to_owned);
    let links = extensions.links;
    let mut draft = Draft::new(
        payload_pointer,
        format!("{api_id}.{message_key}.payload"),
        SCHEMA_KIND,
    )
    .title(Some(title))
    .attrs(attrs)
    .variants_at(extensions.variants, extensions.variants_pointer);
    for (rel, to, target) in links {
        draft = draft.link(rel, to, target);
    }
    cx.add(file, draft);
}

fn load_schemas(file: &SourceFile, api_id: &str, cx: &mut LoadCx) {
    let base = "/components/schemas";
    for key in mapping_keys(file, base) {
        let pointer = yaml_child(base, &key);
        let Some(schema) = file.get(&pointer) else {
            continue;
        };
        if let Some(node_extensions) = file.ext(&pointer)
            && let Some(frame_value) = node_extensions.get("x-puzzle-frame")
        {
            validate_frame(file, &pointer, Some(schema), frame_value, cx);
        }
        let mut attrs = schema.clone();
        if let Some(object) = attrs.as_object_mut() {
            object.insert("api".to_owned(), Value::from(api_id));
        }
        let extensions = read_extensions(file, &pointer, cx);
        let title = schema
            .get("title")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let links = extensions.links;
        let mut draft = Draft::new(&pointer, format!("{api_id}.{key}"), SCHEMA_KIND)
            .title(title)
            .attrs(attrs)
            .variants_at(extensions.variants, extensions.variants_pointer);
        for (rel, to, target) in links {
            draft = draft.link(rel, to, target);
        }
        cx.add(file, draft);
    }
}

fn parse_bit_range(text: &str) -> Option<(u32, u32)> {
    let text = text.trim();
    if let Some((high, low)) = text.split_once(':') {
        let high = high.trim().parse::<u32>().ok()?;
        let low = low.trim().parse::<u32>().ok()?;
        (high >= low).then_some((high, low))
    } else {
        let bit = text.parse::<u32>().ok()?;
        Some((bit, bit))
    }
}

fn validate_frame(
    file: &SourceFile,
    schema_pointer: &str,
    schema: Option<&Value>,
    frame_value: &Value,
    cx: &mut LoadCx,
) {
    let frame_pointer = yaml_child(schema_pointer, "x-puzzle-frame");
    let validator = crate::yaml::validator(&frame_schema());
    let mut valid = true;
    for error in validator.iter_errors(frame_value) {
        valid = false;
        let path = error.instance_path().as_str().to_owned();
        let base = if path.is_empty() {
            frame_pointer.clone()
        } else {
            format!("{frame_pointer}{path}")
        };
        let pointer = match error.kind() {
            jsonschema::error::ValidationErrorKind::AdditionalProperties { unexpected } => {
                unexpected
                    .first()
                    .map_or_else(|| base.clone(), |key| yaml_child(&base, key))
            }
            _ => base,
        };
        let shown = if path.is_empty() { "/" } else { path.as_str() };
        cx.error(
            file,
            &pointer,
            codes::E_MODEL_SCHEMA,
            format!("{shown}: {error}"),
        );
    }
    if !valid {
        return;
    }
    let frame = match parse_frame(frame_value) {
        Ok(frame) => frame,
        Err(error) => {
            cx.error(
                file,
                &frame_pointer,
                codes::E_MODEL_SCHEMA,
                format!("invalid x-puzzle-frame: {error}"),
            );
            return;
        }
    };
    if let Some(properties) = schema
        .and_then(|schema| schema.get("properties"))
        .and_then(Value::as_object)
    {
        let declared: BTreeSet<&str> = properties.keys().map(String::as_str).collect();
        let fields: BTreeSet<&str> = frame
            .fields
            .iter()
            .map(|field| field.name.as_str())
            .collect();
        if declared != fields {
            let missing: Vec<&str> = declared.difference(&fields).copied().collect();
            let extra: Vec<&str> = fields.difference(&declared).copied().collect();
            let describe = |names: Vec<&str>| {
                if names.is_empty() {
                    "none".to_owned()
                } else {
                    names.join(", ")
                }
            };
            cx.error(
                file,
                &frame_pointer,
                codes::E_MODEL_PROTO_FRAME,
                format!(
                    "frame fields do not match the schema properties (missing: {}; extra: {})",
                    describe(missing),
                    describe(extra)
                ),
            );
        }
    }
    for (index, field) in frame.fields.iter().enumerate() {
        let field_pointer = format!("{frame_pointer}/fields/{index}");
        if field.bytes.fixed() == Some(0) {
            cx.error(
                file,
                &format!("{field_pointer}/bytes"),
                codes::E_MODEL_PROTO_FRAME,
                format!("field `{}` must be at least one byte long", field.name),
            );
        }
        if let Some(bits) = &field.bits {
            let bytes = field.bytes.fixed().unwrap_or(1);
            let max_bit = bytes.saturating_mul(8);
            let mut ranges: Vec<(u32, u32)> = Vec::new();
            for (bit_index, bit) in bits.iter().enumerate() {
                let bit_pointer = format!("{field_pointer}/bits/{bit_index}/bits");
                let Some((high, low)) = parse_bit_range(&bit.bits) else {
                    cx.error(
                        file,
                        &bit_pointer,
                        codes::E_MODEL_PROTO_FRAME,
                        format!("invalid bit range `{}` for bit `{}`", bit.bits, bit.name),
                    );
                    continue;
                };
                if u64::from(high) >= max_bit {
                    cx.error(
                        file,
                        &bit_pointer,
                        codes::E_MODEL_PROTO_FRAME,
                        format!(
                            "bit range `{}` of `{}` exceeds the {bytes}-byte field",
                            bit.bits, bit.name
                        ),
                    );
                }
                if let Some((other_high, other_low)) = ranges
                    .iter()
                    .find(|&&(other_high, other_low)| low <= other_high && high >= other_low)
                    .copied()
                {
                    cx.error(
                        file,
                        &bit_pointer,
                        codes::E_MODEL_PROTO_FRAME,
                        format!(
                            "bit range `{}` of `{}` overlaps bits {other_low}..={other_high}",
                            bit.bits, bit.name
                        ),
                    );
                }
                ranges.push((high, low));
            }
        }
        if let Some(target) = &field.length_from
            && !frame.fields.iter().any(|field| field.name == *target)
        {
            cx.error(
                file,
                &format!("{field_pointer}/length-from"),
                codes::E_MODEL_PROTO_FRAME,
                format!("length-from `{target}` refers to no field"),
            );
        }
    }
    if let Some(length) = frame.length {
        let fixed_sum = frame
            .fields
            .iter()
            .filter_map(|field| field.bytes.fixed())
            .fold(0u64, u64::saturating_add);
        if length != fixed_sum {
            cx.error(
                file,
                &format!("{frame_pointer}/length"),
                codes::E_MODEL_PROTO_FRAME,
                format!(
                    "frame length {length} does not match the fixed fields ({fixed_sum} bytes)"
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Ws, codes_and_lines};

    #[test]
    fn missing_puzzle_id_is_reported() {
        let errors = Ws::new(&["api/openapi.yaml"])
            .file(
                "model/api/openapi.yaml",
                "openapi: 3.1.0\ninfo: {title: Gateway API, version: 1.0.0}\npaths: {}\n",
            )
            .load()
            .unwrap_err();
        assert_eq!(codes_and_lines(&errors), [(codes::E_MODEL_PROTO_ID, 2)]);
    }

    #[test]
    fn operation_without_id_is_reported() {
        let errors = Ws::new(&["api/openapi.yaml"])
            .file(
                "model/api/openapi.yaml",
                "openapi: 3.1.0\ninfo: {title: Gateway API, version: 1.0.0, x-puzzle-id: gw}\npaths:\n  /readings: {get: {summary: Read}}\n",
            )
            .load()
            .unwrap_err();
        assert_eq!(codes_and_lines(&errors), [(codes::E_MODEL_PROTO_ID, 4)]);
    }

    #[test]
    fn external_ref_is_rejected() {
        let body = "\
openapi: 3.1.0
info: {title: Gateway API, version: 1.0.0, x-puzzle-id: gw}
paths:
  /readings:
    get:
      operationId: listReadings
      responses:
        '200':
          description: ok
          content:
            application/json:
              schema:
                $ref: 'other.yaml#/Reading'
";
        let errors = Ws::new(&["api/openapi.yaml"])
            .file("model/api/openapi.yaml", body)
            .load()
            .unwrap_err();
        assert_eq!(codes_and_lines(&errors), [(codes::E_MODEL_PROTO_REF, 13)]);
    }

    #[test]
    fn unresolved_local_ref_is_rejected() {
        let body = "\
openapi: 3.1.0
info: {title: Gateway API, version: 1.0.0, x-puzzle-id: gw}
paths: {}
components:
  schemas:
    Reading:
      $ref: '#/components/schemas/Missing'
";
        let errors = Ws::new(&["api/openapi.yaml"])
            .file("model/api/openapi.yaml", body)
            .load()
            .unwrap_err();
        assert_eq!(codes_and_lines(&errors), [(codes::E_MODEL_PROTO_REF, 7)]);
    }

    #[test]
    fn frame_fields_must_match_schema_properties() {
        let body = "\
openapi: 3.1.0
info: {title: Gateway API, version: 1.0.0, x-puzzle-id: gw}
paths: {}
components:
  schemas:
    Frame:
      type: object
      properties: {header: {type: integer}}
      x-puzzle-frame: {byte-order: big, fields: [{name: body, bytes: 1}]}
";
        let errors = Ws::new(&["api/openapi.yaml"])
            .file("model/api/openapi.yaml", body)
            .load()
            .unwrap_err();
        assert_eq!(codes_and_lines(&errors), [(codes::E_MODEL_PROTO_FRAME, 9)]);
    }

    #[test]
    fn frame_bits_must_fit_and_not_overlap() {
        let body = "\
openapi: 3.1.0
info: {title: Gateway API, version: 1.0.0, x-puzzle-id: gw}
paths: {}
components:
  schemas:
    Frame:
      x-puzzle-frame:
        byte-order: big
        fields:
          - name: flags
            bytes: 1
            bits:
              - {name: a, bits: \"7\"}
              - {name: b, bits: \"8\"}
              - {name: c, bits: \"7\"}
";
        let errors = Ws::new(&["api/openapi.yaml"])
            .file("model/api/openapi.yaml", body)
            .load()
            .unwrap_err();
        assert_eq!(
            codes_and_lines(&errors),
            [
                (codes::E_MODEL_PROTO_FRAME, 14),
                (codes::E_MODEL_PROTO_FRAME, 15)
            ]
        );
    }

    #[test]
    fn frame_length_from_and_length_are_checked() {
        let body = "\
openapi: 3.1.0
info: {title: Gateway API, version: 1.0.0, x-puzzle-id: gw}
paths: {}
components:
  schemas:
    Frame:
      x-puzzle-frame:
        byte-order: big
        length: 4
        fields:
          - name: header
            bytes: 1
          - name: payload
            bytes: variable
            length-from: len
";
        let errors = Ws::new(&["api/openapi.yaml"])
            .file("model/api/openapi.yaml", body)
            .load()
            .unwrap_err();
        assert_eq!(
            codes_and_lines(&errors),
            [
                (codes::E_MODEL_PROTO_FRAME, 15),
                (codes::E_MODEL_PROTO_FRAME, 9)
            ]
        );
    }

    #[test]
    fn malformed_frame_is_a_schema_error() {
        let body = "\
openapi: 3.1.0
info: {title: Gateway API, version: 1.0.0, x-puzzle-id: gw}
paths: {}
components:
  schemas:
    Frame:
      x-puzzle-frame: {byte-order: middle, fields: [{name: header, bytes: 1}]}
";
        let errors = Ws::new(&["api/openapi.yaml"])
            .file("model/api/openapi.yaml", body)
            .load()
            .unwrap_err();
        assert_eq!(codes_and_lines(&errors), [(codes::E_MODEL_SCHEMA, 7)]);
    }

    #[test]
    fn x_puzzle_links_and_variants_become_links_and_variants() {
        let requirements = "\
format: puzzle-requirements/v1
requirements:
  - {id: REQ-NET-001, text: Publish readings.}
";
        let body = "\
openapi: 3.1.0
info: {title: Gateway API, version: 1.0.0, x-puzzle-id: gw}
paths:
  /readings:
    get:
      operationId: listReadings
      summary: Read
      x-puzzle-variants: [std]
      x-puzzle-links: {verifies: [REQ-NET-001]}
";
        let loaded = Ws::new(&["requirements.yaml", "api/openapi.yaml"])
            .variants(&["std", "pro"])
            .file("model/requirements.yaml", requirements)
            .file("model/api/openapi.yaml", body)
            .load()
            .unwrap();
        let operation = loaded.model.element("gw.listReadings").unwrap();
        assert_eq!(operation.kind, OPERATION_KIND);
        assert_eq!(operation.title.as_deref(), Some("Read"));
        assert_eq!(operation.variants.as_deref(), Some(&["std".to_owned()][..]));
        assert_eq!(operation.attrs["api"], "gw");
        assert_eq!(operation.attrs["method"], "GET");
        assert_eq!(operation.attrs["address"], "/readings");
        assert!(operation.extensions.contains_key("x-puzzle-links"));
        assert!(
            operation
                .links
                .iter()
                .any(|link| link.rel == crate::Rel::Verifies && link.to == "REQ-NET-001")
        );
    }

    #[test]
    fn unknown_link_kind_in_extension_is_a_schema_error() {
        let body = "\
openapi: 3.1.0
info: {title: Gateway API, version: 1.0.0, x-puzzle-id: gw}
paths:
  /readings:
    get:
      operationId: listReadings
      x-puzzle-links: {unknown-rel: [REQ-NET-001]}
";
        let errors = Ws::new(&["api/openapi.yaml"])
            .file("model/api/openapi.yaml", body)
            .load()
            .unwrap_err();
        assert_eq!(codes_and_lines(&errors), [(codes::E_MODEL_SCHEMA, 7)]);
    }

    #[test]
    fn asyncapi_elements_carry_ids_attrs_and_frame() {
        let body = "\
asyncapi: 3.0.0
info: {title: Gateway MQTT, version: 1.0.0, x-puzzle-id: mqtt}
channels:
  readings:
    address: sensors/{serial}/reading
    x-puzzle-variants: [std]
operations:
  publishReading:
    action: send
    channel:
      $ref: '#/channels/readings'
    summary: Publish a reading
components:
  messages:
    ReadingMessage:
      name: ReadingMessage
      title: Reading
      payload:
        $ref: '#/components/schemas/ReadingFrame'
  schemas:
    ReadingFrame:
      type: object
      required: [header, payload]
      properties:
        header: {type: integer}
        payload: {type: string}
      x-puzzle-frame:
        byte-order: big
        fields:
          - {name: header, bytes: 1}
          - {name: payload, bytes: variable, length-from: header}
";
        let loaded = Ws::new(&["api/asyncapi.yaml"])
            .variants(&["std", "pro"])
            .file("model/api/asyncapi.yaml", body)
            .load()
            .unwrap();
        let api = loaded.model.element("mqtt").unwrap();
        assert_eq!(api.kind, API_KIND);
        assert_eq!(api.title.as_deref(), Some("Gateway MQTT"));
        let channel = loaded.model.element("mqtt.readings").unwrap();
        assert_eq!(channel.kind, CHANNEL_KIND);
        assert_eq!(channel.variants.as_deref(), Some(&["std".to_owned()][..]));
        let operation = loaded.model.element("mqtt.publishReading").unwrap();
        assert_eq!(operation.kind, OPERATION_KIND);
        assert_eq!(operation.attrs["action"], "send");
        assert_eq!(operation.attrs["channel"], "mqtt.readings");
        assert_eq!(operation.attrs["address"], "sensors/{serial}/reading");
        let message = loaded.model.element("mqtt.ReadingMessage").unwrap();
        assert_eq!(message.kind, MESSAGE_KIND);
        assert_eq!(message.title.as_deref(), Some("Reading"));
        let schema = loaded.model.element("mqtt.ReadingFrame").unwrap();
        assert_eq!(schema.kind, SCHEMA_KIND);
        assert!(schema.extensions.contains_key("x-puzzle-frame"));
    }
}
