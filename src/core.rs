#![forbid(unsafe_code)]

use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

pub const MAX_NESTING_DEPTH: usize = 128;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkedOptions {
    #[serde(default = "default_true")]
    pub gfm: bool,
    #[serde(default)]
    pub breaks: bool,
    #[serde(default)]
    pub pedantic: bool,
}

fn default_true() -> bool {
    true
}

impl Default for MarkedOptions {
    fn default() -> Self {
        Self {
            gfm: true,
            breaks: false,
            pedantic: false,
        }
    }
}

impl MarkedOptions {
    fn cmark_options(&self) -> Options {
        let mut opts = Options::empty();
        if self.gfm && !self.pedantic {
            opts.insert(Options::ENABLE_TABLES);
            opts.insert(Options::ENABLE_STRIKETHROUGH);
            opts.insert(Options::ENABLE_TASKLISTS);
        }
        opts
    }
}

fn escape_html(s: &str, out: &mut String) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
}

fn escape_href(url: &str, out: &mut String) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for ch in url.chars() {
        let code = ch as u32;
        if code <= 0x1F || code == 0x7F {
            let b = code as u8;
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
            continue;
        }
        match ch {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("%3C"),
            '>' => out.push_str("%3E"),
            ' ' => out.push_str("%20"),
            '\'' => out.push_str("%27"),
            _ => out.push(ch),
        }
    }
}

fn heading_num(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

/// Cap excessive leading blockquote/list nesting markers in O(n) so pathological inputs
/// (CVE-2026-41680 OOM/recursion) never blow the stack or exhaust memory.
fn clamp_pathological_nesting(input: &str) -> std::borrow::Cow<'_, str> {
    let needs_clamp = input.lines().any(|line| {
        let mut quotes = 0usize;
        for b in line.bytes() {
            match b {
                b'>' => {
                    quotes += 1;
                    if quotes > MAX_NESTING_DEPTH {
                        return true;
                    }
                }
                b' ' | b'\t' => {}
                _ => break,
            }
        }
        false
    });
    if !needs_clamp {
        return std::borrow::Cow::Borrowed(input);
    }
    let mut out = String::with_capacity(input.len());
    for line in input.split_inclusive('\n') {
        let mut quotes = 0usize;
        let mut cut = 0usize;
        for (idx, b) in line.bytes().enumerate() {
            match b {
                b'>' => {
                    quotes += 1;
                    if quotes <= MAX_NESTING_DEPTH {
                        cut = idx + 1;
                    }
                }
                b' ' | b'\t' => {
                    if quotes <= MAX_NESTING_DEPTH {
                        cut = idx + 1;
                    }
                }
                _ => {
                    if quotes > MAX_NESTING_DEPTH {
                        out.push_str(&line[..cut]);
                        out.push_str(&line[idx..]);
                    } else {
                        out.push_str(line);
                    }
                    cut = usize::MAX;
                    break;
                }
            }
        }
        if cut != usize::MAX {
            out.push_str(&line[..cut.min(line.len())]);
            if line.ends_with('\n') && !out.ends_with('\n') {
                out.push('\n');
            }
        }
    }
    std::borrow::Cow::Owned(out)
}

/// Emit text with GFM bare-URL autolinking in O(n) when `gfm && !in_link`.
fn emit_text(text: &str, gfm: bool, in_link: bool, out: &mut String) {
    if !gfm || in_link || (!text.contains("http://") && !text.contains("https://")) {
        escape_html(text, out);
        return;
    }

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i < len {
        let scheme_len = if text[i..].starts_with("https://") {
            8
        } else if text[i..].starts_with("http://") {
            7
        } else {
            0
        };
        if scheme_len > 0 {
            let at_boundary = i == 0
                || !text[..i]
                    .chars()
                    .next_back()
                    .is_some_and(char::is_alphanumeric);
            if at_boundary {
                let mut end = i;
                while end < len {
                    let b = bytes[end];
                    if b <= 0x20 || matches!(b, b'<' | b'>' | b'"' | b'\'') {
                        break;
                    }
                    end += 1;
                }
                // Count parens ONCE in O(url_len) so trailing `)` trimming is strictly O(n)
                let mut opens = 0usize;
                let mut closes = 0usize;
                for &b in &bytes[i..end] {
                    if b == b'(' {
                        opens += 1;
                    } else if b == b')' {
                        closes += 1;
                    }
                }
                while end > i {
                    let last = bytes[end - 1];
                    if matches!(last, b'.' | b',' | b';' | b':' | b'!' | b'?') {
                        end -= 1;
                    } else if last == b')' && closes > opens {
                        end -= 1;
                        closes -= 1;
                    } else {
                        break;
                    }
                }
                let url = &text[i..end];
                if url.len() > scheme_len {
                    out.push_str("<a href=\"");
                    escape_href(url, out);
                    out.push_str("\">");
                    escape_html(url, out);
                    out.push_str("</a>");
                    i = end;
                    continue;
                }
            }
        }
        let ch = text[i..].chars().next().unwrap();
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
        i += ch.len_utf8();
    }
}

