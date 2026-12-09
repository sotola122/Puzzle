// Ported from sotola122/Tessaline src/normalizer-ble.ts (MIT, Copyright sotola122)
//
//! BLE GATT service, characteristic, descriptor and procedure tables.

use indexmap::IndexMap;

use crate::model::{NormalizedFieldTable, NormalizedGenericColumn, NormalizedGenericTable};
use crate::normalize_records::{
    record_array_property, record_property, string_array_property, string_property,
};
use crate::normalize_schema::{
    create_field_table_from_schema_source, is_schema_spec, schema_name_or_type,
};
use crate::value::{Value, js_join};

const fn column(key: &'static str, label: &'static str, code: bool) -> NormalizedGenericColumn {
    NormalizedGenericColumn {
        key,
        label,
        code: if code { Some(true) } else { None },
    }
}

fn service_columns() -> Vec<NormalizedGenericColumn> {
    vec![
        column("name", "Service", false),
        column("uuid", "UUID", true),
        column("type", "Type", true),
        column("description", "Description", false),
    ]
}

fn characteristic_columns() -> Vec<NormalizedGenericColumn> {
    vec![
        column("name", "Characteristic", false),
        column("uuid", "UUID", true),
        column("properties", "Properties", true),
        column("permissions", "Permissions", true),
        column("value", "Value Schema", true),
        column("descriptors", "Descriptors", true),
        column("description", "Description", false),
    ]
}

fn descriptor_columns() -> Vec<NormalizedGenericColumn> {
    vec![
        column("characteristic", "Characteristic", false),
        column("name", "Descriptor", false),
        column("uuid", "UUID", true),
        column("permissions", "Permissions", true),
        column("value", "Value Schema", true),
        column("description", "Description", false),
    ]
}

fn procedure_columns() -> Vec<NormalizedGenericColumn> {
    vec![
        column("name", "Procedure", true),
        column("characteristic", "Characteristic", false),
        column("description", "Description", false),
    ]
}

fn row(pairs: &[(&str, String)]) -> IndexMap<String, String> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), value.clone()))
        .collect()
}

fn text(source: Option<&Value>, key: &str) -> String {
    string_property(source, key).unwrap_or_default().to_owned()
}

fn is_ble(operation: &Value) -> bool {
    operation.get("transport").and_then(Value::as_str) == Some("ble-gatt")
}

/// `normalizeBleGenericTables`.
pub fn normalize_ble_generic_tables(
    spec: &Value,
    operation: &Value,
) -> Vec<NormalizedGenericTable> {
    if !is_ble(operation) {
        return Vec::new();
    }
    let binding = record_property(operation.get("bindings"), "ble-gatt");
    let service = record_property(binding, "service");
    let characteristics = record_array_property(binding, "characteristics");
    let procedures = record_array_property(binding, "procedures");
    let mut tables = Vec::new();

    if let Some(service) = service {
        tables.push(NormalizedGenericTable {
            id: "gatt-service".to_owned(),
            title: "GATT Service".to_owned(),
            columns: service_columns(),
            rows: vec![row(&[
                ("name", service_label(service)),
                ("uuid", text(Some(service), "uuid")),
                ("type", text(Some(service), "type")),
                ("description", text(Some(service), "description")),
            ])],
        });
    }

    if !characteristics.is_empty() {
        tables.push(NormalizedGenericTable {
            id: "gatt-characteristics".to_owned(),
            title: "GATT Characteristics".to_owned(),
            columns: characteristic_columns(),
            rows: characteristics
                .iter()
                .map(|characteristic| {
                    row(&[
                        ("name", characteristic_label(characteristic)),
                        ("uuid", text(Some(characteristic), "uuid")),
                        (
                            "properties",
                            string_array_property(Some(characteristic), "properties").join(", "),
                        ),
                        (
                            "permissions",
                            format_permissions(record_property(
                                Some(characteristic),
                                "permissions",
                            )),
                        ),
                        (
                            "value",
                            format_gatt_value(spec, record_property(Some(characteristic), "value")),
                        ),
                        (
                            "descriptors",
                            record_array_property(Some(characteristic), "descriptors")
                                .into_iter()
                                .map(descriptor_label)
                                .collect::<Vec<_>>()
                                .join(", "),
                        ),
                        ("description", text(Some(characteristic), "description")),
                    ])
                })
                .collect(),
        });
    }

    let descriptor_rows: Vec<_> = characteristics
        .iter()
        .flat_map(|characteristic| {
            record_array_property(Some(characteristic), "descriptors")
                .into_iter()
                .map(|descriptor| {
                    row(&[
                        ("characteristic", characteristic_label(characteristic)),
                        ("name", descriptor_label(descriptor)),
                        ("uuid", text(Some(descriptor), "uuid")),
                        (
                            "permissions",
                            format_permissions(record_property(Some(descriptor), "permissions")),
                        ),
                        (
                            "value",
                            format_gatt_value(spec, record_property(Some(descriptor), "value")),
                        ),
                        ("description", text(Some(descriptor), "description")),
                    ])
                })
                .collect::<Vec<_>>()
        })
        .collect();
    if !descriptor_rows.is_empty() {
        tables.push(NormalizedGenericTable {
            id: "gatt-descriptors".to_owned(),
            title: "GATT Descriptors".to_owned(),
            columns: descriptor_columns(),
            rows: descriptor_rows,
        });
    }

    if !procedures.is_empty() {
        tables.push(NormalizedGenericTable {
            id: "gatt-procedures".to_owned(),
            title: "GATT Procedures".to_owned(),
            columns: procedure_columns(),
            rows: procedures
                .iter()
                .map(|procedure| {
                    row(&[
                        ("name", text(Some(procedure), "name")),
                        ("characteristic", text(Some(procedure), "characteristic")),
                        ("description", text(Some(procedure), "description")),
                    ])
                })
                .collect(),
        });
    }
    tables
}

