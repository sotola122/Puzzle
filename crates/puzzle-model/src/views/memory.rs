//! The memory views (spec section 10): `memory-map`, `regions`, `register-map`,
//! `registers`.

use std::fmt::Write as _;

use puzzle_diag::{Diagnostics, codes};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use super::{Cell, ColumnSpec, Out, Row, View, column, table};
use crate::domains::memory::{
    KIND_FIELD, KIND_REGION, KIND_REGISTER, KIND_REGISTER_BLOCK, KIND_SPACE, attr_u64, block_width,
    field_bits, local_id, parent_id, region_kind, region_range, region_tone,
};
use crate::model::{Element, Model};

pub(crate) static VIEWS: &[&dyn View] = &[&MemoryMap, &Regions, &RegisterMap, &Registers];

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct MemoryMapArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// The address space to draw.
    space: String,
    /// The figure caption.
    #[serde(default)]
    title: Option<String>,
    /// The number of columns of the map; 16 when omitted.
    #[serde(default)]
    cols: Option<u32>,
    /// Only regions that apply to this variant.
    #[serde(default)]
    variant: Option<String>,
}

#[derive(Debug, Clone, Copy)]
struct MemoryMap;

impl View for MemoryMap {
    fn name(&self) -> &'static str {
        "memory-map"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<MemoryMapArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: MemoryMapArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let space = super::target(model, &args.space, KIND_SPACE)?;
        out.about(space);
        ensure_variant(space, args.variant.as_deref())?;
        let regions: Vec<&Element> = model
            .of_kind(KIND_REGION)
            .filter(|region| parent_id(&region.id) == Some(space.id.as_str()))
            .filter(|region| super::in_variant(region, args.variant.as_deref()))
            .collect();
        super::nonempty(&regions)?;
        if args.cols == Some(0) {
            return Err(super::error(
                codes::E_MODEL_VIEW,
                "`cols` must be a positive integer",
            ));
        }
        let digits = space_hex_width(space);
        let mut body = String::new();
        if let Some(cols) = args.cols {
            let _ = writeln!(body, "cols: {cols}");
        }
        for region in &regions {
            let (start, end) = region_range(region).ok_or_else(|| {
                super::error(
                    codes::E_MODEL_VIEW,
                    format!("region `{}` has an invalid address range", region.id),
                )
            })?;
            let title = region
                .title
                .as_deref()
                .map(str::trim)
                .filter(|title| !title.is_empty());
            let label = title
                .unwrap_or_else(|| local_id(&region.id))
                .replace(['\n', '\r'], " ")
                .replace('@', "＠");
            let _ = writeln!(
                body,
                "{}-{}: {} @{}",
                format_hex(u128::from(start), digits),
                format_hex(u128::from(end), digits),
                label.trim(),
                region_tone(region),
            );
        }
        super::fence(out, super::Diagram::Memorymap, args.title.as_deref(), &body);
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct RegionsArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// The address space whose regions to list.
    space: String,
    /// Only regions that apply to this variant.
    #[serde(default)]
    variant: Option<String>,
    /// The columns; `[id, title, start, end, size, kind, access]` when
    /// omitted.
    #[serde(default)]
    columns: Option<Vec<ColumnSpec>>,
    /// `pdf-table` directives written before the table.
    #[serde(default)]
    table: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
struct Regions;

impl View for Regions {
    fn name(&self) -> &'static str {
        "regions"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<RegionsArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: RegionsArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let space = super::target(model, &args.space, KIND_SPACE)?;
        out.about(space);
        ensure_variant(space, args.variant.as_deref())?;
        let rows: Vec<&Element> = model
            .of_kind(KIND_REGION)
            .filter(|region| parent_id(&region.id) == Some(space.id.as_str()))
            .filter(|region| super::in_variant(region, args.variant.as_deref()))
            .collect();
        let digits = space_hex_width(space);
        let columns = [
            column("id", "ID", |region: &&Element| {
                Cell::Text(region.id.clone())
            }),
            column("title", "名前", |region: &&Element| {
                Cell::text(region.title.as_deref())
            }),
            column("start", "開始", move |region: &&Element| {
                cell_hex(attr_u64(region, "start"), digits)
            }),
            column("end", "終了", move |region: &&Element| {
                cell_hex(region_range(region).map(|(_, end)| end), digits)
            }),
            column("size", "大きさ", |region: &&Element| cell_size(region)),
            column("kind", "種類", |region: &&Element| {
                Cell::Text(region_kind(region).to_owned())
            }),
            column("access", "アクセス", |region: &&Element| {
                Cell::attr(region, "access")
            }),
        ];
        table(
            out,
            &columns,
            args.columns.as_deref(),
            &["id", "title", "start", "end", "size", "kind", "access"],
            &rows,
            &args.table,
        )
    }
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct RegisterMapArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// The register to draw, as `<block>.<register>`.
    register: String,
    /// The figure caption.
    #[serde(default)]
    title: Option<String>,
    /// Only fields that apply to this variant.
    #[serde(default)]
    variant: Option<String>,
}

