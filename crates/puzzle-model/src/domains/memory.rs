//! `puzzle-memory/v1` (spec section 10): address spaces with regions and
//! memory-mapped register blocks with registers and fields.

use puzzle_diag::codes;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{CheckCx, Domain, Draft, Links, LoadCx, format_is};
use crate::docs::DocIndex;
use crate::model::{Element, Model};
use crate::source::SourceFile;

pub(crate) const FORMAT: &str = "puzzle-memory/v1";
pub(crate) const KIND_SPACE: &str = "memory.space";
pub(crate) const KIND_REGION: &str = "memory.region";
pub(crate) const KIND_REGISTER_BLOCK: &str = "memory.register-block";
pub(crate) const KIND_REGISTER: &str = "memory.register";
pub(crate) const KIND_FIELD: &str = "memory.field";

/// A `puzzle-memory/v1` file.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
struct MemoryFile {
    /// `puzzle-memory/v1`.
    #[allow(dead_code, reason = "checked by the schema's const")]
    format: String,
    #[serde(default)]
    spaces: Vec<Space>,
    #[serde(default)]
    register_blocks: Vec<RegisterBlock>,
}

/// An address space.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
struct Space {
    id: String,
    #[serde(default)]
    title: Option<String>,
    base: Address,
    size: Address,
    #[serde(default)]
    regions: Vec<Region>,
    #[serde(default)]
    variants: Option<Vec<String>>,
    #[serde(default)]
    links: Option<Links>,
}

/// A region of a space: exactly one of `size` and `end`.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
enum Region {
    Sized(RegionSized),
    Ended(RegionEnded),
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
struct RegionSized {
    id: String,
    #[serde(default)]
    title: Option<String>,
    start: Address,
    size: Address,
    #[serde(default)]
    kind: RegionKind,
    #[serde(default)]
    tone: Option<RegionTone>,
    #[serde(default)]
    access: Option<Access>,
    #[serde(default)]
    description: Option<String>,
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
struct RegionEnded {
    id: String,
    #[serde(default)]
    title: Option<String>,
    start: Address,
    /// The inclusive end address of the region.
    end: Address,
    #[serde(default)]
    kind: RegionKind,
    #[serde(default)]
    tone: Option<RegionTone>,
    #[serde(default)]
    access: Option<Access>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    variants: Option<Vec<String>>,
    #[serde(default)]
    links: Option<Links>,
}

impl Region {
    fn id(&self) -> &str {
        match self {
            Region::Sized(region) => &region.id,
            Region::Ended(region) => &region.id,
        }
    }

    fn title(&self) -> Option<&str> {
        match self {
            Region::Sized(region) => region.title.as_deref(),
            Region::Ended(region) => region.title.as_deref(),
        }
    }

    fn variants(&self) -> Option<Vec<String>> {
        match self {
            Region::Sized(region) => region.variants.clone(),
            Region::Ended(region) => region.variants.clone(),
        }
    }

