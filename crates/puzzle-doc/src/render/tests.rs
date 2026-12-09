use crate::assemble::Assembled;
use crate::document::{Body, Break, FenceOutput, Format, Image, RenderOptions, parse};

/// Renders with every fence kept as code.
fn body(md: &str, fmt: Format) -> Body {
    let doc = parse(&Assembled::from_text(md)).unwrap();
    let outs = vec![FenceOutput::Code; doc.fences().len()];
    doc.render(fmt, &RenderOptions::default(), &outs)
}

fn body_with(md: &str, fmt: Format, opts: &RenderOptions, outs: &[FenceOutput]) -> Body {
    let doc = parse(&Assembled::from_text(md)).unwrap();
    doc.render(fmt, opts, outs)
}

fn typst(md: &str) -> String {
    let b = body(md, Format::Typst);
    assert!(b.diagnostics.is_empty(), "{:?}", b.diagnostics);
    b.text
}

fn html(md: &str) -> String {
    let b = body(md, Format::Html);
    assert!(b.diagnostics.is_empty(), "{:?}", b.diagnostics);
    b.text
}

fn codes(b: &Body) -> Vec<&'static str> {
    b.diagnostics.iter().map(|d| d.code).collect()
}

fn img(path: &str, alt: &str) -> Image {
    Image {
        path: path.into(),
        alt: alt.into(),
        width: 320.0,
        height: 120.0,
    }
}

fn default_opts() -> RenderOptions {
    RenderOptions::default()
}

// ---- 1: title and heading levels ----

#[test]
fn title_is_removed_and_headings_move_up_in_typst() {
    let t = typst("# 文書名\n\n## 章\n\n### 節\n");
    assert!(t.starts_with("= 章\n"), "{t}");
    assert!(t.contains("\n== 節\n"), "{t}");
    assert!(!t.contains("文書名"));
}

#[test]
fn html_keeps_h2_as_chapter() {
    let h = html("# 文書名\n\n## 章\n\n### 節\n");
    assert!(h.contains("<h2 id=\"章\">"), "{h}");
    assert!(h.contains("<h3 id=\"節\">"), "{h}");
    assert!(!h.contains("文書名"));
}

#[test]
fn missing_title_is_an_error_but_the_body_is_written() {
    let b = body("## 章\n\n本文\n", Format::Typst);
    assert_eq!(codes(&b), ["E_DOC_TITLE_MISSING"]);
    assert!(b.diagnostics.iter().next().unwrap().span.is_none());
    assert!(b.text.contains("本文"));
}

#[test]
fn second_h1_is_a_chapter_with_one_warning() {
    let b = body("# 題\n\n## a\n\n# b\n\n# c\n", Format::Typst);
    assert_eq!(codes(&b), ["W_DOC_EXTRA_H1"]);
    assert!(b.text.contains("= b\n"), "{}", b.text);
    assert!(b.text.contains("= c\n"));
    let b = body("# 題\n\n# b\n", Format::Html);
    assert!(b.text.contains("<h2 id=\"b\">"), "{}", b.text);
}

#[test]
fn source_numbers_are_stripped_but_ids_keep_them() {
    let t =
        typst("# T\n\n## 4. 通知\n\n### 1.2. 詳細 の 話\n\n#### 3.4 GHz\n\n## 概要 {#overview}\n");
    assert!(t.starts_with("= 通知\n#label(\"4-通知\")\n"), "{t}");
    assert!(t.contains("== 詳細 の 話\n"), "{t}");
    // `3.4` is not an H4 number: it is part of the title.
    assert!(t.contains("=== 3.4 GHz\n"), "{t}");
    assert!(t.contains("<overview>"), "{t}");
}

#[test]
fn body_ends_with_one_newline() {
    assert!(typst("# T\n\n## a\n\nx\n").ends_with("x\n"));
    assert_eq!(body("# T\n", Format::Typst).text, "");
}

// ---- 2: page breaks ----

#[test]
fn page_break_and_rules() {
    let t = typst("# T\n\na\n\n---\n\nb\n\n***\n\nc\n");
    assert!(t.contains("#pagebreak()"), "{t}");
    assert!(t.contains("#line(length: 100%)"), "{t}");
    assert!(!t.contains("divider"));
    let h = html("# T\n\na\n\n---\n\nb\n\n***\n\nc\n");
    assert!(h.contains("<div class=\"page-break\"></div>"), "{h}");
    assert!(h.contains("<hr />"), "{h}");
}

#[test]
fn page_break_needs_blank_lines_and_the_top_level() {
    // no blank line before: a setext heading
    let t = typst("# T\n\nTitle\n---\n\nx\n");
    assert!(!t.contains("#pagebreak()"), "{t}");
    // inside a fence
    let t = typst("# T\n\n```\n\n---\n\n```\n");
    assert!(!t.contains("#pagebreak()"), "{t}");
    // inside a list item
    let t = typst("# T\n\n- a\n\n  ---\n\n  b\n");
    assert!(!t.contains("#pagebreak()"), "{t}");
    assert!(t.contains("#line(length: 100%)"), "{t}");
}

