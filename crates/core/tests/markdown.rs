// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use zehin_core::{Kind::*, style::*, *};
fn doc(s: &str) -> Document {
    Document::from_bytes(s.as_bytes()).unwrap()
}
#[test]
fn blocks() {
    for (s, k, l, p) in [
        ("## Zal planı", Heading, 2, 3),
        ("  - [x] Rəfi kəs", Task, 1, 8),
        ("3. üç", Number, 0, 3),
        ("> sitat", Quote, 0, 2),
        ("***", Rule, 0, 3),
        ("![[zal.png]]", Image, 0, 0),
        ("![x](zal.png)", Image, 0, 0),
    ] {
        let b = doc(s).block(0);
        assert_eq!((b.kind, b.level, b.prefix), (k, l, p), "{s}");
        assert_eq!(b.checked, k == Task);
    }
    for (s, kinds) in [
        ("---\na: 1\n---", vec![Meta; 3]),
        ("a\n---\na: 1\n---", vec![Text, Rule, Text, Rule]),
        ("```ts\na\n```", vec![Fence, Code, Fence]),
        ("~~~\na\nb", vec![Fence, Code, Code]),
        ("|a|b|\n|-|-|\n|1|2|", vec![Table; 3]),
    ] {
        let d = doc(s);
        for (i, k) in kinds.into_iter().enumerate() {
            let b = d.block(i);
            assert_eq!(b.kind, k, "{s}");
            if d.line_count() == 3 {
                assert_eq!((b.first, b.count), (0, 3));
            }
        }
    }
}
fn spans(s: &str, pieces: &[(&str, u16)]) {
    let mut col = 0;
    let mut expected = Vec::new();
    for &(part, style) in pieces {
        let from = col;
        col += utf16_len(part) as u32;
        if style != 0 {
            expected.push(Span {
                from,
                to: col,
                style,
            });
        }
    }
    assert_eq!(doc(s).spans(0), expected, "{s}");
}
#[test]
fn inline() {
    spans(
        "a **b *c*** d",
        &[
            ("a ", 0),
            ("**", MARKER),
            ("b ", BOLD),
            ("*", MARKER),
            ("c", BOLD | ITALIC),
            ("***", MARKER),
        ],
    );
    spans(
        "[[Zal planı|zal]]",
        &[("[[Zal planı|", MARKER), ("zal", LINK), ("]]", MARKER)],
    );
    spans(
        "[mətn](https://a.az)",
        &[("[", MARKER), ("mətn", LINK), ("](https://a.az)", MARKER)],
    );
    spans("#sayt və C#", &[("#sayt", TAG)]);
    spans(
        "👍 ==vacib== ~~köhnə~~ `kod`",
        &[
            ("👍 ", 0),
            ("==", MARKER),
            ("vacib", HIGHLIGHT),
            ("==", MARKER),
            (" ", 0),
            ("~~", MARKER),
            ("köhnə", STRIKE),
            ("~~", MARKER),
            (" ", 0),
            ("`", MARKER),
            ("kod", CODE),
            ("`", MARKER),
        ],
    );
    for s in [r"\*a\*", "snake_case_ad", "2 * 3 * 4"] {
        assert!(
            doc(s)
                .spans(0)
                .iter()
                .all(|s| s.style & (ITALIC | BOLD) == 0)
        )
    }
}
#[test]
fn links_lead_somewhere() {
    // The bar stands before the letter that is clicked.
    for (text, target, wiki) in [
        ("Bax: [[Zal p¦lanı]]", "Zal planı", true),
        (
            "[[Zal planı#Sıralar|za¦l]] və [[Kassa]]",
            "Zal planı#Sıralar",
            true,
        ),
        ("[[Zal planı]] və [[Ka¦ssa]]", "Kassa", true),
        (
            "- [ ] 👍 [qi¦ymət](<Kassa/Qiymət cədvəli.md>)",
            "Kassa/Qiymət cədvəli.md",
            false,
        ),
        (
            "## [**sa¦yt**](https://a.az/_x_)",
            "https://a.az/_x_",
            false,
        ),
        ("(https://a.az/¦ə?b=1).", "https://a.az/ə?b=1", false),
        ("<https://a¦.az>", "https://a.az", false),
    ] {
        let col = utf16_len(text.split('¦').next().unwrap());
        let link = doc(&text.replace('¦', "")).link(0, col).expect(text);
        assert_eq!((link.target.as_str(), link.wiki), (target, wiki), "{text}");
    }
    for text in [
        "¦[[Zal]]",
        "[[Zal¦]]",
        "`[[Z¦al]]`",
        "a¦ [b](c)",
        "[b](¦c)",
        "[[Zal]]¦",
        "#te¦q",
    ] {
        let col = utf16_len(text.split('¦').next().unwrap());
        assert_eq!(doc(&text.replace('¦', "")).link(0, col), None, "{text}");
    }
    let table = doc("| a | b |\n|---|---|\n| x \\| y | [[Fənn/Semestr\\|Sual-cavab]] |");
    let link = table.link(2, 30).unwrap();
    assert_eq!((link.target.as_str(), link.wiki), ("Fənn/Semestr", true));
    // The sign before a bar that belongs to the text is not part of it.
    let first = table.spans(2)[0];
    assert_eq!((first.from, first.to, first.style), (4, 5, MARKER));
}
#[test]
fn toggle_task_changes_one_character() {
    let mut d = doc("- [ ]  ç\r\n");
    d.toggle_task(0).unwrap();
    assert_eq!(d.to_bytes(), "- [x]  ç\r\n".as_bytes());
    assert!(d.block(0).checked);
    d.undo();
    assert!(!d.block(0).checked);
}
#[test]
fn words_ignore_metadata_code_and_destinations() {
    assert_eq!(
        doc("---\na: 1\n---\n3. üç **söz** [və](https://example.com)\n```\nabc\n```").words(),
        3
    )
}
#[test]
fn background_words_follow_text_and_block_changes() {
    let mut d = doc(&"ə **işıq** e\u{301} 👍 [çay](https://example.org)\r\n".repeat(1200));
    let mut batch = d.word_batch().unwrap();
    d.replace(Pos::default(), Pos { line: 0, col: 1 }, "söz iki");
    batch.count();
    d.accept_words(&batch);
    assert!(d.word_batch().is_some());
    assert_eq!(d.words(), 4801);
    assert!(d.word_batch().is_none());

    // The text is unchanged on all but the first line. It is now code.
    let mut d = doc(&"bir iki\n".repeat(1200));
    let mut batch = d.word_batch().unwrap();
    d.replace(Pos::default(), Pos { line: 0, col: 7 }, "```");
    batch.count();
    d.accept_words(&batch);
    while let Some(mut batch) = d.word_batch() {
        batch.count();
        d.accept_words(&batch);
    }
    assert_eq!(d.words(), 0);
    d.undo();
    assert_eq!(d.words(), 2400);
    d.redo();
    assert_eq!(d.words(), 0);
}

