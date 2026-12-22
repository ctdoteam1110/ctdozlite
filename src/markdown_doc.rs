//! A small, dependency-free Markdown and LaTeX document parser.
//!
//! The parser is intentionally a document model rather than a full
//! CommonMark implementation. It covers the block and inline constructs the
//! application needs for notes and technical documents, keeps source spans
//! for diagnostics and navigation, and reports malformed LaTeX as data
//! instead of failing the whole document.

use std::error::Error;
use std::fmt;

pub const PARSER_VERSION: u32 = 1;
pub const DEFAULT_MAX_INPUT_BYTES: usize = 1_048_576;
pub const DEFAULT_MAX_BLOCKS: usize = 10_000;
pub const DEFAULT_MAX_TABLE_COLUMNS: usize = 64;

const MAX_NESTING_DEPTH: usize = 24;
const MAX_INLINE_DEPTH: usize = 32;

/// Limits applied before and during parsing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseOptions {
    pub max_input_bytes: usize,
    pub max_blocks: usize,
    pub max_table_columns: usize,
}

impl Default for ParseOptions {
    fn default() -> Self {
        Self {
            max_input_bytes: DEFAULT_MAX_INPUT_BYTES,
            max_blocks: DEFAULT_MAX_BLOCKS,
            max_table_columns: DEFAULT_MAX_TABLE_COLUMNS,
        }
    }
}

/// A byte range in the original source. Lines and columns are one-based;
/// columns count Unicode scalar values from the start of the line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SourceSpan {
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub column: usize,
}

impl SourceSpan {
    pub const fn new(start: usize, end: usize, line: usize, column: usize) -> Self {
        Self {
            start,
            end,
            line,
            column,
        }
    }

    pub fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    InputTooLarge {
        actual_bytes: usize,
        limit_bytes: usize,
        span: SourceSpan,
    },
    TooManyBlocks {
        limit: usize,
        span: SourceSpan,
    },
    TableTooWide {
        columns: usize,
        limit: usize,
        span: SourceSpan,
    },
}

impl ParseError {
    pub fn span(&self) -> SourceSpan {
        match self {
            Self::InputTooLarge { span, .. }
            | Self::TooManyBlocks { span, .. }
            | Self::TableTooWide { span, .. } => *span,
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InputTooLarge {
                actual_bytes,
                limit_bytes,
                span,
            } => write!(
                f,
                "input is {actual_bytes} bytes, over the {limit_bytes} byte limit at line {}",
                span.line
            ),
            Self::TooManyBlocks { limit, span } => write!(
                f,
                "document has more than {limit} blocks at line {}",
                span.line
            ),
            Self::TableTooWide {
                columns,
                limit,
                span,
            } => write!(
                f,
                "table has {columns} columns, over the {limit} column limit at line {}",
                span.line
            ),
        }
    }
}

impl Error for ParseError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticKind {
    Latex,
    UnclosedDelimiter,
}

/// A non-fatal problem found while parsing. The surrounding block is still
/// present in the document so a renderer can show the source and the error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub kind: DiagnosticKind,
    pub span: SourceSpan,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LatexErrorKind {
    UnbalancedBrace,
    UnexpectedClosingBrace,
    UnknownCommand,
    UnclosedEnvironment,
    MismatchedEnvironment,
    UnbalancedLeftRight,
    DanglingEscape,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatexError {
    pub kind: LatexErrorKind,
    pub span: SourceSpan,
    pub message: String,
}

impl fmt::Display for LatexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} at line {}, column {}",
            self.message, self.span.line, self.span.column
        )
    }
}

impl Error for LatexError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    pub blocks: Vec<Block>,
    pub diagnostics: Vec<Diagnostic>,
    pub cache_key: String,
    pub source_len: usize,
}

impl Document {
    pub fn plain_text(&self) -> String {
        blocks_plain_text(&self.blocks)
    }

    pub fn toc(&self) -> Vec<TocEntry> {
        extract_toc(&self.blocks)
    }