// ---- 3: alerts ----

#[test]
fn alert_with_title_and_lines() {
    let t = typst("# T\n\n> [!warning] 注意の題\n> 一行目\n> 二行目\n\n後\n");
    assert!(
        t.contains("#alert(kind: \"warning\", title: \"注意の題\")[\n一行目\n\n二行目\n]"),
        "{t}"
    );
    assert!(t.ends_with("後\n"));
}

#[test]
fn alert_without_title_and_all_kinds() {
    for k in ["NOTE", "TIP", "IMPORTANT", "WARNING", "CAUTION"] {
        let t = typst(&format!("# T\n\n> [!{k}]\n> 本文\n"));
        let kind = k.to_lowercase();
        assert!(
            t.contains(&format!("#alert(kind: \"{kind}\")[\n本文\n]")),
            "{t}"
        );
    }
    let t = typst("# T\n\n> [!NOTE]\n");
    assert!(t.contains("#alert(kind: \"note\")["), "{t}");
}

#[test]
fn alert_body_may_hold_code_and_lists() {
    let t = typst("# T\n\n> [!TIP]\n> 先頭\n>\n> ```bash\n> ls\n> ```\n>\n> - 項目\n");
    assert!(t.contains("```bash\nls\n```"), "{t}");
    assert!(t.contains("- 項目"), "{t}");
}

#[test]
fn alert_in_html_and_plain_quote() {
    let h = html("# T\n\n> [!IMPORTANT] 題\n> 本文\n\n> ふつうの引用\n");
    assert!(
        h.contains("<div class=\"markdown-alert markdown-alert-important\">"),
        "{h}"
    );
    assert!(
        h.contains("<p class=\"markdown-alert-title\"><span class=\"markdown-alert-icon\" data-alert-icon=\"important\"></span>Important: 題</p>"),
        "{h}"
    );
    assert!(h.contains("<blockquote>"), "{h}");
    let h = html("# T\n\n> [!NOTE]\n> x\n");
    assert!(
        h.contains("<p class=\"markdown-alert-title\"><span class=\"markdown-alert-icon\" data-alert-icon=\"note\"></span>Note</p>"),
        "{h}"
    );
    let t = typst("# T\n\n> ふつうの引用\n");
    assert!(t.contains("#quote(block: true)["), "{t}");
}

#[test]
fn unknown_alert_marker_is_a_quote() {
    let t = typst("# T\n\n> [!INFO]\n> x\n");
    assert!(t.contains("#quote("), "{t}");
}

// ---- 4: tables ----

const TABLE: &str = "| a | b |\n|---|---|\n| 1 | 2 |\n";

fn table_flags(md: &str, opts: &RenderOptions) -> String {
    let b = body_with(md, Format::Typst, opts, &[]);
    assert!(b.diagnostics.is_empty(), "{:?}", b.diagnostics);
    let start = b.text.find("#table-block(").unwrap();
    b.text[start..=(b.text[start..].find(")[").unwrap() + start)].to_string()
}

#[test]
fn table_block_defaults_and_directives() {
    let o = default_opts();
    assert_eq!(
        table_flags(&format!("# T\n\n{TABLE}"), &o),
        "#table-block(compact: false, keep: false, landscape: false)"
    );
    assert_eq!(
        table_flags(
            &format!("# T\n\n<!-- pdf-table: compact, landscape -->\n{TABLE}"),
            &o
        ),
        "#table-block(compact: true, keep: false, landscape: true)"
    );
    assert_eq!(
        table_flags(
            &format!("# T\n\n<!-- PDF-TABLE : keep-together -->\n\n{TABLE}"),
            &o
        ),
        "#table-block(compact: false, keep: true, landscape: false)"
    );
}

#[test]
fn explicit_break_directives_override_the_default_break() {
    let mut o = default_opts();
    o.tables.default_break = Break::Keep;
    assert!(table_flags(&format!("# T\n\n{TABLE}"), &o).contains("keep: true"));
    let md = format!("# T\n\n<!-- pdf-table: allow-break -->\n{TABLE}");
    assert!(table_flags(&md, &o).contains("keep: false"));
    // Both named: both classes apply and `table-keep-together` wins in the CSS.
    let md = format!("# T\n\n<!-- pdf-table: keep-together, allow-break -->\n{TABLE}");
    assert!(table_flags(&md, &o).contains("keep: true"));
    let md = format!("# T\n\n<!-- pdf-table: allow-break, keep-together -->\n{TABLE}");
    assert!(table_flags(&md, &o).contains("keep: true"));
}