#[test]
fn background_words_survive_shortening_and_a_synchronous_read() {
    let mut d = doc(&"şirin su\n".repeat(900));
    let mut batch = d.word_batch().unwrap();
    d.set_to("elə 👍 belə".as_bytes()).unwrap();
    assert_eq!(d.words(), 2);
    batch.count();
    d.accept_words(&batch);
    assert_eq!(d.words(), 2);
    d.undo();
    while let Some(mut batch) = d.word_batch() {
        batch.count();
        d.accept_words(&batch);
    }
    assert_eq!(d.words(), 1800);
    let end = Pos { line: 105, col: 0 };
    d.replace(end, end, "bir ");
    assert!(d.word_batch().is_none());
    assert_eq!(d.words(), 1801);
}

#[test]
fn background_words_match_the_visible_unicode_text() {
    use unicode_segmentation::UnicodeSegmentation;

    let sample = "---\na: 1\n---\n> [!tip] 📚\n> Əl **işi** və e\u{301}lan\n\n\
                  | ad | yer |\n|---|---|\n| [[Əli\\|dost]] | [Bakı](https://a.az) |\n\
                  👍 [**tünd** *qırmızı*](a) ==işıq== #yazı \n3. 中 文 👨‍👩‍👦 birlikdə\n\
                  ```rs\nignore me\n```\n";
    let d = doc(&sample.repeat(40));
    let mut expected = 0;
    for i in 0..d.line_count() {
        if matches!(d.block(i).kind, Meta | Fence | Code) {
            continue;
        }
        let mut visible = d.line(i).to_owned();
        for s in d.spans(i).iter().rev().filter(|s| s.style == MARKER) {
            let from = byte_at(&visible, s.from as usize);
            let to = byte_at(&visible, s.to as usize);
            visible.replace_range(from..to, "");
        }
        expected += visible.unicode_words().count();
    }
    while let Some(mut batch) = d.word_batch() {
        batch.count();
        d.accept_words(&batch);
    }
    assert_eq!(d.words(), expected);
}

