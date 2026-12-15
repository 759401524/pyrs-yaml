use super::comment::opens_quoted_node;
use crate::ast::Chomping;
use alloc::string::{String, ToString};

/// 反转义双引号 YAML 字符串中的转义序列。
///
/// 支持的转义序列：`\n`, `\r`, `\t`, `\\`, `\"`, `\/`, `\0`, `\a`, `\b`,
/// `\f`, `\e`, `\ `（空格），行续接（`\` + 换行），`\uXXXX`（Unicode），`\UXXXXXXXX`（Unicode），`\xXX`（十六进制）。
///
/// # Arguments
/// * `s` - 包含转义序列的字符串（不含外层双引号）。
///
/// # Returns
/// 反转义后的字符串。
///
/// # Examples
/// ```rust
/// use pyrs_yaml_core::parser::yaml::scalar::unescape_double_quoted;
/// assert_eq!(unescape_double_quoted(r#"hello\nworld"#), "hello\nworld");
/// assert_eq!(unescape_double_quoted(r"\u0041"), "A");
/// ```
pub fn unescape_double_quoted(s: &str) -> String {
    // Every transformation below keys off a backslash; with none present the
    // output equals the input, so skip the per-char state machine entirely
    // (common case: quoted scalars without escapes).
    if !s.contains('\\') {
        return s.to_string();
    }
    let mut result = String::with_capacity(s.len());
    let mut chars = s.chars();

    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => result.push('\n'),
                Some('r') => result.push('\r'),
                Some('t') => result.push('\t'),
                Some('\\') => result.push('\\'),
                Some('"') => result.push('"'),
                Some('/') => result.push('/'),
                Some('0') => result.push('\0'),
                Some('a') => result.push('\x07'),
                Some('b') => result.push('\x08'),
                Some('f') => result.push('\x0C'),
                Some('e') => result.push('\x1B'),
                Some(' ') => result.push(' '),
                Some('\n') => {
                    // Escaped line break folding (YAML 1.2 §5.7): the break and the
                    // *s-space* that follows it disappear. `char::is_whitespace` is
                    // Unicode-wide and would also delete a leading NBSP, which is
                    // content — the value would come back shorter than it was.
                    while let Some(&next) = chars.clone().peekable().peek() {
                        if pyrs_schema::is_yaml_blank(next) {
                            chars.next();
                        } else {
                            break;
                        }
                    }
                }
                Some('u') => {
                    let hex: String = chars.by_ref().take(4).collect();
                    result.push_str(&unescape_unicode_hex(&hex, 4));
                }
                Some('U') => {
                    let hex: String = chars.by_ref().take(8).collect();
                    result.push_str(&unescape_unicode_hex(&hex, 8));
                }
                Some('x') => {
                    let hex: String = chars.by_ref().take(2).collect();
                    result.push_str(&unescape_hex_escape(&hex));
                }
                Some(other) => {
                    result.push('\\');
                    result.push(other);
                }
                None => result.push('\\'),
            }
        } else {
            result.push(c);
        }
    }

    result
}

/// Decode a hex string as a Unicode code point and return the character.
fn unescape_unicode_hex(hex: &str, expected_len: usize) -> String {
    if hex.len() != expected_len {
        return String::new();
    }
    match u32::from_str_radix(hex, 16) {
        Ok(code_point) => char::from_u32(code_point).map_or(String::new(), |c| c.to_string()),
        Err(_) => String::new(),
    }
}

/// Decode a two-character hex escape and return the character.
fn unescape_hex_escape(hex: &str) -> String {
    if hex.len() != 2 {
        return String::new();
    }
    match u8::from_str_radix(hex, 16) {
        Ok(byte) => (byte as char).to_string(),
        Err(_) => String::new(),
    }
}

/// 块标量头的探测结果：`|`/`>` 后可以带 chomping（`-`/`+`）与显式缩进
/// 指示器（`1`-`9`），两者可任意组合（如 `|-2`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BlockHeader {
    /// Chomping 指示符。
    pub chomping: Chomping,
    /// 显式缩进指示器（`|2` 中的 `2`）；`None` 表示源码未显式给出。
    pub indent: Option<u8>,
}