#[test]
fn stacked_directives_accumulate() {
    let o = default_opts();
    let md = format!("# T\n\n<!-- pdf-table: landscape -->\n<!-- pdf-table: compact -->\n{TABLE}");
    assert_eq!(
        table_flags(&md, &o),
        "#table-block(compact: true, keep: false, landscape: true)"
    );
    let h = html(&format!(
        "# T\n\n<!-- pdf-table: compact -->\n<!-- pdf-table: landscape -->\n{TABLE}"
    ));
    assert!(
        h.contains("<div class=\"table-wrapper table-allow-break table-compact table-landscape\">"),
        "{h}"
    );
}

#[test]
fn stacked_break_directives_keep_the_stronger_one() {
    let h = html(&format!(
        "# T\n\n<!-- pdf-table: allow-break -->\n<!-- pdf-table: keep-together -->\n{TABLE}"
    ));
    assert!(
        h.contains("<div class=\"table-wrapper table-keep-together\">"),
        "{h}"
    );
    assert!(!h.contains("table-allow-break"), "{h}");
    let h = html(&format!(
        "# T\n\n<!-- pdf-table: keep-together -->\n<!-- pdf-table: allow-break -->\n{TABLE}"
    ));
    assert!(
        h.contains("<div class=\"table-wrapper table-keep-together\">"),
        "{h}"
    );
}

#[test]
fn blank_lines_between_stacked_directives_do_not_break_the_run() {
    let o = default_opts();
    let md =
        format!("# T\n\n<!-- pdf-table: compact -->\n\n<!-- pdf-table: landscape -->\n\n{TABLE}");
    assert_eq!(
        table_flags(&md, &o),
        "#table-block(compact: true, keep: false, landscape: true)"
    );
}

#[test]
fn text_between_stacked_directives_drops_the_earlier_ones() {
    let o = default_opts();
    let md = format!(
        "# T\n\n<!-- pdf-table: compact -->\n\n段落\n\n<!-- pdf-table: landscape -->\n{TABLE}"
    );
    assert_eq!(
        table_flags(&md, &o),
        "#table-block(compact: false, keep: false, landscape: true)"
    );
}

#[test]
fn another_comment_between_directives_breaks_the_run() {
    let o = default_opts();
    let md = format!(
        "# T\n\n<!-- pdf-table: compact -->\n<!-- a note -->\n<!-- pdf-table: landscape -->\n{TABLE}"
    );
    assert_eq!(
        table_flags(&md, &o),
        "#table-block(compact: false, keep: false, landscape: true)"
    );
}

#[test]
fn directive_is_ignored_when_disabled_or_not_followed_by_a_table() {
    let mut o = default_opts();
    o.tables.directives = false;
    let md = format!("# T\n\n<!-- pdf-table: compact -->\n{TABLE}");
    assert!(table_flags(&md, &o).contains("compact: false"));
    let o = default_opts();
    let md = format!("# T\n\n<!-- pdf-table: compact -->\n\n段落\n\n{TABLE}");
    assert!(table_flags(&md, &o).contains("compact: false"));
    let t = typst(&format!("# T\n\n<!-- pdf-table: compact -->\n{TABLE}"));
    assert!(!t.contains("pdf-table"), "the comment is not written: {t}");
}

#[test]
fn unknown_directive_names_are_not_validated_when_directives_are_disabled() {
    let mut o = default_opts();
    o.tables.directives = false;
    let md = format!("# T\n\n<!-- pdf-table: compact, shrink -->\n{TABLE}");
    let b = body_with(&md, Format::Typst, &o, &[]);
    assert!(b.diagnostics.is_empty(), "{:?}", b.diagnostics);
    assert!(b.text.contains("compact: false"), "{}", b.text);
}

#[test]
fn unsupported_directive_name_is_an_error_with_position() {
    let md = format!("# T\n\n<!-- pdf-table: compact, shrink -->\n{TABLE}");
    let b = body(&md, Format::Typst);
    assert_eq!(codes(&b), ["E_DOC_PARSE"]);
    let d = b.diagnostics.iter().next().unwrap();
    assert!(
        d.message
            .contains("unsupported pdf-table directive: shrink")
    );
    assert_eq!(d.span.as_ref().unwrap().line, 3);
    // The position is that of the stacked line that names it, not of the run.
    let md = format!("# T\n\n<!-- pdf-table: compact -->\n<!-- pdf-table: shrink -->\n{TABLE}");
    let b = body(&md, Format::Typst);
    let d = b.diagnostics.iter().next().unwrap();
    assert_eq!(d.span.as_ref().unwrap().line, 4);
}

#[test]
fn wide_tables_are_compact_and_thresholds_are_options() {
    let head: Vec<String> = (0..7).map(|i| format!("c{i}")).collect();
    let md = format!(
        "# T\n\n|{}|\n|{}|\n|{}|\n",
        head.join("|"),
        ["---"; 7].join("|"),
        ["x"; 7].join("|")
    );
    assert!(table_flags(&md, &default_opts()).contains("compact: true"));
    let mut o = default_opts();
    o.tables.wide_columns = 8;
    assert!(table_flags(&md, &o).contains("compact: false"));
    let h = html(&md);
    assert!(h.contains("table-wide"), "{h}");
    assert!(!h.contains("table-compact"), "{h}");
}

