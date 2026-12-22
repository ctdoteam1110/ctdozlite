use zalo_rust::markdown_doc::{
    cache_key, parse_document, parse_document_with_options, validate_latex, Alignment, Block,
    CalloutFold, DiagnosticKind, Inline, LatexErrorKind, ListKind, ParseError, ParseOptions,
};

fn parse(input: &str) -> zalo_rust::markdown_doc::Document {
    parse_document(input).expect("document should parse")
}

fn paragraph_inlines(input: &str) -> Vec<Inline> {
    let document = parse(input);
    match document.blocks.into_iter().next() {
        Some(Block::Paragraph { inlines, .. }) => inlines,
        other => panic!("expected paragraph, got {other:?}"),
    }
}

#[test]
fn parses_atx_headings_and_closing_hashes() {
    let document = parse("# Title ##\n\n### Deep\n");
    assert_eq!(document.blocks.len(), 2);
    assert!(matches!(
        &document.blocks[0],
        Block::Heading { level: 1, .. }
    ));
    assert_eq!(document.blocks[0].plain_text(), "Title");
    assert!(matches!(
        &document.blocks[1],
        Block::Heading { level: 3, .. }
    ));
}

#[test]
fn parses_setext_headings() {
    let document = parse("Title\n===\n\nSubtitle\n---\n");
    assert!(matches!(
        &document.blocks[0],
        Block::Heading { level: 1, .. }
    ));
    assert!(matches!(
        &document.blocks[1],
        Block::Heading { level: 2, .. }
    ));
    assert_eq!(document.plain_text(), "Title\n\nSubtitle");
}

#[test]
fn toc_deduplicates_slugs_and_keeps_unicode() {
    let document = parse("# Nhiệt điện\n\n## Tổng quan\n\n## Tổng quan\n\n## Tổng quan!\n");
    let toc = document.toc();
    assert_eq!(toc.len(), 4);
    assert_eq!(toc[0].slug, "nhiệt-điện");
    assert_eq!(toc[1].slug, "tổng-quan");
    assert_eq!(toc[2].slug, "tổng-quan-2");
    assert_eq!(toc[3].slug, "tổng-quan-3");
    assert_eq!(toc[2].level, 2);
}

#[test]
fn paragraph_soft_wrap_and_hard_break() {
    let inlines = paragraph_inlines("one\ntwo  \nthree");
    assert!(inlines.contains(&Inline::LineBreak));
    assert_eq!(
        zalo_rust::markdown_doc::inlines_plain_text(&inlines),
        "one two\nthree"
    );
}

#[test]
fn parses_bold_italic_and_bold_italic() {
    let inlines = paragraph_inlines("**bold** and *italic* and ***both***");
    assert!(matches!(&inlines[0], Inline::Bold(_)));
    assert!(matches!(&inlines[2], Inline::Italic(_)));
    assert!(matches!(
        &inlines[4],
        Inline::Bold(children) if matches!(&children[0], Inline::Italic(_))
    ));
}

#[test]
fn underscore_inside_word_is_not_emphasis() {
    let inlines = paragraph_inlines("snake_case_name and _italic_");
    assert_eq!(
        zalo_rust::markdown_doc::inlines_plain_text(&inlines),
        "snake_case_name and italic"
    );
    assert!(inlines
        .iter()
        .any(|inline| matches!(inline, Inline::Italic(_))));
}

#[test]
fn parses_code_spans_with_backticks_inside() {
    let inlines = paragraph_inlines("Use ``a `tick` here`` now");
    assert!(inlines.contains(&Inline::Code("a `tick` here".to_string())));
}

#[test]
fn parses_link_with_title_and_parenthesised_url() {
    let inlines = paragraph_inlines("[site](https://example.com/a_(b) \"Title\")");
    match &inlines[0] {
        Inline::Link {
            destination, title, ..
        } => {
            assert_eq!(destination, "https://example.com/a_(b)");
            assert_eq!(title.as_deref(), Some("Title"));
        }
        other => panic!("expected link, got {other:?}"),
    }
}

#[test]
fn parses_image_and_autolink() {
    let inlines = paragraph_inlines("![diagram](img.png) <https://example.com>");
    assert!(matches!(
        &inlines[0],
        Inline::Image { alt, destination, .. }
            if alt == "diagram" && destination == "img.png"
    ));
    assert!(inlines.iter().any(|inline| matches!(
        inline,
        Inline::Link { destination, .. } if destination == "https://example.com"
    )));
}

#[test]
fn parses_wikilink_with_heading_and_alias() {
    let inlines = paragraph_inlines("See [[Boiler Note#Steam Drum|the drum]]");
    assert!(inlines.contains(&Inline::WikiLink {
        target: "Boiler Note".to_string(),
        heading: Some("Steam Drum".to_string()),
        alias: Some("the drum".to_string()),
    }));
    assert_eq!(
        zalo_rust::markdown_doc::inlines_plain_text(&inlines),
        "See the drum"
    );
}