/// Linear-time O(n) Markdown-to-HTML parser matching `marked.parse(src, opts)`.
pub fn parse_html(input: &str, opts: &MarkedOptions) -> String {
    if input.is_empty() {
        return String::new();
    }
    let clamped = clamp_pathological_nesting(input);
    let parser = Parser::new_ext(&clamped, opts.cmark_options());
    let gfm_autolink = opts.gfm && !opts.pedantic;

    let mut out = String::with_capacity(clamped.len() + clamped.len() / 4 + 16);
    let mut depth: usize = 0;
    let mut in_code_block = false;
    let mut in_table_head = false;
    let mut in_table_body = false;
    let mut table_alignments: Vec<Alignment> = Vec::new();
    let mut cell_index: usize = 0;
    let mut in_link_depth: usize = 0;
    let mut in_image_depth: usize = 0;
    let mut image_alt = String::new();
    let mut image_dest = String::new();
    let mut image_title = String::new();
    let mut text_buf = String::new();

    for event in parser {
        if let Event::Text(text) = event {
            if in_image_depth > 0 {
                image_alt.push_str(&text);
            } else if in_code_block {
                escape_html(&text, &mut out);
            } else {
                text_buf.push_str(&text);
            }
            continue;
        }
        if !text_buf.is_empty() {
            emit_text(&text_buf, gfm_autolink, in_link_depth > 0, &mut out);
            text_buf.clear();
        }
        match event {
            Event::Start(tag) => {
                depth += 1;
                if depth > MAX_NESTING_DEPTH {
                    continue;
                }
                if in_image_depth > 0 {
                    if matches!(tag, Tag::Image { .. }) {
                        in_image_depth += 1;
                    }
                    continue;
                }
                match tag {
                    Tag::Paragraph => out.push_str("<p>"),
                    Tag::Heading { level, .. } => {
                        let n = heading_num(level);
                        out.push_str("<h");
                        out.push((b'0' + n) as char);
                        out.push('>');
                    }
                    Tag::BlockQuote(_) => out.push_str("<blockquote>\n"),
                    Tag::CodeBlock(kind) => {
                        in_code_block = true;
                        match kind {
                            CodeBlockKind::Fenced(lang) => {
                                let lang = lang.split_whitespace().next().unwrap_or("");
                                if lang.is_empty() {
                                    out.push_str("<pre><code>");
                                } else {
                                    out.push_str("<pre><code class=\"language-");
                                    escape_html(lang, &mut out);
                                    out.push_str("\">");
                                }
                            }
                            CodeBlockKind::Indented => out.push_str("<pre><code>"),
                        }
                    }
                    Tag::List(Some(start)) => {
                        if start == 1 {
                            out.push_str("<ol>\n");
                        } else {
                            use std::fmt::Write as _;
                            let _ = writeln!(out, "<ol start=\"{start}\">");
                        }
                    }
                    Tag::List(None) => out.push_str("<ul>\n"),
                    Tag::Item => out.push_str("<li>"),
                    Tag::Emphasis => out.push_str("<em>"),
                    Tag::Strong => out.push_str("<strong>"),
                    Tag::Strikethrough => out.push_str("<del>"),
                    Tag::Link {
                        dest_url, title, ..
                    } => {
                        in_link_depth += 1;
                        out.push_str("<a href=\"");
                        escape_href(&dest_url, &mut out);
                        out.push('"');
                        if !title.is_empty() {
                            out.push_str(" title=\"");
                            escape_html(&title, &mut out);
                            out.push('"');
                        }
                        out.push('>');
                    }
                    Tag::Image {
                        dest_url, title, ..
                    } => {
                        in_image_depth += 1;
                        if in_image_depth == 1 {
                            image_alt.clear();
                            image_dest.clear();
                            image_title.clear();
                            image_dest.push_str(&dest_url);
                            image_title.push_str(&title);
                        }
                    }
                    Tag::Table(aligns) => {
                        table_alignments = aligns;
                        in_table_body = false;
                        out.push_str("<table>\n");
                    }
                    Tag::TableHead => {
                        in_table_head = true;
                        cell_index = 0;
                        out.push_str("<thead>\n<tr>\n");
                    }
                    Tag::TableRow => {
                        if !in_table_head && !in_table_body {
                            in_table_body = true;
                            out.push_str("<tbody>\n");
                        }
                        cell_index = 0;
                        out.push_str("<tr>\n");
                    }
                    Tag::TableCell => {
                        let cell_tag = if in_table_head { "th" } else { "td" };
                        out.push('<');
                        out.push_str(cell_tag);
                        if let Some(align) = table_alignments.get(cell_index) {
                            match align {
                                Alignment::Left => out.push_str(" align=\"left\""),
                                Alignment::Center => out.push_str(" align=\"center\""),
                                Alignment::Right => out.push_str(" align=\"right\""),
                                Alignment::None => {}
                            }
                        }
                        out.push('>');
                        cell_index += 1;
                    }
                    _ => {}
                }
            }
            Event::End(tag_end) => {
                let was_within = depth <= MAX_NESTING_DEPTH;
                depth = depth.saturating_sub(1);
                if !was_within {
                    continue;
                }
                if in_image_depth > 0 {
                    if matches!(tag_end, TagEnd::Image) {
                        in_image_depth = in_image_depth.saturating_sub(1);
                        if in_image_depth == 0 {
                            out.push_str("<img src=\"");
                            escape_href(&image_dest, &mut out);
                            out.push_str("\" alt=\"");
                            escape_html(&image_alt, &mut out);
                            out.push('"');
                            if !image_title.is_empty() {
                                out.push_str(" title=\"");
                                escape_html(&image_title, &mut out);
                                out.push('"');
                            }
                            out.push('>');
                        }
                    }
                    continue;
                }
                match tag_end {
                    TagEnd::Paragraph => out.push_str("</p>\n"),
                    TagEnd::Heading(level) => {
                        let n = heading_num(level);
                        out.push_str("</h");
                        out.push((b'0' + n) as char);
                        out.push_str(">\n");
                    }
                    TagEnd::BlockQuote(_) => out.push_str("</blockquote>\n"),
                    TagEnd::CodeBlock => {
                        in_code_block = false;
                        out.push_str("</code></pre>\n");
                    }
                    TagEnd::List(ordered) => {
                        out.push_str(if ordered { "</ol>\n" } else { "</ul>\n" });
                    }
                    TagEnd::Item => out.push_str("</li>\n"),
                    TagEnd::Emphasis => out.push_str("</em>"),
                    TagEnd::Strong => out.push_str("</strong>"),
                    TagEnd::Strikethrough => out.push_str("</del>"),
                    TagEnd::Link => {
                        in_link_depth = in_link_depth.saturating_sub(1);
                        out.push_str("</a>");
                    }
                    TagEnd::Image => {}
                    TagEnd::Table => {
                        if in_table_body {
                            out.push_str("</tbody>\n");
                            in_table_body = false;
                        }
                        out.push_str("</table>\n");
                        table_alignments.clear();
                    }
                    TagEnd::TableHead => {
                        in_table_head = false;
                        out.push_str("</tr>\n</thead>\n");
                    }
                    TagEnd::TableRow => out.push_str("</tr>\n"),
                    TagEnd::TableCell => {
                        out.push_str(if in_table_head { "</th>\n" } else { "</td>\n" });
                    }
                    _ => {}
                }
            }
            Event::Text(_) => {}
            Event::Code(code) => {
                if in_image_depth > 0 {
                    image_alt.push_str(&code);
                } else {
                    out.push_str("<code>");
                    escape_html(&code, &mut out);
                    out.push_str("</code>");
                }
            }
            Event::Html(html) | Event::InlineHtml(html) => {
                if in_image_depth == 0 {
                    out.push_str(&html);
                }
            }
            Event::SoftBreak => {
                if in_image_depth > 0 {
                    image_alt.push(' ');
                } else if opts.breaks && opts.gfm {
                    out.push_str("<br>");
                } else {
                    out.push('\n');
                }
            }
            Event::HardBreak => {
                if in_image_depth > 0 {
                    image_alt.push(' ');
                } else {
                    out.push_str("<br>");
                }
            }
            Event::Rule => out.push_str("<hr>\n"),
            Event::TaskListMarker(checked) => {
                if checked {
                    out.push_str("<input checked=\"\" disabled=\"\" type=\"checkbox\"> ");
                } else {
                    out.push_str("<input disabled=\"\" type=\"checkbox\"> ");
                }
            }
            _ => {}
        }
    }
    if !text_buf.is_empty() {
        emit_text(&text_buf, gfm_autolink, in_link_depth > 0, &mut out);
    }
    out
}