/// The percentages of `columns: (…)`, or `None` for `columns: N`.
fn column_percentages(typst: &str) -> Option<Vec<f64>> {
    let rest = typst.split("columns: (").nth(1)?;
    let list = rest.split(')').next()?;
    Some(
        list.split(", ")
            .map(|c| c.trim_end_matches('%').parse().unwrap())
            .collect(),
    )
}

fn prose_table(prefix: &str) -> String {
    let prose = "接続時にタイムアウトが発生した場合は、再試行してから結果を報告する。".repeat(3);
    format!(
        "# T\n\n{prefix}| ID | レベル | 内容 | 優先度 |\n|---|---|---|---|\n\
         | TC-001 | 単体 | {prose} | 高 |\n| TC-002 | 結合 | {prose} | 中 |\n"
    )
}

#[test]
fn a_table_that_fits_is_as_wide_as_the_text_area() {
    // TABLE is two short columns: without measuring, Typst would size it to its content
    // and the rule under it (the full text width) would not meet it.
    let p = column_percentages(&typst(&format!("# T\n\n{TABLE}"))).unwrap();
    assert!((p.iter().sum::<f64>() - 100.0).abs() < 1e-6, "{p:?}");
    assert!(p.iter().all(|w| *w > 0.0), "{p:?}");
}

#[test]
fn overflowing_tables_give_prose_columns_more_width_than_code_columns() {
    let t = typst(&prose_table(""));
    let p = column_percentages(&t).unwrap_or_else(|| panic!("{t}"));
    assert_eq!(p.len(), 4);
    assert!((p.iter().sum::<f64>() - 100.0).abs() < 1e-6, "{p:?}");
    assert!(p[2] > 3.0 * p[0], "{p:?}");
    assert!(p[2] > 3.0 * p[3], "{p:?}");
    // No column is narrower than its longest unbreakable run: `TC-`, three CJK characters.
    assert!(p[0] >= 5.0 && p[1] >= 3.5 && p[3] >= 3.5, "{p:?}");
    // HTML is laid out by the browser.
    assert!(!html(&prose_table("")).contains('%'));
}

#[test]
fn landscape_tables_are_fitted_to_the_wider_page() {
    let portrait = column_percentages(&typst(&prose_table(""))).unwrap();
    let landscape =
        column_percentages(&typst(&prose_table("<!-- pdf-table: landscape -->\n"))).unwrap();
    // More room: the narrow columns take a smaller share of the page.
    assert!(landscape[0] < portrait[0], "{portrait:?} {landscape:?}");
}

#[test]
fn long_cells_and_line_breaks_set_the_long_class() {
    let long = "あ".repeat(80);
    let md = format!("# T\n\n| a |\n|---|\n| {long} |\n");
    assert!(html(&md).contains("table-long"));
    let md = format!("# T\n\n| a |\n|---|\n| {} |\n", "あ".repeat(79));
    assert!(!html(&md).contains("table-long"));
    let md = "# T\n\n| a |\n|---|\n| x<br>y |\n| x<br>y |\n| x<br>y |\n";
    assert!(html(md).contains("table-long"));
    let md = "# T\n\n| a |\n|---|\n| x<br>y |\n| x<br>y |\n";
    assert!(!html(md).contains("table-long"));
}

#[test]
fn html_table_classes_follow_directive() {
    let h = html(&format!(
        "# T\n\n<!-- pdf-table: compact, keep-together, landscape -->\n{TABLE}"
    ));
    assert!(
        h.contains(
            "<div class=\"table-wrapper table-keep-together table-compact table-landscape\">"
        ),
        "{h}"
    );
    assert!(
        h.contains("<table class=\"table-keep-together table-compact table-landscape\">"),
        "{h}"
    );
}

#[test]
fn table_cells_get_the_inline_transforms() {
    let t = typst("# T\n\n| a |\n|---|\n| <b>太</b>字<br>次 |\n");
    assert!(t.contains("#strong[太]字 \\ 次"), "{t}");
}

// ---- 5: fences ----

fn fenced(info: &str) -> String {
    format!("# T\n\n```{info}\nsource\n```\n")
}

#[test]
fn code_fence_stays_code() {
    let outs = [FenceOutput::Code];
    let b = body_with(&fenced("bash"), Format::Typst, &default_opts(), &outs);
    assert!(b.text.contains("```bash\nsource\n```"), "{}", b.text);
    let b = body_with(&fenced("c++"), Format::Typst, &default_opts(), &outs);
    assert!(b.text.contains("```cpp\n"), "{}", b.text);
    let b = body_with(&fenced("C#"), Format::Typst, &default_opts(), &outs);
    assert!(b.text.contains("```csharp\n"), "{}", b.text);
    let b = body_with(&fenced(""), Format::Typst, &default_opts(), &outs);
    assert!(b.text.contains("```\nsource\n```"), "{}", b.text);
    let b = body_with(
        "# T\n\n```c\na<b && c>d\n```\n",
        Format::Html,
        &default_opts(),
        &outs,
    );
    assert!(
        b.text
            .contains("<pre><code class=\"language-c\">a&lt;b &amp;&amp; c&gt;d</code></pre>"),
        "{}",
        b.text
    );
}