/// 解析紧跟块标量 sigil（`|`/`>`）之后的字节，判定它是否是一个合法的块头部，
/// 并从中取出 chomping 与缩进指示符。
///
/// 合法块头部的文法：sigil 后至多一个 `1`-`9` 数字与一个 `-`/`+`（顺序不限），
/// 其后只能再接空白或一个 `# 注释`，直至行末。任一不合规的字符都会让它被否定
/// （例如普通/带引号键里内嵌的 `|1:`，其 `1` 后面紧跟 `:` 便不合格）。
/// `from` 是 sigil 之后第一个字节，`line_end` 是该头部行的结束偏移（不含换行）。
fn parse_block_header_tail(bytes: &[u8], from: usize, line_end: usize) -> Option<BlockHeader> {
    let mut chomping = Chomping::Clip;
    let mut indent: Option<u8> = None;
    let mut tail = from;
    while tail < line_end {
        match bytes[tail] {
            b'1'..=b'9' if indent.is_none() => {
                indent = Some(bytes[tail] - b'0');
                tail += 1;
            }
            b'-' if matches!(chomping, Chomping::Clip) => {
                chomping = Chomping::Strip;
                tail += 1;
            }
            b'+' if matches!(chomping, Chomping::Clip) => {
                chomping = Chomping::Keep;
                tail += 1;
            }
            b' ' | b'\t' => tail += 1,
            // A `#` begins a trailing comment; everything after it is ignored,
            // so the sigil is a valid header.
            b'#' => return Some(BlockHeader { chomping, indent }),
            // Any other byte means this sigil is not a block header.
            _ => return None,
        }
    }
    Some(BlockHeader { chomping, indent })
}