#[derive(Debug, Clone, Copy)]
struct RegisterMap;

impl View for RegisterMap {
    fn name(&self) -> &'static str {
        "register-map"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<RegisterMapArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: RegisterMapArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let register = super::target(model, &args.register, KIND_REGISTER)?;
        out.about(register);
        ensure_variant(register, args.variant.as_deref())?;
        let width = parent_id(&register.id)
            .and_then(|block_id| model.element(block_id))
            .filter(|block| block.kind == KIND_REGISTER_BLOCK)
            .map_or(32, block_width);
        let fields: Vec<&Element> = model
            .of_kind(KIND_FIELD)
            .filter(|field| parent_id(&field.id) == Some(register.id.as_str()))
            .filter(|field| super::in_variant(field, args.variant.as_deref()))
            .collect();
        super::nonempty(&fields)?;
        let mut body = format!("width: {width}\n");
        for field in &fields {
            let Some((high, low)) = field_bits(field) else {
                continue;
            };
            let bits = if high == low {
                high.to_string()
            } else {
                format!("{high}:{low}")
            };
            let name = local_id(&field.id)
                .replace(['\n', '\r'], " ")
                .replace('@', "＠")
                .replace('=', "＝");
            match field.attrs.get("reset").and_then(super::scalar_text) {
                Some(reset) => {
                    let _ = writeln!(body, "[{bits}] {name} = {reset}");
                }
                None => {
                    let _ = writeln!(body, "[{bits}] {name}");
                }
            }
        }
        super::fence(
            out,
            super::Diagram::Registermap,
            args.title.as_deref(),
            &body,
        );
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct RegistersArgs {
    #[allow(dead_code, reason = "the view name; checked by the schema's const")]
    view: String,
    /// The register block to list.
    block: String,
    /// Only this register of the block (`<register>` or `<block>.<register>`).
    #[serde(default)]
    register: Option<String>,
    /// Only registers and fields that apply to this variant.
    #[serde(default)]
    variant: Option<String>,
    /// The columns; all columns of the view when omitted.
    #[serde(default)]
    columns: Option<Vec<ColumnSpec>>,
    /// `pdf-table` directives written before the table.
    #[serde(default)]
    table: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
struct Registers;

struct FieldRow {
    /// The field, or the register when it has no fields.
    id: String,
    register: String,
    offset: u64,
    address: u64,
    bits: Option<String>,
    field: Option<String>,
    access: Option<String>,
    reset: Option<String>,
    values: Vec<String>,
    description: Option<String>,
}

impl Row for FieldRow {
    fn element(&self) -> Option<&str> {
        Some(&self.id)
    }
}

impl View for Registers {
    fn name(&self) -> &'static str {
        "registers"
    }

    fn schema(&self) -> Value {
        crate::schema::view_schema::<RegistersArgs>(self.name())
    }

    fn render(&self, model: &Model, args: &Value, out: &mut Out) -> Result<(), Diagnostics> {
        let args: RegistersArgs = super::args(args)?;
        super::check_variant(model, args.variant.as_deref())?;
        let block = super::target(model, &args.block, KIND_REGISTER_BLOCK)?;
        out.about(block);
        ensure_variant(block, args.variant.as_deref())?;
        let block_registers: Vec<&Element> = model
            .of_kind(KIND_REGISTER)
            .filter(|register| parent_id(&register.id) == Some(block.id.as_str()))
            .collect();
        let selected: Vec<&Element> = if let Some(name) = args.register.as_deref() {
            let full = if name.contains('.') {
                name.to_owned()
            } else {
                format!("{}.{}", block.id, name)
            };
            let found: Vec<&Element> = block_registers
                .iter()
                .copied()
                .filter(|register| register.id == name || register.id == full)
                .collect();
            if found.is_empty() {
                return Err(super::error(
                    codes::E_MODEL_VIEW_TARGET,
                    format!("no register `{name}` in block `{}`", block.id),
                ));
            }
            found
        } else {
            block_registers
                .iter()
                .copied()
                .filter(|register| super::in_variant(register, args.variant.as_deref()))
                .collect()
        };
        let selected: Vec<&Element> = selected
            .into_iter()
            .filter(|register| super::in_variant(register, args.variant.as_deref()))
            .collect();
        let width = block_width(block);
        let offset_digits = offset_hex_width(model, block);
        let address_digits = block_hex_width(model, block, width);
        let base = attr_u64(block, "base").unwrap_or(0);
        let mut rows: Vec<FieldRow> = Vec::new();
        for register in selected {
            let offset = attr_u64(register, "offset").unwrap_or(0);
            let address = base.saturating_add(offset);
            let fields: Vec<&Element> = model
                .of_kind(KIND_FIELD)
                .filter(|field| parent_id(&field.id) == Some(register.id.as_str()))
                .filter(|field| super::in_variant(field, args.variant.as_deref()))
                .collect();
            if fields.is_empty() {
                rows.push(FieldRow {
                    id: register.id.clone(),
                    register: local_id(&register.id).to_owned(),
                    offset,
                    address,
                    bits: None,
                    field: None,
                    access: attr_text(register, "access"),
                    reset: attr_text(register, "reset"),
                    values: Vec::new(),
                    description: attr_text(register, "description"),
                });
            } else {
                for field in fields {
                    rows.push(FieldRow {
                        id: field.id.clone(),
                        register: local_id(&register.id).to_owned(),
                        offset,
                        address,
                        bits: attr_text(field, "bits"),
                        field: Some(local_id(&field.id).to_owned()),
                        access: attr_text(field, "access"),
                        reset: attr_text(field, "reset"),
                        values: field_values(field),
                        description: attr_text(field, "description"),
                    });
                }
            }
        }
        let columns = [
            column("register", "レジスタ", |row: &FieldRow| {
                Cell::text(Some(row.register.as_str()))
            }),
            column("offset", "オフセット", move |row: &FieldRow| {
                Cell::Text(format_hex(u128::from(row.offset), offset_digits))
            }),
            column("address", "アドレス", move |row: &FieldRow| {
                Cell::Text(format_hex(u128::from(row.address), address_digits))
            }),
            column("bits", "ビット", |row: &FieldRow| {
                Cell::text(row.bits.as_deref())
            }),
            column("field", "フィールド", |row: &FieldRow| {
                Cell::text(row.field.as_deref())
            }),
            column("access", "アクセス", |row: &FieldRow| {
                Cell::text(row.access.as_deref())
            }),
            column("reset", "初期値", |row: &FieldRow| {
                Cell::text(row.reset.as_deref())
            }),
            column("values", "値の意味", |row: &FieldRow| {
                Cell::List(row.values.clone())
            }),
            column("description", "説明", |row: &FieldRow| {
                Cell::text(row.description.as_deref())
            }),
        ];
        table(
            out,
            &columns,
            args.columns.as_deref(),
            &[
                "register",
                "offset",
                "address",
                "bits",
                "field",
                "access",
                "reset",
                "values",
                "description",
            ],
            &rows,
            &args.table,
        )
    }
}

fn ensure_variant(element: &Element, variant: Option<&str>) -> Result<(), Diagnostics> {
    if super::in_variant(element, variant) {
        Ok(())
    } else {
        Err(super::error(
            codes::E_MODEL_VIEW_TARGET,
            format!(
                "`{}` does not apply to variant `{}`",
                element.id,
                variant.unwrap_or_default()
            ),
        ))
    }
}

fn hex_digits(mut value: u128) -> usize {
    let mut digits = 1;
    while value >= 16 {
        value >>= 4;
        digits += 1;
    }
    digits
}

fn format_hex(value: u128, digits: usize) -> String {
    format!("0x{:0width$X}", value, width = digits.max(1))
}

fn format_size(bytes: u128) -> String {
    const KIB: u128 = 1024;
    const MIB: u128 = 1024 * 1024;
    if bytes >= MIB && bytes.is_multiple_of(MIB) {
        format!("{} MiB", bytes / MIB)
    } else if bytes >= KIB && bytes.is_multiple_of(KIB) {
        format!("{} KiB", bytes / KIB)
    } else {
        format!("{bytes} B")
    }
}

fn cell_hex(value: Option<u64>, digits: usize) -> Cell {
    match value {
        Some(value) => Cell::Text(format_hex(u128::from(value), digits)),
        None => Cell::Empty,
    }
}

fn cell_size(element: &Element) -> Cell {
    match region_range(element) {
        Some((start, end)) => Cell::Text(format_size(u128::from(end) - u128::from(start) + 1)),
        None => Cell::Empty,
    }
}

fn attr_text(element: &Element, key: &str) -> Option<String> {
    element.attrs.get(key).and_then(super::scalar_text)
}

fn field_values(element: &Element) -> Vec<String> {
    element
        .attrs
        .get("values")
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |items| {
            items
                .iter()
                .filter_map(|item| {
                    let value = item.get("value").and_then(super::scalar_text)?;
                    match item.get("meaning").and_then(Value::as_str) {
                        Some(meaning) if !meaning.trim().is_empty() => {
                            Some(format!("{value}: {meaning}"))
                        }
                        _ => Some(value),
                    }
                })
                .collect()
        })
}

