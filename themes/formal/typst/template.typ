// Formal theme document template: the conservative style of Japanese engineering
// specifications (設計書). Black and one dark ink on white; no tone behind the text and no
// pattern, so it prints the same in black and white. Rules:
//   title page   cover-themes/standard.typ: title, document number, version, date, the company,
//                the document control table (from `stamps`), the confidentiality mark
//   after it     the revision history on its own page, then the table of contents
//   every page   header: title at the left, document number and version at the right, a rule;
//                footer: confidentiality at the left, `page / total` at the right, a rule
//   headings     numbered 1 / 1.1 / 1.1.1; a rule under a chapter title and a lighter one under
//                a section title
//   tables       a full grid with a light header shade; code in a bordered box; alerts in
//                bordered boxes whose border style, not a colour, tells the kinds apart
// Spacing scale: 2 / 3 / 5 / 9 mm.

#import "cover-themes/standard.typ": cover
#import "text-kit.typ": code-breaks, code-run, ltrim, soft-break-points, soft-breaks
#import "components/alert.typ": alert, alert-setup
#import "components/code.typ": code-look
#import "components/table.typ": table-block, table-look

// The alert, code and table styles (`[theme.alert]`, `[theme.code]`, `[theme.table]` of the
// profile) are drawn by components/; this file gives them the sizes and spacing of the design.
// Its own alerts (`box`) tell the kinds apart by the border, so every kind is in ink.

