#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "integration tests fail by panicking"
)]
use std::fs;
use std::path::{Path, PathBuf};

use puzzle_diag::{Diagnostics, codes};
use puzzle_html::{HtmlJob, render};
use puzzle_theme::{Revision, Roots, TemplateInputs, Theme};
use tempfile::TempDir;

const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"2\"/>";

struct Fx {
    dir: TempDir,
    theme: Theme,
    inputs: TemplateInputs,
}

impl Fx {
    fn new() -> Fx {
        let theme = puzzle_theme::resolve("@puzzle/blueprint", Path::new(".")).unwrap();
        let inputs = TemplateInputs::from_theme(&theme, "Doc");
        let dir = TempDir::new().unwrap();
        for sub in ["target/assets", "gen", "ws/config/assets", "styles"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        fs::write(dir.path().join("target/assets/a.svg"), SVG).unwrap();
        fs::write(dir.path().join("gen/g.svg"), SVG).unwrap();
        fs::write(
            dir.path().join("ws/config/assets/logo.png"),
            [0x89, b'P', b'N', b'G'],
        )
        .unwrap();
        Fx { dir, theme, inputs }
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.dir.path().join(rel)
    }

    fn render_with(&self, body: &str, stylesheets: &[PathBuf]) -> Result<String, Diagnostics> {
        render(&HtmlJob {
            body,
            inputs: &self.inputs,
            theme: &self.theme,
            stylesheets,
            roots: Roots {
                target: &self.path("target"),
                generated: &self.path("gen"),
                workspace: &self.path("ws"),
            },
        })
    }

    fn render(&self, body: &str) -> String {
        self.render_with(body, &[]).unwrap()
    }
}

fn b64(data: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(data)
}

fn first_error(r: Result<String, Diagnostics>) -> (String, String) {
    let d = r.unwrap_err();
    let first = d.iter().next().unwrap();
    (first.code.to_string(), first.message.clone())
}

/// The text of the first `<pre><code …>` block, without tags and references.
fn code_text(html: &str) -> String {
    let start = html.find("<pre><code").unwrap();
    let start = start + html[start..].find('>').unwrap() + 1;
    let start = start + html[start..].find('>').unwrap() + 1;
    let end = start + html[start..].find("</code>").unwrap();
    let mut out = String::new();
    let mut in_tag = false;
    for c in html[start..end].chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

fn colours(html: &str) -> std::collections::BTreeSet<String> {
    html.match_indices("color:#")
        .map(|(i, _)| html[i + 6..i + 13].to_string())
        .collect()
}

#[test]
fn writes_the_page_skeleton() {
    let fx = Fx::new();
    let html = fx.render("<h2 id=\"a\">A</h2>\n<p>text</p>");
    assert!(
        html.starts_with("<!DOCTYPE html>\n<html lang=\"ja\">\n<head>\n<meta charset=\"utf-8\">")
    );
    assert!(html.contains("<title>Doc</title>"));
    let head_end = html.find("</head>").unwrap();
    let header = html.find("<header class=\"doc-header\">").unwrap();
    let main = html
        .find("<main class=\"doc-body\" data-alert=\"bar\"")
        .unwrap();
    assert!(head_end < header && header < main);
    assert!(html.contains("<h1 class=\"doc-title\">Doc</h1>"));
    assert!(html[main..].contains("<h2 id=\"a\">A</h2>\n<p>text</p>\n</main>\n</body>\n</html>\n"));
    // No cover pattern, stamp or watermark, and nothing optional without a value.
    let page = &html[head_end..];
    assert!(!page.contains("doc-confidential"));
    assert!(!page.contains("doc-meta"));
    assert!(!page.contains("doc-revisions"));
    assert!(!page.contains("watermark"));
    assert!(!page.contains("<script"));
}

#[test]
fn writes_the_header_block_with_escaped_values() {
    let mut fx = Fx::new();
    fx.inputs.title = "A <b>&\"title\"".into();
    fx.inputs.confidential = Some("社外秘 <x>".into());
    fx.inputs.doc_id = Some("DOC-<1>".into());
    fx.inputs.version = Some("1.0".into());
    fx.inputs.date = Some("2026-12-06".into());
    fx.inputs.author = Some("Ann & Bob".into());
    fx.inputs.company = Some("Example Corp".into());
    fx.inputs.department = Some(String::new());
    fx.inputs.revisions = vec![Revision {
        version: "1.0".into(),
        date: "2026-12-06".into(),
        note: "初版 <draft>".into(),
        author: None,
    }];
    let html = fx.render("");
    assert!(html.contains("<title>A &lt;b&gt;&amp;&quot;title&quot;</title>"));
    assert!(html.contains("<h1 class=\"doc-title\">A &lt;b&gt;&amp;&quot;title&quot;</h1>"));
    assert!(html.contains("<p class=\"doc-confidential\">社外秘 &lt;x&gt;</p>"));
    assert!(html.contains("<tr><th scope=\"row\">文書番号</th><td>DOC-&lt;1&gt;</td></tr>"));
    assert!(html.contains("<tr><th scope=\"row\">版数</th><td>1.0</td></tr>"));
    assert!(html.contains("<tr><th scope=\"row\">作成日</th><td>2026-12-06</td></tr>"));
    assert!(html.contains("<tr><th scope=\"row\">作成者</th><td>Ann &amp; Bob</td></tr>"));
    assert!(html.contains("<tr><th scope=\"row\">会社名</th><td>Example Corp</td></tr>"));
    // An empty string means "leave it out".
    assert!(!html.contains("部署"));
    assert!(html.contains("<tr><td>1.0</td><td>2026-12-06</td><td>初版 &lt;draft&gt;</td></tr>"));
    // The rows keep the order doc id, version, date, author, company.
    let at = |s: &str| html.find(s).unwrap();
    assert!(at("文書番号") < at("版数") && at("版数") < at("作成日"));
    assert!(at("作成日") < at("作成者") && at("作成者") < at("会社名"));
    assert!(!html.contains("<b>&"));
}

#[test]
fn code_is_coloured_in_the_syntax_colours_of_the_palette() {
    let code =
        "<pre><code class=\"language-rust\">fn main() { let x = 1 + 2; } // done</code></pre>";
    let colours_of = |fx: &Fx| {
        let html = fx.render(code);
        let mut found: Vec<String> = html
            .split("style=\"color:")
            .skip(1)
            .map(|rest| rest[..rest.find(';').unwrap()].to_owned())
            .collect();
        found.sort();
        found.dedup();
        found
    };
    let mut fx = Fx::new();
    let blue = fx.theme.default_colors().roles;
    let default = colours_of(&fx);
    // The keyword, the function, the number, the comment and the operator are in the palette's
    // colours, and the base is the palette's ink.
    for c in [
        blue.syntax.keyword,
        blue.syntax.function,
        blue.syntax.number,
        blue.syntax.comment,
        blue.syntax.operator,
        blue.ink,
    ] {
        assert!(default.contains(&c.to_string()), "{c} in {default:?}");
    }

    // Another palette colours the same code in its own colours, and none of the first's.
    let burgundy = puzzle_theme::resolve_colors("burgundy").unwrap();
    fx.inputs.apply_colors(&burgundy);
    let other = colours_of(&fx);
    assert!(
        other.contains(&burgundy.roles.syntax.keyword.to_string()),
        "{other:?}"
    );
    assert!(
        other.contains(&burgundy.roles.syntax.number.to_string()),
        "{other:?}"
    );
    assert!(
        !other.contains(&blue.syntax.keyword.to_string()),
        "{other:?}"
    );

    // The mono palette's code is grey: red = green = blue in every colour.
    fx.inputs
        .apply_colors(&puzzle_theme::resolve_colors("mono").unwrap());
    for c in colours_of(&fx) {
        let hex = c.trim_start_matches('#');
        assert!(hex[0..2] == hex[2..4] && hex[2..4] == hex[4..6], "{c}");
    }
}

#[test]
fn the_feature_list_is_written_only_when_there_are_features() {
    let mut fx = Fx::new();
    assert!(!fx.render("").contains("<ul class=\"doc-features\">"));
    fx.inputs.features = vec!["BLE <5>".into(), "8 MiB".into()];
    let html = fx.render("");
    assert!(
        html.contains("<ul class=\"doc-features\">\n<li>BLE &lt;5&gt;</li>\n<li>8 MiB</li>\n</ul>")
    );
}

/// The page without its first `<style>` block, the one with the variables.
fn without_variables(html: &str) -> String {
    let start = html.find("<style").unwrap();
    let end = html[start..].find("</style>").unwrap() + start + "</style>".len();
    format!("{}{}", &html[..start], &html[end..])
}

#[test]
fn every_colour_role_is_a_variable_and_a_palette_changes_only_those() {
    let mut fx = Fx::new();
    let blue = fx.render("<p>text</p>");
    for role in [
        "ink",
        "mute",
        "faint",
        "accent",
        "accent2",
        "confidential",
        "rule",
        "surface",
        "code",
        "tint",
        "watermark",
        "alert-note",
        "alert-tip",
        "alert-important",
        "alert-warning",
        "alert-caution",
    ] {
        assert!(blue.contains(&format!("--{role}: #")), "{role}");
    }
    assert!(blue.contains("--accent: #2b5797;"));

    fx.inputs
        .apply_colors(&puzzle_theme::resolve_colors("mono").unwrap());
    let mono = fx.render("<p>text</p>");
    assert!(mono.contains("--accent: #1f1f1f;"));
    assert_ne!(blue, mono);
    assert_eq!(without_variables(&blue), without_variables(&mono));

    // The accent of the profile is the document's accent, whatever the palette.
    fx.inputs.accent = puzzle_theme::Rgb(1, 2, 3);
    assert!(fx.render("").contains("--accent: #010203;"));
}

#[test]
fn the_revision_table_has_a_column_for_authors_only_when_one_is_named() {
    let mut fx = Fx::new();
    fx.inputs.revisions = vec![
        Revision {
            version: "1.0".into(),
            date: "2026-12-06".into(),
            note: "初版".into(),
            author: Some("Ann & Bob".into()),
        },
        Revision {
            version: "1.1".into(),
            date: "2026-12-07".into(),
            note: "修正".into(),
            author: None,
        },
    ];
    let html = fx.render("");
    assert!(html.contains("<th>版</th><th>日付</th><th>内容</th><th>担当</th>"));
    assert!(html.contains("<td>初版</td><td>Ann &amp; Bob</td></tr>"));
    assert!(html.contains("<td>修正</td><td></td></tr>"));
}

#[test]
fn embeds_images_from_every_root() {
    let fx = Fx::new();
    let body = "<figure><img src=\"/target/assets/a.svg\" alt=\"A &amp; B\" /></figure>\n\
                <p><img src=\"/gen/g.svg\" width=\"320\" /> <img src='/workspace/config/assets/logo.png'></p>";
    let html = fx.render(body);
    let svg = format!("data:image/svg+xml;base64,{}", b64(SVG.as_bytes()));
    assert_eq!(html.matches(&svg).count(), 2);
    let png = format!("data:image/png;base64,{}", b64(&[0x89, b'P', b'N', b'G']));
    assert!(html.contains(&png));
    assert!(html.contains("alt=\"A &amp; B\""));
    assert!(html.contains("width=\"320\""));
    assert!(!html.contains("/target/"));
    assert!(!html.contains("/gen/"));
}

#[test]
fn leaves_other_image_sources_alone() {
    let fx = Fx::new();
    let body = "<img src=\"https://example.com/x.png\"><img src=\"data:image/png;base64,AAAA\">\
                <img src=\"#frag\"><img src=\"/elsewhere/x.png\"><img alt=\"none\">";
    let html = fx.render(body);
    assert!(html.contains(body));
}

#[test]
fn finds_files_with_percent_escapes() {
    let fx = Fx::new();
    fs::write(fx.path("target/assets/my fig.svg"), SVG).unwrap();
    let html = fx.render("<img src=\"/target/assets/my%20fig.svg\">");
    assert!(html.contains("data:image/svg+xml;base64,"));
}

#[test]
fn reports_every_missing_or_unusable_image() {
    let fx = Fx::new();
    fs::write(fx.path("target/assets/doc.pdf"), "x").unwrap();
    let body = "<img src=\"/target/assets/missing.svg\"><img src=\"/gen/none.png\">\
                <img src=\"/target/assets/doc.pdf\"><img src=\"/theme/html/none.svg\">\
                <img src=\"/target/../ws/config/assets/logo.png\">";
    let d = fx.render_with(body, &[]).unwrap_err();
    let messages: Vec<_> = d.iter().map(|x| x.message.clone()).collect();
    assert_eq!(messages.len(), 5, "{messages:?}");
    assert!(d.iter().all(|x| x.code == codes::E_HTML_RENDER));
    assert!(
        messages[0].contains("/target/assets/missing.svg") && messages[0].contains("not found")
    );
    assert!(messages[1].contains("/gen/none.png"));
    assert!(messages[2].contains("unsupported file type"));
    assert!(messages[3].contains("theme"));
    assert!(messages[4].contains("leaves its directory"));
}

#[test]
fn puts_the_stylesheets_in_order_after_the_theme() {
    let fx = Fx::new();
    fs::write(fx.path("styles/one.css"), "/* one */ p { color: red }").unwrap();
    fs::write(fx.path("styles/two.css"), "/* two */ p { color: blue }\n").unwrap();
    let html = fx
        .render_with(
            "<p>x</p>",
            &[fx.path("styles/one.css"), fx.path("styles/two.css")],
        )
        .unwrap();
    let variables = html.find("--font-mono").unwrap();
    let theme = html.find(".doc-confidential").unwrap();
    let one = html.find("/* one */").unwrap();
    let two = html.find("/* two */").unwrap();
    assert!(variables < theme && theme < one && one < two);
    // The variables, the shared component rules, the theme's own and the two profile files.
    assert_eq!(html.matches("<style>").count(), 5);
    assert_eq!(html.matches("</style>").count(), 5);
    assert!(html.find("</style>\n</head>").is_some());
}

#[test]
fn writes_the_theme_tokens_as_variables() {
    let mut fx = Fx::new();
    fx.inputs.accent = "#112233".parse().unwrap();
    let html = fx.render("");
    assert!(html.contains("--ink: #16181d;"));
    assert!(html.contains("--accent: #112233;"));
    assert!(html.contains("--accent2: #3aa0c8;"));
    assert!(html.contains("--confidential: #c8102e;"));
    assert!(html.contains("--font-body: \"Inter\", \"Noto Sans CJK JP\", sans-serif;"));
    assert!(
        html.contains("--font-mono: \"Intel One Mono\", \"Noto Sans Mono CJK JP\", monospace;")
    );
}

#[test]
fn embeds_files_named_by_stylesheet_urls() {
    let fx = Fx::new();
    fs::write(fx.path("styles/pic.svg"), SVG).unwrap();
    fs::write(
        fx.path("styles/site.css"),
        "/* url(commented-out.png) */\n\
         .a { background: url(pic.svg?v=1#x) }\n\
         .b { background: url('/target/assets/a.svg') }\n\
         .c { background: url(\"https://example.com/x.png\") url(data:image/png;base64,AA) url(#f) }\n",
    )
    .unwrap();
    let html = fx.render_with("", &[fx.path("styles/site.css")]).unwrap();
    let svg = format!("url(\"data:image/svg+xml;base64,{}\")", b64(SVG.as_bytes()));
    assert_eq!(html.matches(&svg).count(), 2);
    assert!(html.contains("url(commented-out.png)"));
    assert!(
        html.contains("url(\"https://example.com/x.png\") url(data:image/png;base64,AA) url(#f)")
    );
}

#[test]
fn reports_a_missing_stylesheet_and_a_missing_url_with_its_position() {
    let fx = Fx::new();
    fs::write(
        fx.path("styles/bad.css"),
        "a {}\nb { background: url( \"gone.png\" ) }\n",
    )
    .unwrap();
    let d = fx
        .render_with("", &[fx.path("styles/nope.css"), fx.path("styles/bad.css")])
        .unwrap_err();
    let all: Vec<_> = d.iter().collect();
    assert_eq!(all.len(), 2);
    assert!(all[0].message.contains("nope.css") && all[0].span.is_none());
    let span = all[1].span.as_ref().unwrap();
    assert_eq!(span.file, fx.path("styles/bad.css"));
    assert_eq!((span.line, span.column), (2, 23));
    assert!(all[1].message.contains("gone.png"));
}

#[test]
fn keeps_a_stylesheet_from_closing_its_style_element() {
    let fx = Fx::new();
    fs::write(
        fx.path("styles/x.css"),
        "p::after { content: \"</style><script>x</script>\" }",
    )
    .unwrap();
    let html = fx.render_with("", &[fx.path("styles/x.css")]).unwrap();
    assert_eq!(html.matches("</style>").count(), 4);
    assert!(html.contains("<\\/style>"));
}

#[test]
fn colours_a_rust_block_and_keeps_its_text() {
    let fx = Fx::new();
    let code = "fn main() {\n    let s = \"a<b\"; // c & d\n    println!(\"{}\", s);\n}\n";
    let body = format!(
        "<pre><code class=\"language-rust\">{}</code></pre>",
        code.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    );
    let html = fx.render(&body);
    assert!(html.contains("<pre><code class=\"language-rust\"><span style=\"color:#"));
    assert!(colours(&html).len() >= 3, "{:?}", colours(&html));
    assert_eq!(code_text(&html), code);
    assert!(!html.contains("a<b"));
}

#[test]
fn colours_shell_and_powershell_blocks() {
    let fx = Fx::new();
    let sh = "#!/bin/sh\nexport A=\"x\"\nif [ -f \"$A\" ]; then echo ok; fi\n";
    let ps = "Get-ChildItem | Where-Object { $_.Length -gt 1 } # list\n";
    for (lang, code) in [("sh", sh), ("bash", sh), ("shell", sh), ("powershell", ps)] {
        let body = format!(
            "<pre><code class=\"language-{lang}\">{}</code></pre>",
            code.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
        );
        let html = fx.render(&body);
        assert!(html.contains("<span style=\"color:#"), "{lang}");
        assert!(colours(&html).len() >= 2, "{lang}: {:?}", colours(&html));
        assert_eq!(code_text(&html), code, "{lang}");
    }
}

#[test]
fn leaves_other_code_untouched() {
    let fx = Fx::new();
    let body = "<pre><code>plain &lt;x&gt;</code></pre>\
                <pre><code class=\"language-no-such\">a &amp; b</code></pre>\
                <p><code class=\"language-rust\">fn</code></p>";
    let html = fx.render(body);
    assert!(html.contains(body));
}

#[test]
fn colours_each_block_with_its_own_language() {
    let fx = Fx::new();
    let body = "<pre><code class=\"language-json\">{\"a\": 1}</code></pre>\
                <pre><code>untouched</code></pre>\
                <pre><code class=\"language-rust\">let x = 1;</code></pre>";
    let html = fx.render(body);
    assert!(html.contains("<pre><code>untouched</code></pre>"));
    assert!(html.matches("<span style=\"color:#").count() > 2);
    assert!(!html.contains("{\"a\": 1}</code>"));
}

#[test]
fn renders_the_same_bytes_twice() {
    let fx = Fx::new();
    fs::write(
        fx.path("styles/x.css"),
        ".a { background: url(/gen/g.svg) }",
    )
    .unwrap();
    let body = "<h2 id=\"a\">A</h2><img src=\"/gen/g.svg\"><pre><code class=\"language-rust\">fn f() {}</code></pre>";
    let sheets = [fx.path("styles/x.css")];
    let a = fx.render_with(body, &sheets).unwrap();
    let b = fx.render_with(body, &sheets).unwrap();
    assert_eq!(a, b);
}

#[test]
fn error_code_is_html_render() {
    let fx = Fx::new();
    let (code, _) = first_error(fx.render_with("<img src=\"/gen/none.svg\">", &[]));
    assert_eq!(code, "E_HTML_RENDER");
}

mod document {
    use super::*;
    use puzzle_doc::{FenceOutput, Format, RenderOptions, Source};

    const INDEX: &str = "---\ndoc-id: DOC-001\nversion: 1.0\ndate: 2026-12-06\nauthor: Sample Author\n---\n\
# 通信仕様書\n\n## 概要\n\n本文の一行目。<br>**強調**と`code`。\n\n![構造の図](../assets/a.svg)\n\n\
> [!NOTE] 注意\n> 本文\n\n```rust\nfn main() { println!(\"{}\", 1 < 2); }\n```\n\n\
| A | B |\n| --- | --- |\n| 1 | 2 |\n\n## 詳細\n\n### 手順\n\n文章[^1]。\n\n[^1]: 脚注。\n";

    #[test]
    fn finishes_a_body_from_puzzle_doc() {
        let fx = Fx::new();
        let src = fx.path("target/src");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("index.md"), INDEX).unwrap();
        let assembled = puzzle_doc::assemble(&Source {
            entry: &src.join("index.md"),
            target_root: &fx.path("target"),
            workspace_root: &fx.path("ws"),
            expand: None,
        })
        .unwrap();
        let doc = puzzle_doc::parse(&assembled).unwrap();
        let outputs = vec![FenceOutput::Code; doc.fences().len()];
        let body = doc.render(Format::Html, &RenderOptions::default(), &outputs);
        assert!(
            !body
                .diagnostics
                .iter()
                .any(|d| d.severity == puzzle_diag::Severity::Error)
        );

        let mut fx = fx;
        let meta = doc.meta();
        fx.inputs.title = meta.title.clone();
        fx.inputs.doc_id = meta.doc_id.clone();
        fx.inputs.version = meta.version.clone();
        fx.inputs.date = meta.date.clone();
        fx.inputs.author = meta.author.clone();
        let html = fx.render(&body.text);

        let at = html.find("</style>\n</head>").unwrap();
        let page = &html[at..];
        // The data URI of a 4x2 SVG is short enough to keep in the snapshot.
        insta::assert_snapshot!(page);
        assert!(!page.contains("/target/"));
    }
}

#[test]
fn alert_icon_markers_become_inline_svg_of_the_theme() {
    let fx = Fx::new();
    let kinds = ["note", "tip", "important", "warning", "caution"];
    let marker = |k: &str| {
        format!(
            "<p class=\"markdown-alert-title\"><span class=\"markdown-alert-icon\" data-alert-icon=\"{k}\"></span>{k}</p>"
        )
    };
    let body = kinds.map(marker).concat();
    let html = fx.render(&body);
    assert!(!html.contains("data-alert-icon"), "{html}");
    for k in kinds {
        let theme_svg = fx.theme.alert_icon(k).unwrap();
        let root_rest = theme_svg.strip_prefix("<svg").unwrap();
        let want = format!(
            "<p class=\"markdown-alert-title\"><svg class=\"markdown-alert-icon\" aria-hidden=\"true\" focusable=\"false\"{root_rest}{k}</p>"
        );
        assert!(html.contains(&want), "{k}: {html}");
    }
}

#[test]
fn an_alert_icon_of_an_unknown_kind_is_reported() {
    let fx = Fx::new();
    let err = fx
        .render_with(
            "<p><span class=\"markdown-alert-icon\" data-alert-icon=\"bogus\"></span></p>",
            &[],
        )
        .unwrap_err();
    let d = err.iter().next().unwrap();
    assert_eq!(d.code, codes::E_HTML_RENDER);
    assert!(d.message.contains("bogus"), "{}", d.message);
}

const CODE: &str = "<pre><code class=\"language-rust\">let n = 1;\nlet s = \"x\";\n</code></pre>\n\
                    <pre><code>no language\nsecond\n</code></pre>";

#[test]
fn the_styles_are_named_on_main_and_the_default_adds_no_markup_to_code() {
    let mut fx = Fx::new();
    let html = fx.render(CODE);
    assert!(
        html.contains(
            "<main class=\"doc-body\" data-alert=\"bar\" data-code=\"box\" data-table=\"rule\" data-heading=\"rule\" data-chapter-break data-caption=\"label\" data-caption-position=\"below\" data-quote=\"native\" data-list=\"native\">"
        ),
        "{html}"
    );
    // Numbers and the label are opt-in in the HTML, so the code is coloured text only.
    assert!(!html.contains("class=\"ln\"") && !html.contains("code-lang\">"));

    fx.inputs.components.alert = puzzle_theme::AlertStyle::Card;
    fx.inputs.components.table = puzzle_theme::TableStyle::Zebra;
    let html = fx.render("");
    assert!(html.contains("data-alert=\"card\" data-code=\"box\" data-table=\"zebra\""));
}

#[test]
fn the_new_styles_are_named_on_main_and_a_chapter_that_does_not_start_a_page_has_no_mark() {
    use puzzle_theme::{CaptionPosition, CaptionStyle, HeadingStyle, ListStyle, QuoteStyle};
    let mut fx = Fx::new();
    fx.inputs.components.heading = HeadingStyle::Side;
    fx.inputs.components.chapter_break = false;
    fx.inputs.components.caption = CaptionStyle::Strip;
    fx.inputs.components.caption_position = CaptionPosition::Above;
    fx.inputs.components.quote = QuoteStyle::Mark;
    fx.inputs.components.list = ListStyle::Dash;
    let html = fx.render("");
    assert!(
        html.contains(
            "data-heading=\"side\" data-caption=\"strip\" data-caption-position=\"above\" data-quote=\"mark\" data-list=\"dash\">"
        ),
        "{html}"
    );
    // The attribute is in the stylesheet too; look at the tag.
    let main = &html[html.find("<main ").unwrap()..];
    assert!(!main[..main.find('>').unwrap()].contains("data-chapter-break"));
}

#[test]
fn the_shared_stylesheet_draws_every_heading_caption_quote_and_list_style() {
    use puzzle_theme::{CaptionStyle, HeadingStyle, ListStyle, QuoteStyle};
    let fx = Fx::new();
    let css = fx.theme.component_css();
    let groups: [(&str, Vec<&str>); 4] = [
        ("heading", HeadingStyle::names()),
        ("caption", CaptionStyle::names()),
        ("quote", QuoteStyle::names()),
        ("list", ListStyle::names()),
    ];
    for (family, names) in groups {
        for name in names {
            // `native`, the default caption and the plain heading draw nothing of their own.
            if name == "native"
                || (family == "caption" && name == "label")
                || (family == "heading" && name == "plain")
            {
                continue;
            }
            assert!(
                css.contains(&format!("[data-{family}=\"{name}\"]")),
                "components.css has no rule for {family} {name}"
            );
        }
    }
    assert!(css.contains("[data-chapter-break]"));
    assert!(css.contains("[data-caption-position=\"above\"]"));
}

#[test]
fn line_numbers_wrap_each_line_and_the_label_names_the_language() {
    let mut fx = Fx::new();
    fx.inputs.components.line_numbers.html = true;
    fx.inputs.components.language_label = true;
    let html = fx.render(CODE);
    assert!(html.contains("<main class=\"doc-body\" data-alert=\"bar\" data-code=\"box\" data-code-numbers data-table=\"rule\" data-heading=\"rule\""));
    // Two lines of the Rust block and two of the block without a language.
    assert_eq!(html.matches("<span class=\"ln\">").count(), 4);
    // Only the block with a language gets the label, once.
    assert_eq!(
        html.matches("<span class=\"code-lang\">rust</span>")
            .count(),
        1
    );
    assert_eq!(html.matches("code-lang\">").count(), 1);
    // The text of the code is untouched by the numbering.
    assert!(html.contains("no language\n</span>"), "{html}");
}

#[test]
fn the_header_style_always_labels_and_the_dark_style_is_coloured_for_its_ground() {
    let mut fx = Fx::new();
    fx.inputs.components.code = puzzle_theme::CodeStyle::Header;
    assert!(
        fx.render(CODE)
            .contains("<span class=\"code-lang\">rust</span>")
    );

    fx.inputs.components.code = puzzle_theme::CodeStyle::Dark;
    let html = fx.render(CODE);
    let dark = fx.inputs.colors.dark_code();
    assert!(html.contains(&format!("--code-dark-ground: {};", dark.ground)));
    // The keyword is coloured with the colour made for the dark ground, not the light one.
    assert!(
        html.contains(&format!("color:{}", dark.syntax.keyword)),
        "{html}"
    );
    let light = fx.inputs.colors.syntax.keyword;
    if light != dark.syntax.keyword {
        assert!(!html.contains(&format!("color:{light}")));
    }
}