#[test]
fn figure_output_is_a_numbered_figure() {
    let outs = [FenceOutput::Figure(vec![img("/gen/a.svg", "構造 の 図")])];
    let b = body_with(&fenced("mermaid"), Format::Typst, &default_opts(), &outs);
    assert!(b.diagnostics.is_empty());
    assert!(
        b.text.contains("#figure(\n  image(\"/gen/a.svg\", alt: \"構造 の 図\"),\n  kind: image,\n  caption: [構造 の 図],\n)"),
        "{}",
        b.text
    );
    let b = body_with(
        "# T\n\n## c\n\n```mermaid\nx\n```\n",
        Format::Html,
        &default_opts(),
        &outs,
    );
    assert!(
        b.text
            .contains("<img src=\"/gen/a.svg\" width=\"320\" alt=\"構造 の 図\" />"),
        "{}",
        b.text
    );
    assert!(
        b.text
            .contains("<figcaption><span class=\"fig-num\">図 1-1</span> 構造 の 図</figcaption>"),
        "{}",
        b.text
    );
}

#[test]
fn several_images_share_one_caption() {
    let outs = [FenceOutput::Figure(vec![
        img("/gen/a.svg", "パケット"),
        img("/gen/b.svg", "パケット"),
    ])];
    let b = body_with(&fenced("packet"), Format::Typst, &default_opts(), &outs);
    assert!(b.text.contains("stack(dir: ttb, spacing: 4mm, image(\"/gen/a.svg\", alt: \"パケット\"), image(\"/gen/b.svg\", alt: \"パケット\"))"), "{}", b.text);
    assert_eq!(b.text.matches("caption:").count(), 1);
    let b = body_with(
        "# T\n\n## c\n\n```packet\nx\n```\n",
        Format::Html,
        &default_opts(),
        &outs,
    );
    assert_eq!(b.text.matches("<figure>").count(), 1);
    assert_eq!(b.text.matches("<img ").count(), 2);
}

#[test]
fn empty_alt_gives_number_only_and_no_alt() {
    let outs = [FenceOutput::Figure(vec![img("/gen/a.svg", "")])];
    let b = body_with(&fenced("mermaid"), Format::Typst, &default_opts(), &outs);
    assert!(
        b.text
            .contains("image(\"/gen/a.svg\"),\n  kind: image,\n  caption: [],"),
        "{}",
        b.text
    );
}

#[test]
fn table_output_is_a_bare_image() {
    let outs = [FenceOutput::Table(vec![img("/gen/t.svg", "")])];
    let b = body_with(&fenced("apidoc"), Format::Typst, &default_opts(), &outs);
    assert!(b.text.contains("#image(\"/gen/t.svg\")"), "{}", b.text);
    assert!(!b.text.contains("figure"));
    let b = body_with(&fenced("apidoc"), Format::Html, &default_opts(), &outs);
    assert!(
        b.text
            .contains("<p><img src=\"/gen/t.svg\" width=\"320\" /></p>"),
        "{}",
        b.text
    );
    assert!(!b.text.contains("figure"));
}

#[test]
fn html_output_and_failed() {
    let outs = [FenceOutput::Html("<table id=\"x\"></table>".into())];
    let b = body_with(&fenced("apidoc"), Format::Html, &default_opts(), &outs);
    assert!(b.text.contains("<table id=\"x\"></table>"), "{}", b.text);
    let b = body_with(&fenced("apidoc"), Format::Typst, &default_opts(), &outs);
    assert_eq!(codes(&b), ["E_DSL_RENDER"]);
    assert_eq!(
        b.diagnostics
            .iter()
            .next()
            .unwrap()
            .span
            .as_ref()
            .unwrap()
            .line,
        3
    );
    assert!(!b.text.contains("source"));
    let outs = [FenceOutput::Failed];
    let b = body_with(&fenced("mermaid"), Format::Typst, &default_opts(), &outs);
    assert!(b.diagnostics.is_empty());
    assert!(!b.text.contains("source"));
}

#[test]
fn output_count_mismatch_is_reported_and_missing_ones_are_code() {
    let b = body_with(&fenced("bash"), Format::Typst, &default_opts(), &[]);
    assert_eq!(codes(&b), ["E_DSL_RENDER"]);
    assert!(b.text.contains("```bash\nsource\n```"));
    let outs = [FenceOutput::Code, FenceOutput::Code];
    let b = body_with(&fenced("bash"), Format::Typst, &default_opts(), &outs);
    assert_eq!(codes(&b), ["E_DSL_RENDER"]);
}