#[test]
fn blocks_follow_edits() {
    let sample = "---\na: 1\n---\n## Zal\n```ts\ncode\n```\na|b\n--|--\n1|2\n> ə\n\n> [!tip]- ə\n> - b\n> c\nd\n";
    let mut d = doc(sample);
    let mut seed = 3usize;
    let mut rand = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed >> 8
    };
    for j in 0..2000 {
        if j % 50 == 0 {
            d.set_to(sample.as_bytes()).unwrap();
        }
        let line = rand() % d.line_count();
        let a = Pos {
            line,
            col: rand() % 4,
        };
        let b = Pos {
            line: (line + rand() % 2).min(d.line_count() - 1),
            col: rand() % 6,
        };
        d.replace(
            a,
            b,
            [
                "\n",
                "- ",
                "\n```\n",
                "---\n",
                "a|b\n-|-\n",
                "\n\n",
                "",
                "ö",
                "~~~",
                "> ",
                "> [!note] a\n",
            ][rand() % 11],
        );
        let fresh = Document::from_bytes(&d.to_bytes()).unwrap();
        assert_eq!(d.words(), fresh.words(), "edit {j}");
        for i in 0..d.line_count() {
            assert_eq!(
                d.block(i),
                fresh.block(i),
                "edit {j} line {i}: {:?}",
                String::from_utf8(d.to_bytes())
            );
        }
    }
}
#[test]
fn long_note() {
    let input = "A line with **bold** and ə ı ö ğ ş ç İ 👍\n".repeat(9999) + "last";
    let now = std::time::Instant::now();
    let mut d = doc(&input);
    let parse = now.elapsed();
    let now = std::time::Instant::now();
    let p = Pos { line: 5000, col: 3 };
    d.replace(p, p, "x");
    let edit = now.elapsed();
    eprintln!("parse {parse:?}, edit {edit:?}");
    assert_eq!(d.block(5000).kind, Text);
    if !cfg!(debug_assertions) {
        assert!(parse.as_millis() < 50);
        assert!(edit.as_micros() < 1000);
    }
}
#[test]
fn huge_paste_stays_plain() {
    let mut d = doc(&"[".repeat(200000));
    let p = Pos {
        line: 0,
        col: 100000,
    };
    d.replace(p, p, "ə");
    assert!(d.spans(0).is_empty());
    let mut batch = d.word_batch().unwrap();
    batch.count();
    d.accept_words(&batch);
    assert!(d.word_batch().is_none());
    assert_eq!(d.words(), 1);
}

#[test]
fn inline_backticks_and_list_fences_end_in_the_right_place() {
    let d = doc("```npm install``` here\n# Heading");
    assert_eq!(d.block(0).kind, Text);
    assert!(d.spans(0).iter().any(|s| s.style == CODE));
    assert_eq!(d.block(1).kind, Heading);
    for opener in ["- ```", "1. ```bash"] {
        let d = doc(&format!("{opener}\n   npm i\n   ```\n# heading"));
        assert_eq!(d.block(1).kind, Code);
        assert_eq!(d.block(3).kind, Heading);
    }
}

#[test]
fn syntax_with_no_visible_label_stays_visible() {
    for line in ["[[]]", "[[a|]]", "[](https://a.az)"] {
        spans(line, &[])
    }
    spans(
        "[[x*y*z]]",
        &[("[[", MARKER), ("x*y*z", LINK), ("]]", MARKER)],
    );
}

#[test]
fn punctuation_is_not_highlighting() {
    for line in [
        "if a == b or c == d",
        "x === 1 && y === 2",
        "YWJj== and ZGVm==",
        "https://a.az/?a==1&b==2",
        "== x ==",
    ] {
        assert!(
            !doc(line).spans(0).iter().any(|s| s.style & HIGHLIGHT != 0),
            "{line}"
        );
    }
    spans("#1 (#s\u{327}əhər)", &[("#1 (", 0), ("#s\u{327}əhər", TAG)]);
}