#[test]
fn escapes_are_literal() {
    let inlines = paragraph_inlines(r"\*literal\* and \$5 and \\ slash");
    assert_eq!(
        zalo_rust::markdown_doc::inlines_plain_text(&inlines),
        "*literal* and $5 and \\ slash"
    );
    assert!(!inlines
        .iter()
        .any(|inline| matches!(inline, Inline::InlineMath { .. })));
}

#[test]
fn currency_amounts_are_not_math() {
    let inlines = paragraph_inlines("Costs $5 and $10 today");
    assert!(!inlines
        .iter()
        .any(|inline| matches!(inline, Inline::InlineMath { .. })));
    assert_eq!(
        zalo_rust::markdown_doc::inlines_plain_text(&inlines),
        "Costs $5 and $10 today"
    );
}

#[test]
fn parses_dollar_and_paren_inline_math() {
    let inlines = paragraph_inlines(r"Energy $E = mc^2$ and \(x_i\) done");
    let maths: Vec<&str> = inlines
        .iter()
        .filter_map(|inline| match inline {
            Inline::InlineMath { latex, error } => {
                assert!(error.is_none());
                Some(latex.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(maths, vec!["E = mc^2", "x_i"]);
}

#[test]
fn footnote_reference_and_definition() {
    let document = parse("Claim.[^src]\n\n[^src]: Source note\n");
    assert!(matches!(
        &document.blocks[1],
        Block::FootnoteDefinition { label, .. } if label == "src"
    ));
    assert!(document.plain_text().contains("[^src]: Source note"));
}

#[test]
fn parses_bullet_and_checkbox_lists() {
    let document = parse("- [ ] todo\n- [x] done\n- plain\n");
    match &document.blocks[0] {
        Block::List { kind, items, .. } => {
            assert_eq!(*kind, ListKind::Bullet);
            assert_eq!(items.len(), 3);
            assert_eq!(items[0].checked, Some(false));
            assert_eq!(items[1].checked, Some(true));
            assert_eq!(items[2].checked, None);
        }
        other => panic!("expected list, got {other:?}"),
    }
}

#[test]
fn parses_numbered_list_start_and_paren_marker() {
    let document = parse("3. three\n4. four\n\n1) one\n2) two\n");
    assert!(matches!(
        &document.blocks[0],
        Block::List {
            kind: ListKind::Numbered { start: 3 },
            ..
        }
    ));
    assert!(matches!(
        &document.blocks[1],
        Block::List {
            kind: ListKind::Numbered { start: 1 },
            ..
        }
    ));
    assert!(document.plain_text().contains("3. three"));
}

#[test]
fn parses_nested_list_and_continuation() {
    let document = parse("- parent\n  continued\n  - child a\n  - child b\n- sibling\n");
    match &document.blocks[0] {
        Block::List { items, .. } => {
            assert_eq!(items.len(), 2);
            assert_eq!(
                zalo_rust::markdown_doc::inlines_plain_text(&items[0].inlines),
                "parent continued"
            );
            assert_eq!(items[0].children.len(), 1);
            match &items[0].children[0] {
                Block::List {
                    items: children, ..
                } => assert_eq!(children.len(), 2),
                other => panic!("expected nested list, got {other:?}"),
            }
        }
        other => panic!("expected list, got {other:?}"),
    }
}

#[test]
fn parses_quote_with_nested_blocks() {
    let document = parse("> # Inside\n> quoted **text**\n");
    match &document.blocks[0] {
        Block::Quote { blocks, .. } => {
            assert_eq!(blocks.len(), 2);
            assert!(matches!(&blocks[0], Block::Heading { level: 1, .. }));
        }
        other => panic!("expected quote, got {other:?}"),
    }
}

#[test]
fn parses_obsidian_callout_with_fold_and_title() {
    let document = parse("> [!warning]- Careful now\n> Body **bold**\n");
    match &document.blocks[0] {
        Block::Callout {
            kind,
            title,
            fold,
            blocks,
            ..
        } => {
            assert_eq!(kind, "warning");
            assert_eq!(*fold, Some(CalloutFold::Collapsed));
            assert_eq!(
                title
                    .as_ref()
                    .map(|title| zalo_rust::markdown_doc::inlines_plain_text(title))
                    .as_deref(),
                Some("Careful now")
            );
            assert_eq!(blocks.len(), 1);
        }
        other => panic!("expected callout, got {other:?}"),
    }
}

#[test]
fn parses_table_alignments_escaped_pipe_and_code_pipe() {
    let document = parse("| Name | Value |\n|:-----|------:|\n| a \\| b | `x|y` |\n| short |\n");
    match &document.blocks[0] {
        Block::Table {
            alignments,
            header,
            rows,
            ..
        } => {
            assert_eq!(alignments, &vec![Alignment::Left, Alignment::Right]);
            assert_eq!(header.len(), 2);
            assert_eq!(rows.len(), 2);
            assert_eq!(
                zalo_rust::markdown_doc::inlines_plain_text(&rows[0][0]),
                "a | b"
            );
            assert_eq!(
                zalo_rust::markdown_doc::inlines_plain_text(&rows[0][1]),
                "x|y"
            );
            assert_eq!(rows[1].len(), 2);
        }
        other => panic!("expected table, got {other:?}"),
    }
}

#[test]
fn parses_fenced_code_with_language() {
    let document = parse("```rust\nfn main() {}\n```\n\n~~~\nplain\n~~~\n");
    assert!(matches!(
        &document.blocks[0],
        Block::CodeBlock { language: Some(language), code, .. }
            if language == "rust" && code == "fn main() {}\n"
    ));
    assert!(matches!(
        &document.blocks[1],
        Block::CodeBlock { language: None, .. }
    ));
}

#[test]
fn unclosed_fence_is_diagnostic_not_failure() {
    let document = parse("```rust\nfn main() {}\n");
    assert_eq!(document.blocks.len(), 1);
    assert_eq!(document.diagnostics.len(), 1);
    assert_eq!(
        document.diagnostics[0].kind,
        DiagnosticKind::UnclosedDelimiter
    );
}

#[test]
fn parses_horizontal_rules() {
    let document = parse("above\n\n***\n\n___\n\n- - -\n\nbelow\n");
    let rules = document
        .blocks
        .iter()
        .filter(|block| matches!(block, Block::HorizontalRule { .. }))
        .count();
    assert_eq!(rules, 3);
}

#[test]
fn parses_display_math_dollars_multiline() {
    let document = parse("$$\n\\frac{a}{b} = c\n$$\n");
    match &document.blocks[0] {
        Block::DisplayMath { latex, error, .. } => {
            assert_eq!(latex, "\\frac{a}{b} = c");
            assert!(error.is_none());
        }
        other => panic!("expected display math, got {other:?}"),
    }
    assert!(!document.has_errors());
}

#[test]
fn parses_display_math_brackets_and_single_line() {
    let document = parse("\\[\nx^2 + y^2 = z^2\n\\]\n\n$$E = mc^2$$\n");
    assert_eq!(document.blocks.len(), 2);
    assert!(matches!(&document.blocks[0], Block::DisplayMath { .. }));
    assert!(matches!(&document.blocks[1], Block::DisplayMath { .. }));
}

#[test]
fn latex_validation_accepts_common_constructs() {
    assert!(validate_latex(r"\frac{-b \pm \sqrt{b^2 - 4ac}}{2a}").is_ok());
    assert!(validate_latex(r"\sum_{i=1}^{n} x_i \leq \left( \int_0^1 f(x) \, dx \right)").is_ok());
    assert!(validate_latex("\\begin{aligned}\na &= b \\\\\nc &= d\n\\end{aligned}").is_ok());
    assert!(validate_latex(r"\mathbb{R} \to \mathcal{F}").is_ok());
}

#[test]
fn latex_validation_reports_unknown_command_span() {
    let error = validate_latex(r"a + \bogus{b}").expect_err("unknown command");
    assert_eq!(error.kind, LatexErrorKind::UnknownCommand);
    assert_eq!(error.span.start, 4);
    assert_eq!(error.span.line, 1);
    assert_eq!(error.span.column, 5);
}

#[test]
fn latex_validation_reports_unbalanced_brace_span() {
    let error = validate_latex(r"\frac{1}{2").expect_err("unbalanced brace");
    assert_eq!(error.kind, LatexErrorKind::UnbalancedBrace);
    assert_eq!(error.span.start, 8);
}

#[test]
fn latex_validation_reports_environment_mismatch() {
    let error =
        validate_latex(r"\begin{align} x \end{equation}").expect_err("mismatched environment");
    assert_eq!(error.kind, LatexErrorKind::MismatchedEnvironment);
}

#[test]
fn latex_validation_reports_dangling_escape_and_extra_brace() {
    assert_eq!(
        validate_latex("x + \\").expect_err("dangling").kind,
        LatexErrorKind::DanglingEscape
    );
    assert_eq!(
        validate_latex("x}").expect_err("extra brace").kind,
        LatexErrorKind::UnexpectedClosingBrace
    );
}

#[test]
fn bad_inline_math_keeps_document_and_records_error() {
    let document = parse(r"Before $\unknowncmd{x}$ after");
    assert_eq!(document.blocks.len(), 1);
    assert_eq!(document.diagnostics.len(), 1);
    assert_eq!(document.diagnostics[0].kind, DiagnosticKind::Latex);
    let inlines = match &document.blocks[0] {
        Block::Paragraph { inlines, .. } => inlines,
        other => panic!("expected paragraph, got {other:?}"),
    };
    assert!(inlines.iter().any(|inline| matches!(
        inline,
        Inline::InlineMath { error: Some(error), .. }
            if error.kind == LatexErrorKind::UnknownCommand
    )));
}

#[test]
fn input_size_limit_is_enforced() {
    let options = ParseOptions {
        max_input_bytes: 4,
        ..ParseOptions::default()
    };
    let error = parse_document_with_options("12345", options).expect_err("too large");
    assert!(matches!(
        error,
        ParseError::InputTooLarge {
            actual_bytes: 5,
            limit_bytes: 4,
            ..
        }
    ));
}

#[test]
fn block_limit_is_enforced() {
    let options = ParseOptions {
        max_blocks: 2,
        ..ParseOptions::default()
    };
    let error =
        parse_document_with_options("# a\n\n# b\n\n# c\n", options).expect_err("too many blocks");
    assert!(matches!(error, ParseError::TooManyBlocks { limit: 2, .. }));
}

#[test]
fn table_column_limit_is_enforced() {
    let options = ParseOptions {
        max_table_columns: 2,
        ..ParseOptions::default()
    };
    let error =
        parse_document_with_options("| a | b | c |\n|---|---|---|\n| 1 | 2 | 3 |\n", options)
            .expect_err("table too wide");
    assert!(matches!(
        error,
        ParseError::TableTooWide {
            columns: 3,
            limit: 2,
            ..
        }
    ));
}

#[test]
fn plain_text_extraction_covers_blocks() {
    let document = parse(
        "# Title\n\nIntro **bold** $x^2$.\n\n- [x] done\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n$$\ny = x\n$$\n",
    );
    let text = document.plain_text();
    assert!(text.contains("Title"));
    assert!(text.contains("Intro bold x^2."));
    assert!(text.contains("- [x] done"));
    assert!(text.contains("A | B"));
    assert!(text.contains("1 | 2"));
    assert!(text.contains("y = x"));
}

#[test]
fn cache_key_is_stable_and_content_sensitive() {
    assert_eq!(cache_key("# A\n"), cache_key("# A\n"));
    assert_ne!(cache_key("# A\n"), cache_key("# B\n"));
    assert!(cache_key("# A\n").starts_with("md1:fnv1a64:"));
    let document = parse("# A\n");
    assert_eq!(document.cache_key, cache_key("# A\n"));
    assert_eq!(document.source_len, 4);
}

#[test]
fn empty_and_crlf_documents() {
    assert!(parse("").blocks.is_empty());
    assert!(parse("\n\n  \n").blocks.is_empty());
    let document = parse("# A\r\n\r\nText\r\n");
    assert_eq!(document.blocks.len(), 2);
    assert_eq!(document.plain_text(), "A\n\nText");
}

#[test]
fn deeply_nested_quotes_do_not_panic() {
    let input = format!("{} deep\n", vec![">"; 80].join(" "));
    let document = parse(&input);
    assert_eq!(document.blocks.len(), 1);
    assert!(document.plain_text().contains("deep"));
}

#[test]
fn pathological_inline_markup_does_not_panic() {
    let input = format!("{} {} [[[[ $$$$", "*".repeat(200), "[".repeat(200));
    let document = parse(&input);
    assert_eq!(document.blocks.len(), 1);
}

#[test]
fn strikethrough_and_nested_emphasis_in_link() {
    let inlines = paragraph_inlines("~~old~~ [**bold link**](https://example.com)");
    assert!(matches!(&inlines[0], Inline::Strikethrough(_)));
    assert!(matches!(
        &inlines[2],
        Inline::Link { text, .. } if matches!(&text[0], Inline::Bold(_))
    ));
}

#[test]
fn display_math_trailing_text_is_preserved() {
    let document = parse("$$x^2$$ therefore\n\n$$\ny^2\n$$ hence\n");
    assert_eq!(document.blocks.len(), 4);
    assert!(matches!(&document.blocks[0], Block::DisplayMath { .. }));
    assert_eq!(document.blocks[1].plain_text(), "therefore");
    assert!(matches!(&document.blocks[2], Block::DisplayMath { .. }));
    assert_eq!(document.blocks[3].plain_text(), "hence");
}

#[test]
fn quote_inner_spans_use_document_lines() {
    let document = parse("intro\n\n> # Inside\n> body\n");
    match &document.blocks[1] {
        Block::Quote { blocks, span } => {
            assert_eq!(span.line, 3);
            assert_eq!(blocks[0].span().line, 3);
            assert_eq!(blocks[1].span().line, 4);
            assert!(blocks[0].span().start >= span.start);
        }
        other => panic!("expected quote, got {other:?}"),
    }
}