/// `normalizeBleMessageTables`: one value table per characteristic that
/// declares a schema, then one per such descriptor.
pub fn normalize_ble_message_tables(spec: &Value, operation: &Value) -> Vec<NormalizedFieldTable> {
    if !is_ble(operation) {
        return Vec::new();
    }
    let binding = record_property(operation.get("bindings"), "ble-gatt");
    let characteristics = record_array_property(binding, "characteristics");

    let mut tables = Vec::new();
    let mut count = 0;
    for characteristic in &characteristics {
        if let Some(schema) = read_schema(record_property(Some(characteristic), "value")) {
            count += 1;
            tables.push(create_field_table_from_schema_source(
                spec,
                &format!("characteristic-value.{count}"),
                "Characteristic Value",
                schema,
            ));
        }
    }
    let mut count = 0;
    for characteristic in &characteristics {
        for descriptor in record_array_property(Some(characteristic), "descriptors") {
            if let Some(schema) = read_schema(record_property(Some(descriptor), "value")) {
                count += 1;
                tables.push(create_field_table_from_schema_source(
                    spec,
                    &format!("descriptor-value.{count}"),
                    "Descriptor Value",
                    schema,
                ));
            }
        }
    }
    tables
}

/// `readSchema`: a non-empty schema name, or an object schema with a string `type`.
fn read_schema(value: Option<&Value>) -> Option<&Value> {
    let schema = value?.get("schema")?;
    match schema {
        Value::Str(name) if !name.is_empty() => Some(schema),
        Value::Map(_) if is_schema_spec(schema) => Some(schema),
        _ => None,
    }
}

fn service_label(service: &Value) -> String {
    string_property(Some(service), "name")
        .or_else(|| string_property(Some(service), "uuid"))
        .unwrap_or_default()
        .to_owned()
}

fn characteristic_label(characteristic: &Value) -> String {
    string_property(Some(characteristic), "name")
        .or_else(|| string_property(Some(characteristic), "id"))
        .or_else(|| string_property(Some(characteristic), "uuid"))
        .unwrap_or_default()
        .to_owned()
}

fn descriptor_label(descriptor: &Value) -> String {
    string_property(Some(descriptor), "name")
        .or_else(|| string_property(Some(descriptor), "uuid"))
        .unwrap_or_default()
        .to_owned()
}

fn format_permissions(permissions: Option<&Value>) -> String {
    let Some(Value::Map(entries)) = permissions else {
        return String::new();
    };
    entries
        .iter()
        .map(|(key, value)| {
            let shown = match value {
                Value::Seq(items) => js_join(items, "+"),
                other => other.js_string(),
            };
            format!("{key}:{shown}")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn format_gatt_value(spec: &Value, value: Option<&Value>) -> String {
    let labeled = |label: &str, key: &str| {
        string_property(value, key)
            .filter(|v| !v.is_empty())
            .map(|v| format!("{label}={v}"))
    };
    [
        read_schema(value).map(|schema| schema_name_or_type(Some(spec), schema)),
        string_property(value, "contentType").map(str::to_owned),
        labeled("format", "format"),
        labeled("byteOrder", "byteOrder"),
        labeled("unit", "unit"),
    ]
    .into_iter()
    .flatten()
    .filter(|piece| !piece.is_empty())
    .collect::<Vec<_>>()
    .join(" / ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(text: &str) -> Value {
        crate::parser::parse_spec(text, "t").unwrap()
    }

    #[test]
    fn permissions_and_values_are_formatted() {
        let operation = spec(
            "transport: ble-gatt\nbindings:\n  ble-gatt:\n    service: {uuid: '181A'}\n    characteristics:\n      - uuid: '2A6E'\n        properties: [read, notify]\n        permissions: {read: [encrypted, authenticated], write: open}\n        value: {schema: {type: integer}, contentType: x/y, format: sint16, unit: C}\n",
        );
        let tables = normalize_ble_generic_tables(&operation, &operation);
        assert_eq!(tables[0].rows[0]["name"], "181A");
        let characteristic = &tables[1].rows[0];
        assert_eq!(characteristic["name"], "2A6E");
        assert_eq!(characteristic["properties"], "read, notify");
        assert_eq!(
            characteristic["permissions"],
            "read:encrypted+authenticated, write:open"
        );
        assert_eq!(
            characteristic["value"],
            "integer / x/y / format=sint16 / unit=C"
        );
        let values = normalize_ble_message_tables(&operation, &operation);
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].id, "characteristic-value.1");
    }
}