#[test]
fn block_recognition_respects_the_whole_line() {
    for line in [
        "![logo](a.png) Baxın [sayta](https://a.az)",
        "![[a.png]] and [[Note]]",
        "    # comment",
        "\t# comment",
    ] {
        assert_eq!(doc(line).block(0).kind, Text, "{line}");
    }
    let d = doc("| [[a\\|b]] | c |\n|---|---|\n| 1 | 2 |");
    assert_eq!(d.block(0).kind, Table);
    let d = doc("- list\n    **bold**\n\t**bold**\n  # comment");
    for i in 1..3 {
        assert!(d.spans(i).iter().any(|s| s.style == BOLD));
    }
    assert_eq!(d.block(3).kind, Text);
}

#[test]
fn bare_addresses_are_links() {
    let whole = |s: &str, link: &str, style: u16| {
        let from = utf16_len(&s[..s.find(link).unwrap()]) as u32;
        let to = from + utf16_len(link) as u32;
        let spans: Vec<_> = doc(s)
            .spans(0)
            .into_iter()
            .filter(|s| s.style & LINK != 0)
            .collect();
        assert_eq!(spans, [Span { from, to, style }], "{s}");
    };
    for s in [
        "https://a.az/_a_b_",
        "Ə 👍 https://a.az/_a_b_ sonra",
        "(https://a.az/_a_b_), bax",
        "«https://a.az/_a_b_».",
        "- [ ] https://a.az/_a_b_!",
    ] {
        whole(s, "https://a.az/_a_b_", LINK);
    }
    for link in [
        "https://en.wikipedia.org/wiki/*x*",
        "https://en.wikipedia.org/wiki/A_(b)",
        "HTTP://a.az/~u~/==b==#c",
        "https://şəhər.az/ə_ı_ö",
    ] {
        whole(&format!("bax {link} və"), link, LINK);
    }
    whole("*bax https://a.az/_a_*", "https://a.az/_a_", LINK | ITALIC);
    whole("**https://a.az/_a_**", "https://a.az/_a_", LINK | BOLD);
    whole("[bax https://a.az/_a_](u)", "bax https://a.az/_a_", LINK);
    whole("[[https://a.az/_a_]]", "https://a.az/_a_", LINK);
    whole("<https://a.az/_a_>", "https://a.az/_a_", LINK);
    for s in [
        "`https://a.az/_a_`",
        "xhttps://a.az",
        "https://",
        "a://b",
        "https://...",
    ] {
        assert!(doc(s).spans(0).iter().all(|s| s.style & LINK == 0), "{s}");
    }
    // The text around an address is styled as before.
    let s = "*a* https://a.az/*b *c*";
    let italic = doc(s).spans(0).into_iter().filter(|s| s.style == ITALIC);
    assert_eq!(italic.count(), 2);
}

#[test]
fn a_quote_can_hold_other_blocks() {
    for (s, kind, level, prefix) in [
        (">sitat", Quote, 0, 1),
        ("> - a", Bullet, 0, 4),
        (">   - a", Bullet, 1, 6),
        ("> - [x] a", Task, 0, 8),
        ("> 2. a", Number, 0, 5),
        ("> ## a", Heading, 2, 5),
        (">> - a", Quote, 0, 1),
        ("> ```", Quote, 0, 2),
    ] {
        let b = doc(s).block(0);
        assert_eq!((b.kind, b.level, b.prefix), (kind, level, prefix), "{s}");
        assert!(b.quote && b.callout == Callout::None, "{s}");
    }
    let mut d = doc("> - [ ] a");
    d.toggle_task(0).unwrap();
    assert_eq!(d.to_bytes(), b"> - [x] a");
    assert_eq!(doc(&">".repeat(200000)).block(0).kind, Quote);
}

