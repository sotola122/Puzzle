// Ported from sotola122/beautiful-mermaid src/class/parser.ts (MIT, Copyright (c) 2026 Craft Docs; fork
// maintained by sotola122).

use indexmap::IndexMap;

use super::types::{
    ClassDiagram, ClassMember, ClassNode, ClassRelationship, MarkerAt, RelationshipType,
};
use crate::text::normalize_br_tags;

/// `parseClassDiagram`: `lines` are the trimmed, non-comment lines; the first is the header.
#[allow(clippy::expect_used, reason = "invariant: current class")]
pub fn parse_class(lines: &[String]) -> ClassDiagram {
    let mut class_map: IndexMap<String, ClassNode> = IndexMap::new();
    let mut relationships: Vec<ClassRelationship> = Vec::new();
    let mut current_class: Option<String> = None;
    let mut brace_depth = 0u32;
    let mut in_namespace = false;

    for line in lines.iter().skip(1) {
        if let Some(name) = current_class.clone()
            && brace_depth > 0
        {
            if line == "}" {
                brace_depth -= 1;
                if brace_depth == 0 {
                    current_class = None;
                }
                continue;
            }
            let cls = class_map.get_mut(&name).expect("current class");
            if let Some(c) = re!(r"^<<([A-Za-z0-9_]+)>>$").captures(line) {
                cls.annotation = Some(c[1].to_owned());
                continue;
            }
            if let Some(member) = parse_member(line) {
                if member.is_method {
                    cls.methods.push(member);
                } else {
                    cls.attributes.push(member);
                }
            }
            continue;
        }

        if re!(r"^namespace\s+(\S+)\s*\{$").is_match(line) {
            in_namespace = true;
            continue;
        }
        if line == "}" && in_namespace {
            in_namespace = false;
            continue;
        }

        if let Some(c) = re!(r"^class\s+(\S+?)(?:\s*~([A-Za-z0-9_]+)~)?\s*\{$").captures(line) {
            let id = c[1].to_owned();
            let generic = c.get(2).map(|m| m.as_str().to_owned());
            let cls = ensure_class(&mut class_map, &id);
            if let Some(g) = generic.filter(|g| !g.is_empty()) {
                cls.label = format!("{id}<{g}>");
            }
            current_class = Some(id);
            brace_depth = 1;
            continue;
        }

        if let Some(c) = re!(r"^class\s+(\S+?)(?:\s*~([A-Za-z0-9_]+)~)?\s*$").captures(line) {
            let id = c[1].to_owned();
            let generic = c.get(2).map(|m| m.as_str().to_owned());
            let cls = ensure_class(&mut class_map, &id);
            if let Some(g) = generic.filter(|g| !g.is_empty()) {
                cls.label = format!("{id}<{g}>");
            }
            continue;
        }

        if let Some(c) = re!(r"^class\s+(\S+?)\s*\{\s*<<([A-Za-z0-9_]+)>>\s*\}$").captures(line) {
            let cls = ensure_class(&mut class_map, &c[1]);
            cls.annotation = Some(c[2].to_owned());
            continue;
        }

        if let Some(c) = re!(r"^(\S+?)\s*:\s*(.+)$").captures(line) {
            let rest = c[2].to_owned();
            if !re!(r"<\|--|--|\*--|o--|-->|\.\.>|\.\.\|>").is_match(&rest) {
                let cls = ensure_class(&mut class_map, &c[1]);
                if let Some(member) = parse_member(&rest) {
                    if member.is_method {
                        cls.methods.push(member);
                    } else {
                        cls.attributes.push(member);
                    }
                }
                continue;
            }
        }

        if let Some(rel) = parse_relationship(line) {
            ensure_class(&mut class_map, &rel.from.clone());
            ensure_class(&mut class_map, &rel.to.clone());
            relationships.push(rel);
        }
    }

    ClassDiagram {
        classes: class_map.into_values().collect(),
        relationships,
    }
}

fn ensure_class<'a>(map: &'a mut IndexMap<String, ClassNode>, id: &str) -> &'a mut ClassNode {
    map.entry(id.to_owned()).or_insert_with(|| ClassNode {
        id: id.to_owned(),
        label: id.to_owned(),
        annotation: None,
        attributes: Vec::new(),
        methods: Vec::new(),
    })
}

