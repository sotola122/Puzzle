# Linting

`puzzle lint` checks the prose and the links of your Markdown sources. It has 35 rules for Japanese, three for English, three for links, and a list of forbidden words that you write. The ids, options and messages of the Japanese rules follow [textlint](https://textlint.github.io/) and its rule sets `textlint-rule-preset-ja-spacing`, `textlint-rule-preset-ja-technical-writing` and `textlint-rule-prh`, so a configuration moves over by name. The rules are built into Puzzle; there is nothing else to install, except a dictionary for the rules that read parts of speech.

```text
$ puzzle lint
guide/src/index.md
  5:1  ✓ error  サーバ => サーバー
末尾の長音を付ける                                      prh
  5:4  ✓ error  原則として、全角文字どうしの間にスペースを入れません。  ja-spacing/ja-no-space-between-full-width
  5:6  ✓ error  WiFi => Wi-Fi                                           prh

✖ 3 problems (3 errors, 0 warnings, 0 infos)
✓ 3 fixable problems.
Try to run: $ puzzle lint --fix
[E_LINT_FAILURE] 3 lint problems in 1 file
```

A mark `✓` means the finding can be fixed with `--fix`. The command exits with 1 when a finding is an error; every finding is one unless its [severity](#severity) says `warning`.

## Files checked

`[lint] patterns` is a list of globs relative to the workspace. By default it is `<root>/src/**/*.md` of every enabled target; `--target` limits the run to some targets. The lint reads the source files directly; it does not expand includes, so every file is checked once, with line numbers of that file. `[lint] enabled = false` turns `puzzle lint` into a no-op, and `[verify] lint = true` makes `puzzle verify` run it first.

## Choosing rules

Rules are switched on in `config/build-profile.toml`:

```toml
[lint]
presets = ["ja-spacing", "links"]
prh = ["config/terms.yml"]

[lint.rules]
# switch a rule off
ja-no-space-around-parentheses = false
# or give it options
ja-space-around-code = { before = true, after = true }
```

- `presets` switches on a group of rules. The groups are `ja-spacing` and `ja-technical-writing`, with the options textlint's presets give them, [`en`](#en-3-rules) and [`links`](#links-3-rules).
- `[lint.rules]` maps a rule id to `false` (off), `true` (on, with the preset's options, or the rule's own defaults when no preset applies) or a table of options. Options override the preset's values for that rule.
- `prh` lists prh dictionaries. The `prh` rule is on when the list is not empty.
- `validate-section-refs` is always on.
- Rule keys may carry the prefix the report shows or textlint's: `ja-spacing/ja-space-around-code`, `links/link-file`, `preset-ja-spacing/...` and `@textlint-rule/...` are the same as the bare id. A key that is not a rule id gives the warning `W_LINT_RULE_UNAVAILABLE` and is ignored.

The new workspace from `puzzle init` has `presets = ["ja-spacing", "links"]`.

### Severity

A finding is an error unless its rule says otherwise. The option `severity` works for every rule and keeps the other options of the preset. A run with warnings only exits with 0.

```toml
[lint.rules]
max-comma = { severity = "warning" }
sentence-length = { max = 120, severity = "warning" }
```

### Allowed and forbidden words

```toml
[lint]
allow = ["同等", "/MODE-\\d+/"]

[[lint.forbid]]
pattern = "適宜"
message = "条件を具体的に書く"
severity = "warning"

[[lint.forbid]]
pattern = "/(?<!同)等/"
message = "対象を並べて書く"
```

- `forbid` lists words that must not appear in the text, headings, tables and link texts included. Code is not searched. `pattern` is a plain string or a `/regular expression/flags`, `message` says what to write instead, and `severity` is `"error"` when left out. Every entry is reported as the rule `forbid`. To replace a word automatically, write a [prh dictionary](#prh-dictionaries) instead.
- `allow` lists strings or regular expressions that are right as they are. A finding inside a match is dropped, and `--fix` does not change the match. It has no effect on the rules about whole sentences and paragraphs (`sentence-length`, `max-comma`, `max-ten`, `no-mix-dearu-desumasu`, `ja-no-mixed-period`, `no-doubled-conjunction`, `no-doubled-conjunctive-particle-ga`, `no-doubled-joshi`, `no-unmatched-pair`), on `validate-section-refs` and on links; use one of the next two ways for those.

### Rules for some files

`[[lint.overrides]]` changes rules for the files that match its globs, which are relative to the workspace; a leading `!` excludes. When several entries match a file, the later one wins.

```toml
[[lint.overrides]]
files = ["**/revision-history.md"]
rules = { sentence-length = false, forbid = { severity = "warning" } }
```

### Comments in the text

```markdown
<!-- puzzle-lint-disable forbid -->
The rules named here are off up to the matching `enable`, or to the end of the file.
<!-- puzzle-lint-enable forbid -->

This line is not checked. <!-- puzzle-lint-disable-line -->
```

Name rules separated by spaces or commas; without names the comment is about every rule. `--fix` does not touch what is switched off. The comments do not appear in the output.

## The rules

### `ja-spacing` (10 rules)

Spaces between Japanese and other characters.

| Rule | Checks | Fix |
| --- | --- | --- |
| `ja-nakaguro-or-halfwidth-space-between-katakana` | Katakana words are joined with `・` or a half-width space | |
| `ja-no-space-around-parentheses` | No spaces inside or outside full-width brackets | yes |
| `ja-no-space-between-full-width` | No spaces between full-width characters | yes |
| `ja-space-between-half-and-full-width` | Space between half-width and full-width characters. The option `space` chooses whether one is required or not | yes |
| `ja-space-after-exclamation` | After `！`, a full-width space when another sentence follows | yes |
| `ja-space-after-question` | The same for `？` | yes |
| `ja-space-around-code` | Spaces around inline code | yes |
| `ja-space-around-emphasis` | Spaces around emphasis | yes |
| `ja-space-around-link` | Spaces around links | yes |
| `ja-space-around-strong` | Spaces around strong text | yes |

The four `ja-space-around-*` rules forbid spaces by default. The options `before` and `after` (booleans) require a space on that side instead:

```toml
[lint.rules]
ja-space-around-code = { before = true, after = true }
```

### `ja-technical-writing` (22 rules)

Rules for technical prose. The column "Dictionary" marks the rules that read parts of speech and need the [dictionary](#the-morphological-analysis-dictionary).

| Rule | Checks | Dictionary | Fix |
| --- | --- | --- | --- |
| `sentence-length` | Sentence length. Option `max`, 100 with the preset | | |
| `max-comma` | Number of `,` in a sentence. Option `max`, 3 with the preset | | |
| `max-ten` | Number of `、` in a sentence. Option `max`, 3 with the preset | yes | |
| `max-kanji-continuous-len` | A run of kanji. Option `max`, 6 with the preset | | |
| `no-mix-dearu-desumasu` | である調 and ですます調 mixed. Options `preferInHeader`, `preferInBody` (`ですます` with the preset), `preferInList` (`である`), `strict` | yes | |
| `ja-no-mixed-period` | A sentence that does not end in `periodMark` (`。` by default). Options `periodMark`, `allowPeriodMarks`, `allowEmojiAtEnd`, `forceAppendPeriod`, `checkFootnote`, `allowNodeTypes` | | yes |
| `arabic-kanji-numbers` | Mixed Arabic and kanji numerals | | yes |
| `no-doubled-conjunction` | The same conjunction at the start of consecutive sentences | yes | |
| `no-doubled-conjunctive-particle-ga` | The conjunctive particle が twice in a sentence | yes | |
| `no-double-negative-ja` | Double negatives | yes | |
| `no-doubled-joshi` | The same particle twice in a row. Options `min_interval`, `strict`, `allow`, `separatorChars` | yes | |
| `no-dropping-the-ra` | ら抜き言葉 | yes | |
| `no-nfd` | Decomposed (NFD) Unicode characters | | yes |
| `no-exclamation-question-mark` | `!`, `！`, `?` and `？` | | |
| `no-hankaku-kana` | Half-width katakana | | yes |
| `no-invalid-control-character` | Control characters | | yes |
| `no-unmatched-pair` | A bracket or quote without its partner | | |
| `no-zero-width-spaces` | Zero-width spaces | | yes |
| `ja-unnatural-alphabet` | Alphabet characters that look out of place inside Japanese words | | |
| `ja-no-weak-phrase` | Weak phrases such as 〜かもしれない | yes | |
| `ja-no-successive-word` | The same word twice in a row | yes | |
| `ja-no-abusage` | Common misuse of words | yes | yes |
| `ja-no-redundant-expression` | Redundant phrases | yes | yes |

Options use textlint's names. For example:

```toml
[lint.rules]
sentence-length = { max = 80 }
no-mix-dearu-desumasu = { preferInBody = "である" }
```

### `prh` (1 rule)

Word substitution from dictionaries; see below. Findings are fixable.

### `validate-section-refs` (1 rule)

Reports `§` followed by a digit or a space. Always on. Not fixable.

### `links` (3 rules)

| Rule | Checks |
| --- | --- |
| `link-heading` | A link `#id` points at a heading of the document. Included files count, so a link may point into another file of the same document |
| `link-file` | A relative link points at a file or directory that exists, seen from the file that holds the link |
| `link-url` | An `http` or `https` URL answers. Only with `puzzle lint --external` |

`link-heading` names the heading that was probably meant, when one heading has the same letters or the same section number:

```text
  5:1  error  link target `#12-見出し（注）` does not exist; did you mean `#12-見出し注`?  links/link-heading
```

`--external` runs the `curl` of your machine, eight URLs at a time. `404`, `410`, an unknown host, a refused connection and a certificate that does not verify are errors. Anything else that is not a success, such as `503` or a timeout, is a warning, because it may pass.

### `en` (3 rules)

For English paragraphs, headings and table cells: the ones without Japanese and with at least three lower-case words. Inline code, URLs and HTML are not read. There are no fixes.

| Rule | Checks |
| --- | --- |
| `en-spelling` | Words of three letters or more, lower case after the first letter. American and British spellings are both right |
| `en-repeated-word` | The same word twice in a row (`the the`) |
| `en-article` | `a` before a vowel sound and `an` before a consonant sound. Only before lower-case words |

Grammar is not checked. Add the terms of your field to `allow`:

```toml
[lint]
presets = ["en", "links"]
allow = ["enum", "/[Mm]utex(es)?/"]
```

To keep one of two right spellings, forbid the other: `pattern = "/\\bcolour\\b/"`.

## prh dictionaries

A prh dictionary is a YAML file, listed in `[lint] prh`. Each rule gives the expected spelling and what to replace:

```yaml
version: 1
rules:
  - expected: サーバー
    pattern: /サーバ(?!ー)/
    prh: 末尾の長音を付ける
  - expected: Wi-Fi
    patterns:
      - WiFi
      - Wifi
```

`pattern` (or `patterns`) is a plain string or a `/regex/`. A rule with only `expected` matches that word in other letter cases and character widths. `prh` is the message shown for the rule. `specs` holds `from`/`to` pairs that are checked when the dictionary is loaded; a pair that fails stops the lint with `E_LINT_DICTIONARY`. Dictionary paths are relative to the workspace, and `imports` pulls in other dictionaries. Findings are reported as `pattern => expected`, and `--fix` writes the expected spelling.

Write patterns so they do not match their own fix: `/サーバ(?!ー)/` and not `サーバ`, which would also match the `サーバ` inside `サーバー` and make `--fix` append a second `ー`.

## The morphological analysis dictionary

Rules that read parts of speech need a dictionary: a [Vibrato](https://github.com/daac-tools/vibrato)-compiled IPADIC. Download `ipadic-mecab-2_7_0.tar.xz` from the Vibrato releases, unpack it, and point `[lint] dictionary` at `system.dic.zst` (the compressed file works as it is):

```toml
[lint]
presets = ["ja-spacing", "ja-technical-writing"]
dictionary = "config/dict/system.dic.zst"
```

Puzzle never downloads a dictionary and does not include one. If a rule that needs it is on and no dictionary is set, `puzzle lint` stops with `E_LINT_DICTIONARY`, and the message lists the rules:

```text
[E_LINT_DICTIONARY] no morphological analysis dictionary is set, which these rules need: max-ten, no-mix-dearu-desumasu, ...
  hint: set `[lint] dictionary` to a vibrato-compiled IPADIC (system.dic or system.dic.zst)
```

Either set the dictionary or switch those rules off in `[lint.rules]`. With only `ja-spacing` and `prh`, no dictionary is needed.

## Fixing

`puzzle lint --fix` applies the fixes of the rules marked above, one rule after another, and reports what is left. Review the diff in version control. Findings that have no fix stay in the report.

```text
$ puzzle lint --fix
✔ Fixed 4 problems
```

## JSON output

`puzzle lint --json` prints one object on standard output. Files without findings are left out, and diagnostics go to standard error as usual. The exit code is the same as without `--json`.

```json
{
  "format": "puzzle-lint/v1",
  "files": [
    {
      "path": "docs/src/index.md",
      "findings": [
        {
          "line": 5,
          "column": 1,
          "severity": "error",
          "rule": "forbid",
          "message": "適宜: 条件を具体的に書く",
          "fixable": false
        }
      ]
    }
  ],
  "summary": { "errors": 1, "warnings": 0, "fixable": 0, "fixed": 0 }
}
```

`column` counts UTF-16 units. With `--fix`, the findings are the ones left, and `fixed` is the number of repairs.