/// True inline-only Markdown rendering matching `marked.parseInline(src, opts)`.
/// Prevents block-level syntax (`#`, `>`, `-`, blank-line paragraphs, tables, fences) from firing.
pub fn parse_inline_html(input: &str, opts: &MarkedOptions) -> String {
    if input.is_empty() {
        return String::new();
    }
    // Prefix each line with Private-Use sentinel U+E000 so CommonMark never opens a block construct
    // (headings, blockquotes, lists, fences, hrs, tables, or paragraph breaks), then strip sentinel.
    const SENTINEL: char = '\u{E000}';
    let mut guarded = String::with_capacity(input.len() + 16);
    for (idx, line) in input.split('\n').enumerate() {
        if idx > 0 {
            guarded.push('\n');
        }
        guarded.push(SENTINEL);
        guarded.push_str(line);
    }
    let full = parse_html(&guarded, opts);
    let inner = full
        .strip_prefix("<p>")
        .and_then(|s| s.strip_suffix("</p>\n"))
        .unwrap_or_else(|| full.trim_end_matches('\n'));
    inner.replace(SENTINEL, "")
}

/// Parallel multi-core Rayon batch HTML parsing in a single FFI crossing!
pub fn parse_batch_html(inputs: &[String], opts: &MarkedOptions) -> Vec<String> {
    inputs.par_iter().map(|s| parse_html(s, opts)).collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct MarkedToken {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub depth: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ordered: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tokens: Vec<MarkedToken>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<MarkedToken>,
}

impl MarkedToken {
    fn new(kind: &str) -> Self {
        Self {
            kind: kind.to_string(),
            raw: None,
            text: None,
            depth: None,
            lang: None,
            ordered: None,
            start: None,
            href: None,
            title: None,
            checked: None,
            align: None,
            header: None,
            tokens: Vec::new(),
            items: Vec::new(),
        }
    }
}

fn push_text_with_autolinks(parent: &mut MarkedToken, text: &str, gfm_autolink: bool) {
    if let Some(ref mut t) = parent.text {
        t.push_str(text);
    }
    if !gfm_autolink || (!text.contains("http://") && !text.contains("https://")) {
        if let Some(last) = parent.tokens.last_mut() {
            if last.kind == "text" {
                if let Some(ref mut t) = last.text {
                    t.push_str(text);
                }
                if let Some(ref mut r) = last.raw {
                    r.push_str(text);
                }
                return;
            }
        }
        let mut tok = MarkedToken::new("text");
        tok.raw = Some(text.to_string());
        tok.text = Some(text.to_string());
        parent.tokens.push(tok);
        return;
    }

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut plain_start = 0usize;

    let flush_plain = |parent: &mut MarkedToken, slice: &str| {
        if slice.is_empty() {
            return;
        }
        if let Some(last) = parent.tokens.last_mut() {
            if last.kind == "text" {
                if let Some(ref mut t) = last.text {
                    t.push_str(slice);
                }
                if let Some(ref mut r) = last.raw {
                    r.push_str(slice);
                }
                return;
            }
        }
        let mut tok = MarkedToken::new("text");
        tok.raw = Some(slice.to_string());
        tok.text = Some(slice.to_string());
        parent.tokens.push(tok);
    };

    while i < len {
        let scheme_len = if text[i..].starts_with("https://") {
            8
        } else if text[i..].starts_with("http://") {
            7
        } else {
            0
        };
        if scheme_len > 0 {
            let at_boundary = i == 0
                || !text[..i]
                    .chars()
                    .next_back()
                    .is_some_and(char::is_alphanumeric);
            if at_boundary {
                let mut end = i;
                while end < len {
                    let b = bytes[end];
                    if b <= 0x20 || matches!(b, b'<' | b'>' | b'"' | b'\'') {
                        break;
                    }
                    end += 1;
                }
                let mut opens = 0usize;
                let mut closes = 0usize;
                for &b in &bytes[i..end] {
                    if b == b'(' {
                        opens += 1;
                    } else if b == b')' {
                        closes += 1;
                    }
                }
                while end > i {
                    let last = bytes[end - 1];
                    if matches!(last, b'.' | b',' | b';' | b':' | b'!' | b'?') {
                        end -= 1;
                    } else if last == b')' && closes > opens {
                        end -= 1;
                        closes -= 1;
                    } else {
                        break;
                    }
                }
                if end - i > scheme_len {
                    flush_plain(parent, &text[plain_start..i]);
                    let url = &text[i..end];
                    let mut link = MarkedToken::new("link");
                    link.href = Some(url.to_string());
                    let mut inner = MarkedToken::new("text");
                    inner.raw = Some(url.to_string());
                    inner.text = Some(url.to_string());
                    link.tokens.push(inner);
                    parent.tokens.push(link);
                    i = end;
                    plain_start = end;
                    continue;
                }
            }
        }
        let ch = text[i..].chars().next().unwrap();
        i += ch.len_utf8();
    }
    flush_plain(parent, &text[plain_start..]);
}

/// Lex Markdown into a `marked.lexer`-compatible JSON token array (depth-capped, O(n)).
pub fn lex_to_json(input: &str, opts: &MarkedOptions) -> Result<String, String> {
    if input.is_empty() {
        return Ok("[]".to_string());
    }
    let clamped = clamp_pathological_nesting(input);
    let parser = Parser::new_ext(&clamped, opts.cmark_options());
    let gfm_autolink = opts.gfm && !opts.pedantic;
    let mut stack: Vec<MarkedToken> = vec![MarkedToken::new("__root__")];
    let mut depth: usize = 0;
    let mut in_table_head = false;
    let mut table_alignments: Vec<Alignment> = Vec::new();
    let mut cell_index: usize = 0;
    let mut in_link_or_img: usize = 0;

    for event in parser {
        match event {
            Event::Start(tag) => {
                depth += 1;
                if depth > MAX_NESTING_DEPTH {
                    continue;
                }
                let mut tok = match tag {
                    Tag::Paragraph => MarkedToken::new("paragraph"),
                    Tag::Heading { level, .. } => {
                        let mut t = MarkedToken::new("heading");
                        t.depth = Some(heading_num(level));
                        t
                    }
                    Tag::BlockQuote(_) => MarkedToken::new("blockquote"),
                    Tag::CodeBlock(kind) => {
                        let mut t = MarkedToken::new("code");
                        t.text = Some(String::new());
                        if let CodeBlockKind::Fenced(l) = kind {
                            let lang = l.split_whitespace().next().unwrap_or("");
                            if !lang.is_empty() {
                                t.lang = Some(lang.to_string());
                            }
                        }
                        t
                    }
                    Tag::List(start) => {
                        let mut t = MarkedToken::new("list");
                        t.ordered = Some(start.is_some());
                        if let Some(s) = start {
                            t.start = Some(s);
                        }
                        t
                    }
                    Tag::Item => MarkedToken::new("list_item"),
                    Tag::Emphasis => MarkedToken::new("em"),
                    Tag::Strong => MarkedToken::new("strong"),
                    Tag::Strikethrough => MarkedToken::new("del"),
                    Tag::Link {
                        dest_url, title, ..
                    } => {
                        in_link_or_img += 1;
                        let mut t = MarkedToken::new("link");
                        t.href = Some(dest_url.to_string());
                        if !title.is_empty() {
                            t.title = Some(title.to_string());
                        }
                        t
                    }
                    Tag::Image {
                        dest_url, title, ..
                    } => {
                        in_link_or_img += 1;
                        let mut t = MarkedToken::new("image");
                        t.href = Some(dest_url.to_string());
                        if !title.is_empty() {
                            t.title = Some(title.to_string());
                        }
                        t
                    }
                    Tag::Table(aligns) => {
                        table_alignments = aligns;
                        MarkedToken::new("table")
                    }
                    Tag::TableHead => {
                        in_table_head = true;
                        cell_index = 0;
                        MarkedToken::new("table_head")
                    }
                    Tag::TableRow => {
                        cell_index = 0;
                        MarkedToken::new("table_row")
                    }
                    Tag::TableCell => {
                        let mut t = MarkedToken::new("table_cell");
                        t.header = Some(in_table_head);
                        if let Some(align) = table_alignments.get(cell_index) {
                            t.align = match align {
                                Alignment::Left => Some("left".to_string()),
                                Alignment::Center => Some("center".to_string()),
                                Alignment::Right => Some("right".to_string()),
                                Alignment::None => None,
                            };
                        }
                        cell_index += 1;
                        t
                    }
                    _ => MarkedToken::new("block"),
                };
                if tok.kind == "paragraph" || tok.kind == "heading" {
                    tok.text = Some(String::new());
                }
                stack.push(tok);
            }
            Event::End(tag_end) => {
                let was_within = depth <= MAX_NESTING_DEPTH;
                depth = depth.saturating_sub(1);
                if was_within {
                    if matches!(tag_end, TagEnd::Link | TagEnd::Image) {
                        in_link_or_img = in_link_or_img.saturating_sub(1);
                    } else if matches!(tag_end, TagEnd::TableHead) {
                        in_table_head = false;
                    } else if matches!(tag_end, TagEnd::Table) {
                        table_alignments.clear();
                    }
                }
                if was_within && stack.len() > 1 {
                    let completed = stack.pop().unwrap();
                    if let Some(parent) = stack.last_mut() {
                        if parent.kind == "list" && completed.kind == "list_item" {
                            parent.items.push(completed);
                        } else {
                            parent.tokens.push(completed);
                        }
                    }
                }
            }
            Event::Text(text) => {
                if let Some(parent) = stack.last_mut() {
                    if parent.kind == "code" {
                        if let Some(ref mut t) = parent.text {
                            t.push_str(&text);
                        }
                    } else {
                        push_text_with_autolinks(
                            parent,
                            &text,
                            gfm_autolink && in_link_or_img == 0,
                        );
                    }
                }
            }
            Event::Code(code) => {
                if let Some(parent) = stack.last_mut() {
                    let mut tok = MarkedToken::new("codespan");
                    tok.text = Some(code.to_string());
                    tok.raw = Some(format!("`{code}`"));
                    parent.tokens.push(tok);
                }
            }
            Event::Html(html) | Event::InlineHtml(html) => {
                if let Some(parent) = stack.last_mut() {
                    let mut tok = MarkedToken::new("html");
                    tok.raw = Some(html.to_string());
                    tok.text = Some(html.to_string());
                    parent.tokens.push(tok);
                }
            }
            Event::Rule => {
                if let Some(parent) = stack.last_mut() {
                    let mut tok = MarkedToken::new("hr");
                    tok.raw = Some("---".to_string());
                    parent.tokens.push(tok);
                }
            }
            Event::SoftBreak => {
                if let Some(parent) = stack.last_mut() {
                    if opts.breaks && opts.gfm {
                        parent.tokens.push(MarkedToken::new("br"));
                    } else {
                        push_text_with_autolinks(parent, "\n", false);
                    }
                }
            }
            Event::HardBreak => {
                if let Some(parent) = stack.last_mut() {
                    parent.tokens.push(MarkedToken::new("br"));
                }
            }
            Event::TaskListMarker(checked) => {
                if let Some(parent) = stack.last_mut() {
                    if parent.kind == "list_item" {
                        parent.checked = Some(checked);
                    }
                }
            }
            _ => {}
        }
    }

    while stack.len() > 1 {
        let completed = stack.pop().unwrap();
        if let Some(parent) = stack.last_mut() {
            parent.tokens.push(completed);
        }
    }
    let root = stack.pop().unwrap();
    serde_json::to_string(&root.tokens).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commonmark_gfm_and_cve_2026_41680_safe() {
        let opts = MarkedOptions::default();
        assert_eq!(
            parse_html("# Hello\n\n**bold** and ~~del~~", &opts),
            "<h1>Hello</h1>\n<p><strong>bold</strong> and <del>del</del></p>\n"
        );
        assert_eq!(
            parse_inline_html("**bold** and `code`", &opts),
            "<strong>bold</strong> and <code>code</code>"
        );

        // CVE-2026-41680: deep nesting must not OOM or stack overflow
        let deep = "> ".repeat(5_000) + "leaf";
        let out = parse_html(&deep, &opts);
        assert!(out.contains("leaf"));
    }
}