#[test]
fn fence_numbers_follow_document_order_through_containers() {
    let md = "# T\n\n```a\n1\n```\n\n> [!NOTE]\n> x\n>\n> ```b\n> 2\n> ```\n\n- l\n\n  ```c\n  3\n  ```\n\n```d\n4\n```\n";
    let outs = [
        FenceOutput::Failed,
        FenceOutput::Code,
        FenceOutput::Failed,
        FenceOutput::Code,
    ];
    let b = body_with(md, Format::Typst, &default_opts(), &outs);
    assert!(b.diagnostics.is_empty());
    assert!(!b.text.contains("```a"));
    assert!(b.text.contains("```b"));
    assert!(!b.text.contains("```c"));
    assert!(b.text.contains("```d"));
}

// ---- 6: figures ----

#[test]
fn image_only_paragraph_is_a_figure() {
    let t = typst("# T\n\n![通知フレームの構造](/target/assets/frame.svg)\n");
    assert!(t.contains("#figure(\n  image(\"/target/assets/frame.svg\", alt: \"通知フレームの構造\"),\n  kind: image,\n  caption: [通知フレームの構造],\n)"), "{t}");
}

#[test]
fn figure_caption_rule() {
    for alt in ["", "図", "図1", "図 12"] {
        let t = typst(&format!("# T\n\n![{alt}](/target/a.svg)\n"));
        assert!(t.contains("caption: [],"), "{alt}: {t}");
    }
    let t = typst("# T\n\n![図1 概要](/target/a.svg)\n");
    assert!(t.contains("caption: [図1 概要],"), "{t}");
}

#[test]
fn only_top_level_image_lines_become_figures() {
    let t = typst(
        "# T\n\n文の ![途中](/target/a.svg) の画像\n\n- ![項目](/target/b.svg)\n\n> ![引用](/target/c.svg)\n",
    );
    assert!(!t.contains("#figure"), "{t}");
    assert!(t.contains("#box(image(\"/target/a.svg\""), "{t}");
}

#[test]
fn figure_numbers_restart_in_each_chapter_in_html() {
    let md = "# T\n\n## 一\n\n![a](/target/1.svg)\n\n![b](/target/2.svg)\n\n## 二\n\n![c](/target/3.svg)\n";
    let h = html(md);
    let nums: Vec<&str> = h
        .split("class=\"fig-num\">")
        .skip(1)
        .map(|rest| rest.split('<').next().unwrap())
        .collect();
    assert_eq!(nums, ["図 1-1", "図 1-2", "図 2-1"], "{h}");
}

#[test]
fn image_attributes_do_not_set_the_size() {
    let t = typst("# T\n\n![x](/target/a.svg){width=100px}\n");
    assert!(!t.contains("width"), "{t}");
}

// ---- 7: inline HTML ----

#[test]
fn inline_tags_in_typst() {
    let t = typst(
        "# T\n\na<br>b <b>太</b><strong>強</strong> <i>斜</i><em>強調</em> <u>線</u> <s>消</s> <mark>印</mark> x<sub>下</sub><sup>上</sup>\n",
    );
    assert!(t.contains("a \\ b"), "{t}");
    assert!(t.contains("#strong[太]#strong[強]"), "{t}");
    assert!(t.contains("#emph[斜]#emph[強調]"), "{t}");
    assert!(t.contains("#underline[線]"), "{t}");
    assert!(t.contains("#strike[消]"), "{t}");
    assert!(t.contains("#highlight[印]"), "{t}");
    assert!(t.contains("#sub[下]#super[上]"), "{t}");
}

#[test]
fn inline_tags_in_html() {
    let h = html(
        "# T\n\na<br>b <b>太</b> <u>線</u> <s>消</s> <mark>印</mark> x<sub>下</sub><sup>上</sup>\n",
    );
    assert!(h.contains("a<br />\nb"), "{h}");
    assert!(h.contains("<strong>太</strong>"), "{h}");
    assert!(h.contains("<u>線</u>"), "{h}");
    assert!(h.contains("<del>消</del>"), "{h}");
    assert!(h.contains("<mark>印</mark>"), "{h}");
    assert!(h.contains("<sub>下</sub><sup>上</sup>"), "{h}");
}

#[test]
fn span_styles() {
    let t = typst(
        "# T\n\n信号 <span style=\"text-decoration: overline;\">RESET</span> と <span style=\"color:#c00\">赤</span> と <span style=\"text-decoration: underline line-through; color: #0A0\">混合</span>\n",
    );
    assert!(t.contains("#overline[RESET]"), "{t}");
    assert!(t.contains("#text(fill: rgb(\"#c00\"))[赤]"), "{t}");
    assert!(
        t.contains("#text(fill: rgb(\"#0a0\"))[#strike[#underline[混合]]]"),
        "{t}"
    );
    let h = html(
        "# T\n\n<span style=\"text-decoration: overline\">R</span> <span style=\"color:#c00\">赤</span>\n",
    );
    assert!(
        h.contains("<span style=\"text-decoration: overline\">R</span>"),
        "{h}"
    );
    assert!(h.contains("<span style=\"color: #c00\">赤</span>"), "{h}");
}