    fn links(&self) -> Option<&Links> {
        match self {
            Region::Sized(region) => region.links.as_ref(),
            Region::Ended(region) => region.links.as_ref(),
        }
    }
}

/// A register block.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
struct RegisterBlock {
    id: String,
    #[serde(default)]
    title: Option<String>,
    base: Address,
    #[serde(default = "default_width")]
    width: u32,
    #[serde(default)]
    registers: Vec<Register>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    variants: Option<Vec<String>>,
    #[serde(default)]
    links: Option<Links>,
}

fn default_width() -> u32 {
    32
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
struct Register {
    id: String,
    offset: Address,
    #[serde(default)]
    access: Option<Access>,
    #[serde(default)]
    reset: Option<Address>,
    #[serde(default)]
    fields: Vec<Field>,
    #[serde(default)]
    description: Option<String>,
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
struct Field {
    id: String,
    /// `<hi>:<lo>` or `<bit>`.
    #[schemars(regex(pattern = r"^[0-9]+(:[0-9]+)?$"))]
    bits: String,
    #[serde(default)]
    access: Option<Access>,
    #[serde(default)]
    reset: Option<Address>,
    #[serde(default)]
    values: Vec<FieldValue>,
    #[serde(default)]
    description: Option<String>,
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
struct FieldValue {
    value: Address,
    meaning: String,
}

/// An address: a non-negative integer or a `"0x..."` string.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
enum Address {
    Number(u64),
    Hex(HexString),
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(transparent)]
#[allow(
    dead_code,
    reason = "fields are read through attrs; the struct defines the schema"
)]
struct HexString(#[schemars(regex(pattern = r"^0[xX][0-9a-fA-F]+$"))] String);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[allow(dead_code, reason = "the enum defines the schema")]
pub(crate) enum RegionKind {
    Flash,
    Ram,
    Rom,
    Peripheral,
    Partition,
    Reserved,
    #[default]
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[allow(dead_code, reason = "the enum defines the schema")]
pub(crate) enum RegionTone {
    Accent,
    Data,
    Muted,
    Fixed,
    Note,
    Warn,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[allow(dead_code, reason = "the enum defines the schema")]
pub(crate) enum Access {
    R,
    Rw,
    Rx,
    Rwx,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Memory;

/// Renames the `anyOf` schemars emits for untagged enums to `oneOf`: every
/// untagged enum here has mutually exclusive variants (integer or hex string;
/// `size` or `end`, each with `deny_unknown_fields`).
fn one_of(mut value: Value) -> Value {
    match &mut value {
        Value::Object(map) => {
            if let Some(branches) = map.remove("anyOf") {
                map.insert("oneOf".to_owned(), branches);
            }
            for item in map.values_mut() {
                *item = one_of(std::mem::take(item));
            }
        }
        Value::Array(items) => {
            for item in items {
                *item = one_of(std::mem::take(item));
            }
        }
        _ => {}
    }
    value
}

impl Domain for Memory {
    fn name(&self) -> &'static str {
        "memory"
    }

    fn detects(&self, root: &Value) -> bool {
        format_is(root, FORMAT)
    }

    fn schema(&self) -> Value {
        one_of(crate::schema::file_schema::<MemoryFile>(
            FORMAT,
            "Puzzle memory (puzzle-memory/v1)",
        ))
    }

    fn load(&self, file: &SourceFile, cx: &mut LoadCx) {
        let doc: MemoryFile = match file.parse() {
            Ok(doc) => doc,
            Err(diagnostic) => return cx.push(diagnostic),
        };
        for (space_index, space) in doc.spaces.iter().enumerate() {
            let pointer = format!("/spaces/{space_index}");
            cx.add(
                file,
                Draft::new(&pointer, &space.id, KIND_SPACE)
                    .title(space.title.clone())
                    .attrs(file.attrs(&pointer, &["id", "variants", "links"]))
                    .variants(space.variants.clone())
                    .links(space.links.as_ref()),
            );
            for (region_index, region) in space.regions.iter().enumerate() {
                let region_pointer = format!("{pointer}/regions/{region_index}");
                let id = format!("{}.{}", space.id, region.id());
                cx.add(
                    file,
                    Draft::new(&region_pointer, id, KIND_REGION)
                        .title(region.title().map(str::to_owned))
                        .attrs(file.attrs(&region_pointer, &["id", "variants", "links"]))
                        .variants(region.variants())
                        .links(region.links()),
                );
            }
        }
        for (block_index, block) in doc.register_blocks.iter().enumerate() {
            let pointer = format!("/register-blocks/{block_index}");
            cx.add(
                file,
                Draft::new(&pointer, &block.id, KIND_REGISTER_BLOCK)
                    .title(block.title.clone())
                    .attrs(file.attrs(&pointer, &["id", "variants", "links"]))
                    .variants(block.variants.clone())
                    .links(block.links.as_ref()),
            );
            for (register_index, register) in block.registers.iter().enumerate() {
                let register_pointer = format!("{pointer}/registers/{register_index}");
                let register_id = format!("{}.{}", block.id, register.id);
                cx.add(
                    file,
                    Draft::new(&register_pointer, &register_id, KIND_REGISTER)
                        .attrs(file.attrs(&register_pointer, &["id", "variants", "links"]))
                        .variants(register.variants.clone())
                        .links(register.links.as_ref()),
                );
                for (field_index, field) in register.fields.iter().enumerate() {
                    let field_pointer = format!("{register_pointer}/fields/{field_index}");
                    let field_id = format!("{register_id}.{}", field.id);
                    cx.add(
                        file,
                        Draft::new(&field_pointer, field_id, KIND_FIELD)
                            .attrs(file.attrs(&field_pointer, &["id", "variants", "links"]))
                            .variants(field.variants.clone())
                            .links(field.links.as_ref()),
                    );
                }
            }
        }
    }

    fn check(&self, model: &Model, _docs: &dyn DocIndex, cx: &mut CheckCx<'_>) {
        check_spaces(model, cx);
        check_registers(model, cx);
    }
}

fn check_spaces(model: &Model, cx: &mut CheckCx<'_>) {
    for space in model.of_kind(KIND_SPACE) {
        let base = u128::from(attr_u64(space, "base").unwrap_or(0));
        let size = u128::from(attr_u64(space, "size").unwrap_or(0));
        let space_end = base + size;
        let mut taken: Vec<(u64, u64, &str)> = Vec::new();
        for region in model.of_kind(KIND_REGION) {
            if parent_id(&region.id) != Some(space.id.as_str()) {
                continue;
            }
            let Some((start, end)) = region_range(region) else {
                cx.error(
                    &region.id,
                    "",
                    codes::E_MODEL_MEM_BOUNDS,
                    format!("region `{}` has an invalid address range", region.id),
                );
                continue;
            };
            if u128::from(start) < base || u128::from(end) >= space_end {
                cx.error(
                    &region.id,
                    "",
                    codes::E_MODEL_MEM_BOUNDS,
                    format!("region `{}` is outside space `{}`", region.id, space.id),
                );
            }
            if let Some((_, _, other)) = taken
                .iter()
                .find(|(taken_start, taken_end, _)| start <= *taken_end && *taken_start <= end)
            {
                cx.error(
                    &region.id,
                    "",
                    codes::E_MODEL_MEM_OVERLAP,
                    format!("region `{}` overlaps `{other}`", region.id),
                );
            }
            taken.push((start, end, region.id.as_str()));
        }
    }
}

fn check_registers(model: &Model, cx: &mut CheckCx<'_>) {
    for block in model.of_kind(KIND_REGISTER_BLOCK) {
        let width = block_width(block);
        let mut offsets: Vec<(u64, &str)> = Vec::new();
        for register in model.of_kind(KIND_REGISTER) {
            if parent_id(&register.id) != Some(block.id.as_str()) {
                continue;
            }
            let offset = attr_u64(register, "offset").unwrap_or(0);
            if let Some((_, first)) = offsets.iter().find(|(taken, _)| *taken == offset) {
                cx.error(
                    &register.id,
                    "/offset",
                    codes::E_MODEL_MEM_OVERLAP,
                    format!(
                        "register `{}` repeats offset 0x{offset:X} of `{first}`",
                        register.id
                    ),
                );
            } else {
                offsets.push((offset, register.id.as_str()));
            }
            let register_reset = attr_u64(register, "reset");
            let reset_fits = match register_reset {
                Some(reset) => {
                    if fits_bits(reset, width) {
                        true
                    } else {
                        cx.error(
                            &register.id,
                            "/reset",
                            codes::E_MODEL_MEM_RESET,
                            format!(
                                "register `{}` reset {reset} does not fit in {width} bits",
                                register.id
                            ),
                        );
                        false
                    }
                }
                None => true,
            };
            let mut fields: Vec<(u64, u64, &str)> = Vec::new();
            for field in model.of_kind(KIND_FIELD) {
                if parent_id(&field.id) != Some(register.id.as_str()) {
                    continue;
                }
                let Some((high, low)) = field_bits(field) else {
                    continue;
                };
                if high >= width {
                    cx.error(
                        &field.id,
                        "/bits",
                        codes::E_MODEL_MEM_BOUNDS,
                        format!(
                            "field `{}` bits [{high}:{low}] exceed register width {width}",
                            field.id
                        ),
                    );
                }
                if let Some((_, _, other)) = fields
                    .iter()
                    .find(|(taken_high, taken_low, _)| low <= *taken_high && *taken_low <= high)
                {
                    cx.error(
                        &field.id,
                        "/bits",
                        codes::E_MODEL_MEM_OVERLAP,
                        format!("field `{}` bits [{high}:{low}] overlap `{other}`", field.id),
                    );
                }
                fields.push((high, low, field.id.as_str()));
                if let Some(reset) = attr_u64(field, "reset") {
                    let field_width = high.saturating_sub(low).saturating_add(1);
                    if !fits_bits(reset, field_width) {
                        cx.error(
                            &field.id,
                            "/reset",
                            codes::E_MODEL_MEM_RESET,
                            format!(
                                "field `{}` reset {reset} does not fit in {field_width} bits",
                                field.id
                            ),
                        );
                    } else if reset_fits
                        && high < width
                        && let Some(register_reset) = register_reset
                    {
                        let mask = mask_for(field_width);
                        let shifted = u32::try_from(low)
                            .ok()
                            .and_then(|shift| register_reset.checked_shr(shift))
                            .unwrap_or(0);
                        if (shifted & mask) != reset {
                            cx.error(
                                &field.id,
                                "/reset",
                                codes::E_MODEL_MEM_RESET,
                                format!(
                                    "field `{}` reset {reset} differs from register reset {register_reset} at bits [{high}:{low}]",
                                    field.id
                                ),
                            );
                        }
                    }
                }
            }
        }
    }
}

/// A non-negative integer or a `"0x..."` string as `u64`.
pub(crate) fn value_u64(value: &Value) -> Option<u64> {
    match value {
        Value::Number(number) => number.as_u64(),
        Value::String(text) => {
            let digits = text
                .strip_prefix("0x")
                .or_else(|| text.strip_prefix("0X"))?;
            u64::from_str_radix(digits, 16).ok()
        }
        _ => None,
    }
}

/// The attribute `key` of `element` as a `u64`.
pub(crate) fn attr_u64(element: &Element, key: &str) -> Option<u64> {
    element.attrs.get(key).and_then(value_u64)
}

/// The inclusive `(start, end)` addresses of a region.
pub(crate) fn region_range(element: &Element) -> Option<(u64, u64)> {
    let start = attr_u64(element, "start")?;
    if let Some(size) = attr_u64(element, "size") {
        if size == 0 {
            return None;
        }
        let end = start.checked_add(size - 1)?;
        Some((start, end))
    } else {
        let end = attr_u64(element, "end")?;
        (end >= start).then_some((start, end))
    }
}

/// The kind of a region as written, or `other` when omitted.
pub(crate) fn region_kind(element: &Element) -> &str {
    element
        .attrs
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("other")
}

/// The memory map tone of a region: `tone` when written, else the default of
/// its kind.
pub(crate) fn region_tone(element: &Element) -> &str {
    if let Some(tone) = element.attrs.get("tone").and_then(Value::as_str) {
        return tone;
    }
    match region_kind(element) {
        "flash" | "partition" => "accent",
        "ram" => "data",
        "rom" => "fixed",
        "peripheral" => "note",
        "reserved" => "muted",
        _ => "data",
    }
}

/// The width in bits of a register block; 32 when omitted.
pub(crate) fn block_width(element: &Element) -> u64 {
    attr_u64(element, "width").unwrap_or(32).max(1)
}

/// Parses `"<hi>:<lo>"` or `"<bit>"` into `(high, low)` bit numbers.
pub(crate) fn parse_bits(text: &str) -> Option<(u64, u64)> {
    let (first, second) = match text.split_once(':') {
        Some((high, low)) => (high, Some(low)),
        None => (text, None),
    };
    let a: u64 = first.trim().parse().ok()?;
    let b: u64 = match second {
        Some(low) => low.trim().parse().ok()?,
        None => a,
    };
    Some((a.max(b), a.min(b)))
}

/// The `(high, low)` bits of a field.
pub(crate) fn field_bits(element: &Element) -> Option<(u64, u64)> {
    element
        .attrs
        .get("bits")
        .and_then(Value::as_str)
        .and_then(parse_bits)
}

/// The parent id of a child element (`ctrl.MODE` for `ctrl.MODE.EN`).
pub(crate) fn parent_id(id: &str) -> Option<&str> {
    id.rsplit_once('.').map(|(parent, _)| parent)
}

/// The local name of a child element (`EN` for `ctrl.MODE.EN`).
pub(crate) fn local_id(id: &str) -> &str {
    id.rsplit_once('.').map_or(id, |(_, local)| local)
}

fn fits_bits(value: u64, bits: u64) -> bool {
    bits >= 64 || value < (1u64 << bits)
}

fn mask_for(bits: u64) -> u64 {
    if bits >= 64 {
        u64::MAX
    } else if bits == 0 {
        0
    } else {
        (1u64 << bits) - 1
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{Ws, codes_and_lines};
    use puzzle_diag::codes;

    #[test]
    fn region_needs_exactly_one_of_size_and_end() {
        let errors = Ws::new(&["memory.yaml"])
            .file(
                "model/memory.yaml",
                "\
format: puzzle-memory/v1
spaces:
  - id: flash
    base: 0x0
    size: 0x1000
    regions:
      - id: both
        start: 0x0
        size: 0x100
        end: 0x100
      - id: neither
        start: 0x0
",
            )
            .load()
            .unwrap_err();
        assert_eq!(
            codes_and_lines(&errors),
            [(codes::E_MODEL_SCHEMA, 7), (codes::E_MODEL_SCHEMA, 11)]
        );
    }

    #[test]
    fn region_bounds_are_checked() {
        let errors = Ws::new(&["memory.yaml"])
            .file(
                "model/memory.yaml",
                "\
format: puzzle-memory/v1
spaces:
  - id: flash
    base: 0x0
    size: 0x100
    regions:
      - id: ok
        start: 0x0
        size: 0x80
      - id: out
        start: 0x80
        size: 0x100
",
            )
            .load()
            .unwrap_err();
        assert_eq!(codes_and_lines(&errors), [(codes::E_MODEL_MEM_BOUNDS, 10)]);
    }

    #[test]
    fn regions_in_a_space_must_not_overlap() {
        let errors = Ws::new(&["memory.yaml"])
            .file(
                "model/memory.yaml",
                "\
format: puzzle-memory/v1
spaces:
  - id: flash
    base: 0x0
    size: 0x100
    regions:
      - id: a
        start: 0x0
        size: 0x80
      - id: b
        start: 0x70
        size: 0x20
",
            )
            .load()
            .unwrap_err();
        assert_eq!(codes_and_lines(&errors), [(codes::E_MODEL_MEM_OVERLAP, 10)]);
    }

    #[test]
    fn register_offsets_in_a_block_must_be_unique() {
        let errors = Ws::new(&["memory.yaml"])
            .file(
                "model/memory.yaml",
                "\
format: puzzle-memory/v1
register-blocks:
  - id: ctrl
    base: 0x40000000
    registers:
      - id: A
        offset: 0x00
      - id: B
        offset: 0x00
",
            )
            .load()
            .unwrap_err();
        assert_eq!(codes_and_lines(&errors), [(codes::E_MODEL_MEM_OVERLAP, 9)]);
    }

    #[test]
    fn fields_must_fit_the_register_width() {
        let errors = Ws::new(&["memory.yaml"])
            .file(
                "model/memory.yaml",
                "\
format: puzzle-memory/v1
register-blocks:
  - id: ctrl
    base: 0x40000000
    width: 8
    registers:
      - id: MODE
        offset: 0x0
        fields:
          - id: HIGH
            bits: \"8\"
",
            )
            .load()
            .unwrap_err();
        assert_eq!(codes_and_lines(&errors), [(codes::E_MODEL_MEM_BOUNDS, 11)]);
    }

    #[test]
    fn fields_of_a_register_must_not_overlap() {
        let errors = Ws::new(&["memory.yaml"])
            .file(
                "model/memory.yaml",
                "\
format: puzzle-memory/v1
register-blocks:
  - id: ctrl
    base: 0x40000000
    registers:
      - id: MODE
        offset: 0x00
        fields:
          - id: A
            bits: \"3:0\"
          - id: B
            bits: \"5:2\"
",
            )
            .load()
            .unwrap_err();
        assert_eq!(codes_and_lines(&errors), [(codes::E_MODEL_MEM_OVERLAP, 12)]);
    }

    #[test]
    fn field_reset_must_fit_the_field_width() {
        let errors = Ws::new(&["memory.yaml"])
            .file(
                "model/memory.yaml",
                "\
format: puzzle-memory/v1
register-blocks:
  - id: ctrl
    base: 0x40000000
    registers:
      - id: MODE
        offset: 0x0
        fields:
          - id: F
            bits: \"1:0\"
            reset: 4
",
            )
            .load()
            .unwrap_err();
        assert_eq!(codes_and_lines(&errors), [(codes::E_MODEL_MEM_RESET, 11)]);
    }

    #[test]
    fn field_reset_must_match_the_register_reset() {
        let errors = Ws::new(&["memory.yaml"])
            .file(
                "model/memory.yaml",
                "\
format: puzzle-memory/v1
register-blocks:
  - id: ctrl
    base: 0x40000000
    registers:
      - id: MODE
        offset: 0x0
        reset: 0x3
        fields:
          - id: EN
            bits: \"0\"
            reset: 0
",
            )
            .load()
            .unwrap_err();
        assert_eq!(codes_and_lines(&errors), [(codes::E_MODEL_MEM_RESET, 12)]);
    }

    #[test]
    fn loads_spaces_regions_blocks_registers_and_fields() {
        let loaded = Ws::new(&["memory.yaml"])
            .file(
                "model/memory.yaml",
                "\
format: puzzle-memory/v1
spaces:
  - id: flash
    title: Flash
    base: 0x0
    size: 0x1000
    regions:
      - id: boot
        title: Boot
        start: 0x0
        size: 0x100
        kind: partition
        access: rx
register-blocks:
  - id: ctrl
    title: Control
    base: 0x40000000
    registers:
      - id: MODE
        offset: 0x0
        fields:
          - id: EN
            bits: \"0\"
",
            )
            .load()
            .unwrap();
        let model = loaded.model;
        assert_eq!(
            model
                .elements()
                .iter()
                .map(|element| (element.id.as_str(), element.kind.as_str()))
                .collect::<Vec<_>>(),
            [
                ("flash", "memory.space"),
                ("flash.boot", "memory.region"),
                ("ctrl", "memory.register-block"),
                ("ctrl.MODE", "memory.register"),
                ("ctrl.MODE.EN", "memory.field"),
            ]
        );
        let space = model.element("flash").unwrap();
        assert_eq!(space.title.as_deref(), Some("Flash"));
        assert_eq!(space.source.line, 3);
        let region = model.element("flash.boot").unwrap();
        assert_eq!(region.title.as_deref(), Some("Boot"));
        assert_eq!(region.attrs["kind"], "partition");
        assert_eq!(region.source.line, 8);
        let field = model.element("ctrl.MODE.EN").unwrap();
        assert_eq!(field.attrs["bits"], "0");
        assert_eq!(field.source.line, 22);
    }
}
