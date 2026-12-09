//! Table selection (`include.tables`), a Puzzle addition.
//!
//! Every table of an operation has an id; `include.tables` lists the ids to
//! draw, in drawing order. The ids come from Tessaline's table kinds:
//!
//! | id | table |
//! | --- | --- |
//! | `overview` | Operation Overview (one per spec, before the operations) |
//! | `address` | Address |
//! | `metadata` | Operation Metadata |
//! | `bindings` | Bindings |
//! | `delivery` | Delivery |
//! | `retry` | Retry |
//! | `gatt-service`, `gatt-characteristics`, `gatt-descriptors`, `gatt-procedures` | the BLE GATT tables |
//! | `parameters` | every parameter group; `parameters.<group>` (`parameters.path`) one group |
//! | `request`, `response`, `message` | the single message tables |
//! | `messages` | every table of the `messages` list; `messages.<n>` the n-th (from 1) |
//! | `characteristic-value`, `descriptor-value` | the BLE value tables; `.<n>` the n-th (from 1) |
//! | `responses` | Responses |
//! | `errors` | Errors |
//! | `examples` | Examples |

/// Ids of the tables that exist once per operation.
const SINGLE: [&str; 16] = [
    "overview",
    "address",
    "metadata",
    "bindings",
    "delivery",
    "retry",
    "gatt-service",
    "gatt-characteristics",
    "gatt-descriptors",
    "gatt-procedures",
    "request",
    "response",
    "message",
    "responses",
    "errors",
    "examples",
];
/// Ids that stand for a family: the bare id selects all, `<id>.<suffix>` one.
const FAMILIES: [&str; 4] = [
    "parameters",
    "messages",
    "characteristic-value",
    "descriptor-value",
];

/// Every selector `include.tables` accepts, for messages. `<n>` and
/// `<group>` stand for a suffix.
pub const SELECTORS: [&str; 20] = [
    "overview",
    "address",
    "metadata",
    "bindings",
    "delivery",
    "retry",
    "gatt-service",
    "gatt-characteristics",
    "gatt-descriptors",
    "gatt-procedures",
    "parameters[.<group>]",
    "request",
    "response",
    "message",
    "messages[.<n>]",
    "characteristic-value[.<n>]",
    "descriptor-value[.<n>]",
    "responses",
    "errors",
    "examples",
];

/// True if `selector` names a table kind (the table may still be absent from
/// a given operation).
pub fn is_known_selector(selector: &str) -> bool {
    if SINGLE.contains(&selector) {
        return true;
    }
    FAMILIES.iter().any(|family| {
        selector == *family
            || selector
                .strip_prefix(family)
                .and_then(|rest| rest.strip_prefix('.'))
                .is_some_and(|suffix| !suffix.is_empty())
    })
}

fn matches(id: &str, selector: &str) -> bool {
    id == selector
        || id
            .strip_prefix(selector)
            .is_some_and(|rest| rest.starts_with('.'))
}

/// The items selected by `selectors`, in the order of the selectors (a table
/// is drawn once, at its first selector). `None` keeps every item in its
/// natural order.
pub fn select<T>(items: Vec<(String, T)>, selectors: Option<&[String]>) -> Vec<T> {
    let Some(selectors) = selectors else {
        return items.into_iter().map(|(_, item)| item).collect();
    };
    let mut slots: Vec<Option<(String, T)>> = items.into_iter().map(Some).collect();
    let mut out = Vec::new();
    for selector in selectors {
        for slot in &mut slots {
            if slot.as_ref().is_some_and(|(id, _)| matches(id, selector))
                && let Some((_, item)) = slot.take()
            {
                out.push(item);
            }
        }
    }
    out
}

/// Whether the spec-level overview table is drawn.
pub fn overview_selected(selectors: Option<&[String]>) -> bool {
    selectors.is_none_or(|all| all.iter().any(|s| s == "overview"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items() -> Vec<(String, &'static str)> {
        vec![
            ("address".into(), "A"),
            ("parameters.path".into(), "P1"),
            ("parameters.query".into(), "P2"),
            ("request".into(), "R"),
            ("messages.1".into(), "M1"),
            ("messages.2".into(), "M2"),
            ("errors".into(), "E"),
        ]
    }

    fn pick(selectors: &[&str]) -> Vec<&'static str> {
        let owned: Vec<String> = selectors.iter().map(|s| (*s).to_owned()).collect();
        select(items(), Some(&owned))
    }

    #[test]
    fn tables_follow_the_order_of_the_selectors() {
        assert_eq!(pick(&["errors", "address"]), ["E", "A"]);
        assert_eq!(pick(&["parameters"]), ["P1", "P2"]);
        assert_eq!(pick(&["parameters.query"]), ["P2"]);
        assert_eq!(pick(&["messages.2", "messages"]), ["M2", "M1"]);
        assert_eq!(pick(&["address", "address"]), ["A"]);
        assert_eq!(pick(&["retry"]), Vec::<&str>::new());
        assert_eq!(pick(&["param"]), Vec::<&str>::new());
        let all: Vec<_> = select(items(), None);
        assert_eq!(all.len(), 7);
    }

    #[test]
    fn selector_names_are_validated() {
        for ok in [
            "overview",
            "address",
            "parameters",
            "parameters.path",
            "messages.3",
            "characteristic-value.1",
            "examples",
        ] {
            assert!(is_known_selector(ok), "{ok}");
        }
        for bad in [
            "",
            "tables",
            "parameters.",
            "address.1",
            "Parameters",
            "errors.x",
        ] {
            assert!(!is_known_selector(bad), "{bad}");
        }
    }
}
