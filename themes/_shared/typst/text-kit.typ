// Text helpers shared by the bundled themes: where a line may break inside a table cell or
// an inline code run, and trimming of a content body. A theme mounts this file with
// `shared = ["typst/text-kit.typ"]` and imports it from its template.typ.

// Typst breaks a line only where Unicode allows it, so a token such as
// `MODE=0x10/0x20` or `radio_tx_queue` is one unbreakable word and spills out of
// a narrow table cell. Table text gets a zero-width space after `/ _ = . -`, and
// inside every ASCII run of 20 or more letters and digits (hashes, long
// identifiers); a break there is taken only when the line is full. Japanese text
// breaks between any two characters, which cuts katakana words such as
// ターゲット in two; a word joiner between the characters of a katakana run of
// 2 to 6 characters keeps it whole. (The column widths of a table are sized by
// the same rule: crates/puzzle-doc/src/render/table_width.rs.)
#let soft-break-points = regex("[A-Za-z0-9]{20,}|[/_=.\\-]|[\u{30A1}-\u{30FA}\u{30FC}]{2,6}")
#let katakana-word = regex("^[\u{30A1}-\u{30FA}\u{30FC}]+$")
#let soft-breaks(m) = if m.text.match(katakana-word) != none {
  m.text.clusters().join("\u{2060}")
} else if m.text.len() > 1 {
  m.text.clusters().join("\u{200B}")
} else {
  m.text + "\u{200B}"
}

// Inline code cannot break inside an identifier, so a long one is moved to the
// next line and the Japanese before it is stretched. Allow a break after
// `_ . / - :` that follows a letter or digit and before the capital of a
// camelCase hump. The break is a zero-width box, not a zero-width space, so the
// text layer keeps the identifier intact when it is copied or searched.
#let code-run = regex("[A-Za-z0-9_./:\\-]{3,}")
#let code-delimiters = "_./:-"
#let code-breaks(m) = {
  let out = ()
  let word = ""
  let prev = none
  let after-word = false
  for c in m.text.clusters() {
    let delimiter = code-delimiters.contains(c)
    let hump = prev != none and c.contains(regex("[A-Z]")) and prev.contains(regex("[a-z0-9]"))
    if (not delimiter and after-word) or hump {
      out.push(word)
      out.push(box(width: 0pt))
      word = ""
    }
    word += c
    if delimiter {
      if prev != none and not code-delimiters.contains(prev) { after-word = true }
    } else {
      after-word = false
    }
    prev = c
  }
  out.push(word)
  out.join()
}

// Drops the blank spaces a `[\n ... \n]` body starts and ends with.
#let ltrim(c) = {
  if not c.has("children") { return c }
  let ch = c.children
  while ch.len() > 0 and ch.first() == [ ] { ch = ch.slice(1) }
  while ch.len() > 0 and ch.last() == [ ] { ch = ch.slice(0, -1) }
  ch.join()
}