fn space_hex_width(space: &Element) -> usize {
    let base = u128::from(attr_u64(space, "base").unwrap_or(0));
    let size = u128::from(attr_u64(space, "size").unwrap_or(0));
    let max = if size == 0 { base } else { base + size - 1 };
    hex_digits(max)
}

fn offset_hex_width(model: &Model, block: &Element) -> usize {
    let max = model
        .of_kind(KIND_REGISTER)
        .filter(|register| parent_id(&register.id) == Some(block.id.as_str()))
        .filter_map(|register| attr_u64(register, "offset"))
        .max()
        .unwrap_or(0);
    hex_digits(u128::from(max)).max(2)
}

fn block_hex_width(model: &Model, block: &Element, width: u64) -> usize {
    let base = u128::from(attr_u64(block, "base").unwrap_or(0));
    let bytes = u128::from(width.div_ceil(8).max(1));
    let max_offset = model
        .of_kind(KIND_REGISTER)
        .filter(|register| parent_id(&register.id) == Some(block.id.as_str()))
        .filter_map(|register| attr_u64(register, "offset"))
        .max()
        .unwrap_or(0);
    hex_digits(base + u128::from(max_offset) + bytes - 1)
}

#[cfg(test)]
mod tests {
    use crate::testing::{Ws, first_code, view};
    use puzzle_diag::codes;