#let template(
  // The document
  title: "", // 文書名
  doc-id: none, // 文書番号
  version: none, // shown exactly as written ("v1.0.0", "第1版", "初版"); none leaves it out
  date: none, // 作成日
  author: none, // 作成者
  company: none,
  department: none,
  copyright-year: none,
  logo: none, // path of the logo image
  // Marks on every page
  confidential: none, // text of the mark on the title page and in every footer; none leaves it out
  confidential-color: none,
  watermark: none, // text of the diagonal watermark on every page; none leaves it out
  // The title page
  cover-theme: "standard", // the formal theme has one title page; no pattern
  cover-ratio: (7, 3), // not used: there is no pattern
  cover-seed: 0, // not used: there is no pattern
  stamps: (), // headings of the document control table, e.g. ("作成", "確認", "承認"); empty leaves it out
  accent: none,
  accent2: none,
  revisions: (), // (version, date, note, author) rows; author may be none
  features: (), // feature statements: only the datasheet theme shows them
  toc-depth: 3, // 0 leaves the contents out
  number-depth: 4, // 0 leaves heading numbers out
  fonts: (body: ("Noto Serif CJK JP",), heading: ("Noto Sans CJK JP",), mono: ("Intel One Mono",)),
  colors: none, // every colour role (see themes/_colors)
  components: (alert: "box", code: (style: "box", line-numbers: true, language-label: false), table: "grid"), // see components/
  body,
) = {
  let sans = fonts.heading
  let mono = fonts.mono
  alert-setup(components.alert, colors, (
    tone: "ink",
    labels: (note: "Note", tip: "Tip", important: "Important", warning: "Warning", caution: "Caution"),
    upper: false,
    above: none, // the spacing of paragraphs
    below: none,
    label-size: 9pt,
    label-tracking: 0.04em,
    label-font: sans,
    icon-size: 1.15em,
    icon-gap: 1.8mm,
    label-gap: 2mm,
    body-size: 9.5pt,
    justify: false,
  ))
  let ink = colors.ink
  let mute = colors.mute
  let faint = colors.faint
  let hair = colors.rule
  let shade = colors.surface
  let code-fill = colors.code
  set document(title: title, author: if company != none { company } else { () })
  set text(font: fonts.body, size: 10pt, lang: "ja", fill: ink)
  set par(justify: true, leading: 0.9em, spacing: 1.15em)

  // Watermark: outlined letters only, so it costs almost no ink.
  let watermark-layer = if watermark != none {
    context {
      let mark(size) = text(
        font: sans,
        weight: "bold",
        size: size,
        fill: white.transparentize(100%),
        stroke: (paint: colors.watermark, thickness: 0.6pt, join: "round"),
        watermark,
      )
      let w = measure(mark(100pt)).width
      place(center + horizon, rotate(-45deg, mark(100pt * (195mm / w))))
    }
  }

  set page(
    paper: "a4",
    margin: (top: 30mm, bottom: 28mm, x: 25mm),
    header-ascent: 6mm,
    footer-descent: 7mm,
    background: watermark-layer,
    header: {
      set text(font: sans, size: 8.5pt, fill: ink)
      set par(justify: false)
      stack(
        dir: ttb,
        spacing: 2mm,
        grid(
          columns: (1fr, auto),
          column-gutter: 8mm,
          align: (left + bottom, right + bottom),
          title,
          [#(doc-id, version).filter(x => x != none).join(h(4mm))],
        ),
        line(length: 100%, stroke: 0.4pt + ink),
      )
    },
    footer: context {
      set text(font: sans, size: 8.5pt, fill: ink)
      set par(justify: false)
      stack(
        dir: ttb,
        line(length: 100%, stroke: 0.4pt + ink),
        2.5mm,
        grid(
          columns: (1fr, auto),
          align: (left + horizon, right + horizon),
          if confidential != none { text(weight: "bold", tracking: 0.08em, confidential) },
          [#counter(page).display() / #counter(page).final().first()],
        ),
      )
    },
  )

  // Headings: the number sits on the heading's own line, in the heading's ink.
  set heading(numbering: if number-depth > 0 { (..n) => if n.pos().len() <= number-depth { numbering("1.1", ..n) } } else { none })
  let number = context counter(heading).display("1.1")
  let numbered(it) = it.numbering != none and it.level <= number-depth
  show heading: set text(font: sans, weight: "bold")
  show heading: set par(justify: false, leading: 0.5em)
  show heading.where(level: 1): it => {
    pagebreak(weak: true)
    counter(figure.where(kind: image)).update(0)
    block(width: 100%, above: 0pt, below: 8mm, sticky: true, stroke: (bottom: 0.7pt + ink), inset: (bottom: 3mm), {
      set text(size: 17pt)
      if numbered(it) {
        number
        h(5mm)
      }
      it.body
    })
  }
  show heading.where(level: 2): it => block(
    width: 100%,
    above: 9mm,
    below: 4mm,
    sticky: true,
    stroke: (bottom: 0.3pt + hair),
    inset: (bottom: 2mm),
    {
      set text(size: 12.5pt)
      if numbered(it) {
        number
        h(4mm)
      }
      it.body
    },
  )
  show heading.where(level: 3): it => block(width: 100%, above: 7mm, below: 3mm, sticky: true, {
    set text(size: 11pt)
    if numbered(it) {
      number
      h(3mm)
    }
    it.body
  })
  show heading.where(level: 4): it => block(above: 6mm, below: 3mm, sticky: true, {
    set text(size: 10.5pt)
    if numbered(it) {
      number
      h(2.5mm)
    }
    it.body
  })
  show heading.where(level: 5): it => block(above: 5mm, below: 2mm, sticky: true, {
    set text(size: 10pt)
    if numbered(it) {
      number
      h(2.5mm)
    }
    it.body
  })

  // Table of contents: every entry has dotted leaders and its page number; chapters are bold.
  let toc-entry(it, indent, width, weight, above) = link(it.element.location(), block(
    width: 100%,
    above: above,
    below: 0pt,
    {
      set par(justify: false, hanging-indent: indent + width)
      set text(font: sans, size: 9.5pt, weight: weight)
      h(indent)
      box(width: width, it.prefix())
      it.body()
      box(width: 1fr, inset: (x: 2mm), repeat(text(weight: "regular", fill: mute)[.], gap: 2.6pt))
      it.page()
    },
  ))
  show outline.entry.where(level: 1): it => toc-entry(it, 0mm, 9mm, "bold", 3.6mm)
  show outline.entry.where(level: 2): it => toc-entry(it, 9mm, 11mm, "regular", 1.8mm)
  show outline.entry.where(level: 3): it => toc-entry(it, 20mm, 13mm, "regular", 1.6mm)
  show outline.entry.where(level: 4): it => toc-entry(it, 33mm, 15mm, "regular", 1.6mm)
  show outline.entry.where(level: 5): it => toc-entry(it, 48mm, 17mm, "regular", 1.6mm)

  // Figures: the caption sits below, numbered per chapter. Tables carry neither a caption nor a number.
  set figure(gap: 3mm, numbering: (..n) => context [#counter(heading).get().first()-#n.pos().first()])
  show figure.where(kind: image): set figure(supplement: [図])
  show figure: set block(width: 100%, above: 7mm, below: 7mm)
  show figure.caption: it => block(width: 100%, {
    set par(justify: false)
    set align(center)
    set text(size: 9pt)
    text(font: sans, weight: "bold", [#it.supplement #context it.counter.display(it.numbering)])
    if it.body != [] {
      h(3mm)
      ltrim(it.body)
    }
  })

  show: table-look.with(style: components.table, colors: colors, tokens: (
    inset: (x: 5pt, y: 4.5pt),
    compact-inset: (x: 3.5pt, y: 3.5pt),
    size: 9pt,
    compact-size: 8pt,
    leading: 0.65em,
    above: 5mm,
    below: 5mm,
    header-font: sans,
  ))

  // Code blocks are drawn by components/code.typ. Inline code is a `highlight`, not a `box`, so a
  // long identifier can still break at its break points.
  show: code-look.with(
    style: components.code.style,
    line-numbers: components.code.line-numbers,
    language-label: components.code.language-label,
    colors: colors,
    dark: components.code.at("dark", default: none),
    tokens: (font: mono, size: 8.5pt, inset: (x: 3mm, y: 2.5mm), radius: 0mm, edge: "ink", above: 5mm, below: 5mm),
  )
  // Inline code is 0.89 of the text around it in body text and 0.95 in smaller text such as
  // table cells. crates/puzzle-doc/src/render/table_width.rs measures it the same way. A `raw`
  // element starts at 0.8em of the text around it (Typst's default), hence the 0.8.
  show raw.where(block: false): it => context {
    show code-run: code-breaks
    let outer = text.size / 0.8
    set text(size: outer * if outer < 10pt { 0.95 } else { 0.89 })
    highlight(fill: code-fill, radius: 0pt, extent: 1.2pt, top-edge: "ascender", bottom-edge: "descender", it)
  }

  // Lists, links, footnotes
  set list(marker: [•], indent: 2mm, body-indent: 3mm)
  set enum(indent: 2mm, body-indent: 3mm)
  show link: it => if type(it.dest) == str { text(fill: accent, underline(stroke: 0.4pt, offset: 1.5pt, it)) } else { it }
  set footnote.entry(separator: line(length: 24mm, stroke: 0.4pt + ink), clearance: 3mm, gap: 2mm)
  show footnote.entry: set text(size: 8.5pt)

  // Title page
  page(margin: (top: 30mm, bottom: 28mm, x: 25mm), header: none, footer: none, background: watermark-layer, cover((
    title: title,
    doc-id: doc-id,
    version: version,
    date: date,
    author: author,
    company: company,
    department: department,
    copyright-year: copyright-year,
    logo: logo,
    confidential: confidential,
    confidential-color: confidential-color,
    stamps: stamps,
    fonts: fonts,
    colors: colors,
  )))
  counter(page).update(1)

  // Revision history on its own page, then the contents
  if revisions.len() > 0 {
    heading(numbering: none, outlined: false)[改訂履歴]
    table(
      columns: (18mm, 30mm, 1fr, 32mm),
      inset: (x: 5pt, y: 6.5pt),
      align: (center + horizon, center + horizon, left + horizon, left + horizon),
      table.header([版], [日付], [内容], [担当]),
      ..revisions.map(r => (r.at(0), r.at(1), r.at(2), if r.at(3) != none { r.at(3) } else { [] })).flatten(),
    )
  }
  if toc-depth > 0 {
    heading(numbering: none, outlined: false)[目次]
    outline(title: none, depth: toc-depth)
  }

  body
}