    pub fn has_errors(&self) -> bool {
        !self.diagnostics.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Heading {
        level: u8,
        inlines: Vec<Inline>,
        span: SourceSpan,
    },
    Paragraph {
        inlines: Vec<Inline>,
        span: SourceSpan,
    },
    List {
        kind: ListKind,
        items: Vec<ListItem>,
        span: SourceSpan,
    },
    Quote {
        blocks: Vec<Block>,
        span: SourceSpan,
    },
    Callout {
        kind: String,
        title: Option<Vec<Inline>>,
        fold: Option<CalloutFold>,
        blocks: Vec<Block>,
        span: SourceSpan,
    },
    Table {
        alignments: Vec<Alignment>,
        header: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
        span: SourceSpan,
    },
    CodeBlock {
        language: Option<String>,
        code: String,
        span: SourceSpan,
    },
    DisplayMath {
        latex: String,
        error: Option<LatexError>,
        span: SourceSpan,
    },
    FootnoteDefinition {
        label: String,
        inlines: Vec<Inline>,
        span: SourceSpan,
    },
    HorizontalRule {
        span: SourceSpan,
    },
}

impl Block {
    pub fn span(&self) -> SourceSpan {
        match self {
            Self::Heading { span, .. }
            | Self::Paragraph { span, .. }
            | Self::List { span, .. }
            | Self::Quote { span, .. }
            | Self::Callout { span, .. }
            | Self::Table { span, .. }
            | Self::CodeBlock { span, .. }
            | Self::DisplayMath { span, .. }
            | Self::FootnoteDefinition { span, .. }
            | Self::HorizontalRule { span } => *span,
        }
    }

    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        write_block_plain_text(self, 0, &mut out);
        out.trim_end().to_string()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListKind {
    Bullet,
    Numbered { start: u64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListItem {
    pub inlines: Vec<Inline>,
    pub checked: Option<bool>,
    pub children: Vec<Block>,
    pub span: SourceSpan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalloutFold {
    Expanded,
    Collapsed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alignment {
    None,
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inline {
    Text(String),
    Bold(Vec<Inline>),
    Italic(Vec<Inline>),
    Strikethrough(Vec<Inline>),
    Code(String),
    Link {
        text: Vec<Inline>,
        destination: String,
        title: Option<String>,
    },
    Image {
        alt: String,
        destination: String,
        title: Option<String>,
    },
    WikiLink {
        target: String,
        heading: Option<String>,
        alias: Option<String>,
    },
    InlineMath {
        latex: String,
        error: Option<LatexError>,
    },
    FootnoteRef {
        label: String,
    },
    LineBreak,
}

impl Inline {
    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        write_inline_plain_text(self, &mut out);
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TocEntry {
    pub level: u8,
    pub title: String,
    pub slug: String,
    pub span: SourceSpan,
}

/// Parse a document with the default safety limits.
pub fn parse_document(input: &str) -> Result<Document, ParseError> {
    parse_document_with_options(input, ParseOptions::default())
}

/// Parse a document with caller supplied limits. Limit violations are the
/// only fatal errors; malformed math and unclosed fences are diagnostics.
pub fn parse_document_with_options(
    input: &str,
    options: ParseOptions,
) -> Result<Document, ParseError> {
    if input.len() > options.max_input_bytes {
        return Err(ParseError::InputTooLarge {
            actual_bytes: input.len(),
            limit_bytes: options.max_input_bytes,
            span: SourceSpan::new(0, input.len(), 1, 1),
        });
    }

    let lines = split_lines(input);
    let mut parser = BlockParser {
        source: input,
        options,
        diagnostics: Vec::new(),
        depth: 0,
    };
    let blocks = parser.parse_blocks(&lines)?;
    if count_blocks(&blocks) > options.max_blocks {
        let span = blocks
            .last()
            .map(|block| block.span())
            .unwrap_or_else(|| SourceSpan::new(0, 0, 1, 1));
        return Err(ParseError::TooManyBlocks {
            limit: options.max_blocks,
            span,
        });
    }

    Ok(Document {
        blocks,
        diagnostics: parser.diagnostics,
        cache_key: cache_key(input),
        source_len: input.len(),
    })
}

/// Deterministic cache key for a source document. FNV-1a is used because it
/// is stable across runs and needs no dependency; it is a cache key, not a
/// security hash, and the byte length is included to reduce collisions.
pub fn cache_key(input: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in input.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("md{}:fnv1a64:{:016x}:{}", PARSER_VERSION, hash, input.len())
}

/// Extract top-level headings in document order, with deduplicated slugs.
pub fn extract_toc(blocks: &[Block]) -> Vec<TocEntry> {
    let mut entries = Vec::new();
    let mut used: Vec<String> = Vec::new();
    for block in blocks {
        if let Block::Heading {
            level,
            inlines,
            span,
        } = block
        {
            let title = inlines_plain_text(inlines).trim().to_string();
            let base = slugify(&title);
            let mut slug = base.clone();
            let mut suffix = 2usize;
            while used.iter().any(|item| item == &slug) {
                slug = format!("{base}-{suffix}");
                suffix += 1;
            }
            used.push(slug.clone());
            entries.push(TocEntry {
                level: *level,
                title,
                slug,
                span: *span,
            });
        }
    }
    entries
}

pub fn inlines_plain_text(inlines: &[Inline]) -> String {
    let mut out = String::new();
    for inline in inlines {
        write_inline_plain_text(inline, &mut out);
    }
    out
}

pub fn blocks_plain_text(blocks: &[Block]) -> String {
    let mut parts = Vec::new();
    for block in blocks {
        let text = block.plain_text();
        if !text.trim().is_empty() {
            parts.push(text);
        }
    }
    parts.join("\n\n")
}

fn slugify(title: &str) -> String {
    let mut slug = String::new();
    let mut pending_dash = false;
    for ch in title.chars() {
        if ch.is_alphanumeric() {
            if pending_dash && !slug.is_empty() {
                slug.push('-');
            }
            pending_dash = false;
            for lower in ch.to_lowercase() {
                slug.push(lower);
            }
        } else if ch.is_whitespace() || ch == '-' || ch == '_' {
            pending_dash = true;
        }
    }
    if slug.is_empty() {
        "section".to_string()
    } else {
        slug
    }
}

fn count_blocks(blocks: &[Block]) -> usize {
    let mut total = 0usize;
    for block in blocks {
        total = total.saturating_add(1);
        match block {
            Block::Quote { blocks, .. } | Block::Callout { blocks, .. } => {
                total = total.saturating_add(count_blocks(blocks));
            }
            Block::List { items, .. } => {
                for item in items {
                    total = total.saturating_add(count_blocks(&item.children));
                }
            }
            _ => {}
        }
    }
    total
}

fn write_inline_plain_text(inline: &Inline, out: &mut String) {
    match inline {
        Inline::Text(text) | Inline::Code(text) => out.push_str(text),
        Inline::Bold(children) | Inline::Italic(children) | Inline::Strikethrough(children) => {
            for child in children {
                write_inline_plain_text(child, out);
            }
        }
        Inline::Link { text, .. } => {
            for child in text {
                write_inline_plain_text(child, out);
            }
        }
        Inline::Image { alt, .. } => out.push_str(alt),
        Inline::WikiLink {
            target,
            heading,
            alias,
        } => {
            if let Some(alias) = alias {
                out.push_str(alias);
            } else {
                out.push_str(target);
                if let Some(heading) = heading {
                    out.push_str(" > ");
                    out.push_str(heading);
                }
            }
        }
        Inline::InlineMath { latex, .. } => out.push_str(latex),
        Inline::FootnoteRef { label } => {
            out.push_str("[^");
            out.push_str(label);
            out.push(']');
        }
        Inline::LineBreak => out.push('\n'),
    }
}

fn write_block_plain_text(block: &Block, indent: usize, out: &mut String) {
    let pad = "  ".repeat(indent);
    match block {
        Block::Heading { inlines, .. } | Block::Paragraph { inlines, .. } => {
            out.push_str(&pad);
            out.push_str(&inlines_plain_text(inlines));
            out.push('\n');
        }
        Block::List { kind, items, .. } => {
            for (index, item) in items.iter().enumerate() {
                out.push_str(&pad);
                match kind {
                    ListKind::Bullet => out.push_str("- "),
                    ListKind::Numbered { start } => {
                        out.push_str(&format!("{}. ", start + index as u64));
                    }
                }
                if let Some(checked) = item.checked {
                    out.push_str(if checked { "[x] " } else { "[ ] " });
                }
                out.push_str(&inlines_plain_text(&item.inlines));
                out.push('\n');
                for child in &item.children {
                    write_block_plain_text(child, indent + 1, out);
                }
            }
        }
        Block::Quote { blocks, .. } => {
            for child in blocks {
                write_block_plain_text(child, indent, out);
            }
        }
        Block::Callout {
            kind,
            title,
            blocks,
            ..
        } => {
            out.push_str(&pad);
            match title {
                Some(title) => out.push_str(&inlines_plain_text(title)),
                None => out.push_str(kind),
            }
            out.push('\n');
            for child in blocks {
                write_block_plain_text(child, indent, out);
            }
        }
        Block::Table { header, rows, .. } => {
            let header_text: Vec<String> =
                header.iter().map(|cell| inlines_plain_text(cell)).collect();
            out.push_str(&pad);
            out.push_str(&header_text.join(" | "));
            out.push('\n');
            for row in rows {
                let row_text: Vec<String> =
                    row.iter().map(|cell| inlines_plain_text(cell)).collect();
                out.push_str(&pad);
                out.push_str(&row_text.join(" | "));
                out.push('\n');
            }
        }
        Block::CodeBlock { code, .. } => {
            out.push_str(code);
            if !code.ends_with('\n') {
                out.push('\n');
            }
        }
        Block::DisplayMath { latex, .. } => {
            out.push_str(&pad);
            out.push_str(latex);
            out.push('\n');
        }
        Block::FootnoteDefinition { label, inlines, .. } => {
            out.push_str(&pad);
            out.push_str(&format!("[^{label}]: "));
            out.push_str(&inlines_plain_text(inlines));
            out.push('\n');
        }
        Block::HorizontalRule { .. } => {}
    }
}

/// Validate LaTeX lightly: balanced braces and environments, balanced
/// left/right delimiters, and commands from a known set. This catches the
/// mistakes that break rendering without pretending to be a TeX engine.
pub fn validate_latex(latex: &str) -> Result<(), LatexError> {
    validate_latex_inner(latex, latex, 0)
}

fn validate_latex_at(latex: &str, source: &str, base_offset: usize) -> Result<(), LatexError> {
    validate_latex_inner(latex, source, base_offset)
}

fn latex_span(source: &str, base_offset: usize, start: usize, end: usize) -> SourceSpan {
    let absolute_start = base_offset.saturating_add(start).min(source.len());
    let absolute_end = base_offset.saturating_add(end).min(source.len());
    let safe_start = floor_char_boundary(source, absolute_start);
    let safe_end = floor_char_boundary(source, absolute_end).max(safe_start);
    let before = &source[..safe_start];
    let line = before.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let column = before
        .rsplit('\n')
        .next()
        .map(|tail| tail.chars().count() + 1)
        .unwrap_or(1);
    SourceSpan::new(safe_start, safe_end, line, column)
}

fn floor_char_boundary(text: &str, mut index: usize) -> usize {
    if index >= text.len() {
        return text.len();
    }
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

fn validate_latex_inner(latex: &str, source: &str, base_offset: usize) -> Result<(), LatexError> {
    let bytes = latex.as_bytes();
    let mut brace_stack: Vec<usize> = Vec::new();
    let mut env_stack: Vec<(String, usize)> = Vec::new();
    let mut left_depth = 0usize;
    let mut i = 0usize;

    let make_error = |kind: LatexErrorKind, start: usize, end: usize, message: String| LatexError {
        kind,
        span: latex_span(source, base_offset, start, end),
        message,
    };

    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'{' => {
                brace_stack.push(i);
                i += 1;
            }
            b'}' => {
                if brace_stack.pop().is_none() {
                    return Err(make_error(
                        LatexErrorKind::UnexpectedClosingBrace,
                        i,
                        i + 1,
                        "unexpected closing brace".to_string(),
                    ));
                }
                i += 1;
            }
            b'\\' => {
                let command_start = i;
                i += 1;
                if i >= bytes.len() {
                    return Err(make_error(
                        LatexErrorKind::DanglingEscape,
                        command_start,
                        i,
                        "dangling backslash".to_string(),
                    ));
                }
                if bytes[i].is_ascii_alphabetic() {
                    let name_start = i;
                    while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let name = &latex[name_start..i];
                    if i < bytes.len() && bytes[i] == b'*' {
                        i += 1;
                    }
                    match name {
                        "begin" | "end" => {
                            let (env, next) = read_latex_group(latex, i).ok_or_else(|| {
                                make_error(
                                    LatexErrorKind::UnclosedEnvironment,
                                    command_start,
                                    i,
                                    format!("\\{name} needs an environment name in braces"),
                                )
                            })?;
                            if name == "begin" {
                                env_stack.push((env, command_start));
                            } else {
                                match env_stack.pop() {
                                    Some((open, _)) if open == env => {}
                                    Some((open, _)) => {
                                        return Err(make_error(
                                            LatexErrorKind::MismatchedEnvironment,
                                            command_start,
                                            next,
                                            format!("environment {env} does not close {open}"),
                                        ));
                                    }
                                    None => {
                                        return Err(make_error(
                                            LatexErrorKind::MismatchedEnvironment,
                                            command_start,
                                            next,
                                            format!("\\end{{{env}}} has no matching \\begin"),
                                        ));
                                    }
                                }
                            }
                            i = next;
                        }
                        "left" => {
                            left_depth += 1;
                        }
                        "right" => {
                            if left_depth == 0 {
                                return Err(make_error(
                                    LatexErrorKind::UnbalancedLeftRight,
                                    command_start,
                                    i,
                                    "\\right has no matching \\left".to_string(),
                                ));
                            }
                            left_depth -= 1;
                        }
                        _ => {
                            if !is_known_latex_command(name) {
                                return Err(make_error(
                                    LatexErrorKind::UnknownCommand,
                                    command_start,
                                    i,
                                    format!("unknown LaTeX command \\{name}"),
                                ));
                            }
                        }
                    }
                } else {
                    let symbol = latex[i..].chars().next().unwrap_or('\0');
                    if !"\\%${}&_# ,;:!|()[]/.".contains(symbol) {
                        return Err(make_error(
                            LatexErrorKind::UnknownCommand,
                            command_start,
                            i + symbol.len_utf8(),
                            format!("unknown LaTeX command \\{symbol}"),
                        ));
                    }
                    i += symbol.len_utf8();
                }
            }
            _ => {
                let ch_len = latex[i..]
                    .chars()
                    .next()
                    .map(|ch| ch.len_utf8())
                    .unwrap_or(1);
                i += ch_len;
            }
        }
    }

    if let Some(open) = brace_stack.first() {
        return Err(make_error(
            LatexErrorKind::UnbalancedBrace,
            *open,
            open + 1,
            "unclosed opening brace".to_string(),
        ));
    }
    if let Some((env, start)) = env_stack.first() {
        return Err(make_error(
            LatexErrorKind::UnclosedEnvironment,
            *start,
            latex.len(),
            format!("environment {env} is not closed"),
        ));
    }
    if left_depth > 0 {
        return Err(make_error(
            LatexErrorKind::UnbalancedLeftRight,
            latex.len().saturating_sub(1),
            latex.len(),
            "\\left has no matching \\right".to_string(),
        ));
    }
    Ok(())
}

fn read_latex_group(latex: &str, mut index: usize) -> Option<(String, usize)> {
    let bytes = latex.as_bytes();
    while index < bytes.len() && (bytes[index] == b' ' || bytes[index] == b'\t') {
        index += 1;
    }
    if index >= bytes.len() || bytes[index] != b'{' {
        return None;
    }
    let start = index + 1;
    let mut cursor = start;
    while cursor < bytes.len() && bytes[cursor] != b'}' {
        cursor += 1;
    }
    if cursor >= bytes.len() {
        return None;
    }
    let name = latex[start..cursor].trim().to_string();
    if name.is_empty()
        || !name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '*' || ch == '-')
    {
        return None;
    }
    Some((name, cursor + 1))
}

fn is_known_latex_command(name: &str) -> bool {
    const COMMANDS: &[&str] = &[
        "Delta",
        "Gamma",
        "Lambda",
        "Omega",
        "Phi",
        "Pi",
        "Psi",
        "Sigma",
        "Theta",
        "Xi",
        "alpha",
        "approx",
        "arccos",
        "arcsin",
        "arctan",
        "array",
        "bar",
        "begin",
        "beta",
        "binom",
        "boldsymbol",
        "bot",
        "cap",
        "cdot",
        "cdots",
        "chi",
        "circ",
        "color",
        "cos",
        "cosh",
        "cot",
        "csc",
        "cup",
        "dbinom",
        "ddot",
        "dfrac",
        "delta",
        "det",
        "dim",
        "displaystyle",
        "div",
        "dot",
        "ell",
        "emptyset",
        "end",
        "epsilon",
        "equiv",
        "eta",
        "exists",
        "exp",
        "forall",
        "frac",
        "gamma",
        "ge",
        "geq",
        "gg",
        "hat",
        "hline",
        "iff",
        "iiint",
        "iint",
        "implies",
        "in",
        "infty",
        "int",
        "iota",
        "kappa",
        "lambda",
        "langle",
        "lbrace",
        "lbrack",
        "ldots",
        "le",
        "left",
        "leq",
        "lfloor",
        "lceil",
        "lim",
        "limits",
        "ll",
        "ln",
        "log",
        "longleftarrow",
        "longrightarrow",
        "mapsto",
        "mathbb",
        "mathbf",
        "mathcal",
        "mathfrak",
        "mathit",
        "mathrm",
        "mathsf",
        "mathtt",
        "max",
        "min",
        "mp",
        "mu",
        "nabla",
        "ne",
        "neg",
        "newcommand",
        "neq",
        "nolimits",
        "not",
        "nu",
        "oint",
        "omega",
        "operatorname",
        "oplus",
        "otimes",
        "overline",
        "partial",
        "perp",
        "phi",
        "pi",
        "pm",
        "prod",
        "psi",
        "qquad",
        "quad",
        "rangle",
        "rbrace",
        "rbrack",
        "renewcommand",
        "rfloor",
        "rceil",
        "rho",
        "right",
        "sec",
        "sigma",
        "sim",
        "sin",
        "sinh",
        "sqrt",
        "subset",
        "subseteq",
        "sum",
        "supset",
        "supseteq",
        "tan",
        "tanh",
        "tau",
        "tbinom",
        "text",
        "textbf",
        "textit",
        "textrm",
        "textstyle",
        "theta",
        "tilde",
        "times",
        "to",
        "top",
        "triangle",
        "underline",
        "upsilon",
        "varepsilon",
        "varphi",
        "vartheta",
        "vec",
        "xi",
        "zeta",
    ];
    COMMANDS.contains(&name)
}

fn shift_span(span: &mut SourceSpan, base_offset: usize, base_line: usize) {
    span.start = span.start.saturating_add(base_offset);
    span.end = span.end.saturating_add(base_offset);
    span.line = span.line.saturating_add(base_line.saturating_sub(1));
}

fn shift_inline_spans(inlines: &mut [Inline], base_offset: usize, base_line: usize) {
    for inline in inlines {
        match inline {
            Inline::Bold(children)
            | Inline::Italic(children)
            | Inline::Strikethrough(children)
            | Inline::Link { text: children, .. } => {
                shift_inline_spans(children, base_offset, base_line);
            }
            Inline::InlineMath {
                error: Some(error), ..
            } => shift_span(&mut error.span, base_offset, base_line),
            _ => {}
        }
    }
}

fn shift_block_spans(blocks: &mut [Block], base_offset: usize, base_line: usize) {
    for block in blocks {
        match block {
            Block::Heading { inlines, span, .. }
            | Block::Paragraph { inlines, span }
            | Block::FootnoteDefinition { inlines, span, .. } => {
                shift_span(span, base_offset, base_line);
                shift_inline_spans(inlines, base_offset, base_line);
            }
            Block::List { items, span, .. } => {
                shift_span(span, base_offset, base_line);
                for item in items {
                    shift_span(&mut item.span, base_offset, base_line);
                    shift_inline_spans(&mut item.inlines, base_offset, base_line);
                    shift_block_spans(&mut item.children, base_offset, base_line);
                }
            }
            Block::Quote { blocks, span } => {
                shift_span(span, base_offset, base_line);
                shift_block_spans(blocks, base_offset, base_line);
            }
            Block::Callout {
                title,
                blocks,
                span,
                ..
            } => {
                shift_span(span, base_offset, base_line);
                if let Some(title) = title {
                    shift_inline_spans(title, base_offset, base_line);
                }
                shift_block_spans(blocks, base_offset, base_line);
            }
            Block::Table {
                header, rows, span, ..
            } => {
                shift_span(span, base_offset, base_line);
                for cell in header {
                    shift_inline_spans(cell, base_offset, base_line);
                }
                for row in rows {
                    for cell in row {
                        shift_inline_spans(cell, base_offset, base_line);
                    }
                }
            }
            Block::DisplayMath { error, span, .. } => {
                shift_span(span, base_offset, base_line);
                if let Some(error) = error {
                    shift_span(&mut error.span, base_offset, base_line);
                }
            }
            Block::CodeBlock { span, .. } | Block::HorizontalRule { span } => {
                shift_span(span, base_offset, base_line);
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Line<'a> {
    text: &'a str,
    start: usize,
    number: usize,
}

impl<'a> Line<'a> {
    fn end(&self) -> usize {
        self.start + self.text.len()
    }

    fn span(&self) -> SourceSpan {
        SourceSpan::new(self.start, self.end(), self.number, 1)
    }

    fn is_blank(&self) -> bool {
        self.text.trim().is_empty()
    }
}

fn split_lines(source: &str) -> Vec<Line<'_>> {
    let mut lines = Vec::new();
    let mut start = 0usize;
    let mut number = 1usize;
    let bytes = source.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\n' || bytes[i] == b'\r' {
            let mut end = i;
            if end > start && bytes[end - 1] == b'\r' && bytes[i] == b'\n' {
                end -= 1;
            }
            lines.push(Line {
                text: &source[start..end],
                start,
                number,
            });
            if bytes[i] == b'\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                i += 1;
            }
            i += 1;
            start = i;
            number += 1;
        } else {
            i += 1;
        }
    }
    if start < source.len() || source.is_empty() {
        lines.push(Line {
            text: &source[start..],
            start,
            number,
        });
    }
    lines
}

fn leading_spaces(text: &str) -> (usize, usize) {
    let mut indent = 0usize;
    let mut index = 0usize;
    for ch in text.chars() {
        match ch {
            ' ' => {
                indent += 1;
                index += 1;
            }
            '\t' => {
                indent += 4 - (indent % 4);
                index += 1;
            }
            _ => break,
        }
    }
    (indent, index)
}

fn trimmed_with_offset(text: &str) -> (&str, usize) {
    let start = text.len() - text.trim_start().len();
    (text.trim(), start)
}

struct BlockParser<'a> {
    source: &'a str,
    options: ParseOptions,
    diagnostics: Vec<Diagnostic>,
    depth: usize,
}

impl<'a> BlockParser<'a> {
    fn parse_blocks(&mut self, lines: &[Line<'a>]) -> Result<Vec<Block>, ParseError> {
        let mut blocks = Vec::new();
        let mut i = 0usize;
        while i < lines.len() {
            if lines[i].is_blank() {
                i += 1;
                continue;
            }
            if blocks.len() >= self.options.max_blocks {
                return Err(ParseError::TooManyBlocks {
                    limit: self.options.max_blocks,
                    span: lines[i].span(),
                });
            }

            if let Some((block, next)) = self.parse_fence(lines, i) {
                blocks.push(block);
                i = next;
                continue;
            }
            if let Some((math_blocks, next)) = self.parse_display_math(lines, i) {
                blocks.extend(math_blocks);
                i = next;
                continue;
            }
            if let Some(block) = self.parse_atx_heading(lines[i]) {
                blocks.push(block);
                i += 1;
                continue;
            }
            if is_horizontal_rule(lines[i].text) {
                blocks.push(Block::HorizontalRule {
                    span: lines[i].span(),
                });
                i += 1;
                continue;
            }
            if let Some(block) = self.parse_footnote_definition(lines[i]) {
                blocks.push(block);
                i += 1;
                continue;
            }
            if is_quote_line(lines[i].text) {
                let (block, next) = self.parse_quote(lines, i)?;
                blocks.push(block);
                i = next;
                continue;
            }
            if let Some(result) = self.parse_table(lines, i) {
                let (block, next) = result?;
                blocks.push(block);
                i = next;
                continue;
            }
            if let Some(marker) = parse_list_marker(lines[i].text) {
                let (block, next) = self.parse_list(lines, i, marker.indent)?;
                blocks.push(block);
                i = next;
                continue;
            }
            if i + 1 < lines.len() {
                if let Some(level) = setext_level(lines[i + 1].text) {
                    let (text, offset) = trimmed_with_offset(lines[i].text);
                    let inlines = self.parse_inline(text, lines[i].start + offset);
                    blocks.push(Block::Heading {
                        level,
                        inlines,
                        span: SourceSpan::new(
                            lines[i].start,
                            lines[i + 1].end(),
                            lines[i].number,
                            1,
                        ),
                    });
                    i += 2;
                    continue;
                }
            }

            let (block, next) = self.parse_paragraph(lines, i);
            blocks.push(block);
            i = next;
        }
        Ok(blocks)
    }

    fn parse_inline(&mut self, text: &str, base_offset: usize) -> Vec<Inline> {
        let (inlines, mut diagnostics) = parse_inlines(text, self.source, base_offset);
        self.diagnostics.append(&mut diagnostics);
        inlines
    }

    fn parse_atx_heading(&mut self, line: Line<'a>) -> Option<Block> {
        let (indent, index) = leading_spaces(line.text);
        if indent > 3 {
            return None;
        }
        let rest = &line.text[index..];
        let hashes = rest.bytes().take_while(|byte| *byte == b'#').count();
        if hashes == 0 || hashes > 6 {
            return None;
        }
        let after = &rest[hashes..];
        if !after.is_empty() && !after.starts_with(' ') && !after.starts_with('\t') {
            return None;
        }
        let mut content = after.trim();
        let closing = content
            .bytes()
            .rev()
            .take_while(|byte| *byte == b'#')
            .count();
        if closing > 0 && content.len() > closing {
            let before = &content[..content.len() - closing];
            if before.ends_with(' ') || before.ends_with('\t') {
                content = before.trim_end();
            }
        }
        let content_offset = line.text.find(content).unwrap_or(index + hashes);
        let inlines = if content.is_empty() {
            Vec::new()
        } else {
            self.parse_inline(content, line.start + content_offset)
        };
        Some(Block::Heading {
            level: hashes as u8,
            inlines,
            span: line.span(),
        })
    }

    fn parse_fence(&mut self, lines: &[Line<'a>], start: usize) -> Option<(Block, usize)> {
        let line = lines[start];
        let (indent, index) = leading_spaces(line.text);
        if indent > 3 {
            return None;
        }
        let rest = &line.text[index..];
        let marker = if rest.starts_with("```") {
            '`'
        } else if rest.starts_with("~~~") {
            '~'
        } else {
            return None;
        };
        let run = rest
            .bytes()
            .take_while(|byte| *byte == marker as u8)
            .count();
        let info = rest[run..].trim();
        if marker == '`' && info.contains('`') {
            return None;
        }
        let language = info.split_whitespace().next().map(|word| word.to_string());

        let mut code_lines: Vec<&str> = Vec::new();
        let mut i = start + 1;
        let mut closed = false;
        while i < lines.len() {
            let (line_indent, line_index) = leading_spaces(lines[i].text);
            let candidate = &lines[i].text[line_index..];
            let candidate_run = candidate
                .bytes()
                .take_while(|byte| *byte == marker as u8)
                .count();
            if line_indent <= 3
                && candidate_run >= run
                && candidate[candidate_run..].trim().is_empty()
            {
                closed = true;
                break;
            }
            code_lines.push(lines[i].text);
            i += 1;
        }
        if !closed {
            self.diagnostics.push(Diagnostic {
                kind: DiagnosticKind::UnclosedDelimiter,
                span: line.span(),
                message: "fenced code block is not closed".to_string(),
            });
        }
        let end_line = if closed {
            lines[i]
        } else {
            lines[lines.len() - 1]
        };
        let mut code = code_lines.join("\n");
        if !code.is_empty() {
            code.push('\n');
        }
        let next = if closed { i + 1 } else { i };
        Some((
            Block::CodeBlock {
                language,
                code,
                span: SourceSpan::new(line.start, end_line.end(), line.number, 1),
            },
            next,
        ))
    }

    fn parse_display_math(
        &mut self,
        lines: &[Line<'a>],
        start: usize,
    ) -> Option<(Vec<Block>, usize)> {
        let line = lines[start];
        let (indent, index) = leading_spaces(line.text);
        if indent > 3 {
            return None;
        }
        let rest = &line.text[index..];
        let (open, close) = if rest.starts_with("$$") {
            ("$$", "$$")
        } else if rest.starts_with("\\[") {
            ("\\[", "\\]")
        } else {
            return None;
        };

        let first = &rest[open.len()..];
        if let Some(close_at) = first.find(close) {
            let latex = first[..close_at].trim().to_string();
            let latex_offset =
                line.start + index + open.len() + (first.len() - first.trim_start().len());
            let error = self.check_math(&latex, latex_offset);
            let mut blocks = vec![Block::DisplayMath {
                latex,
                error,
                span: line.span(),
            }];
            let trailing = first[close_at + close.len()..].trim();
            if !trailing.is_empty() {
                let inlines = self.parse_inline(trailing, line.start);
                blocks.push(Block::Paragraph {
                    inlines,
                    span: line.span(),
                });
            }
            return Some((blocks, start + 1));
        }

        let mut parts: Vec<&str> = Vec::new();
        if !first.trim().is_empty() {
            parts.push(first.trim());
        }
        let mut trailing = String::new();
        let mut i = start + 1;
        let mut closed = false;
        while i < lines.len() {
            if let Some(close_at) = lines[i].text.find(close) {
                let before = lines[i].text[..close_at].trim();
                if !before.is_empty() {
                    parts.push(before);
                }
                trailing = lines[i].text[close_at + close.len()..].trim().to_string();
                closed = true;
                break;
            }
            parts.push(lines[i].text);
            i += 1;
        }
        if !closed {
            self.diagnostics.push(Diagnostic {
                kind: DiagnosticKind::UnclosedDelimiter,
                span: line.span(),
                message: "display math block is not closed".to_string(),
            });
        }
        let latex = parts.join("\n").trim().to_string();
        let error = self.check_math(&latex, line.start + index + open.len());
        let end_line = if i < lines.len() {
            lines[i]
        } else {
            lines[lines.len() - 1]
        };
        let next = if closed { i + 1 } else { i };
        let mut blocks = vec![Block::DisplayMath {
            latex,
            error,
            span: SourceSpan::new(line.start, end_line.end(), line.number, 1),
        }];
        if !trailing.is_empty() {
            let inlines = self.parse_inline(&trailing, end_line.start);
            blocks.push(Block::Paragraph {
                inlines,
                span: end_line.span(),
            });
        }
        Some((blocks, next))
    }

    fn check_math(&mut self, latex: &str, base_offset: usize) -> Option<LatexError> {
        match validate_latex_at(latex, self.source, base_offset) {
            Ok(()) => None,
            Err(error) => {
                self.diagnostics.push(Diagnostic {
                    kind: DiagnosticKind::Latex,
                    span: error.span,
                    message: error.message.clone(),
                });
                Some(error)
            }
        }
    }

    fn parse_footnote_definition(&mut self, line: Line<'a>) -> Option<Block> {
        let (indent, index) = leading_spaces(line.text);
        if indent > 3 {
            return None;
        }
        let rest = &line.text[index..];
        let after_open = rest.strip_prefix("[^")?;
        let close = after_open.find("]:")?;
        let label = &after_open[..close];
        if !is_valid_footnote_label(label) {
            return None;
        }
        let content = after_open[close + 2..].trim();
        let offset = line.text.find(content).unwrap_or(line.text.len());
        let inlines = self.parse_inline(content, line.start + offset);
        Some(Block::FootnoteDefinition {
            label: label.to_string(),
            inlines,
            span: line.span(),
        })
    }

    fn parse_quote(
        &mut self,
        lines: &[Line<'a>],
        start: usize,
    ) -> Result<(Block, usize), ParseError> {
        let mut inner: Vec<String> = Vec::new();
        let mut i = start;
        while i < lines.len() && is_quote_line(lines[i].text) {
            inner.push(strip_quote_marker(lines[i].text).to_string());
            i += 1;
        }
        let span = SourceSpan::new(
            lines[start].start,
            lines[i - 1].end(),
            lines[start].number,
            1,
        );

        if let Some(first) = inner.first().cloned() {
            if let Some((kind, fold, title_text)) = parse_callout_header(&first) {
                let title = if title_text.trim().is_empty() {
                    None
                } else {
                    Some(self.parse_inline(title_text.trim(), lines[start].start))
                };
                let body = inner[1..].join("\n");
                let body_offset = if start + 1 < i {
                    lines[start + 1].start
                } else {
                    lines[start].start
                };
                let blocks = self.parse_nested(&body, body_offset, lines[start].number + 1)?;
                return Ok((
                    Block::Callout {
                        kind,
                        title,
                        fold,
                        blocks,
                        span,
                    },
                    i,
                ));
            }
        }

        let body = inner.join("\n");
        let blocks = self.parse_nested(&body, lines[start].start, lines[start].number)?;
        Ok((Block::Quote { blocks, span }, i))
    }

    fn parse_nested(
        &mut self,
        body: &str,
        base_offset: usize,
        base_line: usize,
    ) -> Result<Vec<Block>, ParseError> {
        if self.depth >= MAX_NESTING_DEPTH {
            let inlines = self.parse_inline(body.trim(), base_offset);
            return Ok(vec![Block::Paragraph {
                inlines,
                span: SourceSpan::new(base_offset, base_offset + body.len(), base_line, 1),
            }]);
        }
        let lines = split_lines(body);
        let mut child = BlockParser {
            source: body,
            options: self.options,
            diagnostics: Vec::new(),
            depth: self.depth + 1,
        };
        let mut blocks = child.parse_blocks(&lines)?;
        shift_block_spans(&mut blocks, base_offset, base_line);
        for diagnostic in &mut child.diagnostics {
            shift_span(&mut diagnostic.span, base_offset, base_line);
        }
        self.diagnostics.append(&mut child.diagnostics);
        Ok(blocks)
    }

    fn parse_table(
        &mut self,
        lines: &[Line<'a>],
        start: usize,
    ) -> Option<Result<(Block, usize), ParseError>> {
        if start + 1 >= lines.len() || !lines[start].text.contains('|') {
            return None;
        }
        let alignments = parse_table_delimiter(lines[start + 1].text)?;
        let header_cells = split_table_row(lines[start].text);
        if header_cells.len() != alignments.len() {
            return None;
        }
        if alignments.len() > self.options.max_table_columns {
            return Some(Err(ParseError::TableTooWide {
                columns: alignments.len(),
                limit: self.options.max_table_columns,
                span: lines[start].span(),
            }));
        }

        let header: Vec<Vec<Inline>> = header_cells
            .iter()
            .map(|cell| self.parse_inline(cell.trim(), lines[start].start))
            .collect();

        let mut rows = Vec::new();
        let mut i = start + 2;
        while i < lines.len()
            && !lines[i].is_blank()
            && lines[i].text.contains('|')
            && !is_other_block_start(lines, i)
        {
            let mut cells = split_table_row(lines[i].text);
            cells.resize(alignments.len(), String::new());
            cells.truncate(alignments.len());
            let row: Vec<Vec<Inline>> = cells
                .iter()
                .map(|cell| self.parse_inline(cell.trim(), lines[i].start))
                .collect();
            rows.push(row);
            i += 1;
        }

        let span = SourceSpan::new(
            lines[start].start,
            lines[i - 1].end(),
            lines[start].number,
            1,
        );
        Some(Ok((
            Block::Table {
                alignments,
                header,
                rows,
                span,
            },
            i,
        )))
    }

    fn parse_list(
        &mut self,
        lines: &[Line<'a>],
        start: usize,
        base_indent: usize,
    ) -> Result<(Block, usize), ParseError> {
        let first = match parse_list_marker(lines[start].text) {
            Some(marker) => marker,
            None => {
                return Ok((
                    Block::Paragraph {
                        inlines: Vec::new(),
                        span: lines[start].span(),
                    },
                    start + 1,
                ));
            }
        };
        let kind = match first.ordered_start {
            Some(number) => ListKind::Numbered { start: number },
            None => ListKind::Bullet,
        };
        let marker_style = first.style;
        let mut items = Vec::new();
        let mut i = start;

        while i < lines.len() {
            let marker = match parse_list_marker(lines[i].text) {
                Some(marker) if marker.indent == base_indent && marker.style == marker_style => {
                    marker
                }
                _ => break,
            };
            let item_start = lines[i];
            let mut content: Vec<String> = vec![marker.content.to_string()];
            let mut children: Vec<Block> = Vec::new();
            let mut last = i;
            i += 1;

            while i < lines.len() {
                if lines[i].is_blank() {
                    let mut lookahead = i;
                    while lookahead < lines.len() && lines[lookahead].is_blank() {
                        lookahead += 1;
                    }
                    if lookahead >= lines.len() {
                        i = lookahead;
                        break;
                    }
                    let next_indent = leading_spaces(lines[lookahead].text).0;
                    let next_marker = parse_list_marker(lines[lookahead].text);
                    let next_is_sibling = match &next_marker {
                        Some(marker) => {
                            marker.indent == base_indent && marker.style == marker_style
                        }
                        None => false,
                    };
                    let continues = next_indent > base_indent || next_is_sibling;
                    if continues {
                        i = lookahead;
                        if next_is_sibling {
                            break;
                        }
                        continue;
                    }
                    break;
                }

                if let Some(next) = parse_list_marker(lines[i].text) {
                    if next.indent > base_indent {
                        let (child, next_i) = self.parse_list(lines, i, next.indent)?;
                        children.push(child);
                        last = next_i.saturating_sub(1);
                        i = next_i;
                        continue;
                    }
                    break;
                }

                let indent = leading_spaces(lines[i].text).0;
                if indent > base_indent {
                    content.push(lines[i].text.trim().to_string());
                    last = i;
                    i += 1;
                    continue;
                }
                break;
            }

            let joined = content.join("\n");
            let inlines = self.parse_inline(joined.trim(), item_start.start);
            items.push(ListItem {
                inlines,
                checked: marker.checked,
                children,
                span: SourceSpan::new(item_start.start, lines[last].end(), item_start.number, 1),
            });
        }

        let span = SourceSpan::new(
            lines[start].start,
            lines[i.saturating_sub(1).max(start)].end(),
            lines[start].number,
            1,
        );
        Ok((Block::List { kind, items, span }, i))
    }

    fn parse_paragraph(&mut self, lines: &[Line<'a>], start: usize) -> (Block, usize) {
        let mut parts: Vec<&str> = vec![lines[start].text.trim_start()];
        let mut i = start + 1;
        while i < lines.len()
            && !lines[i].is_blank()
            && !is_other_block_start(lines, i)
            && setext_level(lines[i].text).is_none()
        {
            parts.push(lines[i].text.trim_start());
            i += 1;
        }
        let joined = parts.join("\n");
        let joined = joined.trim_end();
        let offset = lines[start].text.len() - lines[start].text.trim_start().len();
        let inlines = self.parse_inline(&joined, lines[start].start + offset);
        (
            Block::Paragraph {
                inlines,
                span: SourceSpan::new(
                    lines[start].start,
                    lines[i - 1].end(),
                    lines[start].number,
                    1,
                ),
            },
            i,
        )
    }
}

fn is_other_block_start(lines: &[Line<'_>], index: usize) -> bool {
    let text = lines[index].text;
    let (indent, offset) = leading_spaces(text);
    if indent > 3 {
        return false;
    }
    let rest = &text[offset..];
    if rest.starts_with("```")
        || rest.starts_with("~~~")
        || rest.starts_with("$$")
        || rest.starts_with("\\[")
        || is_quote_line(text)
        || is_horizontal_rule(text)
        || parse_list_marker(text).is_some()
    {
        return true;
    }
    let hashes = rest.bytes().take_while(|byte| *byte == b'#').count();
    if (1..=6).contains(&hashes)
        && (rest.len() == hashes
            || rest[hashes..].starts_with(' ')
            || rest[hashes..].starts_with('\t'))
    {
        return true;
    }
    if index + 1 < lines.len()
        && text.contains('|')
        && parse_table_delimiter(lines[index + 1].text).is_some()
    {
        return true;
    }
    false
}

fn is_horizontal_rule(text: &str) -> bool {
    let (indent, offset) = leading_spaces(text);
    if indent > 3 {
        return false;
    }
    let rest = &text[offset..];
    let mut marker: Option<char> = None;
    let mut count = 0usize;
    for ch in rest.chars() {
        match ch {
            '-' | '*' | '_' => {
                match marker {
                    None => marker = Some(ch),
                    Some(existing) if existing != ch => return false,
                    _ => {}
                }
                count += 1;
            }
            ' ' | '\t' => {}
            _ => return false,
        }
    }
    count >= 3
}

fn setext_level(text: &str) -> Option<u8> {
    let (indent, offset) = leading_spaces(text);
    if indent > 3 {
        return None;
    }
    let rest = text[offset..].trim_end();
    if !rest.is_empty() && rest.bytes().all(|byte| byte == b'=') {
        Some(1)
    } else if !rest.is_empty() && rest.bytes().all(|byte| byte == b'-') {
        Some(2)
    } else {
        None
    }
}

fn is_quote_line(text: &str) -> bool {
    let (indent, offset) = leading_spaces(text);
    indent <= 3 && text[offset..].starts_with('>')
}

fn strip_quote_marker(text: &str) -> &str {
    let (_, offset) = leading_spaces(text);
    let rest = &text[offset..];
    let after = rest.strip_prefix('>').unwrap_or(rest);
    after.strip_prefix(' ').unwrap_or(after)
}

fn parse_callout_header(text: &str) -> Option<(String, Option<CalloutFold>, &str)> {
    let rest = text.trim_start().strip_prefix("[!")?;
    let close = rest.find(']')?;
    let kind = &rest[..close];
    if kind.is_empty()
        || !kind
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return None;
    }
    let mut tail = &rest[close + 1..];
    let fold = if let Some(stripped) = tail.strip_prefix('-') {
        tail = stripped;
        Some(CalloutFold::Collapsed)
    } else if let Some(stripped) = tail.strip_prefix('+') {
        tail = stripped;
        Some(CalloutFold::Expanded)
    } else {
        None
    };
    Some((kind.to_ascii_lowercase(), fold, tail.trim_start()))
}

fn is_valid_footnote_label(label: &str) -> bool {
    !label.is_empty()
        && label
            .chars()
            .all(|ch| ch.is_alphanumeric() || ch == '-' || ch == '_' || ch == '.')
}

fn parse_table_delimiter(text: &str) -> Option<Vec<Alignment>> {
    if !text.contains('-') {
        return None;
    }
    let cells = split_table_row(text);
    if cells.is_empty() {
        return None;
    }
    let mut alignments = Vec::new();
    for cell in cells {
        let cell = cell.trim();
        let left = cell.starts_with(':');
        let right = cell.ends_with(':') && cell.len() > 1;
        let core = cell.trim_matches(':');
        if core.is_empty() || !core.bytes().all(|byte| byte == b'-') {
            return None;
        }
        alignments.push(match (left, right) {
            (true, true) => Alignment::Center,
            (true, false) => Alignment::Left,
            (false, true) => Alignment::Right,
            (false, false) => Alignment::None,
        });
    }
    Some(alignments)
}

fn split_table_row(text: &str) -> Vec<String> {
    let trimmed = text.trim();
    let mut cells = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = trimmed.chars().collect();
    let mut in_code = false;
    let mut in_math = false;
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '\\' && i + 1 < chars.len() {
            current.push(ch);
            current.push(chars[i + 1]);
            i += 2;
            continue;
        }
        match ch {
            '`' => {
                in_code = !in_code;
                current.push(ch);
            }
            '$' if !in_code => {
                in_math = !in_math;
                current.push(ch);
            }
            '|' if !in_code && !in_math => {
                cells.push(current.trim().to_string());
                current = String::new();
            }
            _ => current.push(ch),
        }
        i += 1;
    }
    cells.push(current.trim().to_string());
    if trimmed.starts_with('|') && cells.first().map(|cell| cell.is_empty()) == Some(true) {
        cells.remove(0);
    }
    if trimmed.ends_with('|')
        && !trimmed.ends_with("\\|")
        && cells.last().map(|cell| cell.is_empty()) == Some(true)
    {
        cells.pop();
    }
    cells
}

struct ListMarker<'a> {
    indent: usize,
    style: u8,
    ordered_start: Option<u64>,
    checked: Option<bool>,
    content: &'a str,
}

fn parse_list_marker(text: &str) -> Option<ListMarker<'_>> {
    let (indent, offset) = leading_spaces(text);
    let rest = &text[offset..];
    let bytes = rest.as_bytes();
    if bytes.is_empty() {
        return None;
    }

    let (ordered_start, after_marker, style) = if matches!(bytes[0], b'-' | b'+' | b'*') {
        if is_horizontal_rule(text) {
            return None;
        }
        (None, 1usize, bytes[0])
    } else if bytes[0].is_ascii_digit() {
        let digits = bytes
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        if digits > 9 || digits >= bytes.len() || !matches!(bytes[digits], b'.' | b')') {
            return None;
        }
        let number: u64 = rest[..digits].parse().ok()?;
        (Some(number), digits + 1, bytes[digits])
    } else {
        return None;
    };

    let tail = &rest[after_marker..];
    if !tail.is_empty() && !tail.starts_with(' ') && !tail.starts_with('\t') {
        return None;
    }
    let mut content = tail.trim_start_matches([' ', '\t']);
    let mut checked = None;
    for (prefix, value) in [("[ ]", false), ("[x]", true), ("[X]", true)] {
        if let Some(stripped) = content.strip_prefix(prefix) {
            if stripped.is_empty() || stripped.starts_with(' ') || stripped.starts_with('\t') {
                checked = Some(value);
                content = stripped.trim_start_matches([' ', '\t']);
            }
            break;
        }
    }
    Some(ListMarker {
        indent,
        style,
        ordered_start,
        checked,
        content,
    })
}

fn parse_inlines(text: &str, source: &str, base_offset: usize) -> (Vec<Inline>, Vec<Diagnostic>) {
    let mut parser = InlineParser {
        text,
        source,
        base_offset,
        diagnostics: Vec::new(),
        depth: 0,
    };
    let inlines = parser.parse();
    (inlines, parser.diagnostics)
}

struct InlineParser<'t, 's> {
    text: &'t str,
    source: &'s str,
    base_offset: usize,
    diagnostics: Vec<Diagnostic>,
    depth: usize,
}

impl<'t, 's> InlineParser<'t, 's> {
    fn parse(&mut self) -> Vec<Inline> {
        let mut out: Vec<Inline> = Vec::new();
        let mut buffer = String::new();
        let bytes = self.text.as_bytes();
        let mut i = 0usize;

        while i < bytes.len() {
            let rest = &self.text[i..];
            let ch = rest.chars().next().unwrap_or('\0');

            if ch == '\\' && i + 1 < bytes.len() {
                let next = self.text[i + 1..].chars().next().unwrap_or('\0');
                if next == '(' || next == '[' {
                    let close = if next == '(' { "\\)" } else { "\\]" };
                    if let Some(end) = self.text[i + 2..].find(close) {
                        let latex = self.text[i + 2..i + 2 + end].trim().to_string();
                        flush_text(&mut out, &mut buffer);
                        let error = self.check_math(&latex, i + 2);
                        out.push(Inline::InlineMath { latex, error });
                        i += 2 + end + close.len();
                        continue;
                    }
                    buffer.push('\\');
                    buffer.push(next);
                    i += 2;
                    continue;
                }
                if next == '\n' {
                    flush_text(&mut out, &mut buffer);
                    out.push(Inline::LineBreak);
                    i += 2;
                    continue;
                }
                if next.is_ascii_punctuation() {
                    buffer.push(next);
                    i += 1 + next.len_utf8();
                    continue;
                }
                buffer.push(ch);
                i += 1;
                continue;
            }

            if ch == '`' {
                let run = rest.bytes().take_while(|byte| *byte == b'`').count();
                if let Some((content, next)) = read_code_span(self.text, i, run) {
                    flush_text(&mut out, &mut buffer);
                    out.push(Inline::Code(content));
                    i = next;
                    continue;
                }
                buffer.push_str(&rest[..run]);
                i += run;
                continue;
            }

            if ch == '$' {
                if rest.starts_with("$$") {
                    if let Some(end) = self.text[i + 2..].find("$$") {
                        let latex = self.text[i + 2..i + 2 + end].trim().to_string();
                        if !latex.is_empty() {
                            flush_text(&mut out, &mut buffer);
                            let error = self.check_math(&latex, i + 2);
                            out.push(Inline::InlineMath { latex, error });
                            i += 2 + end + 2;
                            continue;
                        }
                    }
                } else if let Some((latex, next)) = read_dollar_math(self.text, i) {
                    flush_text(&mut out, &mut buffer);
                    let error = self.check_math(&latex, i + 1);
                    out.push(Inline::InlineMath { latex, error });
                    i = next;
                    continue;
                }
                buffer.push('$');
                i += 1;
                continue;
            }

            if ch == '!' && rest.starts_with("![") {
                if let Some((label, destination, title, next)) = parse_link_like(self.text, i + 1) {
                    flush_text(&mut out, &mut buffer);
                    out.push(Inline::Image {
                        alt: label,
                        destination,
                        title,
                    });
                    i = next;
                    continue;
                }
            }

            if ch == '[' {
                if rest.starts_with("[[") {
                    if let Some(end) = self.text[i + 2..].find("]]") {
                        let inner = &self.text[i + 2..i + 2 + end];
                        if !inner.trim().is_empty() && !inner.contains('\n') {
                            flush_text(&mut out, &mut buffer);
                            out.push(parse_wikilink(inner));
                            i += 2 + end + 2;
                            continue;
                        }
                    }
                }
                if rest.starts_with("[^") {
                    if let Some(end) = self.text[i + 2..].find(']') {
                        let label = &self.text[i + 2..i + 2 + end];
                        let after = i + 2 + end + 1;
                        let is_definition = self.text[after..].starts_with(':');
                        if is_valid_footnote_label(label) && !is_definition {
                            flush_text(&mut out, &mut buffer);
                            out.push(Inline::FootnoteRef {
                                label: label.to_string(),
                            });
                            i = after;
                            continue;
                        }
                    }
                }
                if let Some((label, destination, title, next)) = parse_link_like(self.text, i) {
                    flush_text(&mut out, &mut buffer);
                    let children = self.parse_child(&label, i + 1);
                    out.push(Inline::Link {
                        text: children,
                        destination,
                        title,
                    });
                    i = next;
                    continue;
                }
                buffer.push('[');
                i += 1;
                continue;
            }

            if ch == '<' {
                if let Some((destination, next)) = parse_autolink(self.text, i) {
                    flush_text(&mut out, &mut buffer);
                    out.push(Inline::Link {
                        text: vec![Inline::Text(destination.clone())],
                        destination,
                        title: None,
                    });
                    i = next;
                    continue;
                }
                buffer.push('<');
                i += 1;
                continue;
            }

            if (ch == '*' || ch == '_') && self.depth < MAX_INLINE_DEPTH {
                if let Some((inline, next)) = self.read_emphasis(i, ch) {
                    flush_text(&mut out, &mut buffer);
                    out.push(inline);
                    i = next;
                    continue;
                }
            }

            if ch == '~' && rest.starts_with("~~") && self.depth < MAX_INLINE_DEPTH {
                if let Some(end) = find_unescaped(self.text, "~~", i + 2) {
                    let inner = &self.text[i + 2..end];
                    if !inner.is_empty() {
                        flush_text(&mut out, &mut buffer);
                        let children = self.parse_child(inner, i + 2);
                        out.push(Inline::Strikethrough(children));
                        i = end + 2;
                        continue;
                    }
                }
            }

            if ch == '\n' {
                if buffer.ends_with("  ") {
                    while buffer.ends_with(' ') {
                        buffer.pop();
                    }
                    flush_text(&mut out, &mut buffer);
                    out.push(Inline::LineBreak);
                } else if !buffer.is_empty() && !buffer.ends_with(' ') {
                    buffer.push(' ');
                }
                i += 1;
                continue;
            }

            buffer.push(ch);
            i += ch.len_utf8();
        }

        flush_text(&mut out, &mut buffer);
        out
    }

    fn parse_child(&mut self, text: &str, offset: usize) -> Vec<Inline> {
        let mut child = InlineParser {
            text,
            source: self.source,
            base_offset: self.base_offset + offset,
            diagnostics: Vec::new(),
            depth: self.depth + 1,
        };
        let inlines = child.parse();
        self.diagnostics.append(&mut child.diagnostics);
        inlines
    }

    fn check_math(&mut self, latex: &str, offset: usize) -> Option<LatexError> {
        match validate_latex_at(latex, self.source, self.base_offset + offset) {
            Ok(()) => None,
            Err(error) => {
                self.diagnostics.push(Diagnostic {
                    kind: DiagnosticKind::Latex,
                    span: error.span,
                    message: error.message.clone(),
                });
                Some(error)
            }
        }
    }

    fn read_emphasis(&mut self, start: usize, marker: char) -> Option<(Inline, usize)> {
        let rest = &self.text[start..];
        let run = rest
            .chars()
            .take_while(|ch| *ch == marker)
            .map(|ch| ch.len_utf8())
            .sum::<usize>();
        if marker == '_' && start > 0 {
            let previous = self.text[..start].chars().last().unwrap_or(' ');
            if previous.is_alphanumeric() {
                return None;
            }
        }
        for width in [3usize, 2, 1] {
            if run < width {
                continue;
            }
            let delimiter: String = std::iter::repeat(marker).take(width).collect();
            let mut search_from = start + width;
            while let Some(end) = find_unescaped(self.text, &delimiter, search_from) {
                let inner = &self.text[start + width..end];
                let after = end + width;
                if inner.is_empty()
                    || inner.starts_with(char::is_whitespace)
                    || inner.ends_with(char::is_whitespace)
                {
                    search_from = end + 1;
                    continue;
                }
                if marker == '_' {
                    let following = self.text[after..].chars().next().unwrap_or(' ');
                    if following.is_alphanumeric() {
                        search_from = end + 1;
                        continue;
                    }
                }
                let children = self.parse_child(inner, start + width);
                let inline = match width {
                    3 => Inline::Bold(vec![Inline::Italic(children)]),
                    2 => Inline::Bold(children),
                    _ => Inline::Italic(children),
                };
                return Some((inline, after));
            }
        }
        None
    }
}

fn flush_text(out: &mut Vec<Inline>, buffer: &mut String) {
    if buffer.is_empty() {
        return;
    }
    let text = std::mem::take(buffer);
    if let Some(Inline::Text(existing)) = out.last_mut() {
        existing.push_str(&text);
    } else {
        out.push(Inline::Text(text));
    }
}

fn read_code_span(text: &str, start: usize, run: usize) -> Option<(String, usize)> {
    let delimiter: String = std::iter::repeat('`').take(run).collect();
    let mut search_from = start + run;
    while let Some(end) = text[search_from..].find(&delimiter) {
        let absolute = search_from + end;
        let after_run = text[absolute..]
            .bytes()
            .take_while(|byte| *byte == b'`')
            .count();
        if after_run == run {
            let mut content = text[start + run..absolute].replace('\n', " ");
            if content.len() > 1
                && content.starts_with(' ')
                && content.ends_with(' ')
                && !content.trim().is_empty()
            {
                content = content[1..content.len() - 1].to_string();
            }
            return Some((content, absolute + run));
        }
        search_from = absolute + after_run;
    }
    None
}

fn read_dollar_math(text: &str, start: usize) -> Option<(String, usize)> {
    let after_open = text[start + 1..].chars().next()?;
    if after_open.is_whitespace() || after_open == '$' {
        return None;
    }
    let bytes = text.as_bytes();
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] == b'\n' && text[i..].starts_with("\n\n") {
            return None;
        }
        if bytes[i] == b'$' {
            let before = text[..i].chars().last().unwrap_or(' ');
            let after = text[i + 1..].chars().next().unwrap_or(' ');
            let content = &text[start + 1..i];
            if !content.is_empty()
                && !before.is_whitespace()
                && !after.is_ascii_digit()
                && !content.contains("$$")
            {
                return Some((content.trim().to_string(), i + 1));
            }
        }
        i += 1;
    }
    None
}

fn find_unescaped(text: &str, needle: &str, from: usize) -> Option<usize> {
    let mut search_from = from;
    while let Some(found) = text[search_from..].find(needle) {
        let absolute = search_from + found;
        let backslashes = text[..absolute]
            .bytes()
            .rev()
            .take_while(|byte| *byte == b'\\')
            .count();
        if backslashes % 2 == 0 {
            return Some(absolute);
        }
        search_from = absolute + needle.len();
    }
    None
}

fn parse_wikilink(inner: &str) -> Inline {
    let (target_part, alias) = match inner.split_once('|') {
        Some((target, alias)) => (target, Some(alias.trim().to_string())),
        None => (inner, None),
    };
    let (target, heading) = match target_part.split_once('#') {
        Some((target, heading)) => (target.trim().to_string(), Some(heading.trim().to_string())),
        None => (target_part.trim().to_string(), None),
    };
    Inline::WikiLink {
        target,
        heading,
        alias: alias.filter(|value| !value.is_empty()),
    }
}

fn parse_link_like(text: &str, start: usize) -> Option<(String, String, Option<String>, usize)> {
    if !text[start..].starts_with('[') {
        return None;
    }
    let label_end = find_matching_bracket(text, start)?;
    let label = text[start + 1..label_end].to_string();
    let open_paren = label_end + 1;
    if !text[open_paren..].starts_with('(') {
        return None;
    }
    let close_paren = find_matching_paren(text, open_paren)?;
    let inside = text[open_paren + 1..close_paren].trim();
    let (destination, title) = parse_link_destination(inside)?;
    Some((label, destination, title, close_paren + 1))
}

fn find_matching_bracket(text: &str, start: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut i = start;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 1,
            b'`' => {
                let run = text[i..].bytes().take_while(|byte| *byte == b'`').count();
                if let Some((_, next)) = read_code_span(text, i, run) {
                    i = next;
                    continue;
                }
            }
            b'[' => depth += 1,
            b']' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn find_matching_paren(text: &str, start: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut quote: Option<u8> = None;
    let mut angle = false;
    let mut i = start;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte == b'\\' {
            i += 2;
            continue;
        }
        if let Some(active) = quote {
            if byte == active {
                quote = None;
            }
            i += 1;
            continue;
        }
        match byte {
            b'"' | b'\'' => quote = Some(byte),
            b'<' if depth == 1 => angle = true,
            b'>' => angle = false,
            b'(' if !angle => depth += 1,
            b')' if !angle => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn parse_link_destination(inside: &str) -> Option<(String, Option<String>)> {
    if inside.is_empty() {
        return Some((String::new(), None));
    }
    if let Some(rest) = inside.strip_prefix('<') {
        let close = rest.find('>')?;
        let destination = unescape_punctuation(&rest[..close]);
        let tail = rest[close + 1..].trim();
        return Some((destination, parse_link_title(tail)));
    }
    let mut split = inside.splitn(2, char::is_whitespace);
    let destination = unescape_punctuation(split.next().unwrap_or(""));
    let tail = split.next().unwrap_or("").trim();
    Some((destination, parse_link_title(tail)))
}

fn parse_link_title(tail: &str) -> Option<String> {
    if tail.len() >= 2 {
        let first = tail.chars().next().unwrap_or('\0');
        let last = tail.chars().last().unwrap_or('\0');
        if (first == '"' && last == '"')
            || (first == '\'' && last == '\'')
            || (first == '(' && last == ')')
        {
            return Some(unescape_punctuation(
                &tail[first.len_utf8()..tail.len() - last.len_utf8()],
            ));
        }
    }
    if tail.is_empty() {
        None
    } else {
        Some(unescape_punctuation(tail))
    }
}

fn parse_autolink(text: &str, start: usize) -> Option<(String, usize)> {
    let end = text[start + 1..].find('>')? + start + 1;
    let inside = &text[start + 1..end];
    if inside.is_empty() || inside.chars().any(char::is_whitespace) {
        return None;
    }
    let looks_like_url = inside.contains("://")
        || inside.starts_with("mailto:")
        || (inside.contains('@') && inside.contains('.'));
    if looks_like_url {
        Some((inside.to_string(), end + 1))
    } else {
        None
    }
}

fn unescape_punctuation(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some(next) if next.is_ascii_punctuation() => out.push(next),
                Some(next) => {
                    out.push('\\');
                    out.push(next);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Best-effort Unicode rendering of common LaTeX for chat bubbles.
/// Unknown commands keep their name so nothing is silently lost.
pub fn latex_to_unicode(tex: &str) -> String {
    let mut s = tex.to_string();
    for (cmd, uni) in [
        ("\\alpha", "α"), ("\\beta", "β"), ("\\gamma", "γ"), ("\\delta", "δ"),
        ("\\epsilon", "ε"), ("\\theta", "θ"), ("\\lambda", "λ"), ("\\mu", "μ"),
        ("\\pi", "π"), ("\\rho", "ρ"), ("\\sigma", "σ"), ("\\tau", "τ"),
        ("\\phi", "φ"), ("\\omega", "ω"), ("\\Delta", "Δ"), ("\\Sigma", "Σ"),
        ("\\Omega", "Ω"), ("\\infty", "∞"), ("\\approx", "≈"), ("\\leq", "≤"),
        ("\\geq", "≥"), ("\\neq", "≠"), ("\\times", "×"), ("\\cdot", "·"),
        ("\\pm", "±"), ("\\sum", "Σ"), ("\\prod", "Π"), ("\\int", "∫"),
        ("\\partial", "∂"), ("\\rightarrow", "→"), ("\\leftarrow", "←"),
        ("\\Rightarrow", "⇒"), ("\\in", "∈"),
    ] {
        s = s.replace(cmd, uni);
    }
    while let Some(start) = s.find("\\frac{") {
        let rest = &s[start + 6..];
        let Some(mid) = rest.find("}{") else { break };
        let num = rest[..mid].to_string();
        let rest2 = &rest[mid + 2..];
        let Some(end) = rest2.find('}') else { break };
        let den = rest2[..end].to_string();
        let tail = rest2[end + 1..].to_string();
        s = format!("{}({num})/({den}){tail}", &s[..start]);
    }
    while let Some(start) = s.find("\\sqrt{") {
        let rest = &s[start + 6..];
        let Some(end) = rest.find('}') else { break };
        let inner = rest[..end].to_string();
        let tail = rest[end + 1..].to_string();
        s = format!("{}√({inner}){tail}", &s[..start]);
    }
    for marker in ["\\text{", "\\mathrm{", "\\mathbf{", "\\mathit{"] {
        while let Some(start) = s.find(marker) {
            let rest = &s[start + marker.len()..];
            let Some(end) = rest.find('}') else { break };
            let inner = rest[..end].to_string();
            let tail = rest[end + 1..].to_string();
            s = format!("{}{inner}{tail}", &s[..start]);
        }
    }
    let sup = |c: char| match c {
        '0' => '⁰', '1' => '¹', '2' => '²', '3' => '³', '4' => '⁴',
        '5' => '⁵', '6' => '⁶', '7' => '⁷', '8' => '⁸', '9' => '⁹',
        '+' => '⁺', '-' => '⁻', _ => c,
    };
    let sub = |c: char| match c {
        '0' => '₀', '1' => '₁', '2' => '₂', '3' => '₃', '4' => '₄',
        '5' => '₅', '6' => '₆', '7' => '₇', '8' => '₈', '9' => '₉',
        '+' => '₊', '-' => '₋', _ => c,
    };
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '^' || c == '_' {
            let f = if c == '^' { sup } else { sub };
            match chars.next() {
                Some('{') => {
                    for inner in chars.by_ref() {
                        if inner == '}' {
                            break;
                        }
                        out.push(f(inner));
                    }
                }
                Some(single) => out.push(f(single)),
                None => {}
            }
        } else if c != '{' && c != '}' {
            out.push(c);
        }
    }
    out
}