#[test]
fn unsupported_tags_are_text_with_a_warning_each() {
    let b = body(
        "# T\n\n<kbd>Ctrl</kbd> と <span style=\"font-weight:bold\">太</span> と <b>閉じない\n",
        Format::Typst,
    );
    assert_eq!(codes(&b), ["W_DOC_HTML_TAG_LITERAL"; 5]);
    assert!(b.text.contains("\\<kbd\\>Ctrl\\</kbd\\>"), "{}", b.text);
    assert!(b.text.contains("\\<b\\>閉じない"), "{}", b.text);
    let msgs: Vec<&str> = b.diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        msgs[0],
        "unsupported inline HTML tag <kbd>; written as text"
    );
    assert_eq!(
        msgs[1],
        "unsupported inline HTML tag </kbd>; written as text"
    );
    assert!(b.diagnostics.iter().all(|d| d.span.is_some()));
    assert_eq!(
        b.diagnostics
            .iter()
            .next()
            .unwrap()
            .span
            .as_ref()
            .unwrap()
            .column,
        1
    );
}

#[test]
fn nested_same_tags_and_comments() {
    let t = typst("# T\n\n<b>a<b>b</b>c</b> と <!-- 消える --> 後\n");
    assert!(t.contains("#strong[a#strong[b]c]"), "{t}");
    assert!(!t.contains("消える"));
}

// ---- 7: HTML blocks ----

#[test]
fn html_table_with_spans() {
    let t = typst(
        "# T\n\n<table>\n<tr><th>名</th><th>値</th></tr>\n<tr><td rowspan=\"2\"><b>A</b></td><td>1</td></tr>\n<tr><td>2</td></tr>\n</table>\n",
    );
    assert!(
        t.contains("#table-block(compact: false, keep: false, landscape: false)["),
        "{t}"
    );
    assert!(t.contains("rowspan: 2"), "{t}");
    assert!(t.contains("#strong[A]"), "{t}");
}

#[test]
fn html_img_is_an_image_but_not_a_figure() {
    let t = typst("# T\n\n<img src=\"/target/a.svg\" alt=\"図\">\n");
    assert!(t.contains("image(\"/target/a.svg\""), "{t}");
    assert!(!t.contains("#figure"), "{t}");
}

#[test]
fn unsupported_html_blocks_are_errors() {
    for (md, tag) in [
        ("<div>x</div>\n", "div"),
        (
            "<details>\n<summary>s</summary>\nb\n</details>\n",
            "details",
        ),
        ("<ul><li>a</li></ul>\n", "ul"),
        ("<table><tr><td><div>x</div></td></tr></table>\n", "div"),
    ] {
        let b = body(&format!("# T\n\n{md}"), Format::Typst);
        assert_eq!(
            codes(&b),
            ["E_DOC_HTML_UNSUPPORTED"],
            "{md}: {:?}",
            b.diagnostics
        );
        let d = b.diagnostics.iter().next().unwrap();
        assert_eq!(
            d.message,
            format!("unsupported HTML block: <{tag}>"),
            "{md}"
        );
        assert_eq!(d.span.as_ref().unwrap().line, 3, "{md}");
    }
}

#[test]
fn comment_blocks_are_dropped_silently() {
    let t = typst("# T\n\n<!-- メモ -->\n\n後\n");
    assert!(!t.contains("メモ"));
    assert!(t.contains("後"));
}

#[test]
fn html_fence_is_converted_and_not_a_fence() {
    let md = "# T\n\n```html\n<table><tr><td>x</td></tr></table>\n```\n";
    let b = body(md, Format::Typst);
    assert!(b.diagnostics.is_empty(), "{:?}", b.diagnostics);
    assert!(b.text.contains("#table-block("), "{}", b.text);
    let b = body("# T\n\n```html\n<div>x</div>\n```\n", Format::Typst);
    assert_eq!(codes(&b), ["E_DOC_HTML_UNSUPPORTED"]);
}

#[test]
fn directive_before_an_html_table_applies() {
    let t = typst("# T\n\n<!-- pdf-table: landscape -->\n<table><tr><td>x</td></tr></table>\n");
    assert!(t.contains("landscape: true"), "{t}");
}

#[test]
fn directive_before_an_html_fence_applies_to_its_table() {
    let t = typst(
        "# T\n\n<!-- pdf-table: landscape -->\n```html\n<table><tr><td>x</td></tr></table>\n```\n",
    );
    assert!(t.contains("landscape: true"), "{t}");
}

// ---- 0: East Asian line breaks ----

