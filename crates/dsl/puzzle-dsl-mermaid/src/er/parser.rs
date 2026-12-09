// Ported from sotola122/beautiful-mermaid src/er/parser.ts (MIT, Copyright (c) 2026 Craft Docs; fork
// maintained by sotola122).

use indexmap::IndexMap;

use super::types::{Cardinality, ErAttribute, ErDiagram, ErEntity, ErRelationship};
use crate::text::normalize_br_tags;

/// `parseErDiagram`: `lines` are the trimmed, non-comment lines; the first is the header.
#[allow(clippy::expect_used, reason = "invariant: current entity")]
pub fn parse_er(lines: &[String]) -> ErDiagram {
    let mut entities: IndexMap<String, ErEntity> = IndexMap::new();
    let mut relationships: Vec<ErRelationship> = Vec::new();
    let mut current: Option<String> = None;

    for line in lines.iter().skip(1) {
        if let Some(id) = &current {
            if line == "}" {
                current = None;
                continue;
            }
            if let Some(attr) = parse_attribute(line) {
                entities
                    .get_mut(id)
                    .expect("current entity")
                    .attributes
                    .push(attr);
            }
            continue;
        }

        if let Some(c) = re!(r"^(\S+)\s*\{$").captures(line) {
            let id = c[1].to_owned();
            ensure_entity(&mut entities, &id);
            current = Some(id);
            continue;
        }

        if let Some(rel) = parse_relationship_line(line) {
            ensure_entity(&mut entities, &rel.entity1);
            ensure_entity(&mut entities, &rel.entity2);
            relationships.push(rel);
        }
    }
    ErDiagram {
        entities: entities.into_values().collect(),
        relationships,
    }
}

fn ensure_entity(map: &mut IndexMap<String, ErEntity>, id: &str) {
    map.entry(id.to_owned()).or_insert_with(|| ErEntity {
        id: id.to_owned(),
        label: id.to_owned(),
        attributes: Vec::new(),
    });
}

fn parse_attribute(line: &str) -> Option<ErAttribute> {
    let c = re!(r"^(\S+)\s+(\S+)(?:\s+(.+))?$").captures(line)?;
    let type_ = c[1].to_owned();
    let name = c[2].to_owned();
    let rest = c.get(3).map_or("", |m| m.as_str().trim());

    let comment = re!(r#""([^"]*)""#)
        .captures(rest)
        .map(|m| normalize_br_tags(&m[1]));
    let without = re!(r#""[^"]*""#).replace(rest, "");
    let mut keys = Vec::new();
    for part in re!(r"\s+").split(without.trim()) {
        let upper = part.to_uppercase();
        if upper == "PK" || upper == "FK" || upper == "UK" {
            keys.push(upper);
        }
    }
    Some(ErAttribute {
        type_,
        name,
        keys,
        comment,
    })
}

fn parse_relationship_line(line: &str) -> Option<ErRelationship> {
    let c = re!(r"^(\S+)\s+([|o}{]+(?:--|\.\.)[|o}{]+)\s+(\S+)\s*:\s*(.+)$").captures(line)?;
    let entity1 = c[1].to_owned();
    let cardinality_str = c[2].to_owned();
    let entity2 = c[3].to_owned();
    let raw = c[4].trim();
    let raw = re!(r#"^["']|["']$"#).replace_all(raw, "").into_owned();
    let label = normalize_br_tags(&raw);

    let l = re!(r"^([|o}{]+)(--|\.\.?)([|o}{]+)$").captures(&cardinality_str)?;
    let c1 = parse_cardinality(&l[1])?;
    let c2 = parse_cardinality(&l[3])?;
    Some(ErRelationship {
        entity1,
        entity2,
        cardinality1: c1,
        cardinality2: c2,
        label,
        identifying: &l[2] == "--",
    })
}

fn parse_cardinality(text: &str) -> Option<Cardinality> {
    let mut chars: Vec<char> = text.chars().collect();
    chars.sort_unstable();
    let sorted: String = chars.into_iter().collect();
    match sorted.as_str() {
        "||" => Some(Cardinality::One),
        "o|" => Some(Cardinality::ZeroOne),
        "|}" | "{|" => Some(Cardinality::Many),
        "{o" | "o{" => Some(Cardinality::ZeroMany),
        _ => None,
    }
}
