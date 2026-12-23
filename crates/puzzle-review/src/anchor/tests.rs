use super::*;

/// A page with one block for each line of `lines`, as `f.md`. A line `| a | b |` is a row whose
/// cells are the text; `# x` is a heading; `^ x` is text without a block, as in a footnote.
fn page(lines: &str) -> PageText {
    let mut page = PageText::default();
    for (index, line) in lines.lines().enumerate() {
        if line.is_empty() {
            continue;
        }
        let shown = line
            .trim_start_matches(['#', '^'])
            .replace(['|'], "")
            .trim()
            .to_owned();
        let start = page.text.len();
        page.text.extend(shown.encode_utf16());
        let end = page.text.len();
        page.text.push(u16::from(b'\n'));
        if line.starts_with('#') {
            page.headings.push((start, shown));
        }
        if !line.starts_with('^') {
            page.blocks.push(TextBlock {
                start,
                end,
                source: format!("f.md:{0}-{0}", index + 1),
                element: None,
            });
        }
    }
    page
}

/// The anchor of the `nth` place with `quote`.
fn anchor(page: &PageText, quote: &str, nth: usize) -> Anchor {
    let at = find_all(&page.text, &units(quote))[nth];
    Anchor::create(page, at, at + units(quote).len()).unwrap()
}

fn line(anchor: &Anchor) -> u32 {
    anchor.sources[0].first
}

const TEXT: &str = "\
# 1. 概要
この装置は計測値を集めてサーバーへ送る。
送る間隔は60秒とし、設定で変えられる。
送信に失敗したときは、3回まで送り直す。
# 2. 動作
電源を入れると自己診断を行う。
異常があれば赤いランプを点ける。
";

#[test]
fn a_selection_is_trimmed_and_checked() {
    let p = page(TEXT);
    let start = find_all(&p.text, &units("送る間隔"))[0];
    let a = Anchor::create(&p, start - 1, start + 4).unwrap();
    assert_eq!(a.quote, "送る間隔");
    assert_eq!(a.heading.as_deref(), Some("1. 概要"));
    assert_eq!(a.position, Position::Found);
    assert_eq!(a.range(&p), Some((start, start + 4)));
    assert_eq!(
        Anchor::create(&p, start - 1, start),
        Err(SelectionError::Empty)
    );
    assert_eq!(Anchor::create(&p, 5, 3), Err(SelectionError::Empty));
    assert_eq!(
        Anchor::create(&p, 0, p.text.len() + 1),
        Err(SelectionError::Empty)
    );
    let long = page(&"あ".repeat(MAX_QUOTE + 1));
    assert_eq!(
        Anchor::create(&long, 0, MAX_QUOTE + 1),
        Err(SelectionError::TooLong)
    );
    assert!(Anchor::create(&long, 0, MAX_QUOTE).is_ok());
}

#[test]
fn characters_of_two_units_are_not_cut() {
    let p = page(&format!("{}x選んだ文y{}", "😀".repeat(20), "😀".repeat(20)));
    let a = anchor(&p, "選んだ文", 0);
    assert!(!a.prefix.contains('\u{FFFD}') && !a.suffix.contains('\u{FFFD}'));
    assert_eq!(a.prefix.encode_utf16().count(), 31);
    // A selection that ends inside a character takes the whole of it.
    let a = Anchor::create(&p, 0, 1).unwrap();
    assert_eq!(a.quote, "😀");
}

#[test]
fn a_new_paragraph_before_it_moves_the_lines() {
    let mut a = anchor(&page(TEXT), "3回まで送り直す", 0);
    assert_eq!(line(&a), 4);
    let next = page(&format!("新しい段落。\n\n{TEXT}"));
    a.track(&next);
    assert_eq!((a.position, line(&a)), (Position::Found, 6));
    assert!(a.range(&next).is_some());
}

#[test]
fn a_text_that_changes_is_followed_until_it_is_back() {
    let mut a = anchor(&page(TEXT), "送る間隔は60秒とし", 0);
    let changed = TEXT.replace("送る間隔は60秒とし", "間隔は30秒とし");
    a.track(&page(&changed));
    assert_eq!(a.position, Position::Changed);
    assert_eq!(a.current.as_deref(), Some("間隔は30秒とし"));
    assert_eq!(a.quote, "送る間隔は60秒とし");
    assert_eq!(line(&a), 3);

    a.track(&page(&format!("前の段落。\n{changed}")));
    assert_eq!((a.position, line(&a)), (Position::Changed, 4));

    // Changed again, from what it was changed to.
    let again = changed.replace("間隔は30秒とし", "間隔は10秒と決め");
    a.track(&page(&format!("前の段落。\n{again}")));
    assert_eq!(a.current.as_deref(), Some("間隔は10秒と決め"));

    a.track(&page(&format!("前の段落。\n{TEXT}")));
    assert_eq!((a.position, line(&a)), (Position::Found, 4));
    assert_eq!(a.current, None);
}