/// 依据块标量**内容首字节**在源码中的位置，定位并解析它的头部（`|`/`>`），
/// 返回 chomping 与显式缩进指示符。
///
/// `content_start` 是 granit 报告给该块标量 span 的**内容首字节**偏移——块标量的
/// span 落在内容上而非头部行，头部 `|`/`>` 恒在内容之前的那一物理行。本函数**按
/// 字节**回退到头部所在物理行，再取该行上第一个尾部符合块头部文法的 `|`/`>`。
///
/// 相比早先“按解析器行号向上逐行扫描”的做法，这里有三个由构造保证的性质：
/// - **对 `\r` 免疫**：granit 只把 `\n` 计为换行，源码 `\r` 会把头部行与内容行折进
///   同一逻辑行，基于行号的向上扫描会落到错误的行、在 emit/重读之间翻转 `|N`↔`|`
///   （libFuzzer `yaml_roundtrip` crash-bdf3f15f）。按字节读取源码真实布局则不受影响。
/// - **绝不触碰内容行**：只看内容之前的那一行，内容行里出现的 `|`/`>` 不会被误判为
///   头部（同一 crash 家族的另一形态）。
/// - **尾部文法而非位置启发式**：带引号或普通键里内嵌的 `|`（如 `k:yam  |1: |2` 键内
///   的 `|1`，其后紧跟 `:`）因尾部不合规而被否定，唯一能延伸到行末（或注释）的合法
///   sigil 才是真头部（libFuzzer `yaml_roundtrip` crash-cad17b2b）。头部至多一个尾部
///   合法的 sigil，故“第一个”即“唯一一个”，注释里内嵌的 `|` 也不会被误取。
///
/// 时间复杂度为 O(头部行宽)，不再随块标量所在深度做二次方的 `lines().nth()` 扫描。
///
/// # Arguments
/// * `yaml` - 原始 YAML 文本。
/// * `content_start` - 块标量**内容首字节**的字节偏移。
///
/// # Returns
/// 探测到的块标量头；未找到合法 `|`/`>` 头部时返回默认值（`Clip` + 无缩进指示器）。
///
/// # Examples
/// ```rust
/// use pyrs_yaml_core::parser::yaml::scalar::detect_block_header;
/// // "yaml: |2\n  x\n"：内容首字节 `x` 位于偏移 10。
/// let h = detect_block_header("yaml: |2\n  x\n", 10);
/// assert_eq!(h.indent, Some(2));
/// ```
pub fn detect_block_header(yaml: &str, content_start: usize) -> BlockHeader {
    let bytes = yaml.as_bytes();
    let content_start = content_start.min(bytes.len());

    // Back up over the first content line's leading indentation, then over any
    // (entirely blank) lines above it, to the last non-blank byte before the
    // content — which is the end of the header line.
    let mut end = content_start;
    while end > 0 && matches!(bytes[end - 1], b' ' | b'\t') {
        end -= 1;
    }
    while end > 0 && matches!(bytes[end - 1], b'\n' | b'\r') {
        end -= 1;
        while end > 0 && matches!(bytes[end - 1], b' ' | b'\t' | b'\n' | b'\r') {
            end -= 1;
        }
    }

    // A block scalar with **no content line** is given a span that starts on the header's own
    // sigil, so the backup above walks past the `: ` between the key and the sigil and stops on the
    // key — with no sigil in the scanned range, `strip: >-` reads as Clip and the round trip drops
    // the author's indicator (measured: granit reports 7..11 for `"strip: >-\n\n"`, starting at the
    // `>`; `"keep: |+\n\n"` and `"b: |2\n\n"` lose `+` and the indent the same way). So when the
    // span starts on a sigil and that sigil is not the first byte of its own line, this *is* the
    // header line: scan its indicators up to the line's end. A content line that merely begins with
    // `|` or `>` is preceded by a line break, which the guard below leaves to the normal path.
    if matches!(bytes.get(content_start), Some(b'|') | Some(b'>')) {
        let mut prior = content_start;
        while prior > 0 && matches!(bytes[prior - 1], b' ' | b'\t') {
            prior -= 1;
        }
        if prior == 0 || !matches!(bytes[prior - 1], b'\n' | b'\r') {
            let mut line_end = content_start + 1;
            while line_end < bytes.len() && !matches!(bytes[line_end], b'\n' | b'\r') {
                line_end += 1;
            }
            if let Some(header) = parse_block_header_tail(bytes, content_start + 1, line_end) {
                return header;
            }
        }
    }

    // Start of the header's physical line: just after the preceding line break
    // (granit's `\n`-only rule aside, we split on either break for byte truth).
    let line_start = (0..end)
        .rev()
        .find(|&k| bytes[k] == b'\n' || bytes[k] == b'\r')
        .map_or(0, |k| k + 1);

    // `|` (0x7C) and `>` (0x3E) are ASCII and never occur inside a multi-byte
    // UTF-8 sequence, so a byte scan locates every candidate sigil safely.
    // A header's sigil is a token of its own: it starts its line or follows a blank, and it is
    // never inside a quoted scalar. The position guard alone is not enough — a quoted key such as
    // `"0 >+#"` puts its `>` after a blank and gives it a validating tail (`+#` reads as Keep plus
    // a comment), so the `>` shadowed the real `|` on the next line and the emission gained a `+`
    // the source never wrote (GitHub issue #800, `? 0 >+#: |`). Track the quote the line is in and
    // skip every byte inside it. A quote opens a region only where a node can begin, per
    // `opens_quoted_node`: an apostrophe inside a plain key (`don't: |+`) is that key's own text.
    // A backslash escapes the next byte in a double-quoted scalar, and a doubled single quote is
    // one escaped quote inside a single-quoted scalar.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Quote {
        None,
        Single,
        Double,
    }
    let mut quote = Quote::None;
    let mut idx = line_start;
    while idx < end {
        let byte = bytes[idx];
        match quote {
            Quote::Double => {
                if byte == b'\\' {
                    idx += 1;
                } else if byte == b'"' {
                    quote = Quote::None;
                }
                idx += 1;
                continue;
            }
            Quote::Single => {
                if byte == b'\'' {
                    if bytes.get(idx + 1) == Some(&b'\'') {
                        idx += 2;
                        continue;
                    }
                    quote = Quote::None;
                }
                idx += 1;
                continue;
            }
            Quote::None => {}
        }
        // A quote opens a quoted region only when it actually closes on this header line.
        // `opens_quoted_node` decides where a scalar *could* begin, which is not the same as one
        // beginning here: a `'` after `? ` looks like an explicit-key indicator, but when the line
        // already holds a plain scalar (`< ? ': |+`) the `?` and the apostrophe are that scalar's
        // own text. An unmatched quote used to open a region that swallowed the real `|+` on the
        // same line, so the emission lost its chomping indicator on the next round (issue #852,
        // libFuzzer `yaml_roundtrip` crash-354b3046; the sibling of issue #810 bug B, where the
        // `?` follows a non-blank and `opens_quoted_node`'s run check already refuses it).
        // A quoted key always closes before the sigil, so this guard cannot hide a real one.
        if matches!(byte, b'"' | b'\'') && opens_quoted_node(bytes, line_start, idx) && {
            let mut j = idx + 1;
            let mut closed = false;
            while j < end {
                if byte == b'\'' {
                    if bytes[j] == b'\'' {
                        // A doubled quote is escaped content, not the close.
                        if bytes.get(j + 1) == Some(&b'\'') {
                            j += 2;
                            continue;
                        }
                        closed = true;
                        break;
                    }
                } else if bytes[j] == b'\\' {
                    // A backslash escapes the next byte inside a double-quoted scalar.
                    j += 2;
                    continue;
                } else if bytes[j] == b'"' {
                    closed = true;
                    break;
                }
                j += 1;
            }
            closed
        } {
            quote = if byte == b'"' {
                Quote::Double
            } else {
                Quote::Single
            };
            idx += 1;
            continue;
        }
        // A `#` at the line start or after a blank opens a comment: every byte
        // after it (including a `|`/`>`) is comment text, not a header. Stop the
        // scan so a comment like `# >` above an empty block scalar is not read as
        // the header — its empty tail would validate as Clip and shadow the real
        // `>+` on the next line, which the content-start fallback below recovers
        // (libFuzzer `yaml_roundtrip` crash-4886e2a5 / crash-ea1fdf7a).
        if byte == b'#' && (idx == line_start || matches!(bytes[idx - 1], b' ' | b'\t')) {
            break;
        }
        // The other shadowing shape is an anchor's name: `&>#` has the `>` flush against
        // `&`, so the position guard still rejects it (libFuzzer `yaml_roundtrip`
        // crash-6d0caaa2 / crash-3411a423). Both guards answer one question: is this a sigil
        // token, or a byte embedded in a key, an anchor or a comment?
        if idx != line_start && !matches!(bytes[idx - 1], b' ' | b'\t') {
            idx += 1;
            continue;
        }
        if byte == b'|' || byte == b'>' {
            // The first sigil whose tail reaches the line end (or a comment) as
            // a valid header is the block header — at most one can qualify.
            if let Some(header) = parse_block_header_tail(bytes, idx + 1, end) {
                return header;
            }
        }
        idx += 1;
    }

    // Nothing above the content held a sigil, so the backup stopped on some other line. That is a
    // content-less block scalar whose own line *is* the header, which is what a note in front of it
    // produces: measured on `" #Irrr\n>+4\r#"`, the backup ended on `# Irrr`, no sigil was found
    // there, and the default answered Clip - so the author's `+` survived one emission and not the
    // next, while the same document without the note (`">+4\r#"`) settled. Tried only after the scan
    // above, this leaves a content line that merely begins with a sigil (`"a: |\n  > x"`) on the
    // normal path, because there the header was found on the line before it and already returned.
    if matches!(bytes.get(content_start), Some(b'|') | Some(b'>')) {
        let mut prior = content_start;
        while prior > 0 && matches!(bytes[prior - 1], b' ' | b'\t') {
            prior -= 1;
        }
        if prior == 0 || matches!(bytes[prior - 1], b'\n' | b'\r') {
            let mut line_end = content_start + 1;
            while line_end < bytes.len() && !matches!(bytes[line_end], b'\n' | b'\r') {
                line_end += 1;
            }
            if let Some(header) = parse_block_header_tail(bytes, content_start + 1, line_end) {
                return header;
            }
        }
    }

    // An empty block scalar *inside an explicit key body* gets a span whose start is the `:` that
    // closes the key, one physical line below its header (measured: granit reports 13..13 for
    // `?\n  0?,': |+\n:\n  ~\n`, where the `|+` sits at 10). Neither content-start fallback above
    // fires because byte 13 is `:`. The guard here is deliberately narrow: the span's line must
    // consist only of the explicit-key value marker (indent + `:` + break), and the line above it
    // must end in a valid sigil header. A content line beginning with `|`, a quoted key holding a
    // sigil, and an anchor's `&>` all fail one of those two tests and keep the old default.
    // Cheap gate first: the measured shape starts on `:`, so every other call — including every
    // block scalar with a content line, which already returned from the main scan — leaves this
    // fallback without a single back-scan. That keeps the recovery free on the hot parse path.
    if bytes.get(content_start) != Some(&b':') {
        return BlockHeader::default();
    }
    let span_line_start = (0..content_start)
        .rev()
        .find(|&k| bytes[k] == b'\n' || bytes[k] == b'\r')
        .map_or(0, |k| k + 1);
    let span_line_end = (span_line_start..bytes.len())
        .find(|&k| bytes[k] == b'\n' || bytes[k] == b'\r')
        .unwrap_or(bytes.len());
    let span_line = &bytes[span_line_start..span_line_end];
    let leading = span_line
        .iter()
        .position(|b| !matches!(b, b' ' | b'\t'))
        .unwrap_or(span_line.len());
    let is_explicit_key_close =
        span_line.get(leading) == Some(&b':') && leading + 1 == span_line.len();
    if is_explicit_key_close && span_line_start > 0 {
        let mut prior_end = span_line_start - 1;
        while prior_end > 0 && matches!(bytes[prior_end - 1], b' ' | b'\t') {
            prior_end -= 1;
        }
        let prior_start = (0..prior_end)
            .rev()
            .find(|&k| bytes[k] == b'\n' || bytes[k] == b'\r')
            .map_or(0, |k| k + 1);
        let line = &bytes[prior_start..prior_end];
        // The tail grammar is the guard, not position guessing: a sigil inside a quoted key or
        // an anchor is followed by the quote/colon/name that closes it, so `parse_block_header_tail`
        // refuses it. Only a sigil whose tail reaches this line's end can be the header — the same
        // answer the main scan reaches, without a second quote tracker (GitHub issue #800).
        // Try every sigil, not just the first: an explicit key may itself contain a `|` before
        // the real `|+` at the end of the line (`? 0|,': |+` from issue #814). The first sigil's
        // tail is rejected by the grammar, the trailing header's is not — exactly the same
        // first-legal-tail rule the main scan applies above.
        for k in line
            .iter()
            .enumerate()
            .filter_map(|(i, b)| matches!(b, b'|' | b'>').then_some(i))
        {
            let sigil = prior_start + k;
            if let Some(header) = parse_block_header_tail(bytes, sigil + 1, prior_end) {
                return header;
            }
        }
    }

    BlockHeader::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unescape_newlines() {
        assert_eq!(unescape_double_quoted(r#"hello\nworld"#), "hello\nworld");
    }

    #[test]
    fn test_unescape_tabs() {
        assert_eq!(unescape_double_quoted(r"hello\tworld"), "hello\tworld");
    }

    #[test]
    fn test_unescape_unicode() {
        assert_eq!(unescape_double_quoted(r"\u0041"), "A");
    }

    #[test]
    fn test_unescape_hex() {
        assert_eq!(unescape_double_quoted(r"\x41"), "A");
    }

    #[test]
    fn test_unescape_backslash() {
        assert_eq!(unescape_double_quoted(r"hello\\world"), r"hello\world");
    }

    #[test]
    fn test_unescape_double_quote() {
        assert_eq!(unescape_double_quoted(r#"hello\"world"#), r#"hello"world"#);
    }

    #[test]
    fn test_unescape_line_continuation() {
        assert_eq!(unescape_double_quoted("hello\\\n  world"), "helloworld");
        // An NBSP after the folded break is content, not separation.
        assert_eq!(
            unescape_double_quoted("hello\\\n\u{a0}world"),
            "hello\u{a0}world"
        );
    }

    /// A block scalar whose body has no line of text is spanned on the header's own sigil, and the
    /// backup that locates the header walked past the `: ` into the key — so the sigil was never in
    /// the scanned range and every spelling read as Clip. The indicators are what this function
    /// exists to recover, and `effective_chomping`'s comment already claims the AST keeps whatever
    /// the source wrote; before this test that claim was false for exactly these inputs.
    #[test]
    fn a_header_with_no_content_line_still_reports_its_indicators() {
        for (src, want) in [
            ("a: |-\n\n", Chomping::Strip),
            ("a: >-\n\n", Chomping::Strip),
            ("a: |+\n\n", Chomping::Keep),
            ("a: >+\n\n", Chomping::Keep),
            ("a: |2\n\n", Chomping::Clip),
            ("-\n  a: |-\n\n", Chomping::Strip),
        ] {
            let sigil = src.find(['|', '>']).expect("the source has a sigil");
            assert_eq!(detect_block_header(src, sigil).chomping, want, "{src:?}");
        }
        // The indentation indicator rides on the same scan.
        assert_eq!(detect_block_header("a: |2\n\n", 3).indent, Some(2));
        assert_eq!(detect_block_header("a: |-2\n\n", 3).indent, Some(2));
    }

    /// A content line that merely begins with a sigil is not the header: its span starts a physical
    /// line of its own, so the scan must keep walking back to the real header rather than read the
    /// content's first byte as a sigil.
    #[test]
    fn a_content_line_beginning_with_a_sigil_is_not_the_header() {
        let src = "a: |+\n |\n";
        let content = src.rfind('|').expect("a second sigil, in the content");
        assert_eq!(detect_block_header(src, content).chomping, Chomping::Keep);
        let src = "a: |-\n  >x\n";
        let content = src.rfind('>').expect("a sigil-shaped content byte");
        assert_eq!(detect_block_header(src, content).chomping, Chomping::Strip);
    }

    /// The reader-level claim the two tests above support: the node the parse builds carries it.
    #[test]
    fn an_empty_block_scalar_node_keeps_the_chomping_it_was_written_with() {
        use crate::ast::CustomNode;
        use crate::parser::parse;
        use crate::parser::yaml::Schema;
        for (src, want) in [
            ("a: |-\n\n", Chomping::Strip),
            ("a: >+\n\n", Chomping::Keep),
        ] {
            let node = parse(src, Schema::Core).expect("valid");
            let pairs = match &node {
                CustomNode::Mapping { pairs, .. } => pairs,
                other => panic!("expected a mapping, got {other:?}"),
            };
            let (_, value) = pairs.iter().next().expect("one pair");
            match value {
                CustomNode::Scalar { chomping, .. } => assert_eq!(chomping, &want, "{src:?}"),
                other => panic!("expected a scalar value, got {other:?}"),
            }
        }
    }

    /// An empty block scalar inside an explicit (complex) key is reported by the reader with a
    /// span whose start lands on the `:` that closes the key body, not on the `|`/`>` header —
    /// measured 10..13 for the emitted `?\n  0?,': |+\n:\n  ~\n`. Both content-start fallbacks
    /// above only fire when the byte at `content_start` is itself a sigil, so this shape read back
    /// as Clip, and the next emission spelled `|`: one byte lost per round. GitHub issue #812,
    /// libFuzzer `yaml_roundtrip` crash-5f393a17eae637d8101e6b2076b66538d81d850c.
    #[test]
    fn an_empty_block_scalar_behind_an_explicit_key_keeps_its_indicator_across_rounds() {
        use crate::ast::CustomNode;
        use crate::parser::parse;
        use crate::parser::yaml::Schema;
        use crate::serializer::to_yaml;

        // The 10-byte minimised input, and the writer's own first emission. Both must settle.
        for src in ["? 0?,': |+", "?\n  0?,': |+\n:\n  ~\n"] {
            let node = parse(src, Schema::Core).unwrap_or_else(|e| panic!("{src:?}: {e}"));
            let one = to_yaml(&node);
            let again = parse(&one, Schema::Core)
                .unwrap_or_else(|e| panic!("emitted document refused: {e}\n---\n{one:?}"));
            assert_eq!(
                to_yaml(&again),
                one,
                "second round must not drop the chomping: {one:?}"
            );
        }

        // Reader level: the header lives on the line above span start, and is recovered.
        let src = "?\n  0?,': |+\n:\n  ~\n";
        let node = parse(src, Schema::Core).expect("valid");
        let CustomNode::Mapping { pairs, .. } = &node else {
            panic!("expected a mapping, got {node:?}");
        };
        let (key, _) = pairs.iter().next().expect("one pair");
        let CustomNode::Mapping { pairs: inner, .. } = key else {
            panic!("expected a mapping key, got {key:?}");
        };
        let (_, value) = inner.iter().next().expect("one inner pair");
        match value {
            CustomNode::Scalar { chomping, .. } => {
                assert_eq!(chomping, &Chomping::Keep, "lost the `+` on re-read")
            }
            other => panic!("expected a scalar value, got {other:?}"),
        }
    }

    /// Issue #814: a key that itself contains a `|` before the real `|+` header. The fallback
    /// used to take the first sigil on the line, hand `,': |+` to the tail grammar, get `None`
    /// and fall back to Clip — so `|+` was lost on every round, all eight writer shapes.
    #[test]
    fn an_explicit_key_with_an_embedded_sigil_keeps_the_empty_body_header() {
        use crate::parser::parse;
        use crate::parser::yaml::Schema;
        use crate::serializer::to_yaml;

        // The three issue-#814 shapes, reduced to the inline explicit key that distinguishes
        // them: each key carries a `|` before the real `|+` header. The writer turns these into
        // a multi-line explicit key, where the reader's fallback must still find the trailing
        // `|+` rather than the `|` embedded in the key.
        for src in [
            "? 0|,': |+",             // embedded `|` directly after `0`
            "? 0|,,': |+",            // embedded `|` with more commas
            "? 0?,,,,,,, 0|,,,': |+", // embedded `|` later in a longer key
        ] {
            let node = parse(src, Schema::Core).unwrap_or_else(|e| panic!("{src:?}: {e}"));
            let one = to_yaml(&node);
            let again = parse(&one, Schema::Core)
                .unwrap_or_else(|e| panic!("emitted document refused: {e}\n---\n{one:?}"));
            assert_eq!(
                to_yaml(&again),
                one,
                "second round must not drop the chomping: {one:?}"
            );
        }
    }

    #[test]
    fn detect_block_header_literal_clip() {
        let s = "key: |\n  content";
        assert_eq!(
            detect_block_header(s, s.find("content").unwrap()).chomping,
            Chomping::Clip
        );
    }

    #[test]
    fn detect_block_header_strip() {
        let s = "key: |-\n  content";
        assert_eq!(
            detect_block_header(s, s.find("content").unwrap()).chomping,
            Chomping::Strip
        );
    }

    #[test]
    fn detect_block_header_keep() {
        let s = "key: |+\n  content";
        assert_eq!(
            detect_block_header(s, s.find("content").unwrap()).chomping,
            Chomping::Keep
        );
    }

    #[test]
    fn detect_block_header_folded_strip() {
        let s = "key: >-\n  content";
        assert_eq!(
            detect_block_header(s, s.find("content").unwrap()).chomping,
            Chomping::Strip
        );
    }

    #[test]
    fn detect_block_header_explicit_indent() {
        let s = "yaml: |2\n  x\n";
        assert_eq!(detect_block_header(s, s.find('x').unwrap()).indent, Some(2));
    }

    #[test]
    fn detect_block_header_indent_and_chomping() {
        let s = "k: |3-\n  v\n";
        let h = detect_block_header(s, s.find('v').unwrap());
        assert_eq!(h.indent, Some(3));
        assert_eq!(h.chomping, Chomping::Strip);
    }

    #[test]
    fn detect_block_header_skips_embedded_sigil_in_key() {
        // crash-cad17b2b shape: plain key `k:yam  |1`, real header `|2`. The
        // embedded `|1` fails the tail grammar (a `:` follows), the header wins.
        let s = "k:yam  |1: |2\r  x|&y";
        let h = detect_block_header(s, s.find('x').unwrap());
        assert_eq!(h.indent, Some(2));
        assert_eq!(h.chomping, Chomping::Clip);
    }

    #[test]
    fn detect_block_header_ignores_content_line_sigil() {
        // crash-bdf3f15f shape: header `|2` above a content line holding `|`.
        // Byte anchoring never scans the content line, so the `|` in `x|y` is
        // not mistaken for the header.
        let s = "k: |2\n  x|y\n";
        assert_eq!(detect_block_header(s, s.find('x').unwrap()).indent, Some(2));
    }

    #[test]
    fn detect_block_header_trailing_comment_not_confused() {
        // The `|2` sits in a comment; the real header is the first `|` (Clip,
        // no indent). Scanning stops at the first sigil with a valid tail.
        let s = "key: | # a |2\n  content";
        let h = detect_block_header(s, s.find("content").unwrap());
        assert_eq!(h.indent, None);
        assert_eq!(h.chomping, Chomping::Clip);
    }

    #[test]
    fn detect_block_header_quoted_key_pipe() {
        // crash-cad17b2b test shape: `|1` inside a double-quoted key, the real
        // header is the trailing `|` (Clip, no indent).
        let s = "\"k:yam  |1\": |\n  x";
        let h = detect_block_header(s, s.find('x').unwrap());
        assert_eq!(h.indent, None);
        assert_eq!(h.chomping, Chomping::Clip);
    }

    #[test]
    fn detect_block_header_sigil_inside_key_text_is_not_the_header() {
        // crash-6d0caaa2 test shape: the `>` inside the quoted key has a
        // validating tail (`+#` reads as Keep plus a comment), so before the
        // position guard it shadowed the real `|` and the emission gained a `+`.
        let s = "?\n  \"h>+#\": |\n:\n  ~\n";
        // granit spans this empty body on the `:` of the next line (offset 14).
        let h = detect_block_header(s, 14);
        assert_eq!(h, BlockHeader::default());

        // crash-3411a423 test shape: the same shadowing through an anchor's
        // name, where the real header is the `>+` after the CR.
        let s = "&>#\r>+\r8";
        let h = detect_block_header(s, s.find('8').unwrap());
        assert_eq!(h.chomping, Chomping::Keep);
    }

    /// GitHub issue #800: the `>` inside `"0 >+#"` follows a blank and has a validating tail
    /// (`+#` reads as Keep plus a comment), so the position guard alone took it for the header and
    /// the real `|` below was never reached. A quote is a token boundary now, so the quoted key's
    /// text is skipped. The single-quoted spelling is the same defect one quote style over.
    #[test]
    fn detect_block_header_skips_a_sigil_inside_a_quoted_key() {
        for (src, content) in [
            ("?\n  \"0 >+#\": |\n:\n  ~\n", 15usize),
            ("?\n  '0 >+#': |\n:\n  ~\n", 15usize),
        ] {
            assert_eq!(
                detect_block_header(src, content),
                BlockHeader::default(),
                "{src:?}"
            );
        }
    }

    /// A quote opens a quoted region only where a node can begin. An apostrophe inside a plain
    /// scalar key is that key's own text, so `|+` after `don't:` is still the real header.
    #[test]
    fn detect_block_header_keeps_an_apostrophe_inside_a_plain_key() {
        let src = "don't: |+\n  x\n";
        assert_eq!(
            detect_block_header(src, src.find('x').unwrap()).chomping,
            Chomping::Keep
        );
    }

    /// Issue #852 / libFuzzer `yaml_roundtrip` crash-354b3046: the same plain-scalar apostrophe
    /// one token over. Issue #810's run check refuses a `?` that follows a non-blank (`0? '`), but
    /// a `? ` after a blank looks like an explicit-key indicator even when the line already holds
    /// a plain key (`< ? '`). The unmatched `'` used to open a region that swallowed `|+`.
    /// Granit spans this empty body on the *next* mapping key (`~` at offset 10), so none of the
    /// content-start fallbacks fire: the main scan alone has to answer Keep.
    #[test]
    fn detect_block_header_keeps_an_apostrophe_after_a_question_marker() {
        let src = "< ? ': |+\n~: ~\n";
        assert_eq!(src.find('~'), Some(10));
        assert_eq!(
            detect_block_header(src, 10),
            BlockHeader {
                chomping: Chomping::Keep,
                indent: None,
            },
            "an unmatched apostrophe must not shadow the block header"
        );
    }

    #[test]
    fn detect_block_header_blank_lines_before_content() {
        let s = "key: |-\n\n\n  content";
        assert_eq!(
            detect_block_header(s, s.find("content").unwrap()).chomping,
            Chomping::Strip
        );
    }

    #[test]
    fn detect_block_header_no_sigil_returns_default() {
        let s = "key: value";
        let h = detect_block_header(s, s.find("value").unwrap());
        assert_eq!(h, BlockHeader::default());
    }

    #[test]
    fn detect_block_header_comment_sigil_above_empty_body() {
        // crash-4886e2a5 / crash-ea1fdf7a: a standalone comment whose text begins
        // with a block sigil (`# >`, `# |`) sits above an empty block scalar. The
        // empty body's span starts on the real header sigil; the backup lands on
        // the comment line, whose `>`/`|` has an empty tail and would validate as
        // Clip — shadowing the real `+`. The comment opens with `#`, so the scan
        // stops and the content-start fallback reads the author's Keep.
        let s = "# >\n>+\n";
        let h = detect_block_header(s, s.rfind('>').unwrap());
        assert_eq!(h.chomping, Chomping::Keep);
        let s = "# |\n|+\n";
        let h = detect_block_header(s, s.rfind('|').unwrap());
        assert_eq!(h.chomping, Chomping::Keep);
        // A bare sigil with no `+` stays Clip — the fix recovers the indicator,
        // it does not invent one.
        let s = "# >\n>\n";
        let h = detect_block_header(s, s.rfind('>').unwrap());
        assert_eq!(h.chomping, Chomping::Clip);
    }
}
