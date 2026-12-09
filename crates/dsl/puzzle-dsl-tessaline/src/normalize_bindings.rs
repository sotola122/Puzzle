// Ported from sotola122/Tessaline src/normalizer-bindings.ts (MIT, Copyright sotola122)
//
//! Address, binding, delivery and retry rows.

use crate::model::{KeyValueRow, NormalizedAddress};
use crate::normalize_records::{flatten_value_rows, record_property, string_property};
use crate::value::Value;

fn address_label(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "path" => "Path",
        "topic" => "Topic",
        "url" => "URL",
        "serviceMethod" => "Service Method",
        "method" => "Method",
        "filePath" => "File Path",
        "queue" => "Queue",
        "exchange" => "Exchange",
        "gattService" => "GATT Service UUID",
        "gattCharacteristic" => "GATT Characteristic UUID",
        _ => return None,
    })
}

/// `normalizeAddress`.
pub fn normalize_address(operation: &Value) -> Option<NormalizedAddress> {
    let address = operation.get("address").filter(|a| a.is_record())?;
    let kind = address.get("kind").map_or_default(Value::js_string);
    Some(NormalizedAddress {
        value: address.get("value").map_or_default(Value::js_string),
        method: string_property(Some(address), "method")
            .map(str::to_owned)
            .or_else(|| infer_method_like_label(operation)),
        label: address_label(&kind).map_or_else(|| kind.clone(), str::to_owned),
        kind,
    })
}

/// `normalizeBindingRows`: the bindings, then delivery and retry.
pub fn normalize_binding_rows(operation: &Value) -> Vec<KeyValueRow> {
    let bindings = operation.get("bindings");
    let mut rows = if operation.get("transport").and_then(Value::as_str) == Some("ble-gatt") {
        flatten_ble_gatt_binding_rows(bindings.and_then(|b| b.get("ble-gatt")))
    } else {
        match bindings {
            Some(Value::Map(entries)) => entries
                .iter()
                .flat_map(|(key, value)| flatten_value_rows(Some(value), key))
                .collect(),
            _ => Vec::new(),
        }
    };
    rows.extend(flatten_value_rows(operation.get("delivery"), "delivery"));
    rows.extend(flatten_value_rows(operation.get("retry"), "retry"));
    rows
}

/// `normalizeDeliveryRows`.
pub fn normalize_delivery_rows(operation: &Value) -> Vec<KeyValueRow> {
    normalize_policy_rows(operation, "delivery")
}

/// `normalizeRetryRows`.
pub fn normalize_retry_rows(operation: &Value) -> Vec<KeyValueRow> {
    normalize_policy_rows(operation, "retry")
}

fn infer_method_like_label(operation: &Value) -> Option<String> {
    let transport = operation.get("transport").and_then(Value::as_str)?;
    let binding = operation.get("bindings").and_then(|b| b.get(transport));
    let upper = |key: &str, fallback: &str| {
        string_property(binding, key)
            .unwrap_or(fallback)
            .to_uppercase()
    };
    Some(match transport {
        "mqtt" => upper("direction", "message"),
        "websocket" => "CONNECT".to_owned(),
        "sse" => "STREAM".to_owned(),
        "kafka" => upper("direction", "event"),
        "amqp" => upper("direction", "publish"),
        "grpc" => upper("mode", "RPC"),
        "graphql" => upper("operationType", "graphql"),
        "jsonrpc" => "CALL".to_owned(),
        "file" => upper("direction", "file"),
        "ble-gatt" => "GATT".to_owned(),
        _ => return None,
    })
}

fn flatten_ble_gatt_binding_rows(binding: Option<&Value>) -> Vec<KeyValueRow> {
    let mut rows = Vec::new();
    if let Some(role) = string_property(binding, "role").filter(|r| !r.is_empty()) {
        rows.push(KeyValueRow {
            key: "ble-gatt.role".to_owned(),
            value: role.to_owned(),
            code: Some(true),
        });
    }
    rows.extend(flatten_value_rows(
        record_property(binding, "service"),
        "ble-gatt.service",
    ));
    rows.extend(flatten_value_rows(
        record_property(binding, "connection"),
        "ble-gatt.connection",
    ));
    rows
}

fn normalize_policy_rows(operation: &Value, policy_key: &str) -> Vec<KeyValueRow> {
    let mut rows = flatten_value_rows(operation.get(policy_key), policy_key);
    if let Some(Value::Map(bindings)) = operation.get("bindings") {
        for (binding_key, binding) in bindings {
            rows.extend(flatten_value_rows(
                record_property(Some(binding), policy_key),
                &format!("{binding_key}.{policy_key}"),
            ));
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(text: &str) -> Value {
        crate::parser::parse_spec(text, "t").unwrap()
    }

    #[test]
    fn method_like_labels_follow_the_transport() {
        let cases = [
            (
                "transport: mqtt\nbindings: {mqtt: {direction: publish}}",
                "PUBLISH",
            ),
            ("transport: mqtt", "MESSAGE"),
            ("transport: websocket", "CONNECT"),
            ("transport: grpc\nbindings: {grpc: {mode: unary}}", "UNARY"),
            ("transport: grpc", "RPC"),
            ("transport: graphql", "GRAPHQL"),
            ("transport: jsonrpc", "CALL"),
        ];
        for (source, expected) in cases {
            let operation = op(&format!("{source}\naddress: {{kind: topic, value: x}}"));
            assert_eq!(
                normalize_address(&operation).unwrap().method.as_deref(),
                Some(expected),
                "{source}"
            );
        }
        let http = op("transport: http\naddress: {kind: path, value: /x}");
        assert_eq!(normalize_address(&http).unwrap().method, None);
        let explicit = op("transport: mqtt\naddress: {kind: topic, value: x, method: SUB}");
        assert_eq!(
            normalize_address(&explicit).unwrap().method.as_deref(),
            Some("SUB")
        );
    }

    #[test]
    fn address_labels_fall_back_to_the_kind() {
        let known = op("transport: http\naddress: {kind: serviceMethod, value: x}");
        assert_eq!(normalize_address(&known).unwrap().label, "Service Method");
        let other = op("transport: http\naddress: {kind: custom, value: x}");
        assert_eq!(normalize_address(&other).unwrap().label, "custom");
    }

    #[test]
    fn delivery_rows_include_binding_policies() {
        let operation = op(
            "delivery: {mode: atLeastOnce}\nbindings:\n  mqtt:\n    qos: 1\n    delivery: {ttl: 60s}\n",
        );
        let delivery: Vec<_> = normalize_delivery_rows(&operation)
            .into_iter()
            .map(|r| (r.key, r.value))
            .collect();
        assert_eq!(
            delivery,
            [
                ("delivery.mode".to_owned(), "atLeastOnce".to_owned()),
                ("mqtt.delivery.ttl".to_owned(), "60s".to_owned()),
            ]
        );
        let bindings: Vec<_> = normalize_binding_rows(&operation)
            .into_iter()
            .map(|r| r.key)
            .collect();
        assert_eq!(bindings, ["mqtt.qos", "mqtt.delivery.ttl", "delivery.mode"]);
    }
}