#[test]
fn a_quote_with_a_sign_is_a_callout() {
    let d = doc("> [!IMPORTANT] Müəllimin kitabı\n> - a\n>\n> [!note] b\nc\n> d");
    let head = d.block(0);
    assert_eq!((head.kind, head.prefix), (Quote, 15));
    for i in 0..4 {
        let b = d.block(i);
        assert_eq!(
            (b.callout, b.first, b.count),
            (Callout::Important, 0, 4),
            "{i}"
        );
    }
    assert_eq!(d.block(1).kind, Bullet);
    assert_eq!(d.block(3).prefix, 2);
    assert_eq!(d.block(5).callout, Callout::None);
    for (s, callout, fold) in [
        ("> [!note]", Callout::Note, Fold::None),
        (">[!Tip]+ a", Callout::Tip, Fold::Open),
        ("> [!faq]- a", Callout::Question, Fold::Closed),
        ("> [!warning|wide] a", Callout::Warning, Fold::None),
        ("> [!anything] a", Callout::Note, Fold::None),
        ("> [!note](https://a.az)", Callout::None, Fold::None),
        ("> [!] a", Callout::None, Fold::None),
        ("> [note] a", Callout::None, Fold::None),
        ("[!note] a", Callout::None, Fold::None),
    ] {
        let b = doc(s).block(0);
        assert_eq!((b.callout, b.fold), (callout, fold), "{s}");
    }
    assert_eq!(doc("> [!note]- one two\n> three").words(), 3);
}

#[test]
fn front_matter_is_read_as_properties() {
    let read = |s: &str| {
        doc(&format!("---\n{s}\n---\ntext")).properties().map(|p| {
            p.into_iter()
                .map(|p| (p.name, p.values.join("|"), p.list, p.line))
                .collect::<Vec<_>>()
        })
    };
    let p = |name: &str, values: &str, list, line| (name.into(), values.into(), list, line);
    assert_eq!(
        read("tags:\n  - informasiya\n  - mühazirə\n- sdu\ndate: 2026-12-31 # today\n"),
        Some(vec![
            p("tags", "informasiya|mühazirə|sdu", true, 4),
            p("date", "2026-12-31", false, 5),
        ])
    );
    assert_eq!(
        read("# comment\naliases: [\"a, b\", c]\nsource: https://a.az/#x\nup: \"[[Zal]]\"\nempty:"),
        Some(vec![
            p("aliases", "a, b|c", true, 2),
            p("source", "https://a.az/#x", false, 3),
            p("up", "[[Zal]]", false, 4),
            p("empty", "", true, 5),
        ])
    );
    // Whatever these cannot show has to stay on the page as it is written.
    for s in [
        "",
        "a:\n  b: 1",
        "a: |\n  text",
        "a: {b: 1}",
        "a: [1,\n  2]",
        "a:\n  - b: 1",
        "a: 1\n- b",
        "a: \"open",
        "words",
        "a: 1\n  continued",
    ] {
        assert_eq!(read(s), None, "{s}");
    }
    assert_eq!(doc("text").properties(), None);
}

#[test]
fn formulas_are_source_ranges() {
    let d = doc("😀 $x_i^2$ və $$a_b$$\n> $y$\n# $q$\n- $a$\n| $|x|$ | z |\n|--|--|");
    assert_eq!(
        d.spans(0),
        vec![
            Span {
                from: 3,
                to: 10,
                style: MATH
            },
            Span {
                from: 14,
                to: 21,
                style: DISPLAY
            }
        ]
    );
    for i in 1..=4 {
        assert!(d.spans(i).iter().any(|s| s.style == MATH));
    }
    assert_eq!(d.block(4).kind, Table);
    for input in [
        r"5$ and 10$",
        r"\$x\$",
        r"$ a $",
        r"$$",
        r"$x$3",
        "    x",
        "~~~\n$x$\n~~~",
    ] {
        let d = doc(input);
        for i in 0..d.line_count() {
            assert!(
                !d.spans(i).iter().any(|s| s.style & (MATH | DISPLAY) != 0),
                "{input}"
            );
        }
    }
}

#[test]
fn displays_follow_edits_and_respect_fences() {
    let mut d = doc("$$\nx_1\n$$\n> [!note]\n> $$a\n> +b$$\n~~~\n$$\ny\n$$\n~~~");
    assert_eq!(d.display_math(1), 0..3);
    assert_eq!(d.display_math(4), 4..6);
    assert!(d.display_math(8).is_empty());
    d.replace(Pos { line: 0, col: 0 }, Pos { line: 0, col: 2 }, "");
    assert!(d.display_math(1).is_empty());
    d.undo().unwrap();
    assert_eq!(d.display_math(1), 0..3);
}