fn non_empty(text: Option<&str>) -> Option<String> {
    text.map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
}

fn parse_member(line: &str) -> Option<ClassMember> {
    let trimmed = line.trim();
    let trimmed = trimmed.strip_suffix(';').unwrap_or(trimmed);
    if trimmed.is_empty() {
        return None;
    }

    let mut visibility = String::new();
    let mut rest = trimmed.to_owned();
    if let Some(first) = rest.chars().next()
        && matches!(first, '+' | '-' | '#' | '~')
    {
        visibility = first.to_string();
        rest = rest[first.len_utf8()..].trim().to_owned();
    }

    if let Some(c) = re!(r"^(.+?)\(([^)]*)\)(?:\s*(.+))?$").captures(&rest) {
        let name = c[1].trim().to_owned();
        let params = non_empty(c.get(2).map(|m| m.as_str()));
        let type_ = non_empty(c.get(3).map(|m| m.as_str()));
        let is_static = name.ends_with('$') || rest.contains('$');
        let is_abstract = name.ends_with('*') || rest.contains('*');
        let name = name.strip_suffix(['$', '*']).unwrap_or(&name).to_owned();
        return Some(ClassMember {
            visibility,
            name,
            type_,
            is_static,
            is_abstract,
            is_method: true,
            params,
        });
    }

    let parts: Vec<&str> = re!(r"\s+").split(&rest).collect();
    let (name, type_) = if parts.len() >= 2 {
        (parts[1..].join(" "), Some(parts[0].to_owned()))
    } else {
        (
            parts.first().map_or(rest.clone(), |p| (*p).to_owned()),
            None,
        )
    };
    let is_static = name.ends_with('$');
    let is_abstract = name.ends_with('*');
    Some(ClassMember {
        visibility,
        name: name.strip_suffix(['$', '*']).unwrap_or(&name).to_owned(),
        type_: type_.filter(|t| !t.is_empty()),
        is_static,
        is_abstract,
        is_method: false,
        params: None,
    })
}

fn parse_relationship(line: &str) -> Option<ClassRelationship> {
    let c = re!(
        r#"^(\S+?)\s+(?:"([^"]*?)"\s+)?(<\|--|<\|\.\.|\*--|o--|-->|--\*|--o|--\|>|\.\.>|\.\.\|>|<--|<\.\.?|--)\s+(?:"([^"]*?)"\s+)?(\S+?)(?:\s*:\s*(.+))?$"#
    )
    .captures(line)?;
    let from = c[1].to_owned();
    let from_cardinality = c
        .get(2)
        .filter(|m| !m.as_str().is_empty())
        .map(|m| normalize_br_tags(m.as_str()));
    let arrow = c[3].trim();
    let to_cardinality = c
        .get(4)
        .filter(|m| !m.as_str().is_empty())
        .map(|m| normalize_br_tags(m.as_str()));
    let to = c[5].to_owned();
    let label = non_empty(c.get(6).map(|m| m.as_str())).map(|l| normalize_br_tags(&l));
    let (type_, marker_at) = parse_arrow(arrow)?;
    Some(ClassRelationship {
        from,
        to,
        type_,
        marker_at,
        label,
        from_cardinality,
        to_cardinality,
    })
}

fn parse_arrow(arrow: &str) -> Option<(RelationshipType, MarkerAt)> {
    use MarkerAt::{From, To};
    use RelationshipType::{
        Aggregation, Association, Composition, Dependency, Inheritance, Realization,
    };
    Some(match arrow.trim() {
        "<|--" => (Inheritance, From),
        "--|>" => (Inheritance, To),
        "<|.." => (Realization, From),
        "..|>" => (Realization, To),
        "*--" => (Composition, From),
        "--*" => (Composition, To),
        "o--" => (Aggregation, From),
        "--o" => (Aggregation, To),
        "-->" => (Association, To),
        "<--" => (Association, From),
        "..>" => (Dependency, To),
        "<.." => (Dependency, From),
        "--" => (Association, To),
        _ => return None,
    })
}