#[test]
fn east_asian_soft_breaks() {
    let t = typst("# T\n\n日本語の\n行末で\n改行する。\nEnglish\n日本語\n続き **太字**\n次\n");
    assert!(
        t.contains("日本語の行末で改行する。 English 日本語続き #strong[太字]次"),
        "{t}"
    );
    let h = html("# T\n\n日本語の\n行末。\n");
    assert!(h.contains("<p>日本語の行末。</p>"), "{h}");
}

// ---- links ----

#[test]
fn links_to_missing_headings_become_text() {
    let b = body(
        "# T\n\n## 用語 {#terms}\n\n[用語](#terms) と [無い](#nowhere) と [外](https://example.com/)\n",
        Format::Typst,
    );
    assert_eq!(codes(&b), ["W_DOC_LINK_UNRESOLVED"]);
    let d = b.diagnostics.iter().next().unwrap();
    assert_eq!(
        d.message,
        "link target #nowhere does not exist; written as text"
    );
    assert_eq!(d.span.as_ref().unwrap().line, 5);
    assert!(b.text.contains("#link(<terms>)[用語]"), "{}", b.text);
    assert!(b.text.contains("と 無い と"), "{}", b.text);
    assert!(b.text.contains("https://example.com/"));
}

// ---- footnotes ----

#[test]
fn footnotes() {
    let t = typst("# T\n\n本文[^1]。\n\n[^1]: 脚注の本文。\n");
    assert!(t.contains("#footnote[脚注の本文。]"), "{t}");
    let h = html("# T\n\n本文[^1]。\n\n[^1]: 脚注の本文。\n");
    assert!(h.contains("footnote-ref"), "{h}");
    assert!(h.contains("id=\"footnotes\""), "{h}");
}

// ---- toc flag and HTML numbering ----

fn opts(f: impl FnOnce(&mut RenderOptions)) -> RenderOptions {
    let mut o = default_opts();
    f(&mut o);
    o
}

#[test]
fn toc_flag() {
    let md = "# T\n\n## 概要\n\n### 詳細\n";
    let flag = |md: &str, o: &RenderOptions, fmt| body_with(md, fmt, o, &[]).toc;
    for fmt in [Format::Typst, Format::Html] {
        assert!(flag(md, &default_opts(), fmt));
        assert!(!flag(md, &opts(|o| o.toc.enabled = false), fmt));
        assert!(!flag("# T\n\n本文だけ\n", &default_opts(), fmt));
        assert!(!flag("# T\n\n## 目次\n\n## 概要\n", &default_opts(), fmt));
        assert!(!flag(
            "# T\n\n## 1. 目次\n\n## 概要\n",
            &default_opts(),
            fmt
        ));
    }
    // all headings are deeper than the depth
    let md = "# T\n\n## a\n";
    let o = opts(|o| o.toc.depth = 1);
    assert!(flag(md, &o, Format::Typst));
}

#[test]
fn html_toc_and_section_numbers() {
    let md = "# T\n\n## 概要\n\n### 用語\n\n#### 細目\n\n## 仕様\n";
    let h = body_with(
        md,
        Format::Html,
        &opts(|o| {
            o.toc.depth = 2;
            o.numbering.depth = 3;
        }),
        &[],
    )
    .text;
    assert!(h.starts_with("<nav id=\"toc\" role=\"doc-toc\">"), "{h}");
    assert!(h.contains("<ul><li><a href=\"#概要\">1 概要</a><ul><li><a href=\"#用語\">1.1 用語</a></li></ul></li><li><a href=\"#仕様\">2 仕様</a></li></ul>"), "{h}");
    assert!(
        h.contains("<h3 id=\"用語\"><span class=\"sec-num\">1.1</span> 用語</h3>"),
        "{h}"
    );
    assert!(
        h.contains("<h4 id=\"細目\">細目</h4>")
            || h.contains("<h4 id=\"細目\"><span class=\"sec-num\">1.1.1</span> 細目</h4>"),
        "{h}"
    );
    assert!(!h.contains("細目</a>"), "deeper than toc depth");
}

#[test]
fn html_numbers_can_be_disabled_and_limited() {
    let md = "# T\n\n## 概要\n\n### 用語\n";
    let h = body_with(
        md,
        Format::Html,
        &opts(|o| o.numbering.enabled = false),
        &[],
    )
    .text;
    assert!(!h.contains("sec-num"), "{h}");
    let h = body_with(md, Format::Html, &opts(|o| o.numbering.depth = 1), &[]).text;
    assert!(h.contains("<span class=\"sec-num\">1</span> 概要"), "{h}");
    assert!(h.contains("<h3 id=\"用語\">用語</h3>"), "{h}");
}

#[test]
fn render_does_not_change_the_document() {
    let doc = parse(&Assembled::from_text("# T\n\n## a\n\n日本語\n続き\n")).unwrap();
    let a = doc.render(Format::Typst, &default_opts(), &[]).text;
    let b = doc.render(Format::Typst, &default_opts(), &[]).text;
    assert_eq!(a, b);
    assert_eq!(doc.meta().title, "T");
}