#[test]
fn a_removed_paragraph_has_no_other_place() {
    let mut a = anchor(&page(TEXT), "3回まで送り直す", 0);
    let without = TEXT.replace("送信に失敗したときは、3回まで送り直す。\n", "");
    assert_ne!(without, TEXT);
    let next = page(&without);
    a.track(&next);
    // The blocks on both sides are there, so the place is known and has nothing in it.
    match a.position {
        Position::Changed => assert!(a.current.as_deref().unwrap().trim().is_empty(), "{a:?}"),
        Position::Lost => assert_eq!(a.range(&next), None),
        Position::Found => panic!("{a:?}"),
    }
    // With its surroundings gone too, it is lost and keeps the last lines.
    let mut a = anchor(&page(TEXT), "3回まで送り直す", 0);
    let next = page("# 1. 別の章\nまったく別の文書になった。\n");
    a.track(&next);
    assert_eq!((a.position, line(&a)), (Position::Lost, 4));
    assert_eq!(a.heading.as_deref(), Some("1. 概要"));
    assert_eq!(a.range(&next), None);
    // And it comes back with the text.
    a.track(&page(TEXT));
    assert_eq!(a.position, Position::Found);
}

const TABLE: &str = "\
# 3. 端子
| 1 | 入力 | 有効 |
| 2 | 入力 | 有効 |
| 3 | 出力 | 無効 |
| 4 | 出力 | 無効 |
| 5 | 入力 | 有効 |
おわり。この表の後の文章は十分に長い。
";

#[test]
fn a_row_among_equal_rows_stays_that_row() {
    let same = "# 表\n| 入力 | 有効 |\n| 入力 | 有効 |\n| 入力 | 有効 |\n後の文。\n";
    let mut a = anchor(&page(same), "有効", 1);
    assert_eq!(line(&a), 3);
    a.track(&page(&format!("前の文。\n{same}")));
    assert_eq!((a.position, line(&a)), (Position::Found, 4));
}

#[test]
fn a_renumbered_table_does_not_give_another_row() {
    let mut a = anchor(&page(TABLE), "2  入力  有効", 0);
    assert_eq!(line(&a), 3);
    let renumbered = TABLE
        .replace("| 5 |", "| 6 |")
        .replace("| 4 |", "| 5 |")
        .replace("| 3 |", "| 4 |")
        .replace("| 2 | 入力", "| 3 | 入力")
        .replace(
            "| 1 | 入力 | 有効 |\n",
            "| 1 | 入力 | 有効 |\n| 2 | 予備 | 無効 |\n",
        );
    a.track(&page(&renumbered));
    // The row is line 4 now. Any other line is wrong; not knowing is not.
    if a.position != Position::Lost {
        assert!([3, 4].contains(&line(&a)), "{a:?}");
        assert_eq!(a.position, Position::Changed, "{a:?}");
    }
}

#[test]
fn the_other_copy_of_a_removed_sentence_does_not_get_the_comment() {
    let shared = "送信の前に電池の残量を確かめ、足りなければ送らない。";
    let both = format!(
        "# 1. 起動時\n起動した直後の動きを決める。\n{shared}\n# 2. 定期送信\n一定の間隔で動く。\n{shared}\nおわり。\n"
    );
    let mut a = anchor(&page(&both), shared, 0);
    assert_eq!(line(&a), 3);
    let one = format!("# 2. 定期送信\n一定の間隔で動く。\n{shared}\nおわり。\n");
    a.track(&page(&one));
    assert_eq!(a.position, Position::Lost, "{a:?}");
}

#[test]
fn a_short_word_left_somewhere_else_is_not_the_place() {
    let mut a = anchor(&page(TABLE), "有効", 0);
    a.track(&page(
        "# 別の章\nこの設定は、電源を入れた後に有効になる。\n",
    ));
    assert_eq!(a.position, Position::Lost);
}

#[test]
fn a_footnote_has_no_lines_and_is_found() {
    let text = format!("{TEXT}^ 脚注の本文はここに書いてある。\n");
    let p = page(&text);
    let mut a = anchor(&p, "脚注の本文", 0);
    assert!(a.sources.is_empty());
    a.track(&page(&format!("前の段落。\n{text}")));
    assert_eq!(a.position, Position::Found);
    assert!(a.sources.is_empty());
}

#[test]
fn a_selection_over_two_files_has_two_ranges() {
    let mut p = page("一つ目の段落。\n二つ目の段落。\n");
    p.blocks[1].source = "g.md:7-9".into();
    p.blocks[0].element = Some(("main.U1".into(), "model/h.yaml:3".into()));
    let a = Anchor::create(&p, 0, p.text.len()).unwrap();
    let ranges: Vec<(&str, u32, u32)> = a
        .sources
        .iter()
        .map(|r| (r.file.as_str(), r.first, r.last))
        .collect();
    assert_eq!(ranges, [("f.md", 1, 1), ("g.md", 7, 9)]);
    assert_eq!(a.element.unwrap().id, "main.U1");
}