    const MEMORY: &str = "\
format: puzzle-memory/v1
spaces:
  - id: flash
    title: Flash
    base: 0x0
    size: 0x10000
    regions:
      - id: boot
        title: Bootloader
        start: 0x0
        size: 0x4000
        kind: partition
        access: rx
      - id: config
        title: Config
        start: 0x4000
        end: 0xFFFF
        kind: ram
        access: rw
register-blocks:
  - id: ctrl
    title: Control
    base: 0x40000000
    width: 32
    registers:
      - id: MODE
        offset: 0x00
        access: rw
        reset: 0x1
        fields:
          - id: EN
            bits: \"0\"
            access: rw
            reset: 1
            values:
              - {value: 0, meaning: Disabled}
              - {value: 1, meaning: Enabled}
          - id: RATE
            bits: \"3:1\"
            access: rw
            reset: 0
      - id: STATUS
        offset: 0x04
        access: r
        reset: 0x1
        fields:
          - id: READY
            bits: \"0\"
            access: r
            reset: 1
";

    fn model() -> crate::Model {
        Ws::new(&["memory.yaml"])
            .file("model/memory.yaml", MEMORY)
            .model()
    }

    #[test]
    fn memory_map_renders_a_memorymap_fence() {
        let out = view(
            &model(),
            "\
view: memory-map
space: flash
title: Flash layout
cols: 8
",
        )
        .unwrap();
        assert_eq!(
            out,
            "\
```memorymap
title: Flash layout
cols: 8
0x0000-0x3FFF: Bootloader @accent
0x4000-0xFFFF: Config @data
```
"
        );
    }

    #[test]
    fn regions_renders_the_default_columns() {
        let out = view(&model(), "view: regions\nspace: flash\n").unwrap();
        assert_eq!(
            out,
            "\
| ID | 名前 | 開始 | 終了 | 大きさ | 種類 | アクセス |
| --- | --- | --- | --- | --- | --- | --- |
| flash.boot | Bootloader | 0x0000 | 0x3FFF | 16 KiB | partition | rx |
| flash.config | Config | 0x4000 | 0xFFFF | 48 KiB | ram | rw |
"
        );
    }

    #[test]
    fn regions_accepts_custom_columns_and_directives() {
        let out = view(
            &model(),
            "\
view: regions
space: flash
columns: [title, {field: size, title: Size}]
table: [compact]
",
        )
        .unwrap();
        assert_eq!(
            out,
            "\
<!-- pdf-table: compact -->
| 名前 | Size |
| --- | --- |
| Bootloader | 16 KiB |
| Config | 48 KiB |
"
        );
    }

    #[test]
    fn register_map_renders_a_registermap_fence() {
        let out = view(
            &model(),
            "\
view: register-map
register: ctrl.MODE
title: Mode register
",
        )
        .unwrap();
        assert_eq!(
            out,
            "\
```registermap
title: Mode register
width: 32
[0] EN = 1
[3:1] RATE = 0
```
"
        );
    }

    #[test]
    fn registers_expands_registers_into_fields() {
        let out = view(&model(), "view: registers\nblock: ctrl\n").unwrap();
        assert_eq!(
            out,
            "\
| レジスタ | オフセット | アドレス | ビット | フィールド | アクセス | 初期値 | 値の意味 | 説明 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| MODE | 0x00 | 0x40000000 | 0 | EN | rw | 1 | 0: Disabled、1: Enabled | - |
| MODE | 0x00 | 0x40000000 | 3:1 | RATE | rw | 0 | - | - |
| STATUS | 0x04 | 0x40000004 | 0 | READY | r | 1 | - | - |
"
        );
    }

    #[test]
    fn registers_can_select_one_register() {
        let out = view(
            &model(),
            "\
view: registers
block: ctrl
register: MODE
columns: [register, field, bits]
",
        )
        .unwrap();
        assert_eq!(
            out,
            "\
| レジスタ | フィールド | ビット |
| --- | --- | --- |
| MODE | EN | 0 |
| MODE | RATE | 3:1 |
"
        );
    }

    #[test]
    fn errors() {
        let model = model();
        assert_eq!(
            first_code(view(&model, "view: memory-map\nspace: nope\n")),
            codes::E_MODEL_VIEW_TARGET
        );
        assert_eq!(
            first_code(view(&model, "view: regions\nspace: flash\nvariant: lite\n")),
            codes::E_MODEL_VIEW_TARGET
        );
        assert_eq!(
            first_code(view(
                &model,
                "view: regions\nspace: flash\ncolumns: [id, colour]\n"
            )),
            codes::E_MODEL_VIEW
        );
        assert_eq!(
            first_code(view(&model, "view: register-map\nregister: ctrl.NOPE\n")),
            codes::E_MODEL_VIEW_TARGET
        );
        assert_eq!(
            first_code(view(
                &model,
                "view: registers\nblock: ctrl\nregister: NOPE\n"
            )),
            codes::E_MODEL_VIEW_TARGET
        );
        assert_eq!(
            first_code(view(&model, "view: memory-map\nspace: flash\ncols: 0\n")),
            codes::E_MODEL_VIEW
        );
    }

    #[test]
    fn memory_map_sanitizes_region_titles() {
        let body = "\
format: puzzle-memory/v1
spaces:
  - id: flash
    base: 0x0
    size: 0x10000
    regions:
      - {id: boot, title: \"Boot @0x0\", start: 0x0, size: 0x4000, kind: partition}
      - {id: quiet, title: \"   \", start: 0x4000, size: 0x4000, kind: ram}
";
        let model = Ws::new(&["memory.yaml"])
            .file("model/memory.yaml", body)
            .model();
        let out = view(&model, "view: memory-map\nspace: flash\n").unwrap();
        assert_eq!(
            out,
            "\
```memorymap
0x0000-0x3FFF: Boot ＠0x0 @accent
0x4000-0x7FFF: quiet @data
```
"
        );
    }

    #[test]
    fn register_map_sanitizes_field_names() {
        let body = "\
format: puzzle-memory/v1
register-blocks:
  - id: ctrl
    base: 0x40000000
    width: 16
    registers:
      - id: MODE
        offset: 0x0
        fields:
          - {id: \"A@B\", bits: \"0\"}
          - {id: \"X = Y\", bits: \"1\"}
";
        let model = Ws::new(&["memory.yaml"])
            .file("model/memory.yaml", body)
            .model();
        let out = view(&model, "view: register-map\nregister: ctrl.MODE\n").unwrap();
        assert_eq!(
            out,
            "\
```registermap
width: 16
[0] A＠B
[1] X ＝ Y
```
"
        );
    }
}
