use crate::ast::{Chomping, Comment, CustomNode, NodeMap, NodeMeta, ScalarStyle, Tag};
use crate::error::{DepthError, SerializeError};
use crate::parser::yaml::schema::core_type_is_non_string;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// 块标量头部的两项指示符，作为一组传递，避免在 `write_scalar` 及其下游
/// 逐层加参数。
#[derive(Debug, Clone, Copy)]
struct BlockScalarHeader<'a> {
    /// Chomping 指示符（`|` / `|-` / `|+`）。
    chomping: &'a Chomping,
    /// 显式缩进指示器（`|2` 中的 `2`）；`None` 表示重新探测。
    indent: Option<u8>,
    /// Inline (`# text`) tail comment for the block header line. granit only
    /// reads a block-scalar header comment on the header line itself — a
    /// comment written on the line *after* `|` is absorbed as block content
    /// (libFuzzer `yaml_roundtrip` crash-cfb3fa83), so it rides here and
    /// `write_block_header` places it before the newline.
    comment: Option<&'a str>,
}

/// Where a note line goes when it cannot ride the line it belongs to.
///
/// Two lines can hold one note's line: above the line the note's node starts on, or above the
/// `&a` / `!tag` header line that prefixes it. A reader spans a node from its header, so a note
/// left between a header and its body re-reads as the *header's* leading note and the next
/// emission lifts it - which is why `NoteFirst` is the default and the spelling that settles in one
/// round. `HeaderFirst` keeps the note inside the gap; it is asked for by a caller that wants the
/// anchor line to lead, and it is not a fixed point for a header written on its own line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NotePlacement {
    /// Write the note above the enclosing `&a` / `!tag` header line. The default.
    #[default]
    NoteFirst,
    /// Write the note directly above the note's own line, inside a header's gap.
    HeaderFirst,
}

/// Serialization options
#[derive(Debug, Clone, PartialEq)]
pub struct SerializeOptions {
    pub indent_size: usize,
    pub explicit_start: bool,
    pub explicit_end: bool,
    pub sort_keys: bool,
    pub max_depth: usize,
    pub width: usize,
    pub indent_mapping: usize,
    pub indent_sequence: usize,
    pub indent_offset: usize,
    pub note_placement: NotePlacement,
}

impl Default for SerializeOptions {
    fn default() -> Self {
        Self {
            indent_size: 2,
            explicit_start: false,
            explicit_end: false,
            sort_keys: false,
            max_depth: 1000,
            width: 80,
            indent_mapping: 2,
            indent_sequence: 2,
            indent_offset: 0,
            note_placement: NotePlacement::default(),
        }
    }
}

/// Serialize a CustomNode AST back to YAML string
///
/// ```
/// use pyrs_yaml_core::ast::CustomNode;
/// use pyrs_yaml_core::serializer::to_yaml;
/// use pyrs_yaml_core::ast::NodeMap;
/// let mut pairs = NodeMap::default();
/// pairs.insert(CustomNode::plain_scalar("a"), CustomNode::plain_scalar("1"));
/// let node = CustomNode::Mapping {
///     pairs,
///     flow_style: false,
///     meta: Default::default(),
/// };
/// let output = to_yaml(&node);
/// assert_eq!(output, "a: 1\n");
/// ```
pub fn to_yaml(node: &CustomNode) -> String {
    to_yaml_with_options(node, &SerializeOptions::default()).expect("serialization failed")
}

/// Serialize with custom options
///
/// ```
/// use pyrs_yaml_core::ast::CustomNode;
/// use pyrs_yaml_core::serializer::{to_yaml_with_options, SerializeOptions};
/// use pyrs_yaml_core::ast::NodeMap;
/// let mut pairs = NodeMap::default();
/// pairs.insert(CustomNode::plain_scalar("a"), CustomNode::plain_scalar("1"));
/// let node = CustomNode::Mapping {
///     pairs,
///     flow_style: false,
///     meta: Default::default(),
/// };
/// let opts = SerializeOptions {
///     indent_size: 4,
///     explicit_start: true,
///     explicit_end: false,
///     sort_keys: false,
///     ..Default::default()
/// };
/// let output = to_yaml_with_options(&node, &opts).unwrap();
/// assert!(output.starts_with("---\n"));
/// ```
pub fn to_yaml_with_options(
    node: &CustomNode,
    options: &SerializeOptions,
) -> Result<String, SerializeError> {
    let mut serializer = Serializer::new(options);
    if options.explicit_start {
        serializer.output.push_str("---\n");
    }
    serializer.serialize_node_internal(
        node,
        options.indent_offset,
        options.indent_offset,
        false,
        0,
    )?;
    if options.explicit_end {
        serializer.output.push_str("...\n");
    }
    Ok(serializer.output)
}

/// The writer entry a cold caller inside this crate uses for one node.
///
/// `key_position_text` in the parser is its only caller, and it runs once per mapping
/// that holds at least two container keys. Sharing the public entry's call site is the
/// obvious shape and a measured one: a second `to_yaml` caller drawn from the parser made
/// LLVM outline `to_yaml_with_options`, and the six `serialize_*` scenarios each read
/// +74,000 counted instructions (+2.35% on `serialize_small`) with identical emitted
/// bytes. Building the serializer here keeps the public writer's call graph exactly as
/// the Ir floors priced it; the body mirrors the default-options path line for line.
#[doc(hidden)]
#[inline(never)]
pub fn to_yaml_default_outlined(node: &CustomNode) -> Option<String> {
    let options = SerializeOptions::default();
    let mut serializer = Serializer::new(&options);
    serializer
        .serialize_node_internal(node, options.indent_offset, options.indent_offset, false, 0)
        .ok()?;
    Some(serializer.output)
}

struct Serializer {
    output: String,
    indent_size: usize,
    sort_keys: bool,
    /// Memoized indent strings by width (avoids `repeat()` on every call)
    /// Indent step per block-mapping nesting level
    indent_mapping: usize,
    /// Indent step per block-sequence nesting level
    indent_sequence: usize,
    /// Maximum recursion depth before serialization fails
    max_depth: usize,
    /// Line width for wrapping (0 = no wrapping)
    width: usize,
    /// True while the line just finished can still take a trailing note.
    ///
    /// A YAML line has exactly one trailing slot, so a note may be appended to a
    /// line only when nothing has claimed it and the line is a value line rather
    /// than a note line, a block-scalar body line, or a wrapped continuation.
    /// Set where the line is written - the text alone cannot tell a block body
    /// line from a nested mapping line - and consulted only by the writer that
    /// needs the slot (a container's own inline note).
    trailing_note_slot_open: bool,
    /// Offset just after a tag that was written with no scalar text after it — the
    /// end of a "pending" line. A note line written next is reported by the reader as
    /// that value's leading note, so the note's owner would silently change and the
    /// document needs a second round to settle (libFuzzer `yaml_roundtrip`
    /// crash-c5b367d3, 22 bytes). `close_pending_tag_line` inserts the value's own null
    /// text at this offset before such a line is written, which keeps both the owner and
    /// the one-round fixed point. `None` unless the last-written scalar was tag-only.
    pending_tag_insert_at: Option<usize>,
    /// Offset of the first line of the pair or item being written right now.
    ///
    /// A container's own note sometimes has to go above the block rather than on its last
    /// line (see `note_line_above_last_pair`), and "above" means the start of the entry
    /// that ended the block — which only the writer of that entry knows.
    pair_line_start: usize,
    /// Offset of the line break that ended the block header written for the entry in
    /// progress, or `None` while no block header is on the go.
    ///
    /// Below a `|`/`>` header every line is content, so a note appended at the tail of
    /// such a value re-reads as bytes of the string, not as a comment. The header line
    /// is the only slot in that entry a reader reports a comment from, and only the
    /// block writer knows where it ended.
    block_header_break: Option<usize>,
    /// Line start of the outermost `&a` / `!tag` header whose gap the value being written starts,
    /// for the first line of that gap only. A headed container hands it to its first item, and a
    /// nested first item extends the chain, so a container note that cannot be spelled above its
    /// own header is written above the outermost one - where the reader's hoist of a first item's
    /// leading note lands on the next emission (libFuzzer `edit_yaml` crash-2d978c7b). The gap
    /// travels as an argument through the item writers and this slot is only the hand-off into
    /// the recursion, so it is written on a headed chain and taken by the container it starts.
    enclosing_header_start: Option<usize>,
    /// `NotePlacement::NoteFirst`, taken from the options: whether a note line that would land
    /// inside a header's gap is lifted above that header.
    note_first: bool,
    /// Whether the line just finished is an alias value's. An alias carries no metadata, so a
    /// note left in its trailing slot is re-read onto the pair's *key*, whose writer lifts it
    /// above the enclosing header; a container note riding that slot inline therefore costs a
    /// round (libFuzzer `edit_yaml` crash-35c8809a). Set by the alias writer, cleared by the pair
    /// and item writers before their value, so it names the last value the block wrote.
    tail_slot_is_alias: bool,
    /// Count of note lines the next node's prologue would repeat: `write_sequence_item`
    /// writes a simple item's stack above its dash and sets this to the lines the child
    /// would otherwise emit, so the child's prologue stays the parent's function.
    suppress_leading_notes: usize,
}

/// Chomping actually written for a block scalar: the claim is honored wherever a header can spell it.
///
/// The three indicators say how much of the body's line-break tail survives a read - `|-` none, `|`
/// exactly one, `|+` all of them. Two claims have no header at all: `Clip` and `Keep` each hand back at
/// least one trailing break, so claimed for a value that ends in none they would *invent a byte*. Those are
/// the claims this rule corrects, to `Strip`. `Strip` is never corrected in the other direction, even when
/// the value ends in a break: `-` exists, and asking for it is exactly the edit a caller means -
/// `set_chomping("strip")` on a clipped value is a request that the next read drop that break, and deriving
/// `|` back would overrule a header the user just set.
///
/// The `Clip` promotions stay as they were, and they are the same kind of case: a value ending in blank
/// lines cannot round-trip as Clip at any position, because granit's Clip read strips every trailing line
/// that ends with a newline, so `+` is the only header that re-reads to the same value (libFuzzer
/// `yaml_roundtrip` crash-c18cb1fd).
///
/// Measured through the property tier's mismatch taxonomy: honoring `Clip` for a value without a trailing
/// break wrote `|\n  abc\n`, which reads back as `abc\n` - 255 of 4000 drawn trees, each one a value of
/// length N read as length N+1. The pinned block fixtures all carried a trailing `\n` in their values, which
/// is how the rule went untested.
///
/// `no_content_line` is the caller's already-computed `first_text_line.is_empty()`: the
/// body holds no line with text in it, so it is either empty or made of nothing but
/// line breaks. Both spellings lose the indentation indicator on re-read — measured,
/// `>+8\n\n` comes back as `Folded`/`Keep`/`block_indent: None` — but the chomping is
/// kept, and for an all-break body that is load-bearing: the value consists of breaks
/// alone, so a re-read `Clip` would strip them (`">+8\r\r#" -> ">+8\n\n" -> ">\n\n" ->
/// ""`). Sharing one computation of that flag between `effective_chomping` and the
/// indicator branch is a gate requirement, not micro-optimisation: a standalone scan
/// measured `+0.65%` on `serialize_block_scalars` (deterministic, three runs identical)
/// which, with the ~1.45% WSL-to-runner drift the 2% tolerance was calibrated on,
/// landed at `+2.11%` and failed the committed instruction-count gate for duplicating
/// work both writers already do.
///
/// An **empty** body writes its declared chomping back verbatim, and the scalar
/// terminator is skipped so the header is the whole emission. With no body line, every
/// indicator re-reads the header as `""`, so the AST's claim is the faithful spelling.
/// Forcing `Clip` here made nodes that differ only in `chomping` spell identically, and
/// map equality reads that field: a container key `|+1` beside `|` was accepted by the
/// reader and emitted as two identical `? …: |` keys its own reader refuses (libFuzzer
/// `yaml_roundtrip` crash-469125e3).
pub(crate) fn effective_chomping(
    value: &str,
    chomping: &Chomping,
    no_content_line: bool,
) -> Chomping {
    if value.is_empty() {
        return *chomping;
    }
    if matches!(chomping, Chomping::Clip) && (no_content_line || value.ends_with("\n\n")) {
        return Chomping::Keep;
    }
    if matches!(chomping, Chomping::Clip | Chomping::Keep) && !value.ends_with('\n') {
        return Chomping::Strip;
    }
    *chomping
}

/// Whether a node can be serialized inline on the same line as a mapping
/// key's colon (compact sequence item form): scalars, nulls, aliases, and
/// flow-style containers all end with a newline of their own.
///
/// An empty container counts as inlineable whatever flag it carries, because there is no block form
/// for it to take: `write_container_node` always spells it `[]` / `{}` on the key's line, so a
/// `flow_style: false` left by an edit that emptied the last of its items was vetoing a compactness
/// the emission does not have. The reader answers `[]` with `flow_style: true`, so the first round
/// broke the fixed point and the second moved the mapping up under the dash (libFuzzer `edit_yaml`
/// crash-a58caa38).
fn inlineable_value(v: &CustomNode) -> bool {
    match v {
        CustomNode::Scalar { .. } | CustomNode::Null { .. } | CustomNode::Alias { .. } => true,
        container => !is_block_container(container),
    }
}

/// Shared shape parameters for the mapping/sequence container skeleton
/// consumed by [`Serializer::write_container_node`].
#[derive(Clone, Copy)]
struct ContainerSkeleton<'a> {
    empty: bool,
    meta: &'a NodeMeta,
    flow_style: bool,
    indent_width: usize,
    in_value_context: bool,
    open: char,
    close: char,
    /// A stack of leading notes belonging to the container's first entry, lifted
    /// above the anchor/tag header line this skeleton writes — see
    /// [`first_entry_note`].
    preamble_note: Option<&'a [Comment]>,
}

/// Whether a written line already holds a comment marker.
///
/// A `#` opens a comment only outside quoted scalars and only when preceded by
/// the start of the line or whitespace; everywhere else it is ordinary text
/// (`"+#"`, `!-#`). Walking the line with quote state is what separates the two,
/// and the escape rules differ per quote style: `''` inside single quotes, a
/// backslash inside double quotes.
pub(crate) fn line_has_comment_marker(line: &[u8]) -> bool {
    let (mut single, mut double, mut after_space) = (false, false, true);
    let mut i = 0;
    while i < line.len() {
        let b = line[i];
        if single {
            if b == b'\'' {
                if line.get(i + 1) == Some(&b'\'') {
                    // `''` is an escaped quote, so it does not close the scalar.
                    i += 2;
                    continue;
                }
                single = false;
            }
        } else if double {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                double = false;
            }
        } else {
            match b {
                b'\'' => single = true,
                b'"' => double = true,
                b'#' if after_space => return true,
                _ => {}
            }
        }
        after_space = b == b' ' || b == b'\t';
        i += 1;
    }
    false
}

/// Whether a block mapping can be emitted in the compact `- key: value`
/// sequence-item form: it really is spelled block, no anchor and no tag, non-empty, all keys
/// simple scalars and all values inlineable. Mirrors the guard used by `write_sequence_item`;
/// shared so the splice layer and the serializer can never drift.
///
/// "Really spelled block" is [`is_block_container`], not the `flow_style` flag: a mapping whose
/// members veto the braces takes this form too, which is what puts its key's note stack above the
/// dash instead of on the dash line the flag would have opened for it.
///
/// A note the item itself carries does not disqualify it. The dash line's own break is
/// what the reader reports the note from, so `- a: 1  # n` and `# n` above the dash both
/// re-read as this item's note, while `- ` + a block starting on the next line re-reads as
/// the *pair's* - and the next emission then takes the compact form, so the text moved
/// (libFuzzer `edit_yaml` crash-61474da6: `- \n  a: 1  # n` then `- a: 1  # n`).
pub fn is_compact_item(node: &CustomNode) -> bool {
    matches!(
        node,
        CustomNode::Mapping {
            pairs,
            meta,
            ..
        } if is_block_container(node)
            && meta.anchor().is_none()
            && meta.tag().is_none()
            && meta.comment().is_none_or(|c| !c.standalone)
            && !pairs.is_empty()
            && pairs.iter().all(|(k, v)| {
                // An alias key cannot share the dash line either: the compact path
                // writes keys through `write_scalar_for_key`, whose catch-all spells
                // any non-scalar `null`, so `*x` became a second null key that folded
                // with a real one on re-read and dropped a pair. The block-body form
                // routes it through `write_mapping_pair`, which emits `? *x` — the
                // only spelling the reader accepts (libFuzzer `yaml_roundtrip`
                // crash-cd7fab01).
                !key_needs_explicit_marker(k, false)
                    // A standalone note cannot share the `- key:` line: it
                    // would emit `# …` mid-line and strand the value. An empty
                    // container is the exception `write_mapping_pair` already
                    // makes: it inlines `{}` and demotes the note to the
                    // pair-line tail, so the note lands where the next read
                    // reports it and the dash line stands (libFuzzer
                    // `edit_yaml` crash-ad42b9cc).
                    && (v.leading_comment().is_none() || Serializer::is_empty_container(v))
                    // The dash line cannot hold a key whose simple spelling leaves the
                    // reader's 1024-character window either. Such a key takes the
                    // `?`-marker form in `write_mapping_pair`, which is the block body
                    // this guard routes it to.
                    && inlineable_value(v)
            })
    )
}

/// The reader's simple-key window: a key written inline must reach its `:` within 1024
/// characters of the key's own first character. libyaml refuses once
/// `simple_key->mark.index + 1024 < parser->mark.index`, and granit and PyYAML agree —
/// measured on this tree, quoted key content of 1022 characters reads back while 1023
/// does not, plain keys of 1024 characters read back while 1025 do not, and 1024 CJK
/// characters are still inside the window, so the count is characters, not bytes.
/// Indentation and the `- ` dash sit outside it; a key's anchor, tag and quotes do not.
/// The `?`-marker form is not windowed at all (5000 characters measured).
///
/// Public because the direct writer (`safe_dump`'s no-AST route) has no node style to
/// measure and instead counts the characters it just emitted against this same window.
pub const SIMPLE_KEY_WINDOW: usize = 1024;

/// The byte length at which a scalar key can no longer be inside the window by
/// construction. The widest escape the writer emits is six characters (`\u{XXXX}`, or nine
/// for `\U` on a four-byte character, which is 2.25 per byte), so 170 bytes spell at most
/// 1022 characters under any style. Only a longer scalar, or one carrying an anchor or a
/// tag, can put its colon outside the window.
const SIMPLE_KEY_PREFIX_BYTES: usize = SIMPLE_KEY_WINDOW / 6;

/// Whether this key must leave the simple form because its spelling leaves the reader's
/// window. The spelled-width question is asked only when the cheap prefix says it can
/// matter: this runs once per key on the writer's hot path, so a short scalar that carries
/// no properties answers from two fields.
#[inline]
fn key_needs_window_marker(key: &CustomNode, flow: bool) -> bool {
    let may_cross = match key {
        CustomNode::Scalar { value, meta, .. } => {
            value.len() > SIMPLE_KEY_PREFIX_BYTES || meta.has_properties()
        }
        CustomNode::Null { meta, .. } => meta.has_properties(),
        _ => false,
    };
    may_cross && key_crosses_simple_window(key, flow)
}

/// Whether this key's simple spelling would leave the colon outside the reader's window,
/// so the `?`-marker form has to carry it. Complex keys answer `false`: they already take
/// that marker, whose body is not windowed.
fn key_crosses_simple_window(key: &CustomNode, flow: bool) -> bool {
    let (meta, body) = match key {
        CustomNode::Scalar {
            value, style, meta, ..
        } => (meta, scalar_key_body_width(value, style, flow)),
        CustomNode::Null { meta, .. } => (meta, 4),
        _ => return false,
    };
    let mut width = body;
    if let Some(name) = meta.anchor() {
        width += name.chars().count() + 2; // `&name `
    }
    if let Some(tag) = meta.tag() {
        width += Serializer::yaml_tag_text(tag).chars().count() + 1; // `tag `
    }
    width > SIMPLE_KEY_WINDOW
}

/// The one question behind the `?`-marker form: a collection or alias key has no
/// simple spelling at all, and a scalar/null key leaves the reader's simple-key
/// window once its anchor, tag or width pushes the colon past it. `write_mapping_pair`
/// dispatches on this; `is_compact_item` must refuse exactly the same keys, or the
/// compact path would spell a key the pair writer would have marked. The width half
/// stays behind [`key_needs_window_marker`]'s cheap prefix so the common short key
/// still answers from two fields.
#[inline]
fn key_needs_explicit_marker(key: &CustomNode, flow: bool) -> bool {
    matches!(
        key,
        CustomNode::Mapping { .. } | CustomNode::Sequence { .. } | CustomNode::Alias { .. }
    ) || key_needs_window_marker(key, flow)
}

/// The spelled width, in characters, of a scalar used as a simple key.
///
/// A plain token spells one character per character, and the widest escape a
/// double-quoted character takes is ten characters (`\U{:08x}`), so a value of at most
/// 102 bytes cannot reach the window under any style. That is the hot path — where the
/// answer is "no" — and a byte-length test answers it without walking the text.
fn scalar_key_body_width(value: &str, style: &ScalarStyle, flow: bool) -> usize {
    if value.len() <= SIMPLE_KEY_WINDOW / 10 {
        return value.len();
    }
    match style {
        ScalarStyle::Plain => {
            // The style on the node is not the style on the page: this is exactly
            // `write_scalar_for_key`'s plain arm, which quotes a key that cannot be
            // plain at all. Counting the plain spelling of a key the writer renders
            // double-quoted is how a 602-character key (600 backslashes and a tab)
            // was measured at 602 and emitted at 1209 — the `yaml_roundtrip` inputs
            // of 2026-11-14 are that shape, and the reader refused the result.
            if value.is_empty() {
                2 // `""`
            } else if flow && flow_plain_unsafe(value) {
                double_quoted_width(value)
            } else if needs_double_quoted(value) {
                if value.contains('\\') && single_quoted_holds(value) {
                    value.chars().count() + 2 + value.matches('\'').count()
                } else {
                    double_quoted_width(value)
                }
            } else {
                value.chars().count()
            }
        }
        ScalarStyle::SingleQuoted if single_quoted_holds(value) => {
            value.chars().count() + 2 + value.matches('\'').count()
        }
        _ => double_quoted_width(value),
    }
}

/// Whether [`Serializer::write_scalar`]'s single-quote arm can represent the text at all.
fn single_quoted_holds(value: &str) -> bool {
    !value.contains('\n')
        && !value.chars().any(char::is_control)
        && !value.chars().any(is_yaml_noncharacter)
}

/// Character width of [`write_double_quoted_scalar`]'s output, without building it.
fn double_quoted_width(value: &str) -> usize {
    let mut width = 2;
    for c in value.chars() {
        width += match c {
            '\\' | '"' | '\n' | '\r' | '\t' | '\0' | '\x08' | '\x0C' | '\x1B' | '/' => 2,
            c if c.is_control() || is_yaml_noncharacter(c) || c == '\u{FEFF}' => {
                if (c as u32) > 0xFFFF { 10 } else { 6 }
            }
            _ => 1,
        };
    }
    width
}

/// Serialize a single block-mapping pair via [`Serializer::write_mapping_pair`],
/// producing exactly the bytes a splice regeneration splices in.
pub fn pair_to_string(
    key: &CustomNode,
    value: &CustomNode,
    indent_width: usize,
    depth: usize,
) -> Result<String, SerializeError> {
    let mut s = Serializer::new(&SerializeOptions::default());
    s.write_mapping_pair(key, value, indent_width, depth)?;
    Ok(s.output)
}

/// Serialize a single block-sequence item via [`Serializer::write_sequence_item`].
pub fn item_to_string(
    item: &CustomNode,
    indent_width: usize,
    depth: usize,
) -> Result<String, SerializeError> {
    let mut s = Serializer::new(&SerializeOptions::default());
    s.write_sequence_item(item, indent_width, depth, None)?;
    Ok(s.output)
}

/// Initial capacity for the document buffer; the argument and its measurements live on the
/// JSON writer's `OUT_CAPACITY`. This writer's half of it, in counted instructions on the same
/// host: `serialize_medium` 32,648,421 → 27,457,876 (−15.9%), `serialize_block` 14,518,712 →
/// 10,899,301 (−24.9%), `serialize_note_flow` 64,411,669 → 59,227,943 (−8.1%).
const OUT_CAPACITY: usize = 512;

impl Serializer {
    fn new(options: &SerializeOptions) -> Self {
        Self {
            output: String::with_capacity(OUT_CAPACITY),
            indent_size: options.indent_size,
            sort_keys: options.sort_keys,
            indent_mapping: options.indent_mapping,
            indent_sequence: options.indent_sequence,
            max_depth: options.max_depth,
            width: options.width,
            trailing_note_slot_open: false,
            pending_tag_insert_at: None,
            pair_line_start: 0,
            block_header_break: None,
            enclosing_header_start: None,
            note_first: matches!(options.note_placement, NotePlacement::NoteFirst),
            tail_slot_is_alias: false,
            suppress_leading_notes: 0,
        }
    }

    /// Append `width` spaces.
    ///
    /// This was a `Vec<String>` cache: a length test, a `resize` the first time a depth appeared, a
    /// `" ".repeat` that allocated one string per distinct width, and a borrow of the entry. The
    /// whole job is a slice of a run of spaces, and a document indented past the end of the table
    /// is not what this function is measured on.
    fn write_indent(&mut self, width: usize) {
        const SPACES: &str = "                                                                ";
        if width <= SPACES.len() {
            self.output.push_str(&SPACES[..width]);
        } else {
            self.output.extend(core::iter::repeat_n(' ', width));
        }
    }

    /// 写入锚点（`&name`）和标签（`!!type`）前缀。
    fn write_anchor_tag(&mut self, meta: &pyrs_ast::ast::NodeMeta) {
        let (anchor, tag) = (meta.anchor(), meta.tag());
        if anchor.is_none() && tag.is_none() {
            return;
        }
        if let Some(anchor_name) = anchor {
            // Emit the bare `&name ` token. Under the granit-aligned scanner
            // (`scan_anchor_name` = maximal `is_anchor_char` run) any name the
            // AST can hold re-scans to itself after the trailing space, so no
            // quoting is needed — the old quoted-emit branch was compensating
            // for the scanner's invented value-indicator-colon stripping.
            self.output.push('&');
            self.output.push_str(anchor_name);
            self.output.push(' ');
        }
        if let Some(t) = tag {
            self.output.push_str(&Self::yaml_tag_text(t));
            self.output.push(' ');
        }
    }

    /// Render a tag for YAML emission, percent-encoding characters that are not
    /// valid tag URI characters.
    ///
    /// granit hands the reader the *decoded* suffix, so the source tag `!y5%7c`
    /// arrives as the suffix `y5|`. Emitting that decoded text is not merely
    /// cosmetic: `|` is not a permitted tag character, so our own reader then
    /// rejects the output ("while scanning a tag, did not find expected
    /// whitespace or line break") and the round trip is not idempotent (libFuzzer
    /// `yaml_roundtrip` crash-b91536ce, 7 bytes `!y5%7c `). Re-encoding on write
    /// restores a readable spelling, and the encoding is deterministic
    /// so the second round emits the same bytes.
    ///
    /// The safe set depends on the *form* being emitted, because the reader uses
    /// two different predicates; see [`Self::TAG_SHORTHAND_SAFE`] and
    /// [`Self::TAG_VERBATIM_SAFE`].
    fn yaml_tag_text(tag: &Tag) -> String {
        // granit spells the bare `!` tag as an empty handle with `!` as its
        // suffix. Encoding that sentinel would yield `%21` — no leading `!`, so
        // not a tag token at all — hence it keeps its own spelling.
        if tag.suffix == "!" && tag.handle.is_empty() {
            return String::from("!");
        }
        // A verbatim `!<uri>` is scanned with `is_uri_char`, which tolerates flow
        // indicators inside the URI, so they are re-emitted as they were read:
        // `!<tag:yaml.org,2002:str>` must not degrade to a percent-spelled URI.
        if tag.handle.is_empty() {
            return format!(
                "!<{}>",
                Self::encode_tag_uri(&tag.suffix, Self::TAG_VERBATIM_SAFE)
            );
        }
        if tag.suffix.is_empty() && tag.handle == "!" {
            return String::from("!");
        }
        let suffix = Self::encode_tag_uri(&tag.suffix, Self::TAG_SHORTHAND_SAFE);
        format!("{}{suffix}", tag.handle)
    }

    /// The characters granit's shorthand suffix scan accepts: `is_tag_char` is
    /// `is_uri_char && !is_flow && c != '!'`. `,`, `[`, `]` and `!` *end* the scan,
    /// and at flow level 0 the scanner then requires a blank, a line break or EOF,
    /// so spelling them literally makes our own output unparseable
    /// (`InvalidTagTerminator`). That is reachable without a hand-built AST: the
    /// escape `!a%2cb` decodes to a suffix carrying a literal `,`, which the writer
    /// used to emit raw (libFuzzer `yaml_roundtrip` crash-e92ce66f, 43 bytes
    /// `!5yrrrrrrrrrrrrrrrrrr'rrrrrrrrrrrrrrrrr%2c `; the same root cause as
    /// crash-a1516147 `!5%2cy7 `). `%` is absent because it introduces an escape,
    /// `>`/`{`/`}` because they are not URI characters at all.
    ///
    /// Stored as a 128-entry membership table rather than a byte string: the scan
    /// is per byte of every tag on every serialize, and a table lookup beats a
    /// linear `slice::contains` (and folds the alphanumeric test into the same one
    /// lookup).
    const TAG_SHORTHAND_SAFE: &'static [bool; 128] = &safe_table(b"#$&'()*+/:;=?@-._~");

    /// The characters a verbatim `!<uri>` accepts: granit's `is_uri_char` — the
    /// shorthand set plus the flow indicators and `!`, all of which are legal
    /// inside `<...>` and decode to themselves.
    const TAG_VERBATIM_SAFE: &'static [bool; 128] = &safe_table(b"!#$&'()*+,;=:@/?[]-._~");

    /// Percent-encode everything outside `safe`, the character set the reader
    /// accepts for this tag form. `%` is always encoded, so a suffix carrying a
    /// literal percent re-reads as the same text instead of starting a fresh
    /// escape.
    fn encode_tag_uri(s: &str, safe: &[bool; 128]) -> String {
        if s.bytes().all(|b| lookup(safe, b)) {
            return s.to_string();
        }
        let mut out = String::with_capacity(s.len() + 8);
        for b in s.bytes() {
            if lookup(safe, b) {
                out.push(b as char);
            } else {
                // Spelled out rather than `format!("%{b:02x}")`: that allocated a
                // fresh String for *every* escaped byte, and tag suffixes are the
                // one place where escapes are the common case, not the exception.
                out.push('%');
                out.push(ASCII_HEX[(b >> 4) as usize]);
                out.push(ASCII_HEX[(b & 0x0f) as usize]);
            }
        }
        out
    }

    /// An empty container: a `Mapping`/`Sequence` with no entries/items,
    /// regardless of flow style (a block-style empty collection is serialized
    /// by its flow token `{}`/`[]`). Such a node cannot host a standalone
    /// comment on its own line in value position — YAML would interpret the
    /// bare `{}`/`[]` as a node needing a key or item — so standalone comments
    /// on empty containers are demoted to inline.
    fn is_empty_container(node: &CustomNode) -> bool {
        match node {
            CustomNode::Mapping { pairs, .. } => pairs.is_empty(),
            CustomNode::Sequence { items, .. } => items.is_empty(),
            _ => false,
        }
    }

    /// 写入一个空集合的行内注释（`  # text`）。
    ///
    /// Standalone notes on an empty container demote to inline (a bare
    /// `{}` / `[]` on its own line is invalid YAML), so a note's home is that
    /// single slot here. PR #117 keeps the semantics identical across both
    /// conventions: `standalone_slot()` normalises so a TOML-origin node's
    /// leading note lands on the same line as its `{}`.
    fn output_empty_node_comment(&mut self, meta: &NodeMeta) {
        if let Some(c) = empty_slot_notes(meta).0
            && note_is_writable(c)
        {
            self.output.push_str("  # ");
            push_note_text(&mut self.output, &c.text);
            self.trailing_note_slot_open = false;
        } else {
            self.trailing_note_slot_open = true;
        }
    }

    /// Close the last tag-only pending line by writing its value's own null text, so a
    /// note line about to follow lands where the AST has it. Only acts while that line
    /// is still the last one written: if more than its own terminator has been appended
    /// since, the pending line is no longer adjacent to this note and must be left alone.
    fn close_pending_tag_line(&mut self) {
        let Some(at) = self.pending_tag_insert_at else {
            return;
        };
        if self.output[at..].matches('\n').count() > 1 {
            self.pending_tag_insert_at = None;
            return;
        }
        self.write_pending_null_text();
    }

    /// Write the pending value's null text, drop the marker, and report the bytes added.
    fn write_pending_null_text(&mut self) -> usize {
        let Some(at) = self.pending_tag_insert_at.take() else {
            return 0;
        };
        // `write_anchor_tag` already leaves one space after the tag, so asking for a
        // second one here produced `!-  ~`, which a re-read normalises to `!- ~` — and a
        // fixed point has to be spelled the way the reader spells it (caught by the
        // note-survival gate, not by any of the placement tests).
        let text = if self.output[..at].ends_with(' ') {
            "~"
        } else {
            " ~"
        };
        // Through `insert_note_at` like the other insertion site: the marker was
        // taken above, so there is no offset left to rebase here, but one writer
        // path for output insertion keeps a future rebase from being forgotten.
        self.insert_note_at(at, text);
        text.len()
    }

    /// Close a tag-only line captured before the current entry was written, when that
    /// line is still the one directly above `line_start`, and report where the line
    /// start moved to.
    ///
    /// `write_note_line` closes such a line while it is still the last one written, but
    /// this is the other way a note line reaches the output: a simple key's inline note
    /// that cannot ride its pair line is inserted *above* the pair after the pair has
    /// been written. If the line above that pair is a pending tag-only value, the note
    /// lands directly under it, and the reader hands it to that value instead — the note
    /// then changes owner on the second round (`bg: !:` / `<<: #*b` / a value line
    /// settles only its second emission).
    ///
    /// The marker has to be captured by the caller: every scalar write resets
    /// `pending_tag_insert_at`, and the pair writes its key and value before this note
    /// is placed, so the live field no longer names the line above. Two guards keep a
    /// captured offset honest — the line must still end exactly at `line_start` (a note
    /// line written in between already closed it), and its tail must still be empty or
    /// only a comment (not an explicit `~` or other token).
    fn close_captured_pending_line(&mut self, pending: Option<usize>, line_start: usize) -> usize {
        let Some(at) = pending else {
            return line_start;
        };
        if at >= line_start || self.output[at..line_start].matches('\n').count() != 1 {
            return line_start;
        }
        let line_end = self.output[at..]
            .find('\n')
            .map_or(self.output.len(), |k| at + k);
        let tail = self.output[at..line_end].trim_start_matches([' ', '\t']);
        if !(tail.is_empty() || tail.starts_with('#')) {
            return line_start;
        }
        let text = if self.output[..at].ends_with(' ') {
            "~"
        } else {
            " ~"
        };
        if self.pending_tag_insert_at == Some(at) {
            self.pending_tag_insert_at = None;
        }
        self.insert_note_at(at, text);
        line_start + text.len()
    }

    /// Insert note text into output that has already been written, at `at`.
    ///
    /// `pending_tag_insert_at` is an absolute offset into `self.output`, so an insertion
    /// strictly before it moves the byte it names. Writers that place a simple key's inline
    /// note on a line the value has already left must go through here, or the pending line
    /// silently stops being pending: `close_pending_tag_line` counts newlines from the stale
    /// offset, finds more than one, concludes the line is no longer adjacent, and leaves the
    /// value unfinished — which is how the note line after `… ! ` came to be swallowed
    /// (libFuzzer `yaml_roundtrip` crash-5561902a, minimised to 15 bytes). An insertion
    /// exactly *at* the marker preserves its meaning — the null text still belongs right
    /// after the tag — so only a strictly-earlier insert shifts it.
    fn insert_note_at(&mut self, at: usize, text: &str) {
        if let Some(pending) = self.pending_tag_insert_at.as_mut()
            && *pending > at
        {
            *pending += text.len();
        }
        self.output.insert_str(at, text);
    }

    /// Remember the break that ended the block header just written.
    ///
    /// The header's line is the last place in the entry where a `#` is a comment:
    /// every line below it is content, and a note appended there re-reads as bytes
    /// of the value. Recorded here because only this writer knows where the header
    /// ended; see `note_slot_above_block_body`.
    fn record_block_header_break(&mut self) {
        self.block_header_break = self.output.len().checked_sub(1);
    }

    /// The slot a note may take when the entry so far runs past a block header.
    ///
    /// `None` while the header line is still the last line written, because then the
    /// writer's tail *is* that line and the ordinary placement already works.
    fn note_slot_above_block_body(&self) -> Option<usize> {
        let header_break = self.block_header_break?;
        (header_break + 1 < self.output.len()).then_some(header_break)
    }

    /// The block-header slot, but only while that header *is* the pair's own line.
    ///
    /// `block_header_break` names the last block header written anywhere, and a container value
    /// writes its own pairs after it: taken unconditionally, an outer key's note landed in a
    /// nested pair's header line, splitting `>-5` around the comment it inserted.
    fn note_slot_on_pair_line(&self, own_line_start: usize) -> Option<usize> {
        let header_break = self.note_slot_above_block_body()?;
        let own_line = self.output.get(own_line_start..header_break)?;
        (!own_line.contains('\n')).then_some(header_break)
    }

    /// True while the line just finished is the pending tag-only line: its scalar text was
    /// never written, so anything appended after it belongs to that value on re-read.
    fn pending_line_is_last(&self) -> bool {
        let Some(at) = self.pending_tag_insert_at else {
            return false;
        };
        self.output[at..].matches('\n').count() <= 1
    }

    /// Write a container's own note as a line above the entry that ended its block.
    ///
    /// Reached when the last line of that block is a pending tag-only line (`… ! `). A
    /// comment appended there is read back as that value's leading note, so the container
    /// loses it and the text needs a second round; a note line *below* the block is read
    /// back as the leading note of the node that ended the block (crash-11ced252), and
    /// closing the pending line first then hands the note back to the value as its inline
    /// comment, which the next emission drags onto the line again — that oscillation is
    /// what #280 recorded. Measured against those three, above the pair is the only
    /// placement that is both a fixed point on the first emission and keeps the note on
    /// the node that owns it: `: !` CR `#U` CR `... #-` settles as
    /// `# -` / `~:` / `  # U` / `  ! `, where the note stays the root mapping's own.
    fn note_line_above_last_pair(&mut self, text: &str) {
        let at = self.pair_line_start;
        self.note_line_above(at, text);
    }

    /// Write `text` as a comment line above the line that starts at `at`, at that line's
    /// own indent.
    fn note_line_above(&mut self, at: usize, text: &str) {
        let at = at.min(self.output.len());
        // `at` names a line, so it has to start one. A pair captures its line start before its
        // own key is written, and closing a pending tag-only line during that write inserts the
        // value's null text *before* the capture - which leaves the captured offset pointing into
        // the middle of the line it just lengthened, and inserting there split the null text onto
        // a line of its own: `~: ! ~` became `~: ! # b` + `~`, text this engine's reader refuses
        // (`simple key expected ':'`, libFuzzer `yaml_roundtrip` crash-2c76568e). Every insertion
        // that moves a line also moves its start by the same amount, so the line the capture
        // meant is the next one.
        let at = if at == 0 || self.output[..at].ends_with('\n') {
            at
        } else {
            self.output[at..]
                .find('\n')
                .map_or(self.output.len(), |at_line| at + at_line + 1)
        };
        // A note left between an `&a` / `!tag` header line and the body it heads re-reads as the
        // header's own leading note, because granit spans a node from its header. `NoteFirst`
        // writes it where that read files it, above the header, instead of paying for the round the
        // gap placement costs (libFuzzer `edit_yaml` crash-547a9705); `HeaderFirst` keeps it here.
        let at = if self.note_first {
            self.header_gap_start(at)
        } else {
            at
        };
        let indent: String = self.output[at..]
            .chars()
            .take_while(|c| *c == ' ')
            .collect();
        // Through `insert_note_at`, because the inserted bytes precede the pending marker:
        // an untracked insert would leave that offset pointing into the new note line, and
        // the next closure would then measure from the wrong place (crash-5561902a's defect).
        self.insert_note_at(at, &format!("{}\n", note_line(&indent, text)));
    }

    /// The line start that owns `at`, walking up over the header lines that prefix it.
    ///
    /// A body line whose immediately preceding line holds nothing but anchors and tags (`&a0`,
    /// `!s:`, `&a !tag`) at no deeper an indent is that header's body, and a note written between
    /// them is read as the header's. Nested chains are crossed because each header prefixes the
    /// line below it, and the lift stops at the first line a reader would not hoist over.
    ///
    /// A header that is the document's first line is still a header: the line above a body starts
    /// at offset 0 when no earlier break exists, and asking for an earlier `\n` there gave up the
    /// lift altogether - `!base:` over an unindented sequence left its first entry's note in that
    /// gap, where granit reports it on the root, so the second emission hoisted it above the tag
    /// line (libFuzzer `edit_yaml` crash-92f3fc65 and crash-e392c402).
    fn header_gap_start(&self, at: usize) -> usize {
        let body_indent = self.output[at..].find(|c: char| c != ' ').unwrap_or(0);
        self.header_gap_start_over(at, body_indent)
    }

    /// [`Self::header_gap_start`] where the body's column is known without being written.
    ///
    /// At a tail no line has started yet, so `header_gap_start` measures an indent of zero and a
    /// header at any column but the document's own stops the walk. A note about to go above a
    /// marker line whose column the caller knows (`indent_width`) is above the same header a
    /// written line would be: with `indent_offset: 2` the two lines both sit at column 2 and the
    /// note belongs above the header, where the next round otherwise hoists it.
    fn header_gap_start_over(&self, at: usize, body_indent: usize) -> usize {
        let mut start = at;
        while start > 0 {
            let before = &self.output[..start];
            // `start` names a line, so the byte before it ends the line above. That line begins
            // after the break which precedes this one, or at offset 0 when there is no earlier
            // break and the header is the first thing the document wrote.
            let previous = before[..before.len() - 1]
                .rfind('\n')
                .map_or(0, |break_before| break_before + 1);
            let line = self.output[previous..start].trim_end_matches([' ', '\n']);
            let indent = line.len() - line.trim_start_matches(' ').len();
            if indent > body_indent || !is_header_line(line) {
                break;
            }
            start = previous;
        }
        start
    }

    /// Write a note as a line of its own. This is the single place that knows a note line
    /// is being emitted, so it closes a pending tag-only line first: `k: !-` followed by
    /// `# n` re-reads with the note inside the value (the scanner still has no scalar
    /// text for that value), which both changes the note's owner and costs a second
    /// round; writing the value's own null text first — `k: !- ~` — keeps the note where
    /// the AST has it and settles at once (crash-c5b367d3).
    fn write_note_line(&mut self, indent_width: usize, text: &str) {
        // `write_sequence_item` writes a simple item's stack above its dash and
        // counts the lines the child's prologue would repeat here. Exactly the
        // child's own stack is skipped, so a stack deeper inside still lands.
        if self.suppress_leading_notes > 0 {
            self.suppress_leading_notes -= 1;
            return;
        }
        if note_text_to_write(text).is_empty() {
            return;
        }
        self.close_pending_tag_line();
        self.write_indent(indent_width);
        self.output.push_str("# ");
        push_note_text(&mut self.output, text);
        self.output.push('\n');
        // A note line has used its trailing slot, and a following note cannot
        // share it.
        self.trailing_note_slot_open = false;
    }

    /// Write a note lifted off a nested marker, at the line the re-read reports it on.
    ///
    /// `write_note_line` appends at the tail, which is right for a note that belongs to the node
    /// about to start there. A hoisted note has no such guarantee: the tail can be the gap under the
    /// enclosing pair's own header line (`&a !tag:`), and granit spans a node through the break that
    /// ends that line, so the gap spelling re-reads one owner higher and the second emission lifts
    /// it (libFuzzer `yaml_roundtrip` crash-543366c4). `header_gap_start` is the rule
    /// `note_line_above` already applies, and it is reached here rather than at that function
    /// because the pending tag-only line still has to be closed first, and the close moves the tail
    /// the offset is read from. The tail keeps `write_note_line` itself, so `HeaderFirst` — which
    /// wants the gap — and every hoist with no header above it pay what they paid before. The
    /// walk is told the column of the line this note will head (`indent_width`), because at the
    /// tail there is no line yet to measure: an indented header (`indent_offset` > 0) is crossed
    /// by the same rule as a flush-left one, instead of costing the round granit's re-read charges.
    fn write_hoisted_note_line(&mut self, indent_width: usize, text: &str) {
        if note_text_to_write(text).is_empty() {
            return;
        }
        self.close_pending_tag_line();
        let tail = self.output.len();
        let at = if self.note_first {
            self.header_gap_start_over(tail, indent_width)
        } else {
            tail
        };
        if at == tail {
            self.write_note_line(indent_width, text);
            return;
        }
        // Above a header the note takes that header's own column, read straight out of `output`:
        // building the indent as its own `String` and the line with `format!` cost
        // `serialize_note_flow` +5.16% against the +1.10% this path pays now, because its fixture
        // carries marker notes and the scenario counts every temporary per note (see
        // `push_note_text`, priced the same way).
        let gap = &self.output[at..];
        let indent_len = gap
            .as_bytes()
            .iter()
            .position(|byte| *byte != b' ')
            .unwrap_or(gap.len());
        let mut line = String::with_capacity(indent_len + text.len() + 3);
        line.push_str(&gap[..indent_len]);
        line.push_str("# ");
        push_note_text(&mut line, text);
        line.push('\n');
        self.insert_note_at(at, &line);
        self.trailing_note_slot_open = false;
    }

    /// True when the line just finished already carries a comment marker.
    ///
    /// The writer tracks slot ownership itself, so this only catches the shape it
    /// cannot distinguish by state: a `#` that sits on the line as *text*. Raw
    /// byte scanning read every `#` as a marker, so a quoted scalar holding one
    /// (`"+#": !-`) looked already commented; the refusal then demoted the note to
    /// a line of its own, and the reader hands such a line to the following node,
    /// so the emission settled only on its second round (libFuzzer
    /// `yaml_roundtrip` crash-22cb5f67, 15 bytes). Quoting decides what is text,
    /// so quoting is what this checks — see [`line_has_comment_marker`].
    fn tail_line_has_note(&self) -> bool {
        let bytes = self.output.as_bytes();
        let end = bytes.len().saturating_sub(1);
        let start = bytes[..end]
            .iter()
            .rposition(|b| *b == b'\n')
            .map_or(0, |i| i + 1);
        line_has_comment_marker(&bytes[start..end])
    }

    /// Whether the block's last line belongs to a node that wrote a header line of its own.
    ///
    /// The question decides what an alias's trailing slot is worth: a note riding that line is
    /// re-read onto the node that ends it, and a node with a header lifts such a note above the
    /// header on the next emission - so the enclosing container must not use the slot. A node
    /// written without one keeps the note on the line, and the slot stays a fixed point. The
    /// header need not belong to the node the alias sits in (libFuzzer `edit_yaml`
    /// crash-09e50854: the header heads the inner mapping, not the sequence that owns the note).
    fn ended_line_under_a_header(&self) -> bool {
        let Some(block) = self.output.strip_suffix('\n') else {
            return false;
        };
        let line_start = block.rfind('\n').map_or(0, |break_before| break_before + 1);
        self.header_gap_start(line_start) < line_start
    }

    /// Write the notes that cannot fit the single inline slot of an empty
    /// container above its line, so a stack of them is never dropped.
    ///
    /// Only possible when the container genuinely starts a line: a value written
    /// straight after `key: ` has no line left to preface, and text cannot produce
    /// that shape with a note stack anyway (one inline slot per line). Measured
    /// before this existed: a comment-only TOML document emitted `{}  # d1` and
    /// lost `# d2` outright.
    fn write_empty_slot_notes(&mut self, sk: &ContainerSkeleton<'_>) {
        let (_, above) = empty_slot_notes(sk.meta);
        if above.is_empty() || !(self.output.ends_with('\n') || self.output.is_empty()) {
            return;
        }
        for note in above {
            self.write_note_line(sk.indent_width, &note.text);
        }
    }

    /// 核心递归序列化方法，处理所有节点类型的缩进和格式化。
    /// `block_base` is the indentation column governing a block scalar's
    /// parent line: the `|`/`>` body must sit deeper than that line, so it is
    /// the *pair/item* indent — not the scalar's own write_indent — whenever a
    /// header shares a line with its parent (`key: |`, `- |`, compact items).
    fn serialize_node_internal(
        &mut self,
        node: &CustomNode,
        indent_width: usize,
        block_base: usize,
        in_value_context: bool,
        depth: usize,
    ) -> Result<(), SerializeError> {
        if depth >= self.max_depth {
            return Err(SerializeError::MaxDepthExceeded(DepthError(self.max_depth)));
        }

        // Handle standalone comments first (all of them, in source order — a
        // stack of note lines above one key is ordinary, and printing only the
        // first or only the last silently drops the rest), but not on empty
        // containers, where a bare `{}`/`[]` on its own line would be invalid
        // YAML — those comments are demoted to inline by the writer below.
        // PR #117: `leading_comments()` normalises across the new
        // `decor.leading_comments` slot (used by the native TOML and
        // JSON engines) and the older `comment(standalone = true)`
        // slot the YAML receiver still writes today, so a document
        // converted from TOML / JSON keeps its leading notes when
        // re-serialised as YAML.
        if !Self::is_empty_container(node) && node.has_notes() {
            for comment in node.leading_comments() {
                self.write_note_line(indent_width, &comment.text);
            }
        }

        match node {
            CustomNode::Scalar {
                value,
                style,
                meta,
                chomping,
                block_indent,
                ..
            } => self.write_scalar_node(
                value,
                style,
                meta,
                BlockScalarHeader {
                    chomping,
                    indent: *block_indent,
                    comment: meta
                        .comment()
                        .filter(|c| !c.standalone)
                        .map(|c| &c.text[..]),
                },
                indent_width,
                block_base,
            )?,
            CustomNode::Mapping {
                pairs,
                meta,
                flow_style,
                ..
            } => self.write_mapping_node(
                pairs,
                meta,
                *flow_style,
                indent_width,
                depth,
                in_value_context,
            )?,
            CustomNode::Sequence {
                items,
                meta,
                flow_style,
                ..
            } => self.write_sequence_node(
                items,
                meta,
                *flow_style,
                indent_width,
                depth,
                in_value_context,
            )?,
            CustomNode::Null { meta, .. } => self.write_null_node(meta, indent_width)?,
            CustomNode::Alias { name, .. } => self.write_alias_node(name, indent_width)?,
        }
        Ok(())
    }

    /// Serialize a scalar node (plain / quoted / block) with its anchor, tag and
    /// trailing comment. Extracted from `serialize_node_internal`.
    fn write_scalar_node(
        &mut self,
        value: &str,
        style: &ScalarStyle,
        meta: &NodeMeta,
        block: BlockScalarHeader<'_>,
        indent_width: usize,
        block_base: usize,
    ) -> Result<(), SerializeError> {
        self.write_indent(indent_width);
        if meta.anchor().is_some() || meta.tag().is_some() {
            self.write_anchor_tag(meta);
        }
        // An empty plain scalar renders as nothing, and an empty line does not read back as the same
        // node: `k: ` and `- ` both re-read as a null whose own spelling is `~`, so writing nothing
        // cost a round (libFuzzer `edit_yaml` crash-63749496; crash-07b6a10e is the same body with an
        // anchor on it, and an anchor names a node without suppressing resolution). A tag is the
        // opposite case — it suppresses resolution, so the text has to survive and the body is spelled
        // `''` by `spell_empty_flow_body` instead.
        // A value that renders as nothing but its tag leaves the line "pending": the scanner has seen
        // no scalar text, so a note line written next is reported as this value's leading note
        // whichever node the note belonged to. Recorded here so the next note line can close the line
        // first (`… !- ~`) — the only fix that keeps the note's owner; see `close_pending_tag_line`.
        self.pending_tag_insert_at = if value.is_empty() && matches!(style, ScalarStyle::Plain) {
            if meta.tag().is_some() {
                // Issue #339: `write_anchor_tag` left a separator for content that never comes, so
                // the line ended on a space (`n: !!null `, and worse, `n: !!null   # c` with a
                // trailing note). Dropped here rather than popped at the terminator: this is the
                // one place that knows both facts - the text is empty and the properties were just
                // written - and the recorded index is taken *after* the drop, so
                // `close_pending_tag_line` stays byte-consistent and already spells its `~` with a
                // leading space when there is no longer one behind it.
                if self.output.ends_with(' ') {
                    self.output.pop();
                }
                Some(self.output.len())
            } else {
                None
            }
        } else {
            None
        };
        let line_start = self.output.len();
        self.write_scalar(value, style, block, self.width, block_base);
        // The null text is written after the scalar, and that ordering is measured, not stylistic:
        // the same single write placed ahead of `write_scalar` costs the block-style writer scenarios
        // +0.62…0.65% (`serialize_medium` 32,570,893 against trunk's 32,370,862) on documents holding
        // no empty scalar at all, while here it reads 32,360,862 — below the tree with no such branch
        // (`docs/dev/perf.md`). Asking the emptiness question twice is what keeps it there: hoisting
        // `value.is_empty() && matches!(style, Plain)` into a boolean above the branch so it is asked
        // once reads 32,690,872, a full percentage point worse.
        if self.pending_tag_insert_at.is_none()
            && value.is_empty()
            && matches!(style, ScalarStyle::Plain)
        {
            self.output.push('~');
        }
        let block_body = matches!(style, ScalarStyle::Literal | ScalarStyle::Folded);
        let mut noted = false;
        if let Some(c) = meta.comment()
            && !c.standalone
            && note_is_writable(c)
            && !block_body
        {
            // A note needs a body to sit on. While this line is still tag-only (`- !fuzz2`), the
            // reader has no scalar for the note to belong to, files it as the item's leading note,
            // and the next emission spells that above the dash (libFuzzer `edit_yaml`
            // crash-3dd60cad). Same close `write_note_line` applies before a note line, applied to
            // the inline slot: `- !fuzz2 ~  # n` re-reads with the note on the item it was written for.
            self.close_pending_tag_line();
            self.output.push_str("  # ");
            push_note_text(&mut self.output, &c.text);
            noted = true;
        }
        // The slot is used up by this scalar's own note, and neither a block
        // body's last content line nor a wrapped continuation can host one.
        self.trailing_note_slot_open =
            !noted && !block_body && !self.output[line_start..].contains('\n');
        // An empty block body left its header line unterminated, so this newline closes
        // that line; for every other scalar it ends the line just written.
        self.output.push('\n');
        Ok(())
    }

    /// Serialize a mapping node in either flow (`{ ... }`) or block style,
    /// including anchor/tag and trailing comment. The container skeleton is
    /// shared with sequences by [`write_container_node`]; only the element
    /// renderer, pair separator, and block iteration differ.
    fn write_mapping_node(
        &mut self,
        pairs: &NodeMap<CustomNode, CustomNode>,
        meta: &NodeMeta,
        flow_style: bool,
        indent_width: usize,
        depth: usize,
        in_value_context: bool,
    ) -> Result<(), SerializeError> {
        // A flow mapping that carries a note it cannot spell goes block rather than dropping the
        // note: inside the braces each member owns one line-end slot, so a second note — or a
        // container holding one further down — has no room while any ancestor stays in flow
        // (maintainer ruling, 2026-10-14). Asked only when the node claims flow style, so a block
        // document still pays nothing here.
        let flow_style = mapping_is_spelled_flow(pairs, flow_style);
        // A note stack riding the first entry cannot stay *below* this node's own
        // anchor/tag header line: granit reports a note in that position as the
        // tagged node's leading comment, so the next round moves it above the
        // header and a single emission step never reaches a fixed point (libFuzzer
        // `yaml_roundtrip` crash-77a8039b, 28 bytes; crash-e6551c75 and
        // crash-8f7085b0 for the marker-spine half). See [`lift_first_entry_notes`].
        // The lift reads the entry the emission writes first: the source's first pair, or the
        // sorted-first one when `sort_keys` reorders the body (see
        // [`lift_first_entry_notes_at`]).
        let lift_index = if self.sort_keys {
            sorted_first_index(pairs)
        } else {
            0
        };
        let (stripped_map, preamble_notes) =
            lift_first_entry_notes(pairs, meta, flow_style, in_value_context, lift_index);
        let pairs: &NodeMap<CustomNode, CustomNode> = stripped_map.as_ref().unwrap_or(pairs);
        let preamble_notes = preamble_notes.as_deref();
        let sk = ContainerSkeleton {
            empty: pairs.is_empty(),
            meta,
            flow_style,
            indent_width,
            in_value_context,
            open: '{',
            close: '}',
            preamble_note: preamble_notes,
        };
        self.write_container_node(
            &sk,
            |s, flow_column| {
                for (i, (key, value)) in pairs.iter().enumerate() {
                    if i > 0 {
                        s.output.push_str(", ");
                    }
                    s.write_flow_pair(key, value, depth, flow_column)?;
                }
                Ok(())
            },
            |s, _gap| {
                let mut pairs_vec: Vec<(&CustomNode, &CustomNode)> = pairs.iter().collect();
                pairs_vec.sort_by(|a, b| sorted_key(Some(a.0)).cmp(sorted_key(Some(b.0))));
                if sort_breaks_anchor_order(&pairs_vec) {
                    for (key, value) in pairs.iter() {
                        s.write_mapping_pair(key, value, indent_width, depth)?;
                    }
                } else {
                    for (key, value) in pairs_vec.iter().copied() {
                        s.write_mapping_pair(key, value, indent_width, depth)?;
                    }
                }
                Ok(())
            },
            |s, _gap| {
                for (key, value) in pairs.iter() {
                    s.write_mapping_pair(key, value, indent_width, depth)?;
                }
                Ok(())
            },
        )
    }

    /// Serialize a sequence node in either flow (`[ ... ]`) or block style,
    /// including anchor/tag and trailing comment. See [`write_mapping_node`]
    /// for the shared skeleton.
    fn write_sequence_node(
        &mut self,
        items: &[CustomNode],
        meta: &NodeMeta,
        flow_style: bool,
        indent_width: usize,
        depth: usize,
        in_value_context: bool,
    ) -> Result<(), SerializeError> {
        // Same rule as a flow mapping: an item note the braces cannot hold sends the sequence to
        // block style rather than being dropped.
        let flow_style = sequence_is_spelled_flow(items, flow_style);
        // Same lift as a block mapping's first key: a note under a `&a` / `!tag`
        // header line re-reads as the sequence's own leading comment.
        let (stripped_items, preamble_notes) =
            lift_first_item_notes(items, meta, flow_style, in_value_context);
        let items: &[CustomNode] = stripped_items.as_deref().unwrap_or(items);
        let preamble_notes = preamble_notes.as_deref();
        let sk = ContainerSkeleton {
            empty: items.is_empty(),
            meta,
            flow_style,
            indent_width,
            in_value_context,
            open: '[',
            close: ']',
            preamble_note: preamble_notes,
        };
        self.write_container_node(
            &sk,
            |s, flow_column| {
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        s.output.push_str(", ");
                    }
                    s.write_flow_item(item, depth, flow_column)?;
                }
                Ok(())
            },
            // Sequences never sort their items: the sorted branch is the
            // ordinary block pass (mirrors the pre-refactor behavior).
            move |s: &mut Self, gap| {
                let mut iter = items.iter();
                if let Some(first) = iter.next() {
                    s.write_sequence_item(first, indent_width, depth, gap)?;
                }
                for item in iter {
                    s.write_sequence_item(item, indent_width, depth, None)?;
                }
                Ok(())
            },
            |s, gap| {
                let mut iter = items.iter();
                if let Some(first) = iter.next() {
                    s.write_sequence_item(first, indent_width, depth, gap)?;
                }
                for item in iter {
                    s.write_sequence_item(item, indent_width, depth, None)?;
                }
                Ok(())
            },
        )
    }

    /// Shared mapping/sequence skeleton: flow form (bracketed, comma-separated
    /// inline elements), the block preamble (anchor/tag line outside a value
    /// context), the empty-container fallback with its node comment, and the
    /// trailing inline comment after block elements.
    fn write_container_node(
        &mut self,
        sk: &ContainerSkeleton<'_>,
        flow: impl FnOnce(&mut Self, usize) -> Result<(), SerializeError>,
        block_sorted: impl FnOnce(&mut Self, Option<usize>) -> Result<(), SerializeError>,
        block: impl FnOnce(&mut Self, Option<usize>) -> Result<(), SerializeError>,
    ) -> Result<(), SerializeError> {
        let ContainerSkeleton {
            empty,
            meta,
            flow_style,
            indent_width,
            in_value_context,
            open,
            close,
            preamble_note,
        } = *sk;
        // The outermost `&a` / `!tag` header whose body this node starts, handed down by the
        // first item of a headed container. A note this container cannot spell above its own
        // header would land between that header and its body, where the reader files it on the
        // outer container and the next emission hoists it a line up (libFuzzer `edit_yaml`
        // crash-2d978c7b). Above the outer header is where that hoist lands, so the first
        // emission has to write it there. Taken in every context, including a mapping value
        // that never starts the gap's first line: the target is consumed here and not passed
        // into a body it cannot describe.
        let inherited_header = self.enclosing_header_start.take();
        if flow_style {
            // An empty flow token written at a line start gets the same preface as
            // its block counterpart below; mid-line (`key: []`) there is no line to
            // preface, which `write_empty_slot_notes` checks.
            if empty {
                self.write_empty_slot_notes(sk);
            }
            // When a flow container starts its own line (a block-context
            // value under a `key:` whose standalone comment forced the newline
            // branch), it still needs the line indent; the inline callers
            // pass indent_width = 0, so this is a no-op for `key: [..]`.
            self.write_indent(indent_width);
            if meta.anchor().is_some() || meta.tag().is_some() {
                self.write_anchor_tag(meta);
            }
            self.output.push(open);
            // The column a member note's continuation must land on: one past this bracket, read off
            // the line as written (a container that starts its own line and one that follows `k: `
            // or `- ` both get their own column).
            let flow_column = self.column_after_open();
            if !empty {
                flow(self, flow_column)?;
            }
            self.output.push(close);
            if empty {
                self.output_empty_node_comment(meta);
            } else if let Some(c) = meta.inline_slot()
                && note_is_writable(c)
            {
                self.output.push_str("  # ");
                push_note_text(&mut self.output, &c.text);
                self.trailing_note_slot_open = false;
            } else {
                self.trailing_note_slot_open = true;
            }
            self.output.push('\n');
        } else {
            if empty {
                // Spell as `{}` / `[]` and keep the anchor/tag on the same line: a
                // standalone tag line followed by the braces one indent shallow
                // (under an explicit-key `?`) is ambiguous and cannot re-parse.
                // An empty container has no block form, so a mapping/sequence
                // *value* reaches here inline (`key: &a {}`) — emit its own
                // anchor/tag even in value context, or it would vanish.
                self.write_empty_slot_notes(sk);
                self.write_indent(indent_width);
                if meta.anchor().is_some() || meta.tag().is_some() {
                    self.write_anchor_tag(meta);
                }
                self.output.push(open);
                self.output.push(close);
                self.output_empty_node_comment(meta);
                self.output.push('\n');
                return Ok(());
            }

            // Where this container's own block begins, before any preamble line is written:
            // the line starting here is the last line a note of this container may sit above
            // without splitting a tag line from the body it tags.
            let body_start = self.output.len();
            let mut wrote_header = false;

            if !in_value_context && (meta.anchor().is_some() || meta.tag().is_some()) {
                for note in preamble_note.unwrap_or_default() {
                    self.write_note_line(indent_width, &note.text);
                }
                self.write_indent(indent_width);
                self.write_anchor_tag(meta);
                self.output.push('\n');
                wrote_header = true;
            }

            // The first item inherits this container's own gap, so a headed chain extends to
            // the outermost header instead of stopping at the nearest one: an outer target is
            // already the gap's start, and this container's own header starts it otherwise. A
            // value context is not the gap's first line, so it passes nothing to its body.
            let gap = if in_value_context {
                None
            } else {
                inherited_header.or(wrote_header.then_some(body_start))
            };
            if self.sort_keys {
                block_sorted(self, gap)?
            } else {
                block(self, gap)?
            }

            if let Some(c) = meta.comment()
                && !c.standalone
                && note_is_writable(c)
            {
                // A note in a container's *inline* slot has to land on a line the reader
                // reports inline notes from, and for most shapes that is the line the block
                // just finished: `p: !  # own` keeps the note on the pair line and settles in
                // one round. It cannot be that line when the line is a pending tag-only line
                // (`… ! `), because a comment written there is re-read as that value's
                // leading note — the container loses the note and the document needs a second
                // round. Neither of the two nearby alternatives holds for that case: a bare
                // note line *below* the block is read back as the leading note of the node
                // that ended the block (crash-11ced252), and closing the pending line first
                // hands the note to the value as its inline comment, which the next emission
                // drags back onto the line (`… ! ~` + note line → `… ! ~  # -o`) — the
                // oscillation #280 recorded and settled for by preferring the fixed point.
                // `note_line_above_last_pair` is the placement that keeps both: it puts the
                // note above the entry that ended the block, where it re-reads as that
                // container's own leading note. A note line is still the fallback whenever the
                // tail line cannot host one for other reasons (a block-scalar body, a wrapped
                // continuation, or a slot already used).
                if self.pending_line_is_last() {
                    if sk.open == '[' {
                        // A sequence has no pair line: the line that ended its block is an item's
                        // own dash line, and a note above that is re-read as the item's (or its
                        // value's) leading note, not the sequence's - the shape libFuzzer
                        // crash-08b30707 costs a second round. Above the block's first line is
                        // where the reader files a sequence's own note, which is what
                        // `lift_first_item_notes` already relies on.
                        let at = inherited_header.unwrap_or_else(|| {
                            self.output[..body_start].rfind('\n').map_or(0, |k| k + 1)
                        });
                        self.note_line_above(at, &c.text);
                    } else if wrote_header {
                        // A note between this mapping's own `&a` / `!tag` line and the body
                        // re-reads as the mapping's *leading* note, which the next emission
                        // hoists above the header - so writing it above the last pair costs a
                        // round (libFuzzer `edit_yaml` crash-b22d0653: an anchored item whose
                        // `~` pair ended in a tagged empty scalar). Above the header is where
                        // the reader files it; `body_start` is that header's line start. When
                        // this mapping is the first item of a headed container, the same hoist
                        // repeats one level up, so the note goes above the outer header.
                        self.note_line_above(inherited_header.unwrap_or(body_start), &c.text);
                    } else {
                        self.note_line_above_last_pair(&c.text);
                    }
                } else if self.tail_slot_is_alias && (wrote_header || inherited_header.is_some()) {
                    // The block ended on an alias value's line. An alias has no metadata, so a
                    // note riding its trailing slot is re-read onto the pair's key, and the key's
                    // writer lifts it above the header (`note_line_above` measures the gap from the
                    // pair's line start, crossing the indented `&a` line that the tail-based scan
                    // here cannot). Riding the slot inline therefore costs a round; above the
                    // header is where the re-read files it, so the first emission writes it there
                    // (libFuzzer `edit_yaml` crash-35c8809a / crash-e26004a5).
                    self.note_line_above(inherited_header.unwrap_or(body_start), &c.text);
                } else if self.tail_slot_is_alias && self.ended_line_under_a_header() {
                    // Same alias tail, but the header heads a *child* node rather than this
                    // container, so neither of the offsets above names it. The note re-reads onto
                    // that child, whose writer lifts it above its own header on the next
                    // emission (libFuzzer `edit_yaml` crash-09e50854). Above the line this
                    // container's block starts on is where the re-read files a container's own
                    // note - the placement the `indent_width > 0` fallback below already uses.
                    self.note_line_above(body_start, &c.text);
                } else if self.trailing_note_slot_open
                    && self.output.ends_with('\n')
                    && !self.tail_line_has_note()
                    // A container writing its own note outside value context is a
                    // document-level owner: when its body ends on an alias, the
                    // reader has no node metadata to attach a trailing note to and
                    // drops it (issue #808's `: *b  # ?`). Fall through to the note
                    // line below, which the reader files on the owner. In value
                    // context the editor's `- *x  # A` shape is a fixed point - the
                    // reader files that note on the containing collection - so the
                    // slot stays. Value context, not the indent, is the split:
                    // `indent_offset` shifts a document owner off column zero.
                    && !(self.tail_slot_is_alias && !in_value_context)
                {
                    self.output.pop();
                    self.output.push_str("  # ");
                    push_note_text(&mut self.output, &c.text);
                    self.output.push('\n');
                    self.trailing_note_slot_open = false;
                } else if indent_width > 0 {
                    // A note line of its own below the body is only reported back to this
                    // container when the container starts at column 0, because granit spans a
                    // node through the break that ends *its own* line: written deeper than that,
                    // the note sits on the far side of the range, homes on whatever follows, and
                    // the next emission loses it (crash-0e1c4378 is the same drift one shape over;
                    // `a_block_scalar_body_never_borrows_the_containers_note` pins the column-0
                    // case, where the line is the document's tail). Above the line this container's
                    // own block starts on is where the reader files a container's note, so that is
                    // where it goes - and it is the same placement `note_line_above_last_pair`
                    // measures for a pending tag line. A headed parent makes that slot its first
                    // item's leading note, so the note moves above the parent's header instead
                    // (crash-2d978c7b).
                    let at = inherited_header.unwrap_or_else(|| {
                        self.output[..body_start].rfind('\n').map_or(0, |k| k + 1)
                    });
                    self.note_line_above(at, &c.text);
                } else {
                    self.write_note_line(indent_width, &c.text);
                }
            }
        }
        Ok(())
    }

    /// Serialize a null node with its anchor, tag and trailing comment.
    /// Extracted from `serialize_node_internal`.
    fn write_null_node(
        &mut self,
        meta: &NodeMeta,
        indent_width: usize,
    ) -> Result<(), SerializeError> {
        self.write_indent(indent_width);
        if meta.anchor().is_some() || meta.tag().is_some() {
            self.write_anchor_tag(meta);
        }
        self.output.push_str("null");
        if let Some(c) = meta.comment()
            && !c.standalone
            && note_is_writable(c)
        {
            self.output.push_str("  # ");
            push_note_text(&mut self.output, &c.text);
            self.trailing_note_slot_open = false;
        } else {
            self.trailing_note_slot_open = true;
        }
        self.output.push('\n');
        Ok(())
    }

    /// Serialize an alias node (`*name`). Extracted from `serialize_node_internal`.
    ///
    /// Boundary note: alias nodes carry `NodeMeta` now, but the writer still
    /// emits only `*name` — a trailing note on an alias continues to be
    /// managed by the parser's re-homing path onto the owning key, not read
    /// from the alias's own comment slot. If aliases ever gain self-carried
    /// comments in emission, this is the hook point.
    fn write_alias_node(&mut self, name: &str, indent_width: usize) -> Result<(), SerializeError> {
        self.write_indent(indent_width);
        self.output.push('*');
        self.output.push_str(name);
        self.trailing_note_slot_open = true;
        self.tail_slot_is_alias = true;
        self.output.push('\n');
        Ok(())
    }

    /// Write a scalar value directly to output based on style and chomping.
    /// `remaining` is the remaining width on the current line (0 = don't wrap).
    /// `block_base` is the parent-line indent governing a block scalar's body.
    fn write_scalar(
        &mut self,
        value: &str,
        style: &ScalarStyle,
        block: BlockScalarHeader<'_>,
        remaining: usize,
        block_base: usize,
    ) {
        match style {
            ScalarStyle::Plain => self.write_plain_scalar(value, remaining),
            // Single-quoted scalars cannot represent control characters, Unicode
            // noncharacters, or (losslessly) newlines — a raw `\0` inside `'…'`
            // is not re-parseable. When a value carries such a char (e.g. a
            // JSON5 single-quoted string holding a control char, whose
            // SingleQuoted style the parser preserves for fidelity), downgrade
            // to double-quoted, which can escape them. Found by the dialect
            // no-panic / re-parse fuzz: from_json5 emitted `'\0'` that
            // re-parse rejected.
            ScalarStyle::SingleQuoted
                if value.contains('\n')
                    || value.chars().any(char::is_control)
                    || value.chars().any(is_yaml_noncharacter) =>
            {
                self.write_double_quoted_scalar(value)
            }
            ScalarStyle::SingleQuoted => self.write_single_quoted_scalar(value),
            ScalarStyle::DoubleQuoted => self.write_double_quoted_scalar(value),
            ScalarStyle::Literal => self.write_literal_scalar(value, block, block_base),
            ScalarStyle::Folded => self.write_folded_scalar(value, block, block_base),
        }
    }

    /// Write one `key: value` pair of a block mapping, including indentation,
    /// the `?` marker for complex keys, and the value emission (block value on
    /// a new line, or inline).
    pub(crate) fn write_mapping_pair(
        &mut self,
        key: &CustomNode,
        value: &CustomNode,
        indent_width: usize,
        depth: usize,
    ) -> Result<(), SerializeError> {
        // Captured before the pair writes anything: writing the key and value resets
        // `pending_tag_insert_at`, and the key's inline note is placed afterwards.
        let pending_before = self.pending_tag_insert_at;
        self.pair_line_start = self.output.len();
        let own_line_start = self.pair_line_start;
        // Where the key's own line starts. Kept apart from `own_line_start`, which names the
        // position the enclosing container's note is filed above: writing the key's leading
        // notes can insert bytes *before* that position (closing a pending tag-only line) and
        // then appends the note lines, so the key line moved. The key's inline note is placed
        // relative to where the key actually landed; using the stale offset put a note
        // mid-line over the pending value (`~: ! ~` + `# b` inserted at the old start), and
        // the resulting `~: ! # b` / `~` line pair was text this reader refuses (crash-76e05a78).
        let mut key_line_start = own_line_start;
        self.block_header_break = None;
        self.tail_slot_is_alias = false;
        // Keys that cannot be spelled compactly: a mapping or a sequence body needs the `?`
        // indicator, and so does an alias — `*x: v` is refused by this engine's own reader
        // ("simple key expected ':'"), and ruamel.yaml's scanner raises on it from 0.19 while
        // 0.18.16 reads it as an empty-tuple key (both measured). The marker is the only form
        // that reads the same everywhere, and the durable refusal is ours, not theirs.
        // A key whose simple spelling cannot reach its `:` inside the reader's window
        // takes the marker too: the reader accepts an explicit key of any length, while
        // re-reading the long simple form fails (the 2026-11-14 `yaml_roundtrip` inputs:
        // 1023-character quoted content, 1025-character plain). The question is shared
        // with `is_compact_item` so neither branch can spell a key the other would mark.
        let explicit_key_marker = key_needs_explicit_marker(key, false);
        // Only the marker branches consult the alias flag, so it is read after the dispatch:
        // the simple-key path — every key of every ordinary document — never asks.
        let alias_key = explicit_key_marker && matches!(key, CustomNode::Alias { .. });

        if explicit_key_marker {
            // Complex key: use ? indicator. A standalone note on the key
            // must precede the `?` marker — serializing the key body
            // mid-line would emit the comment *after* `? ` (spelling
            // `? # a` + an orphaned key node that cannot re-parse). Emit
            // the note ourselves, then strip it from the cloned body.
            //
            // The two lifts compose rather than compete. A marker chain can carry a
            // note on the key node *and* leave a second one riding the first entry
            // of the body, and the reader reports that one at the marker's level too;
            // taking only the key's own note wrote the body note one indent deeper,
            // where the next re-read hoisted it — the emission then settled only on
            // its second round (libFuzzer `yaml_roundtrip` crash-456176be,
            // crash-f8525a9e, crash-c9031de4: `?` + ` ### standab:` + ` ?` +
            // `  # ! y%% yam2:#l: tr` + `  ~: ~`, where the source tree holds the
            // first note on the key mapping and the second on its inner `~` key).
            let mut stripped;
            let hoisted;
            let key_notes = key.leading_comments();
            let key = if !key_notes.is_empty() {
                for comment in key_notes {
                    self.write_note_line(indent_width, &comment.text);
                }
                stripped = strip_leading_comment(key);
                hoisted = hoist_marker_note(&mut stripped);
                &stripped
            } else if is_block_container(key) {
                // The key has no note of its own, but a chain of markers on one line
                // leaves one riding a nested key inside its body, where the reader
                // will not put it back. Bring it up to this marker's line instead.
                // A sequence body has the same problem one level down: the note sits
                // on its first item, the writer puts it above the `- `, and granit
                // reports that line on the sequence instead (see `hoist_marker_note`).
                stripped = key.clone();
                hoisted = hoist_marker_note(&mut stripped);
                &stripped
            } else {
                hoisted = Vec::new();
                key
            };
            for note in &hoisted {
                self.write_hoisted_note_line(indent_width, note.text.as_ref());
            }
            self.write_indent(indent_width);
            self.output.push('?');
            if let CustomNode::Alias { name, .. } = key {
                // Two tokens fit on the marker line, and that is how the source spelled it. An
                // indented body would be legal but would invent a shape the reader never had, so
                // the alias stays on the `?` line and its value may follow `: ` inline.
                self.output.push(' ');
                self.output.push('*');
                self.output.push_str(name);
                self.trailing_note_slot_open = true;
                self.output.push('\n');
            } else {
                self.output.push('\n');
                // The key body lives on its own lines one step deeper than the
                // `?` marker. Starting it mid-line (`? A: …`) pinned the node's
                // first column to the `? ` width while every following line used
                // indent_width, splitting multi-pair / nested keys across two
                // incompatible indents that could not re-parse.
                let body_indent = indent_width + self.indent_mapping;
                self.serialize_node_internal(key, body_indent, body_indent, false, depth + 1)?;
            }
        } else {
            // Simple key
            // Handle standalone comments before the key (every note in the stack,
            // in source order). `has_notes` keeps the note-free case off the
            // normalised view: it is every simple key of every document.
            if key.has_notes() {
                for comment in key.leading_comments() {
                    // Through `write_note_line`, not a hand-rolled `# ` write: that is
                    // where a pending tag-only line gets closed, and a key note printed
                    // straight after `bg: !:` is otherwise swallowed by that value
                    // (libFuzzer `yaml_roundtrip` crash-c5b367d3).
                    self.write_note_line(indent_width, &comment.text);
                }
            }
            // `write_note_line` is where a pending tag-only line gets closed, and that
            // close inserts its `~` before this pair's line; every note line it appended
            // sits above the key too. The key line starts here now.
            key_line_start = self.output.len();
            self.write_indent(indent_width);
            self.write_scalar_for_key(key, false);
        }

        if explicit_key_marker {
            // The key body always ended its line (`serialize_node_internal`
            // terminates with `\n`), so the value marker needs its own line
            // aligned with the `?` indicator — pushing `:` bare would land it
            // at column 0 and close any enclosing collection.
            self.write_indent(indent_width);
        }
        self.output.push(':');

        // Where a simple key's trailing note may still be written: the end of the
        // `key:` line once the value has moved down to a line of its own, or (by
        // default) the end of whatever line the pair finishes on. Without the first
        // case the note lands on the value's line, where a reader reports it as the
        // *value's* leading note for a tag-only scalar — the note then changes owner
        // every round and the emission never settles.
        let mut key_note_at: Option<usize> = None;

        // Check if value needs to be on next line
        if (is_block_container(value)
            || value.leading_comment().is_some() && !Self::is_empty_container(value))
            || (explicit_key_marker && !alias_key)
        {
            // Write a block container's anchor/tag after the colon: only
            // block-style Mapping / Sequence suppress their own header in
            // value context (`write_container_node`'s non-flow branch), so
            // only those need the parent to pre-emit it. A flow container
            // (`!tag [..]`) always writes its own header on its line even in
            // value context — pre-emitting for it duplicated the tag
            // (`a: !a` … `!a [0]`) and the text could not re-parse. Scalar /
            // Null nodes likewise still write their own anchor+tag on the
            // node line — pre-emitting for those duplicated the header
            // (`A: !a` … `!a null`) and a standalone comment landed
            // between the two halves. An empty block container reaches the
            // next-line branch only under a complex key, and now writes its
            // own anchor/tag in `write_container_node`, so pre-emitting would
            // duplicate it (`: !a` … `!a {}`).
            if writes_header_where_reader_sees_it(value.anchor(), value.tag(), || {
                is_block_container(value)
            }) {
                if let Some(anchor_name) = value.anchor() {
                    self.output.push_str(" &");
                    self.output.push_str(anchor_name);
                }
                if let Some(t) = value.tag() {
                    self.output.push(' ');
                    self.output.push_str(&Self::yaml_tag_text(t));
                }
            }
            self.output.push('\n');
            key_note_at = Some(self.output.len() - 1);
            let child_indent = indent_width + self.indent_mapping;
            // The header lands on its own line, but a block scalar's indentation
            // indicator is still measured from the pair, as every reader does —
            // `block_base` is that parent column, not `child_indent`.
            self.serialize_node_internal(value, child_indent, indent_width, true, depth + 1)?;
        } else {
            self.output.push(' ');
            // Inline value: the header shares the `key:` line, so a block
            // body must be measured from the pair indent, not from zero.
            self.serialize_node_internal(value, 0, indent_width, true, depth + 1)?;
        }

        // granit attaches a note that trails a simple key to *that key* node, but
        // once the pair is written as `key: value` there is no spelling for a
        // comment between the key and its `:` — YAML puts a trailing note after the
        // value, and re-reading hands it to the value node. The note used to be
        // dropped outright (`? a # note` + `: b` emitted `a: b`); it now rides the
        // only slot a reader can report it from, so it survives the round trip and
        // the line is stable because the next parse agrees on that position. One line
        // has one trailing slot, and complex keys are left alone, their notes travel
        // with the `?` body.
        if !explicit_key_marker {
            let key_note = match key {
                CustomNode::Scalar { meta, .. } | CustomNode::Null { meta, .. } => meta
                    .comment()
                    .filter(|c| !c.standalone)
                    .map(|c| c.text.clone()),
                _ => None,
            };
            if let Some(text) = key_note {
                // The question is the pair line's slot, not the value's note. A value whose body
                // starts below - a leading note forces that - leaves the pair line free, so the key's
                // note can ride it, and asking the value instead made the note move on the second
                // round (quality-ledger (ds)). For a container the one exception is the merge key:
                // `<<: # note` over a body on the next line reads back as a *literal* key while the
                // same note above the pair keeps the merge (crash-69931a77), so only there does a
                // container keep its note above. A pending tag-only line is still open, so a comment
                // there is read as the value's leading note.
                let body_below_leaves_the_line = key_note_at.is_some()
                    && !self.pending_line_is_last()
                    && (matches!(value, CustomNode::Scalar { .. } | CustomNode::Null { .. })
                        || !crate::parser::yaml::merge::is_merge_key(key));
                // A merge key over a container written below must keep its note above the pair,
                // whatever note the value carries: `<<: # note` reads back as a literal key, while
                // the same note above the pair keeps the merge (crash-69931a77). The value's own
                // note may not decide the slot, because a re-read can move that note from the
                // parent container onto the value and flip the placement on the next emission
                // (GitHub issue #800, `<<: #:` over a noted sequence body).
                let merge_over_body = key_note_at.is_some() && pair_line_slot_owner(key, value);
                if (body_below_leaves_the_line || (value.comment().is_none() && !merge_over_body))
                    && self.output.ends_with('\n')
                {
                    let fallback = key_note_at.unwrap_or(self.output.len() - 1);
                    let at = self
                        .note_slot_on_pair_line(key_line_start)
                        .unwrap_or(fallback);
                    self.insert_note_at(at, &note_line("  ", &text));
                } else {
                    // One line, one trailing slot. A note line above the pair is not a
                    // fallback of convenience: measured against the reader, a comment line
                    // written directly above a key belongs to that key, so the note keeps
                    // its owner instead of disappearing (`a: 1` + `# K` + `b: 2  # V` reads
                    // back with `K` on `b`). A pending tag-only line directly above is the
                    // exception that has to be closed first, or the note becomes that
                    // value's leading note instead (`bg: !:` + `<<: #*b`).
                    let above = self.close_captured_pending_line(pending_before, key_line_start);
                    self.note_line_above(above, &text);
                }
            }
        }

        // The field's reader, `note_line_above_last_pair`, runs one level up after this
        // pair returns: a block value (a sequence item especially) writes its own starts
        // into the field, so restoring the pair's line on the way out keeps an enclosing
        // mapping's note above the pair that ended *its* block rather than a descendant's
        // dash line, where the reader hands the note to that descendant (ledger (ep)).
        self.pair_line_start = own_line_start;

        Ok(())
    }

    /// Write one `- ` item of a block sequence, keeping the compact inline
    /// form for plain mappings on the dash line.
    pub(crate) fn write_sequence_item(
        &mut self,
        item: &CustomNode,
        indent_width: usize,
        depth: usize,
        enclosing_header: Option<usize>,
    ) -> Result<(), SerializeError> {
        // Three note slots that `write_mapping_pair` respects are unreachable from this
        // hand-rolled line, and all three have to be written here:
        //
        // * the item's own leading stack, which only a line above the dash can hold — by the
        //   time the loop below runs, `- ` is already open on the key's line;
        // * a *later* pair's key leading stack, which goes at the pair's own indent (a first
        //   pair's key never owns one: measured across twelve crafted shapes, the reader
        //   hands such a note to the item or to the enclosing sequence);
        // * a key's inline note, which rides its pair line.
        //
        // Measured once: `is_compact_item` walks every pair, and this is a hot path, so the
        // branch below reuses one answer rather than asking twice.
        let compact = is_compact_item(item);
        // The first item of a headed container starts the gap's first line, so a note it cannot
        // keep above its own dash targets the outermost header of the chain. A later item is not
        // that line and is passed no target.
        self.pair_line_start = self.output.len();
        self.tail_slot_is_alias = false;
        // Captured before this item writes anything: the line directly above belongs to the item
        // before it, and an empty tagged scalar there leaves a tag-only line still open. A note this
        // item has to place above its own dash would land under that line and be read back as that
        // value's leading note, so the close runs first — the same remedy the pair paths apply
        // (libFuzzer `edit_yaml` crash-beb3428d: `- &a0 !!ss:` / `# fuzz 47` settled only after a
        // round, as `- &a0 !!ss: ~`).
        let pending_above = self.pending_tag_insert_at;
        // `has_notes` first, as every writer here does: it is two discriminant tests and
        // never dereferences the boxed `NodeDecor`, while `leading_comments` builds the
        // normalised view — and a note-free item is the common case.
        //
        // A scalar or flow item's stack goes above its dash; a block container keeps its own
        // below. Below the dash, the note lines sit where the reader has not yet resolved the
        // entry's value, so it buffers them until it does — and refuses past granit's
        // `max_buffered_comment_events` (96): a scalar item carrying 100 leading notes emitted
        // 100 lines below its dash and failed to re-parse ("too many consecutive comments
        // before resolving collection entry", libFuzzer `yaml_roundtrip` crash-c5f32014). A
        // block body's stack cannot move up: above the dash the reader reports it on the
        // enclosing sequence, and the next emission hoists it a level. Empty containers stay
        // out — their notes are demoted to inline by the writers below, since a bare `{}`/`[]`
        // cannot hold a line of its own.
        let hoisted_notes = item.has_notes()
            && (compact || (!Self::is_empty_container(item) && !is_block_container(item)));
        if hoisted_notes {
            let stack = item.leading_comments();
            for comment in stack {
                // `write_hoisted_note_line`, not `write_note_line`: when this item is the
                // first of a headed container the tail is the gap under that container's
                // `&a` / `!tag` line, and a note written there re-reads as the *header's*
                // leading note, so the second emission lifts it above the header. Measured
                // on `fuzz/seeds/edit_yaml/former-crash-fb62e776.seed` after the edit
                // script turns the item into a flow sequence: `- ` / `  !fuzz6 ` /
                // `  # fuzz 47` / `  - &a0 [{}]` settled only on its second round. With no
                // header above, `write_hoisted_note_line` appends exactly where
                // `write_note_line` did.
                self.write_hoisted_note_line(indent_width, &comment.text);
            }
            // The child's prologue would print this stack again; the count lets
            // `write_note_line` drop exactly those lines and nothing deeper. Set
            // only here, so a note-free item stores nothing; a compact item never
            // reaches the child's prologue, so its count stays zero and a later
            // pair's key notes are not swallowed.
            if !compact {
                self.suppress_leading_notes = stack.len();
            }
        }
        // Where the dash line begins, after any note lines written above it: an item's own
        // inline note that cannot claim the tail slot goes here, one line up.
        let dash_line_start = self.output.len();
        self.write_indent(indent_width);
        self.output.push_str("- ");

        if compact {
            // Compact form: `- key: value` with subsequent keys
            // indented to align under the first key. Only when the
            // mapping carries no anchor or tag and every key/value can
            // share the dash line.
            let CustomNode::Mapping { pairs, meta, .. } = item else {
                return Err(SerializeError::Internal("is_compact_item on non-mapping"));
            };
            for (pi, (key, value)) in pairs.iter().enumerate() {
                // Captured before this pair writes anything; see
                // `close_captured_pending_line`.
                let pending_before = self.pending_tag_insert_at;
                // Compact key column is where the first key landed on the dash line —
                // dash indent + the two bytes of `- `. Not `indent_sequence`: that step
                // moves a *block* body off its indicator, while this mapping's keys all
                // share the column after `- `, and a deeper continuation line does not
                // parse (`indent_sequence: 4` emitted `- ~: ~` over a 4-space second
                // pair, refused as "mapping values are not allowed in this context").
                let key_base = indent_width + 2;
                // The first pair shares the dash line, so its own start is that line —
                // everything after the last break written so far. Later pairs begin here.
                let own_line_start = if pi == 0 {
                    self.output.rfind('\n').map_or(0, |k| k + 1)
                } else {
                    self.output.len()
                };
                if pi > 0 {
                    // Same slot rule as `write_mapping_pair`: every note in the stack, in
                    // source order, on a line of its own at the pair's indent.
                    if key.has_notes() {
                        for comment in key.leading_comments() {
                            self.write_note_line(key_base, &comment.text);
                        }
                    }
                    self.write_indent(key_base);
                } else if key.has_notes() {
                    // The first pair has no line of its own to put notes on - it shares the
                    // dash - so they go above the item's line. `write_mapping_pair` prints a
                    // simple key's notes for every pair; this loop only printed them from the
                    // second one on, which is how `- null: 'x'` lost a `# 2` the key carried.
                    for comment in key.leading_comments() {
                        let text = comment.text.to_string();
                        let above =
                            self.close_captured_pending_line(pending_before, own_line_start);
                        self.note_line_above(above, &text);
                    }
                }
                self.block_header_break = None;
                self.write_scalar_for_key(key, false);
                self.output.push(':');
                self.output.push(' ');
                self.serialize_node_internal(value, 0, key_base, true, depth + 1)?;

                // The loop hand-rolls the `key: value` line, and until now it hand-rolled
                // only the text: a note granit attaches to a simple key had no slot here,
                // so `- a: !   # n` emitted `- a: ! ` and the note was gone from the first
                // round — silent data loss rather than a relocation. Same rule as
                // `write_mapping_pair`: the note rides the line it belongs to, and the
                // value keeps the slot when it carries a note of its own.
                //
                // Ordered for the hot path: a plain field test on the key decides whether
                // to look any further, so a note-free pair costs one `Option` check rather
                // than two method calls plus a tail scan.
                let key_note = match key {
                    CustomNode::Scalar { meta, .. } | CustomNode::Null { meta, .. } => {
                        meta.comment().filter(|c| !c.standalone)
                    }
                    _ => None,
                };
                if let Some(note) = key_note {
                    if value.comment().is_none() && self.output.ends_with('\n') {
                        let at = self
                            .note_slot_on_pair_line(own_line_start)
                            .unwrap_or(self.output.len() - 1);
                        self.insert_note_at(at, &note_line("  ", &note.text));
                    } else {
                        let above =
                            self.close_captured_pending_line(pending_before, own_line_start);
                        self.note_line_above(above, &note.text);
                    }
                }
            }
            // The item's own inline note has two homes the reader reports it back from: the
            // tail slot of the last pair line, or — when the pair loop claimed that slot — a
            // line of its own above the dash. What has no home is the break *after* the dash:
            // `- \n  a: 1  # n` re-reads the note as the pair's, and the next emission takes
            // the compact line, so the text moved (libFuzzer `edit_yaml` crash-61474da6).
            if let Some(c) = meta
                .comment()
                .filter(|c| !c.standalone)
                .filter(|c| note_is_writable(c))
            {
                if self.trailing_note_slot_open
                    && self.output.ends_with('\n')
                    && !self.tail_line_has_note()
                {
                    self.output.pop();
                    self.output.push_str("  # ");
                    push_note_text(&mut self.output, &c.text);
                    self.output.push('\n');
                    self.trailing_note_slot_open = false;
                } else {
                    // Above the dash is between a header and the body when this item is the
                    // first of an anchored sequence, and the reader files a note there as the
                    // sequence's leading note - the second emission hoists it above the header
                    // (libFuzzer `edit_yaml` crash-2fc59020). Above the header is that slot,
                    // and the outermost header of a headed chain is where the hoist ends.
                    let at = self.close_captured_pending_line(
                        pending_above,
                        enclosing_header.unwrap_or(dash_line_start),
                    );
                    self.note_line_above(at, &c.text);
                }
            }
        } else if !Self::is_empty_container(item) && is_block_container(item) {
            // An empty block container never takes this branch: `{}` / `[]` have no block
            // spelling, so a line of their own re-reads as a *flow* node and the next
            // emission inlines it — `pbt::tests::prop_mapping_order_preserved` caught that
            // on main (`- ` / `    {}` then `- {}`). On the dash line is the fixed point,
            // and the same holds when the item carries a note: `- \n  {}  # cn` settles only
            // once the note has come up to the dash line too.
            self.output.push('\n');
            let child_indent = indent_width + self.indent_sequence;
            // The first item of a headed chain hands the gap on to the container it starts,
            // whose own first item may extend the chain. Only a block container reaches this
            // branch, and only a block container consumes it.
            if let Some(start) = enclosing_header {
                self.enclosing_header_start = Some(start);
            }
            // As for the mapping value above: the indicator a block scalar on this
            // line carries is relative to the dash, not to the item's own column.
            // A body's own note stack stays below the dash: above it the reader reports
            // the note on the enclosing sequence, and the next emission hoists it a level.
            self.serialize_node_internal(item, child_indent, indent_width, false, depth + 1)?;
        } else {
            // For simple items (including flow-style containers),
            // they go on the same line as the dash. Don't pass
            // indent_width to avoid extra indentation; a block body still
            // hangs off the dash line, so the base is the dash indent.
            // A hoisted stack is already on the lines above, and the count set
            // there keeps this call from printing it a second time.
            self.serialize_node_internal(item, 0, indent_width, false, depth + 1)?;
        }

        Ok(())
    }

    /// Write a scalar formatted as a mapping key.
    fn write_scalar_for_key(&mut self, node: &CustomNode, flow: bool) {
        // A mapping key carries the same node properties as a value: granit
        // attaches an anchor/tag that precede a simple key to that key node, so
        // the emitter must write them too. Dropping them lost the metadata on
        // re-parse (libFuzzer `yaml_roundtrip` crash-62bcff6f: `&f& !&&f&&&  :`,
        // whose empty key held both an anchor and a tag). Complex keys already
        // route through `serialize_node_internal`, which emits properties, so
        // this covers only the scalar / null paths here.
        if let Some(meta) = match node {
            CustomNode::Scalar { meta, .. } | CustomNode::Null { meta, .. } => Some(meta),
            _ => None,
        } {
            self.write_anchor_tag(meta);
        }
        match node {
            CustomNode::Scalar {
                value,
                style: ScalarStyle::Plain,
                ..
            } => {
                if value.is_empty() {
                    // An unquoted empty key re-reads as the null `~` scalar, not
                    // an empty string — quote it to keep the value faithful.
                    self.output.push_str("\"\"");
                } else if flow && flow_plain_unsafe(value) {
                    // `,`/`[`,`]`,`{`,`}` end a plain token inside a flow
                    // collection; quoting is the only lossless escape.
                    self.write_double_quoted_scalar(value);
                } else if is_short_alphanumeric(value) {
                    self.output.push_str(value);
                } else {
                    self.write_plain_scalar(value, 0);
                }
            }
            CustomNode::Scalar {
                value,
                style,
                chomping,
                block_indent,
                ..
            } => {
                // A key line cannot host a block scalar header either: the
                // body would collide with the `:` and the mapping structure.
                // Quote it, same normalization as flow values.
                let style = match style {
                    ScalarStyle::Literal | ScalarStyle::Folded => &ScalarStyle::DoubleQuoted,
                    other => other,
                };
                // `style` is no longer a block style, so the indentation
                // indicator never reaches the writer here.
                self.write_scalar(
                    value,
                    style,
                    BlockScalarHeader {
                        chomping,
                        indent: *block_indent,
                        comment: None,
                    },
                    0,
                    0,
                )
            }
            _ => {
                self.output.push_str("null");
            }
        }
    }

    /// Write a plain scalar, quoting if necessary.
    /// `remaining` is the remaining width on the current line (0 = don't wrap).
    fn write_plain_scalar(&mut self, value: &str, remaining: usize) {
        write_plain_scalar(&mut self.output, value, remaining, self.width);
    }

    /// Write a single-quoted scalar (single quotes escaped by doubling).
    fn write_single_quoted_scalar(&mut self, value: &str) {
        write_single_quoted_scalar(&mut self.output, value);
    }

    /// Write a double-quoted scalar with escape sequences.
    fn write_double_quoted_scalar(&mut self, value: &str) {
        write_double_quoted_scalar(&mut self.output, value);
    }

    /// Emit a block scalar header: the `|`/`>` sigil, the chomping indicator
    /// and — when the source pinned one — the explicit indentation indicator.
    /// Order follows the spec (`c-b-block-header`): chomping precedes
    /// indentation, so a stripped, explicitly indented scalar is `|-2`.
    fn write_block_header(
        &mut self,
        sigil: char,
        block: BlockScalarHeader<'_>,
        chomping: &Chomping,
    ) {
        self.output.push(sigil);
        self.output.push_str(match chomping {
            Chomping::Strip => "-",
            Chomping::Clip => "",
            Chomping::Keep => "+",
        });
        if let Some(indent) = block.indent.filter(|n| (1..=9).contains(n)) {
            self.output.push((b'0' + indent) as char);
        }
        if let Some(text) = block.comment {
            // The comment rides the header line: a comment on the line after
            // `|`/`>` would be absorbed into the block content on re-read
            // (libFuzzer `yaml_roundtrip` crash-cfb3fa83).
            self.output.push_str("  # ");
            push_note_text(&mut self.output, text);
        }
    }

    /// Write a literal block scalar (`|`) with its block header.
    fn write_literal_scalar(
        &mut self,
        value: &str,
        block: BlockScalarHeader<'_>,
        block_base: usize,
    ) {
        let auto_width = self.block_width(block_base, block.indent);
        let first_text_line = value.lines().find(|l| !l.is_empty()).unwrap_or("");
        let no_content_line = first_text_line.is_empty();
        let chomping = effective_chomping(value, block.chomping, no_content_line);
        // Mirror the folded writer: when the first content line itself begins
        // with a blank, granit's auto-indent detection would take that deeper
        // column as the block indent and read the shallower following lines as
        // a dedent (ending the block / erroring on re-parse) — libFuzzer
        // `yaml_roundtrip` crash-e432d4b8 (`|1` whose explicit indicator the AST
        // dropped, leaving a value like ` 1|l\n:t\n`). Force the indicator so
        // detection is skipped and the leading blanks stay content. The same
        // resolved indent feeds `write_base_indent` so header and body agree.
        let force_indicator = block.indent.is_none() && first_text_line.starts_with([' ', '\t']);
        let indent = if no_content_line {
            // Neither an empty nor an all-break body can carry a recoverable
            // indentation indicator: on re-parse granit drops it (there is no content
            // line to measure the indent against), so emitting `|N` drifts to `|` the
            // next round (libFuzzer `yaml_roundtrip` crash-d4ea8a23, and the `\r\r#`
            // shape that also decayed the value). Emit the bare sigil so the shape is
            // idempotent.
            None
        } else if force_indicator {
            Some((auto_width - block_base) as u8)
        } else {
            block.indent
        };
        let header = BlockScalarHeader {
            chomping: &chomping,
            indent,
            comment: block.comment,
        };
        self.write_block_header('|', header, &chomping);
        if value.is_empty() {
            // With no body line the header line is the whole emission, and the
            // caller's terminator closes it. A newline here would be a blank body
            // line, which `|+` reads back as "\n" (crash-469125e3's sibling claim).
            self.block_header_break = None;
        } else {
            self.output.push('\n');
            self.record_block_header_break();
            self.write_base_indent(value, block_base, indent);
        }
    }

    fn write_folded_scalar(
        &mut self,
        value: &str,
        block: BlockScalarHeader<'_>,
        block_base: usize,
    ) {
        let auto_width = self.block_width(block_base, block.indent);
        let first_text_line = value.lines().find(|l| !l.is_empty()).unwrap_or("");
        let no_content_line = first_text_line.is_empty();
        let chomping = effective_chomping(value, block.chomping, no_content_line);
        // granit's folded read map (measured against its scanner):
        //   - k blank lines before a NORMAL continuation line re-read as k '\n'
        //     (the break before them folds away);
        //   - a MORE-INDENTED continuation line keeps its own leading break, so
        //     k blanks there re-read as k + 1 - one blank less is needed for a
        //     given run;
        //   - k blanks right after the header are k leading newlines.
        // A first content line that itself begins with a blank would also be
        // eaten by granit's auto-indent detection, so force an explicit
        // indentation indicator in that case (with it set, detection is skipped
        // and the leading blanks stay content). Run-consumed segments mean an
        // empty segment can only ever be the leading one.
        let force_indicator = block.indent.is_none() && first_text_line.starts_with([' ', '\t']);
        let width = auto_width;
        let header = BlockScalarHeader {
            chomping: &chomping,
            indent: if no_content_line {
                // Neither an empty nor an all-break folded body can carry the
                // indentation indicator on re-parse, so emitting `>N` drifts to `>`
                // next round (mirror of the literal writer; libFuzzer `yaml_roundtrip`
                // crash-d4ea8a23 family).
                None
            } else if force_indicator {
                Some((width - block_base) as u8)
            } else {
                block.indent
            },
            comment: block.comment,
        };
        self.write_block_header('>', header, &chomping);
        if value.is_empty() {
            // Mirror of the literal writer: the caller's terminator closes the
            // header line, and no body line exists for a note to ride.
            self.block_header_break = None;
        } else {
            self.output.push('\n');
            self.record_block_header_break();
        }
        let mut rest = value;
        let mut started = false;
        loop {
            let nl = match rest.find('\n') {
                Some(k) => k,
                None => {
                    if !rest.is_empty() {
                        self.write_indent(width);
                        self.output.push_str(rest);
                    }
                    break;
                }
            };
            let line = &rest[..nl];
            let mut r = 1usize;
            while rest[nl + r..].starts_with('\n') {
                r += 1;
            }
            let after = &rest[nl + r..];
            let this_more_indented = line.starts_with([' ', '\t']);
            if !line.is_empty() {
                self.write_indent(width);
                self.output.push_str(line);
            }
            // granit's fold rule keys on `leading_blank`/`trailing_blank`: a
            // more-indented line (starting with a blank) both keeps its own
            // leading break un-folded AND sets `leading_blank`, so the break on
            // the line AFTER it is likewise kept. The break we are about to
            // emit sits between the line just written (`this_more_indented`, a
            // more-indented line keeps the break after it) and the next content
            // line (`next_more_indented`, whose leading break is kept). A run of
            // r newlines therefore needs no blank padding (just r physical
            // newlines) when either neighbour is more-indented; only a fold
            // between two plain text lines costs the extra break (r + 1).
            // Leading runs have no prior text line and trailing runs defer to
            // `write_scalar_node`.
            let had_text = started || !line.is_empty();
            if !line.is_empty() {
                started = true;
            }
            let next_more_indented = after.starts_with([' ', '\t']);
            let newlines = if after.is_empty() {
                r - 1
            } else if !had_text || this_more_indented || next_more_indented {
                r
            } else {
                r + 1
            };
            for _ in 0..newlines {
                self.output.push('\n');
            }
            if after.is_empty() {
                break;
            }
            rest = after;
        }
    }

    /// Content column of a block body: the explicit indicator wins, else one
    /// indent step below the header line - the same rule `write_base_indent`
    /// uses for literal blocks (parsed block content is stored de-indented,
    /// so sniffing the value for leading spaces would scan the whole body for
    /// nothing). Keep the two writers in lockstep.
    fn block_width(&self, block_base: usize, explicit_indent: Option<u8>) -> usize {
        match explicit_indent.filter(|n| (1..=9).contains(n)) {
            Some(n) => block_base + n as usize,
            None => block_base + self.indent_size,
        }
    }

    /// Write each line of the block scalar content with base indentation appended.
    /// Writes directly to output (no intermediate Vec or join); indentation goes
    /// through the memoized `write_indent` cache instead of a fresh `repeat()`
    /// allocation per block scalar. The body sits one step deeper than the line
    /// carrying the `|`/`>` header, wherever that line lives (top level, a
    /// nested pair, after a dash).
    ///
    /// `explicit_indent` is the source's indentation indicator, which is
    /// relative to the *parent* line, not to `self.indent_size`. It has to win:
    /// the indicator is already on the wire, and if the body did not land at
    /// exactly `block_base + n` the reader would derive a different content
    /// indent and silently change the value. A body whose first line is deeper
    /// than the rest (`|2` over `[1, 2, 3]` / `  `) is the case that needs it —
    /// auto-detection alone would see the deeper first line and misread the
    /// shallower one as a dedent. Values carrying an out-of-range indicator
    /// (only reachable from hand-built ASTs) fall back to `indent_size`, whose
    /// number the header above did not print, so the two stay consistent.
    fn write_base_indent(&mut self, value: &str, block_base: usize, explicit_indent: Option<u8>) {
        let width = match explicit_indent.filter(|n| (1..=9).contains(n)) {
            Some(n) => block_base + n as usize,
            None => block_base + self.indent_size,
        };
        let mut first = true;
        for line in value.lines() {
            if !first {
                self.output.push('\n');
            }
            if !line.is_empty() {
                self.write_indent(width);
                self.output.push_str(line);
            }
            first = false;
        }
    }

    /// A member's note inside a flow container, written on the line the member ends.
    ///
    /// `#` closes its line, so the rest of the pair starts on the next one at `flow_column` — the
    /// column just past the bracket that opened this container. Measured: the reader accepts any
    /// column for a closing bracket or a following `, `, but refuses a *value* at column 0 when the
    /// container opened mid-line (`k: {` / `- {`), which is "wrongly indented flow collection
    /// continuation". One deeper than the bracket satisfies every context, including a block item
    /// whose dash already owns the shallower columns.
    fn write_flow_note(&mut self, gap: &str, note: &Comment, flow_column: usize) {
        self.output.push_str(gap);
        self.output.push_str("# ");
        push_note_text(&mut self.output, &note.text);
        self.output.push('\n');
        self.write_indent(flow_column);
        self.trailing_note_slot_open = false;
    }

    /// Write one pair of a flow mapping: `key: value`, or `? *x : value` for an alias key.
    ///
    /// Both flow writers route through here so the marker rule lives once — it is the same rule
    /// the block path applies in `write_mapping_pair`, and the compact `*x: v` is refused when
    /// read back (`simple key expected ':'`), while `{? *x : v}` is measured readable.
    fn write_flow_pair(
        &mut self,
        key: &CustomNode,
        value: &CustomNode,
        depth: usize,
        flow_column: usize,
    ) -> Result<(), SerializeError> {
        // Read through the note's own slot first: the reader attaches a note that ends the key's
        // line to the key, so a key note cannot be written after the value.
        let key_note = flow_member_note(key);
        match key {
            CustomNode::Alias { name, .. } => {
                self.output.push_str("? *");
                self.output.push_str(name);
                // The space before the colon belongs to the marker form: `*x:` reads back as an
                // alias named `x:`, which resolves to no anchor at all.
                self.output.push_str(" :");
            }
            CustomNode::Mapping { .. } | CustomNode::Sequence { .. } => {
                self.output.push_str("? ");
                self.serialize_flow_value(key, depth + 1)?;
                self.output.push(':');
            }
            other if key_needs_window_marker(other, true) => {
                // The window is enforced in flow mappings too — `{"a"×1023: 1}` is refused
                // — and the marker form is the only spelling that reads back at any length
                // (`{? "a"×2000: 1}` measured).
                self.output.push_str("? ");
                self.write_scalar_for_key(other, true);
                self.output.push(':');
            }
            other => {
                self.write_scalar_for_key(other, true);
                self.output.push(':');
            }
        }
        match key_note {
            Some(note) => self.write_flow_note(" ", note, flow_column),
            None => self.output.push(' '),
        }
        self.serialize_flow_value(value, depth + 1)?;
        if let Some(note) = flow_member_note(value) {
            self.spell_empty_flow_body(value);
            self.write_flow_note("  ", note, flow_column);
        }
        Ok(())
    }

    /// Spell a member's body when the text just written left nothing on the line.
    ///
    /// A plain scalar with empty text renders as nothing, so a tag in front of it makes the member a
    /// *tag-only* entry — and a note written after that has no value to attach to on the line: the
    /// reader hands it to the enclosing pair, and the next emission moves the tag behind it. That
    /// second round is the drift `edit_yaml` catches as "an edit's emission did not settle"; measured,
    /// `{a: !t   # n` re-reads as `{a: # n` + `!t }` while `{a: !t ''  # n` re-reads as the tree it
    /// came from. The empty scalar keeps its value either way — `''` is the same text written
    /// quoted — so the spelling is decided by what the line has to hold.
    ///
    /// Only for a node whose tag suppresses resolution. Without one the body was already spelled by
    /// the scalar writers' own empty-plain branch, and asking this twice would write `~ ''`.
    fn spell_empty_flow_body(&mut self, value: &CustomNode) {
        if let CustomNode::Scalar {
            value: text,
            style: ScalarStyle::Plain,
            meta,
            ..
        } = value
            && text.is_empty()
            && meta.tag().is_some()
        {
            self.output.push_str("''");
        }
    }

    /// Write one element of a flow sequence, with the note its slot can still hold.
    fn write_flow_item(
        &mut self,
        item: &CustomNode,
        depth: usize,
        flow_column: usize,
    ) -> Result<(), SerializeError> {
        self.serialize_flow_value(item, depth + 1)?;
        if let Some(note) = flow_member_note(item) {
            self.spell_empty_flow_body(item);
            self.write_flow_note("  ", note, flow_column);
        }
        Ok(())
    }

    /// Column just past the bracket that was written last, i.e. where a line broken by a member
    /// note has to continue. Read off the buffer's current line, so a container that begins its own
    /// line and one that follows `k: ` or `- ` both land one deeper than their bracket.
    fn column_after_open(&self) -> usize {
        let line_start = self.output.rfind('\n').map_or(0, |i| i + 1);
        self.output.len() - line_start
    }

    fn serialize_flow_value(
        &mut self,
        node: &CustomNode,
        depth: usize,
    ) -> Result<(), SerializeError> {
        if depth >= self.max_depth {
            return Err(SerializeError::MaxDepthExceeded(DepthError(self.max_depth)));
        }

        match node {
            CustomNode::Scalar {
                value,
                style,
                meta,
                chomping,
                block_indent,
                ..
            } => {
                if meta.anchor().is_some() || meta.tag().is_some() {
                    self.write_anchor_tag(meta);
                }
                // The same hole an empty plain scalar leaves after a dash or a colon, answered the
                // same way — asked before the downgrade, which is about a style the text can carry.
                if value.is_empty() && matches!(style, ScalarStyle::Plain) && meta.tag().is_none() {
                    self.output.push('~');
                    return Ok(());
                }
                // A block scalar (`|` / `>`) cannot live inside a flow
                // collection — its body needs a dedicated, deeper-indented
                // region that flow syntax has no room for. Downgrade to a
                // double-quoted scalar so the emitted text always re-parses
                // (the value survives; only the lost style is normalized,
                // exactly like ruamel/PyYAML do for block scalars in flow).
                let style = match style {
                    ScalarStyle::Literal | ScalarStyle::Folded => &ScalarStyle::DoubleQuoted,
                    // Flow indicators end a plain token mid-scalar, not just
                    // at its start — `needs_double_quoted` only guards the
                    // block-context spelling.
                    ScalarStyle::Plain if flow_plain_unsafe(value) => &ScalarStyle::DoubleQuoted,
                    other => other,
                };
                self.write_scalar(
                    value,
                    style,
                    BlockScalarHeader {
                        chomping,
                        indent: *block_indent,
                        comment: None,
                    },
                    self.width,
                    0,
                );
            }
            CustomNode::Null { meta, .. } => {
                if meta.anchor().is_some() || meta.tag().is_some() {
                    self.write_anchor_tag(meta);
                }
                self.output.push_str("null");
            }
            CustomNode::Mapping { pairs, meta, .. } => {
                if meta.anchor().is_some() || meta.tag().is_some() {
                    self.write_anchor_tag(meta);
                }
                self.output.push('{');
                let flow_column = self.column_after_open();
                for (i, (key, value)) in pairs.iter().enumerate() {
                    if i > 0 {
                        self.output.push_str(", ");
                    }
                    self.write_flow_pair(key, value, depth, flow_column)?;
                }
                self.output.push('}');
            }
            CustomNode::Sequence { items, meta, .. } => {
                if meta.anchor().is_some() || meta.tag().is_some() {
                    self.write_anchor_tag(meta);
                }
                self.output.push('[');
                let flow_column = self.column_after_open();
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        self.output.push_str(", ");
                    }
                    self.write_flow_item(item, depth, flow_column)?;
                }
                self.output.push(']');
            }
            CustomNode::Alias { name, .. } => {
                self.output.push('*');
                self.output.push_str(name);
            }
        }
        Ok(())
    }
}

// Shared scalar-formatting helpers used by both [`Serializer`] (the AST path)
// and the Python-side `DirectWriter` fast path. Operating on a caller-owned
// `String` keeps them crate-agnostic and stops the two mirror implementations
// from drifting. Output is byte-identical to the previous serializer methods.
//
// `remaining` is the remaining width on the current line (0 disables the
// first-line wrap); `width` is the full wrap width used for continuations.

/// Append `value` to `out` as a single-quoted YAML scalar (quotes doubled).
pub fn write_single_quoted_scalar(out: &mut String, value: &str) {
    out.push('\'');
    for c in value.chars() {
        if c == '\'' {
            out.push_str("''");
        } else {
            out.push(c);
        }
    }
    out.push('\'');
}

/// Whether `c` is a Unicode noncharacter (U+FFFE/U+FFFF and the plane-end
/// twins U+1FFFE…U+10FFFF). granit-parser rejects these even inside quoted
/// scalars, so they must always be escaped.
// `is_yaml_noncharacter` now lives in the shared `pyrs-schema` crate (used by
// both the scalar resolvers and the YAML emitter); re-exported here so
// `crate::serializer::is_yaml_noncharacter` callers keep resolving.
pub use pyrs_schema::is_yaml_noncharacter;

/// Lower-case hex digits, matching the `%{b:02x}` spelling the round-trip tests
/// and the committed fuzz seeds pin.
const ASCII_HEX: [char; 16] = [
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'a', 'b', 'c', 'd', 'e', 'f',
];

/// Build a byte-membership table from `extra`, with every ASCII alphanumeric
/// already set — so a tag suffix scan is one indexed load per byte instead of an
/// alphanumeric test plus a linear slice search.
const fn safe_table(extra: &[u8]) -> [bool; 128] {
    let mut table = [false; 128];
    let mut i = 0usize;
    while i < 128 {
        table[i] = (i as u8).is_ascii_alphanumeric();
        i += 1;
    }
    let mut j = 0usize;
    while j < extra.len() {
        table[extra[j] as usize] = true;
        j += 1;
    }
    table
}

/// Membership test that keeps non-ASCII (and anything past the table) out.
#[inline]
fn lookup(table: &[bool; 128], b: u8) -> bool {
    match table.get(usize::from(b)) {
        Some(&allowed) => allowed,
        None => false,
    }
}

/// Append `value` to `out` as a double-quoted YAML scalar, escaping control
/// and special characters.
pub fn write_double_quoted_scalar(out: &mut String, value: &str) {
    out.push('"');
    for c in value.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            '\x08' => out.push_str("\\b"),
            '\x0C' => out.push_str("\\f"),
            '\x1B' => out.push_str("\\e"),
            '/' => out.push_str("\\/"),
            c if c.is_control() || is_yaml_noncharacter(c) || c == '\u{FEFF}' => {
                // `\u` escapes are 4 hex digits (BMP only); characters above
                // U+FFFF must use the 8-digit `\U` form.
                //
                // U+FEFF needs its own test: YAML treats it as *restricted* (legal
                // only as a byte-order mark at the very start of a stream), and it
                // is a `Cf` format character - neither `is_control()` (which covers
                // `Cc`) nor a Unicode noncharacter - so both existing checks miss it.
                // granit hands the writer the decoded text, so a scalar carrying a
                // BOM was emitted raw even inside double quotes, and our own parser
                // then rejected our output outright: "a BOM must not appear inside a
                // document" (libFuzzer `yaml_roundtrip` crash-2d14c6f6).
                // `needs_double_quoted` already forces the quoting (it lists
                // U+FEFF); this arm supplies the escape that quoting alone cannot
                // provide, since single- and plain styles have no escape mechanism.
                let u = c as u32;
                if u > 0xFFFF {
                    out.push_str(&format!("\\U{:08x}", u));
                } else {
                    out.push_str(&format!("\\u{:04x}", u));
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Whether a plain scalar must be rendered double-quoted because it would be
/// ambiguous or invalid as an unquoted token.
fn needs_double_quoted(value: &str) -> bool {
    // Empty scalars must always be quoted: an empty plain token parses back as
    // null, not as an empty string.
    if value.is_empty() {
        return true;
    }
    // A token with edge whitespace can never survive plain emission: the
    // parser strips it (`" "` reparses as an empty — or in flow, broken —
    // token), so quote it even when the raw text would schema-resolve to a
    // non-string (e.g. `" "` → null). The schema promise is moot once
    // re-parsing cannot recover the token at all. Line breaks belong to that
    // set for the same reason and were the half this test was missing: `"\n"`
    // resolves to null, so the non-string shortcut below sent it out bare, and
    // a bare break is not an inline token at all — it ended the line and the
    // value came back as `~` (found by `prop_style_setting_roundtrip` once the
    // generator could draw a break).
    //
    // Byte tests rather than `starts_with([' ', '\t', '\n', '\r'])`: the four-element
    // char-array pattern is a search the inliner copies into every caller, and this
    // predicate sits on the writer's per-scalar path. Measured on one host with the
    // `serialize_anchors` scenario, the pattern form costs 60,000 instructions a run
    // over this one (22,577,384 against 22,517,384, 2,000 iterations, 30 each) - which
    // is both the +0.59% that reddened the Ir gate and the whole margin it had.
    // All four are ASCII, so the first (last) byte answers the first (last) character,
    // and the binding is reused by the scan below.
    let bytes = value.as_bytes();
    if matches!(bytes[0], b' ' | b'\t' | b'\n' | b'\r')
        || matches!(bytes[bytes.len() - 1], b' ' | b'\t' | b'\n' | b'\r')
    {
        return true;
    }
    // A plain scalar that BEGINS with a document indicator is read back as the
    // marker, not the string, when it lands at column 0: bare `...` re-reads as a
    // document-end, `---` as a document-start, and `... k` / `--- k` as a marker
    // followed by invalid trailing content. Quote the exact indicators AND the
    // `<marker> …` prefixed forms. `---`/`-…` is partly caught by the leading-`-`
    // rule below, but `...` starts with `.` - not a YAML indicator - so it slips
    // past every other clause (libFuzzer `yaml_roundtrip`: crash-41acfbbe ` ...`
    // -> null; crash-08f05e25 ` ...\nk` -> `... k` -> "invalid content after
    // document end marker").
    if value == "..." || value == "---" || value.starts_with("... ") || value.starts_with("--- ") {
        return true;
    }
    // A plain scalar that resolves to a non-string type (int/float/bool/null)
    // is emitted unquoted: its loaded type under the core schema equals
    // `resolve_core_type(text)`, so plain emission always reproduces that type
    // on re-parse. Quoting a value like `-1` would instead load back as the
    // string "-1", because quoted scalars are never schema-resolved (YAML 1.2).
    if core_type_is_non_string(value) {
        return false;
    }
    // Genuine strings: quote only when raw emission would be ambiguous or
    // invalid YAML (YAML indicator characters at the token start, an embedded
    // colon or hash, or a newline).
    //
    // One byte pass answers what used to be four `contains`, two `chars().any`
    // and sixteen `starts_with` scans of the same text. For a seven-bit byte,
    // `char::is_control` is exactly `b < 0x20 || b == 0x7f`, and every code point
    // this list cares about above ASCII - NBSP, the BOM, a C1 control, a YAML
    // non-character - contributes a byte >= 0x80, which the same pass records and
    // hands to the character-level half below. UTF-8 never hides one of those
    // bytes inside another character, so a text made only of bytes below 0x80 has
    // already been answered by the loop. The test
    // `needs_double_quoted_agrees_with_the_scan_for_every_code_point` pins both
    // halves against the reference form.
    if leading_indicator(bytes[0]) {
        return true;
    }
    let mut saw_high_byte = false;
    for &b in bytes {
        if b < 0x20 || b == 0x7f || b == b':' || b == b'#' {
            return true;
        }
        if b >= 0x80 {
            saw_high_byte = true;
        }
    }
    // No byte above ASCII means none of the remaining cases - NBSP, the BOM, a C1
    // control, a non-character - can be present, so the answer is "plain is fine".
    saw_high_byte && beyond_ascii_needs_quotes(value)
}

/// Whether `b` cannot begin a plain token. The characters this replaces one by one
/// were `- { } [ ] * & ! ? % @ ` ' " | > ,`, each asked with its own `starts_with`.
const fn leading_indicator(b: u8) -> bool {
    matches!(
        b,
        b'-' | b'{'
            | b'}'
            | b'['
            | b']'
            | b'*'
            | b'&'
            | b'!'
            | b'?'
            | b'%'
            | b'@'
            | b'`'
            | b'\''
            | b'"'
            | b'|'
            | b'>'
            | b','
    )
}

/// The character-level half, reached only for a text that actually holds a byte above ASCII.
fn beyond_ascii_needs_quotes(value: &str) -> bool {
    value
        .chars()
        .any(|c| matches!(c, '\u{00a0}' | '\u{feff}') || c.is_control() || is_yaml_noncharacter(c))
}

/// Take every standalone leading note off a node, leaving no empty decoration
/// behind. Ingest order is preserved, so a stack of comment lines above a key
/// comes back as the same stack.
///
/// Read through `CustomNode::leading_comments()` rather than the `decor` field: a
/// note lives in one of two conventions — the receiver fills the legacy
/// `comment { standalone: true }` slot, hand-built fixtures the `decor` list — and
/// peeking at only one of them is the same fork the `standalone_slice()` normaliser
/// exists to prevent. Notably the list can hold a note whose `standalone` flag is
/// `false` (the merge and null-key re-homing moves notes there), which a
/// convention-by-convention read would either miss or duplicate. `remove_leading_comment`
/// clears both conventions, so what is taken here cannot also be emitted there.
fn take_leading_notes(node: &mut CustomNode) -> Vec<crate::ast::Comment> {
    let notes = node.leading_comments().to_vec();
    node.remove_leading_comment();
    notes
}

/// Pull up the notes that a nested explicit key would otherwise emit inside its
/// own body: walk the first-pair-key spine of a block mapping (the chain of `?`
/// markers a single line opens) and take **every** stack sitting on it, outer
/// before inner.
///
/// granit reports a note that trails a marker line one level shallower than the node
/// our receiver attached it to, so writing it at the body indent cannot survive a
/// round trip — the note climbs a level every serialization and never settles
/// (libFuzzer `yaml_roundtrip` crash-ac5d9043, minimised to `? ? ? #~`). The hoisted
/// spelling above the outermost `?` is the fixed point at every marker depth, and is
/// where a single-marker line already puts the note, so this keeps both spellings
/// agreeing. crash-0e1c4378 needed this hoist as one of two fixes — its other half is
/// the note-binding side, `line_break_between` in the parser.
///
/// A block **sequence** body is walked the same way as a mapping's first key: the
/// writer puts the first item's note above its `- ` at the body indent, and the
/// reader reports that line on the sequence rather than on the item it was written
/// for, so the note climbs to the marker line on the next round (crash-1445c91a /
/// crash-f1643b2d, both minimising to `?` + `-` + `#?` + ` ? `). The item can never
/// keep the note in place; the marker line is where a re-read agrees with the
/// emission, and it is where the sequence's own note was already written.
///
/// Taking only the first stack was not enough, and the tree says why: in
/// crash-f8525a9e the spine is three markers deep and carries two separate stacks —
/// `#` on the middle mapping and `!!"#~` on the innermost `~` key — while the fixed
/// point puts both above the outer `?`, in that order. Stopping at the first stack
/// hoisted one note and left the other a level deeper, so the emission settled only
/// on its second round.
fn hoist_marker_note(key: &mut CustomNode) -> Vec<crate::ast::Comment> {
    let mut notes = Vec::new();
    match key {
        CustomNode::Mapping {
            pairs,
            flow_style,
            meta,
        } => {
            // The question is whether the body lands on its own lines, not what the node claims:
            // a flow-marked key that the demotion sends to block has the same spine, so asking the
            // flag alone left its notes below `? ` where the next round hoists them (see
            // [`mapping_is_spelled_flow`]).
            let spelled_flow = pairs.is_empty() || mapping_is_spelled_flow(pairs, *flow_style);
            if spelled_flow {
                return notes;
            }
            // Only a container that writes its own anchor/tag header line re-reads a note placed
            // under it as its own, which is what [`lift_first_entry_notes`] reacts to. Without a
            // header, the body keeps the note on the inner key - the reader honours that, and the
            // position is load-bearing: it is what tells two mapping keys apart when the note is
            // the only difference (`pbt::tests::the_key_rule_agrees_with_the_writer_and_the_reader`).
            // The early return above already answered the spelling question; handing
            // that answer on costs a captured bool instead of a second walk.
            let header =
                writes_header_where_reader_sees_it(meta.anchor(), meta.tag(), || !spelled_flow);
            // `IndexMap` never hands out `&mut K` (it would break the hash invariant),
            // so take the entry out, work on the owned key, and put it back where it
            // was.
            if let Some((mut first_key, first_value)) = pairs.shift_remove_index(0) {
                notes.extend(take_leading_notes(&mut first_key));
                // The inline slot is the other half of the problem *where a header stands*: under
                // the header both lifts would move it, and [`lift_first_entry_notes`] spells it
                // above the header inside the marker body - where the next read hands it to the
                // key mapping this walk is looking at, and it climbs above the outer `?`. Taking
                // it here as well makes the first emission already the marker-level spelling
                // (libFuzzer `yaml_roundtrip` crash-6cfbaa57, minimised to `? &x` + ` ? a  # c`).
                //
                // A marker body needs the same take without any header when the entry's value
                // owns its line's trailing slot: the key note is then written on a line of its own
                // above the entry, which the reader reports on the key mapping rather than on the
                // entry - so the next round hoists it above `?` (crash-430f4f0e).
                if let Some(inline) = first_entry_inline_note(&first_key)
                    && (header
                        || first_entry_note_climbs(&first_value)
                        || pair_line_slot_owner(&first_key, &first_value))
                {
                    notes.push(inline);
                    first_key.remove_comment();
                }
                // Keep walking: a deeper marker can carry its own stack, and the reader
                // reports that one at this level too.
                notes.extend(hoist_marker_note(&mut first_key));
                pairs.shift_insert(0, first_key, first_value);
            }
        }
        CustomNode::Sequence {
            items, flow_style, ..
        } => {
            // Same question as the mapping arm: the lift follows a body written on its own lines.
            if items.is_empty() || sequence_is_spelled_flow(items, *flow_style) {
                return notes;
            }
            if let Some(first) = items.first_mut() {
                // A scalar or compact item writes its note above the `- `, and the reader
                // reports that line on the sequence, so the note climbs to the marker and
                // must be taken here (crash-1445c91a / crash-f1643b2d). An item that writes a
                // block body on lines of its own keeps its leading stack in that body: the
                // note lands below the item's `-`, the reader files it on the item, and
                // lifting it here put it one level too high where the next read hoisted it
                // again (libFuzzer `edit_yaml` crash-92e7b87c). The walk still descends - a
                // deeper compact marker can carry a stack the reader reports at this level.
                //
                // The question is what [`Serializer::write_sequence_item`] will *do* with
                // the stack, not what the item claims: its stack goes above the dash iff
                // the item writes compactly or not in block style at all. A flow-spelled
                // mapping that carries an explicit key is neither compact (`is_compact_item`
                // wants a block container) nor a block container, yet it writes on the dash
                // line - so asking only `!is_compact_item` here kept its stack below the
                // dash while the writer hoisted it, and the reader filed that line on the
                // sequence: the next emission carried the stack above the enclosing `?`,
                // and the pair of readings never agreed (libFuzzer `yaml_roundtrip`
                // crash-7c96b92b, minimised to `?` + `-` + `#?` + an indented flow map).
                let body_below = !Serializer::is_empty_container(first)
                    && match first {
                        CustomNode::Mapping { .. } => {
                            !is_compact_item(first) && is_block_container(first)
                        }
                        _ => is_block_container(first),
                    };
                if !body_below {
                    notes.extend(take_leading_notes(first));
                }
                notes.extend(hoist_marker_note(first));
            }
        }
        _ => return notes,
    }
    notes
}

/// The note riding a block container's first entry key *on its own line end*, when the lift has to
/// move it: a note between the key and the break is re-read one level shallower than the receiver
/// put it whenever a marker line or an anchor/tag header stands above, which is why both
/// [`hoist_marker_note`] and [`lift_first_entry_notes`] ask this one question. A container key's
/// inline slot is never read - only a scalar or null key owns a line this can move a note off.
fn first_entry_inline_note(key: &CustomNode) -> Option<Comment> {
    match key {
        CustomNode::Scalar { meta, .. } | CustomNode::Null { meta, .. } => meta
            .comment()
            .filter(|c| !c.standalone)
            .filter(|c| note_is_writable(c))
            .cloned(),
        _ => None,
    }
}

/// Who owns a pair line's single trailing slot when a container value is written below:
/// the merge key's note must go above the pair. `<<: # note` over a body re-reads as a
/// literal key and loses the merge (crash-69931a77 / #800), so the writer moves the note
/// above. [`hoist_marker_note`] needs the same answer one level up: a note left above
/// the pair inside a `?` body re-reads on the key mapping, and the next emission lifts
/// it above the marker - #808 paid that second round before this rule was shared.
///
/// The writer still applies its own line-state guard (`key_note_at`); only the durable
/// key/value question lives here, so the two sites cannot disagree about it again.
#[inline]
fn pair_line_slot_owner(key: &CustomNode, value: &CustomNode) -> bool {
    crate::parser::yaml::merge::is_merge_key(key)
        && matches!(
            value,
            CustomNode::Mapping { .. } | CustomNode::Sequence { .. }
        )
}

/// Whether a first entry's key note cannot keep its pair line without a header: the value's own
/// note owns the line's trailing slot, so the pair writer puts the key note on a line of its own
/// above the entry. Inside a marker body the reader reports that line on the key mapping, not on
/// the entry, so a marker lift has to take it even when the body writes no anchor/tag header.
///
/// Mirrors the pair writer's slot rule: a scalar or null value whose body starts below frees the
/// pair line (its leading note forced the break), so the key note stays there.
fn first_entry_note_climbs(value: &CustomNode) -> bool {
    value.comment().is_some_and(|c| !c.standalone)
        && !(matches!(value, CustomNode::Scalar { .. } | CustomNode::Null { .. })
            && value.leading_comment().is_some())
}

/// Split an empty container's notes between the one inline slot the reader
/// reports them back from, and the lines above the token.
///
/// Returns `(demoted, above)`. An inline `comment` already owns the slot, so then
/// every standalone note goes above; otherwise the LAST note takes the slot — the
/// position a re-read reports it from, which is what makes the shape a fixed point
/// after one emission.
fn empty_slot_notes(meta: &NodeMeta) -> (Option<&Comment>, &[Comment]) {
    let notes = meta.standalone_slice();
    if let Some(inline) = meta.inline_slot() {
        return (Some(inline), notes);
    }
    match notes.split_last() {
        Some((last, above)) => (Some(last), above),
        None => (None, notes),
    }
}

/// Whether a block container writes its own anchor/tag header line above the
/// body: the only shape where a note printed *under* that line cannot stay where
/// it was written, because the reader hands it to the tagged node itself. Flow
/// containers keep the header on their own line, and a container in value context
/// has the parent pre-emit the header, so neither is affected.
fn writes_block_header(meta: &NodeMeta, flow_style: bool, in_value_context: bool) -> bool {
    !in_value_context
        && writes_header_where_reader_sees_it(meta.anchor(), meta.tag(), || !flow_style)
}

/// Does this trimmed line hold nothing but the header tokens of the line below it?
///
/// `&a0`, `!s:` and `&a !tag` head a block; a `- ` item, a `key:` line or a note line do not, and
/// only a header swallows a note written between it and its body.
fn is_header_line(line: &str) -> bool {
    let mut saw_token = false;
    for token in line.split_ascii_whitespace() {
        if !(token.starts_with('&') || token.starts_with('!')) {
            return false;
        }
        saw_token = true;
    }
    saw_token
}

/// What a note's text looks like on the line: the reader hands a comment back without its
/// surrounding blanks, so a writer that keeps them emits a line whose re-read differs and the
/// document settles only on its second round (`{a: A  #  A }` reads back as `A`, which re-emits as
/// `# A`). Every site that puts a note on a line goes through here, flow and block alike, so one
/// rule answers it once and the first emission is already canonical.
fn note_text_to_write(text: &str) -> &str {
    text.trim_matches(pyrs_schema::is_yaml_blank)
}

/// One note line: the indent, the `#` carrier, and the text as that carrier can hold it.
fn note_line(indent: &str, text: &str) -> String {
    let mut line = String::with_capacity(indent.len() + text.len() + 3);
    line.push_str(indent);
    line.push_str("# ");
    push_note_text(&mut line, text);
    line
}

/// Write a note's text as the one line a comment carrier can hold: outer blanks dropped, and every
/// interior break written as a space. `note_text_to_write` alone left the break in, and a note line
/// ends there — `a: 1 # x\n!` came back with `!` as document content, and in an array a note like
/// `"<\n&"` re-read as a bare `&` value, so a note could inject a node (proptest, after
/// `arb_comment` was widened to draw `\n` and `\r`). Pushed rather than returned: the `Cow` this
/// first used allocated nothing per note and still cost `serialize_note_flow` +8.80% on the
/// enforcing image, so a clean note now costs one scan and no temporary.
fn push_note_text(out: &mut String, text: &str) {
    let trimmed = note_text_to_write(text);
    // The break is searched byte-wise, not by `contains(['\n', '\r'])`: both bytes are ASCII and no
    // UTF-8 continuation byte can equal either, so a byte scan is exact and measured cheaper —
    // 64,806,027 for the character form against 64,412,121 here, on `serialize_note_flow` with the
    // pinned compiler. `#[inline]` on this helper changed neither reading (64,412,063), so what the
    // scenario pays is the extra pass over the note text, not the call.
    if trimmed
        .as_bytes()
        .iter()
        .any(|b| *b == b'\n' || *b == b'\r')
    {
        out.push_str(&trimmed.replace(['\n', '\r'], " "));
    } else {
        out.push_str(trimmed);
    }
}

/// Whether a note still has something to say once its blanks are gone. A comment of only blanks has
/// only spaces has no spelling this engine's reader keeps - `#  ` comes back as no comment at
/// all - so writing one makes the next round differ, and the canonical emission writes none.
/// Every site that can put a note on a line asks this, so the answer stays in one place.
fn note_is_writable(note: &Comment) -> bool {
    !note_text_to_write(&note.text).is_empty()
}

/// The one note slot a flow member has: this engine's reader attaches a note inside the braces to
/// the member whose line it ends, and only there — measured over eight spellings, and the reason a
/// note that owns its own line in the tree is written as a line-end note here.
///
/// Reading the two slots through `inline_slot` / `standalone_slot` keeps one answer with
/// `NodeMeta::standalone_slice`: a note can live in either convention, and a writer that peeked at
/// only one of them would call a decorated member note-free.
fn flow_member_note(node: &CustomNode) -> Option<&Comment> {
    node.comment()
        .filter(|c| !c.standalone)
        .or_else(|| node.leading_comments().first())
        .filter(|note| note_is_writable(note))
}

/// Whether a member carries more notes than flow context can hold. A second note has no slot, and
/// silently dropping one is the loss this path used to commit for every member note.
///
/// `leading_comments` is the normalised standalone view — it already reports a note carried in the
/// legacy `comment` slot — so counting it next to the inline slot cannot double-count one.
fn member_overflows_flow(node: &CustomNode) -> bool {
    usize::from(node.comment().is_some_and(|c| !c.standalone)) + node.leading_comments().len() > 1
}

/// Whether every note below `node` has a spelling inside a flow collection.
///
/// A flow collection can only nest flow collections, so one member with two notes — or a container
/// holding one further down — has no representation while an ancestor stays in braces, and the
/// outermost such container is the one that must go block. The container's *own* note is not this
/// function's business: `write_container_node` already writes it after the closing bracket.
fn notes_have_flow_spelling(node: &CustomNode) -> bool {
    if member_overflows_flow(node) {
        return false;
    }
    match node {
        CustomNode::Mapping { pairs, .. } => pairs
            .iter()
            .all(|(k, v)| notes_have_flow_spelling(k) && notes_have_flow_spelling(v)),
        CustomNode::Sequence { items, .. } => items.iter().all(notes_have_flow_spelling),
        _ => true,
    }
}

/// Whether a flow-marked mapping really is spelled with braces, and the same for a sequence.
///
/// Both are the single source of the demotion the container writers take, and the question a
/// *parent* has to ask before deciding where the child's line starts: a child that claims flow but
/// is about to fall back to block has a multi-line body, and writing `- ` or `k: ` for it strands
/// that body at the parent's column instead of under the indicator.
fn mapping_is_spelled_flow(pairs: &NodeMap<CustomNode, CustomNode>, flow_style: bool) -> bool {
    flow_style
        && pairs
            .iter()
            .all(|(k, v)| notes_have_flow_spelling(k) && notes_have_flow_spelling(v))
}

fn sequence_is_spelled_flow(items: &[CustomNode], flow_style: bool) -> bool {
    flow_style && items.iter().all(notes_have_flow_spelling)
}

/// Whether a node really takes a block spelling: a `Mapping` / `Sequence` whose emission
/// [`Serializer::write_mapping_node`] / [`Serializer::write_sequence_node`] will demote from the
/// `flow_style` flag, or which never claimed flow. An empty container is never a block here — the
/// braces are its only spelling, whatever flag an edit left behind.
///
/// This is the question a parent asks before it decides where the child's line starts. Settling it
/// from the flag alone opened `- ` for a child that then wrote a block body, and that body landed
/// at the parent's column instead of under the dash — an emission no reader takes back
/// (property tier `prop_style_setting_roundtrip`).
fn is_block_container(node: &CustomNode) -> bool {
    match node {
        CustomNode::Mapping {
            pairs, flow_style, ..
        } => !pairs.is_empty() && !mapping_is_spelled_flow(pairs, *flow_style),
        CustomNode::Sequence {
            items, flow_style, ..
        } => !items.is_empty() && !sequence_is_spelled_flow(items, *flow_style),
        _ => false,
    }
}

/// Whether a container's anchor/tag is written as a header line the reader spans
/// the body from. The question is the *spelling*, not the `flow_style` flag: a
/// flow-marked container whose members veto the braces still takes the block branch
/// and writes a header, so asking the flag alone left a note below a line the reader
/// attributed to the container. Three decisions ask this one question - the marker
/// hoist and its `spine_has_notes` twin, which must take a note that would fall under
/// such a line, and `write_mapping_pair`, which pre-emits the header for a block
/// value. [`writes_block_header`] adds one guard for the lift paths: in value context
/// the parent pre-emits onto its own colon line, leaving no gap to lift out of.
///
/// The properties are asked first and the spelling question is deferred to
/// `spelled_block`, because the common container carries neither an anchor nor a
/// tag and must not pay the walk its spelling test costs (measured: eager
/// arguments put serialize_medium +0.58% and serialize_anchors +0.69% past the
/// Ir floor, and the deferral alone returned both inside it).
#[inline]
fn writes_header_where_reader_sees_it(
    anchor: Option<&str>,
    tag: Option<&Tag>,
    spelled_block: impl FnOnce() -> bool,
) -> bool {
    (anchor.is_some() || tag.is_some()) && spelled_block()
}

/// Lift a block mapping's first-entry leading-note stack above the anchor/tag
/// header line [`Serializer::write_container_node`] writes for the container, and
/// return the body copy with those notes removed so they are not written twice.
///
/// `None` (and the untouched body) when there is nothing to lift or when the
/// container writes no header line. A container that carries notes of its own is
/// lifted too: `serialize_node_internal` has already written its stack above the
/// header, so the lifted one lands right after it, and that order is the measured
/// fixed point — `# a` + `# b` + `!tag` + body. The guard that used to refuse this
/// (`meta.standalone_slot().is_some()`) existed because a node held one leading
/// slot, so a second stack there would have overwritten the first and traded drift
/// for lost text; `decor.leading_comments` is a `Vec` now, so the premise is gone
/// and the lift is unconditional. The lift costs a map clone and only happens for a
/// tagged/anchored block container whose first entry carries notes.
///
/// The stack is taken off the whole marker spine, not just the first key: a header
/// line competes with every note the reader would report at this level, and leaving
/// one in the body puts it *below* the header, where the next round hoists it and
/// the emission only settles on its second pass. Measured on libFuzzer
/// `yaml_roundtrip` crash-e6551c75 (60 bytes) and crash-8f7085b0 (43 bytes,
/// `!3b55?b55?` + ` ? ?` + five note lines + `?` + `  ~: ~` + `:` + `  ~`), whose
/// first round writes the header then the five notes and whose fixed point is the
/// notes above the header.
///
/// The deferment recorded in `ROADMAP.md` was that this walk would drag notes out
/// of *nested* markers and break the pinned `- ?` / `# c` / `? a` / `: b` shape.
/// Withdrawn and re-measured: with the spine walk removed only the test above goes
/// red, and every other shape in the family (`notes_stack_above_a_tagged_containers_own_note`,
/// `a_note_under_a_tag_header_is_lifted_above_it`, `notes_above_an_empty_container_all_survive`,
/// `seq_item_value_with_standalone_comment_is_not_compacted`) passes both ways, so
/// the blast radius was inferred rather than observed and the fear was unfounded.
/// `sort_keys` writes a pair other than the source's first one first, and the lift is
/// about the notes *between the header and the first pair written*: reading the
/// insertion-order entry leaves the sorted-first entry's own stack in that gap, where
/// the reader hands it to the container and the next emission hoists it above the
/// header — the one-round failure of libFuzzer `yaml_roundtrip` crash-8d630b22, whose
/// sorted order begins with a `?` key carrying a note stack that the unsorted order
/// does not. The sorted pass re-orders `stripped` anyway, so moving the lifted entry
/// to the front of the body copy costs nothing there.
fn lift_first_entry_notes(
    pairs: &NodeMap<CustomNode, CustomNode>,
    meta: &NodeMeta,
    flow_style: bool,
    in_value_context: bool,
    index: usize,
) -> (
    Option<NodeMap<CustomNode, CustomNode>>,
    Option<Vec<Comment>>,
) {
    if !writes_block_header(meta, flow_style, in_value_context) {
        return (None, None);
    }
    let Some((first_key, first_value)) = pairs.get_index(index) else {
        return (None, None);
    };
    // A simple key's inline note is written on its own line above the pair when the
    // value keeps the line's trailing slot; under a `&a` / `!tag` header that line
    // re-reads as the container's leading note, so it belongs in the same lift as
    // the key's leading stack (libFuzzer `yaml_roundtrip` crash-8b98eb75: a `!`
    // header over a first pair whose key carried `#: #*b`). The marker-chain half of
    // the same slot is [`hoist_marker_note`]'s.
    let first_key_inline = first_entry_inline_note(first_key);
    // Borrow before allocating. Taking the spine needs an owned key and a copy of
    // the map, and every anchored/tagged block container would pay both — even the
    // overwhelming majority that carry no note anywhere on the spine. Measured:
    // cloning unconditionally before this check cost `serialize_small` 16.7%
    // (7.7 -> 9.3 µs), `serialize_block` 12.6% and `serialize_medium` 10.5% on the
    // CodSpeed gate, which is what caught it.
    if first_key.leading_comments().is_empty()
        && first_key_inline.is_none()
        && !spine_has_notes(first_key)
    {
        return (None, None);
    }
    let mut notes = first_key.leading_comments().to_vec();
    // Only the slot this lift actually read may be cleared: a container key's
    // inline note is not collected here and must stay on the body copy.
    let lifted_inline = first_key_inline.is_some();
    notes.extend(first_key_inline);
    // `IndexMap` never hands out `&mut K`, so take the entry out, strip its
    // notes, and put it back where it was.
    let mut stripped = pairs.clone();
    stripped.shift_remove_index(index);
    // `strip_leading_comment` also drops the `blank_before` decoration that the
    // lifted lines now carry, so the body copy goes through it rather than
    // through a bare `remove_leading_comment`.
    let mut worked = strip_leading_comment(first_key);
    if lifted_inline {
        worked.remove_comment();
    }
    notes.extend(hoist_marker_note(&mut worked));
    if notes.is_empty() {
        return (None, None);
    }
    stripped.shift_insert(0, worked, first_value.clone());
    (Some(stripped), Some(notes))
}

/// The text `sort_keys` orders a pair by: a scalar key's content, everything else as empty.
///
/// One definition for the sort, the first-entry lift's index and the anchor-order check,
/// so the three cannot disagree about which pair is written first.
fn sorted_key(key: Option<&CustomNode>) -> &str {
    match key {
        Some(CustomNode::Scalar { value, .. }) => value.as_ref(),
        _ => "",
    }
}

/// The entry a stable sort by [`sorted_key`] emits first: the first of the minimal keys.
fn sorted_first_index(pairs: &NodeMap<CustomNode, CustomNode>) -> usize {
    let mut first = 0;
    let mut first_key = sorted_key(pairs.get_index(0).map(|(key, _)| key));
    for (index, (key, _)) in pairs.iter().enumerate().skip(1) {
        let key = sorted_key(Some(key));
        if key < first_key {
            first = index;
            first_key = key;
        }
    }
    first
}

/// The metadata a node carries, if it can carry any (`Alias` cannot).
fn node_meta(node: &CustomNode) -> Option<&NodeMeta> {
    match node {
        CustomNode::Scalar { meta, .. }
        | CustomNode::Mapping { meta, .. }
        | CustomNode::Sequence { meta, .. }
        | CustomNode::Null { meta } => Some(meta),
        CustomNode::Alias { .. } => None,
    }
}

/// Record every `&name` this node defines, in emission order.
fn collect_anchor_names<'a>(node: &'a CustomNode, out: &mut Vec<&'a str>) {
    if let CustomNode::Alias { .. } = node {
        return;
    }
    if let Some(anchor) = node_meta(node).and_then(NodeMeta::anchor) {
        out.push(anchor);
    }
    match node {
        CustomNode::Mapping { pairs, .. } => {
            for (key, value) in pairs {
                collect_anchor_names(key, out);
                collect_anchor_names(value, out);
            }
        }
        CustomNode::Sequence { items, .. } => {
            for item in items {
                collect_anchor_names(item, out);
            }
        }
        _ => {}
    }
}

/// Does this subtree use an alias whose `local` definition has not been emitted yet?
///
/// The walk follows the writer's own order — a node's header, then a mapping's pairs
/// (key before value) or a sequence's items — because that is the order a reader binds
/// `&name` in.
fn alias_precedes_definition<'a>(
    node: &'a CustomNode,
    local: &[&str],
    seen: &mut Vec<&'a str>,
) -> bool {
    if let CustomNode::Alias { name, .. } = node {
        let name = name.as_str();
        return local.contains(&name) && !seen.contains(&name);
    }
    if let Some(anchor) = node_meta(node).and_then(NodeMeta::anchor) {
        seen.push(anchor);
    }
    match node {
        CustomNode::Mapping { pairs, .. } => pairs.iter().any(|(key, value)| {
            alias_precedes_definition(key, local, seen)
                || alias_precedes_definition(value, local, seen)
        }),
        CustomNode::Sequence { items, .. } => items
            .iter()
            .any(|item| alias_precedes_definition(item, local, seen)),
        _ => false,
    }
}

/// Whether emitting these pairs in this order would put an alias above its definition.
///
/// YAML binds an alias to the nearest *preceding* `&name`, so sorting a mapping that both
/// defines and uses one can emit text this engine's reader refuses ("found unknown
/// anchor") — the corpus's `use: *x` over `~: {abase: &x 1}` shape, where `"use"` sorts
/// before `"~"`. `sort_keys` keeps the source order for such a mapping rather than
/// paying a refusal; only names defined inside this mapping's own pairs are checked,
/// because a name defined around it is already in scope when the body starts.
fn sort_breaks_anchor_order(order: &[(&CustomNode, &CustomNode)]) -> bool {
    let mut local: Vec<&str> = Vec::new();
    for (key, value) in order {
        collect_anchor_names(key, &mut local);
        collect_anchor_names(value, &mut local);
    }
    if local.is_empty() {
        return false;
    }
    let mut seen: Vec<&str> = Vec::new();
    order.iter().any(|(key, value)| {
        alias_precedes_definition(key, &local, &mut seen)
            || alias_precedes_definition(value, &local, &mut seen)
    })
}

/// Whether any note stack sits on the marker spine of `key`, without taking the
/// spine apart to find out — the read-only twin of [`hoist_marker_note`], used to
/// keep the caller's clone and allocation off the hot path when there is nothing
/// to lift.
fn spine_has_notes(key: &CustomNode) -> bool {
    match key {
        CustomNode::Mapping {
            pairs,
            flow_style,
            meta,
        } => {
            let spelled_flow = pairs.is_empty() || mapping_is_spelled_flow(pairs, *flow_style);
            if spelled_flow {
                return false;
            }
            let (first_key, _) = match pairs.get_index(0) {
                Some(entry) => entry,
                None => return false,
            };
            // Mirrors the walk below: under a header, [`hoist_marker_note`] also takes the first
            // key's inline note. Asking only the leading stacks here skipped the lift that the
            // walk would have made, so the first emission left the note under the header, the
            // reader handed it to the container, and the next emission hoisted it - the
            // one-round failure of libFuzzer `edit_yaml` crash-db718a7e.
            let header =
                writes_header_where_reader_sees_it(meta.anchor(), meta.tag(), || !spelled_flow);
            !first_key.leading_comments().is_empty()
                || (header && first_entry_inline_note(first_key).is_some())
                || spine_has_notes(first_key)
        }
        // The sequence arm is what makes this the twin of [`hoist_marker_note`]: without it a note
        // riding the first item of a complex *sequence* key stays below the container's own
        // `&anchor` header line, and the emission settles only on its second round.
        CustomNode::Sequence {
            items, flow_style, ..
        } => {
            if items.is_empty() || sequence_is_spelled_flow(items, *flow_style) {
                return false;
            }
            let first = &items[0];
            !first.leading_comments().is_empty() || spine_has_notes(first)
        }
        _ => false,
    }
}

/// The [`lift_first_entry_notes`] equivalent for a block sequence's first item.
///
/// It walks the first item's whole marker spine, not just its own leading stack: the reader
/// reports a note that trails a nested `?`/`-` marker at the container's level, so leaving it in
/// the body puts it below the `&anchor`/`!tag` header line, where the next round hoists it and the
/// emission only settles on its second pass (libFuzzer `yaml_roundtrip` crash-094d4d6a, minimised
/// to a `!`-tagged sequence whose first item is `? ~` with a `# ?` riding the marker). The mapping
/// lift already did this via [`hoist_marker_note`]; the sequence lift read only the first item's own
/// stack, so the nested note leaked below the header.
fn lift_first_item_notes(
    items: &[CustomNode],
    meta: &NodeMeta,
    flow_style: bool,
    in_value_context: bool,
) -> (Option<Vec<CustomNode>>, Option<Vec<Comment>>) {
    if !writes_block_header(meta, flow_style, in_value_context) {
        return (None, None);
    }
    let Some(first_item) = items.first() else {
        return (None, None);
    };
    // Borrow before allocating: a tagged sequence whose first item carries no note anywhere on its
    // spine keeps the clone off the hot path, the same guard [`lift_first_entry_notes`] uses.
    // An item the writer spells on lines of its own keeps its own leading stack in the body: the
    // note lands below the item's `-`, deeper than the marker, and the reader files it on the item
    // (libFuzzer `edit_yaml` crash-439f5d2c). Lifting it above the sequence's header, as this
    // function used to do for every first item, put it one level too high: the reader filed it on
    // the sequence, and the second emission hoisted it above the tag line.
    //
    // The split is the writer's own branch in `write_sequence_item`: an item there takes either the
    // compact form - where a note above the dash is the only slot it has, and only the sequence can
    // report it - or a body on lines of its own. `is_compact_item` answers the mapping half; a
    // sequence always takes the body, and a scalar or flow node takes it only when a note forces
    // the break.
    let own = first_item.leading_comments();
    if own.is_empty() && !spine_has_notes(first_item) {
        return (None, None);
    }
    let body_below = !Serializer::is_empty_container(first_item)
        && match first_item {
            CustomNode::Mapping { .. } => !is_compact_item(first_item),
            _ => is_block_container(first_item) || !own.is_empty(),
        };
    let own: &[Comment] = if body_below { &[] } else { own };
    let mut notes = own.to_vec();
    let mut worked = if own.is_empty() {
        first_item.clone()
    } else {
        strip_leading_comment(first_item)
    };
    notes.extend(hoist_marker_note(&mut worked));
    if notes.is_empty() {
        return (None, None);
    }
    let mut stripped = items.to_vec();
    stripped[0] = worked;
    (Some(stripped), Some(notes))
}

/// Clone of a node with every effective leading (standalone) comment removed
/// from *both* storage conventions (`decor.leading_comments` and a standalone
/// `comment`), so `serialize_node_internal` will not re-emit notes the
/// caller has already written above a `?` marker.
fn strip_leading_comment(node: &CustomNode) -> CustomNode {
    let mut stripped = node.clone();
    stripped.remove_leading_comment();
    match &mut stripped {
        CustomNode::Scalar { meta, .. }
        | CustomNode::Mapping { meta, .. }
        | CustomNode::Sequence { meta, .. }
        | CustomNode::Null { meta, .. } => {
            if let Some(decor) = meta.decor_mut_if_any() {
                decor.leading_comments.clear();
            }
            if meta.comment().is_some_and(|c| c.standalone) {
                meta.clear_comment();
            }
            if meta.decor().is_some_and(|d| !d.blank_before) {
                meta.clear_decor();
            }
        }
        CustomNode::Alias { .. } => {}
    }
    stripped
}

/// Whether a plain scalar would break when emitted inside a flow
/// collection. `needs_double_quoted` already rejects leading indicators and
/// embedded `:`/`#`; the extra flow-context danger is an *embedded* `,` `[`
/// `]` `{` `}`, which terminates the plain token per YAML 12.3.3 and corrupts
/// the surrounding flow structure.
fn flow_plain_unsafe(value: &str) -> bool {
    value.contains(',')
        || value.contains('[')
        || value.contains(']')
        || value.contains('{')
        || value.contains('}')
}

/// Append `value` to `out` as a plain scalar, double-quoting it if required
/// and wrapping to `width` when it overflows `remaining`.
pub fn write_plain_scalar(out: &mut String, value: &str, remaining: usize, width: usize) {
    if value.len() <= 8 && value.bytes().all(|b| b.is_ascii_alphanumeric()) {
        out.push_str(value);
        return;
    }
    if needs_double_quoted(value) {
        if value.contains('\\')
            && !value.contains('\n')
            && !value.chars().any(char::is_control)
            && !value.chars().any(is_yaml_noncharacter)
        {
            // granit-parser mishandles `\\<escape-letter>` inside double-quoted
            // scalars (e.g. `\\0` collapses to NUL). Single-quoted scalars keep
            // backslashes literal, so prefer them whenever the value contains a
            // backslash (and no newline, which single-quoted cannot represent,
            // and no control/noncharacter, which single-quoted cannot escape).
            write_single_quoted_scalar(out, value);
        } else {
            write_double_quoted_scalar(out, value);
        }
    } else if remaining > 0
        && value.len() > remaining
        // Folding a plain scalar across a line break is lossless only when every
        // break is a *single* space (a break folds back to exactly one space). If
        // the value contains a run of 2+ spaces or a tab, the wrap can break
        // beside it and leave trailing spaces that re-parse to a different number
        // of spaces, so the value is no longer idempotent (libFuzzer
        // `yaml_roundtrip` crash-9ee754bf: `…999  y|` folded to `…999 \n y|`).
        // Emit such values unwrapped (one long, lossless line) instead.
        && !value.contains("  ")
        && !value.contains('\t')
    {
        let safe_remaining = value.floor_char_boundary(remaining);
        match value[..safe_remaining].rfind(' ') {
            Some(split) => {
                out.push_str(&value[..split]);
                // Strip with YAML's separation set: the fold supplies exactly the
                // one space we drop here, but a Unicode `trim` would also eat an
                // NBSP at the edge — and NBSP is content, so the value would come
                // back shorter than it went in.
                let rest = value[split..].trim_matches(pyrs_schema::is_yaml_blank);
                if !rest.is_empty() {
                    // Continuation lines must be indented past the block
                    // indentation; aligning to the value's own column is always
                    // safe (and matches the value start column for inline
                    // contexts like `- item` or `key: value`).
                    let line_start = out.rfind('\n').map_or(0, |i| i + 1);
                    let cont_indent = (out.len() - line_start).max(2);
                    out.push('\n');
                    wrap_plain_scalar(out, rest, width, cont_indent);
                }
            }
            None => {
                // No whitespace to fold across: a mid-token line break would
                // re-parse as an inserted space and change the value. Emit the
                // whole value as one (potentially long) lossless line.
                out.push_str(value);
            }
        }
    } else {
        out.push_str(value);
    }
}

/// Wrap `value` to `width` with continuation lines indented `cont_indent`
/// columns. Used by [`write_plain_scalar`] when a value overflows the current
/// line.
pub fn wrap_plain_scalar(out: &mut String, value: &str, width: usize, cont_indent: usize) {
    let wrap_indent_str = " ".repeat(cont_indent);
    let mut remaining_rest = value;
    while !remaining_rest.is_empty() {
        out.push_str(&wrap_indent_str);
        if remaining_rest.len() <= width.saturating_sub(wrap_indent_str.len()) {
            out.push_str(remaining_rest);
            break;
        }
        let avail = width.saturating_sub(wrap_indent_str.len());
        if avail == 0 {
            out.push_str(remaining_rest);
            break;
        }
        let safe_avail = remaining_rest.floor_char_boundary(avail);
        match remaining_rest[..safe_avail].rfind(' ') {
            Some(split) => {
                out.push_str(&remaining_rest[..split]);
                out.push('\n');
                remaining_rest = remaining_rest[split..].trim_matches(pyrs_schema::is_yaml_blank);
            }
            None => {
                // No whitespace to fold across; another folded line would
                // re-parse as an inserted space and change the value. Emit the
                // remainder as one (potentially long) lossless line.
                out.push_str(remaining_rest);
                break;
            }
        }
    }
}

/// Whether a key or scalar value is a short, purely alphanumeric token that
/// can be emitted without any quoting or wrapping.
pub fn is_short_alphanumeric(value: &str) -> bool {
    value.len() <= 8 && value.bytes().all(|b| b.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The six-scan form this module replaced, kept here and never shipped, so the
    /// one-byte-pass claim can be checked against an independent restatement rather than
    /// against itself. Every code point, in the leading position and embedded, plus the
    /// edge cases the fast path answers differently: edge whitespace, and an edge break,
    /// which this clause has to catch before the non-string shortcut below it — a bare
    /// `"\n"` resolves to null, so the shortcut would send the break out unquoted.
    fn reference_needs_double_quoted(value: &str) -> bool {
        if value.is_empty() {
            return true;
        }
        if value.starts_with([' ', '\t', '\n', '\r']) || value.ends_with([' ', '\t', '\n', '\r']) {
            return true;
        }
        if value == "..."
            || value == "---"
            || value.starts_with("... ")
            || value.starts_with("--- ")
        {
            return true;
        }
        if core_type_is_non_string(value) {
            return false;
        }
        value.contains(':')
            || value.contains('#')
            || value.contains('\n')
            || value.contains('\u{00a0}')
            || value.contains('\u{feff}')
            || value.chars().any(char::is_control)
            || value.chars().any(is_yaml_noncharacter)
            || value.starts_with('-')
            || value.starts_with('{')
            || value.starts_with('}')
            || value.starts_with('[')
            || value.starts_with(']')
            || value.starts_with('*')
            || value.starts_with('&')
            || value.starts_with('!')
            || value.starts_with('?')
            || value.starts_with('%')
            || value.starts_with('@')
            || value.starts_with('`')
            || value.starts_with('\'')
            || value.starts_with('"')
            || value.starts_with('|')
            || value.starts_with('>')
            || value.starts_with(',')
    }

    #[test]
    fn needs_double_quoted_agrees_with_the_scan_for_every_code_point() {
        let mut cases: Vec<String> = Vec::new();
        let mut push = |c: char| {
            let s = c.to_string();
            cases.extend([
                s.clone(),
                format!("a{s}"),
                format!("{s}b"),
                format!("a{s}b"),
                format!("{s} "),
                format!(" {s}"),
            ]);
        };
        for cp in 0u32..0x1_0000 {
            if let Some(c) = char::from_u32(cp) {
                push(c);
            }
        }
        // Astral planes are sampled rather than walked: this is 65k cases per plane and the
        // only thing above the BMP that changes the answer is a non-character or a control,
        // both of which the sampled steps include.
        for cp in (0x1_0000u32..0x11_0000).step_by(251) {
            if let Some(c) = char::from_u32(cp) {
                push(c);
            }
        }
        for c in ['\u{fffd}', '\u{fffe}', '\u{ffff}', '\u{1fffe}', '\u{1ffff}'] {
            push(c);
        }
        for value in cases {
            assert_eq!(
                needs_double_quoted(&value),
                reference_needs_double_quoted(&value),
                "{value:?}"
            );
        }
    }
    #[test]
    fn an_edge_line_break_is_quoted_even_when_the_text_resolves_to_null() {
        // `"\n"` resolves to null, so the non-string shortcut inside `needs_double_quoted` sent it
        // out bare; a bare break ends the line, and the value came back as `~`. Found by
        // `prop_style_setting_roundtrip` once the generator could draw a break.
        for value in ["\n", "\r", "\na", "a\n", "\r\n", "a\r"] {
            assert!(needs_double_quoted(value), "{value:?}");
        }
        // A break that is not at an edge is caught by the embedded-newline clause, and plain text
        // without one stays unquoted.
        assert!(needs_double_quoted("a\nb"));
        assert!(!needs_double_quoted("a b"));
    }

    #[test]
    fn the_key_width_estimate_matches_the_writer() {
        // The window guard decides on `double_quoted_width` instead of rendering the key, so
        // the two must agree character for character.
        let tricky = [
            "\\",
            "\"",
            "/",
            "\n",
            "\r\n",
            "\t",
            "\0",
            "\x08",
            "\x0C",
            "\x1B",
            "\u{7F}",
            "\u{85}",
            "\u{FEFF}",
            "\u{FDD0}",
            "\u{FFFE}",
            "\u{1FFFE}",
            "中",
            "a b",
            "? x: y",
            "# z",
            "'",
        ];
        for value in tricky {
            let mut rendered = String::new();
            write_double_quoted_scalar(&mut rendered, value);
            assert_eq!(
                double_quoted_width(value),
                rendered.chars().count(),
                "{value:?}"
            );
        }

        // Above the 102-byte band the estimate is exact, for both quoted styles.
        for fill in ["a", "\"", "\\", "\u{1FFFE}"] {
            let value = fill.repeat(120);
            let mut double = String::new();
            write_double_quoted_scalar(&mut double, &value);
            assert_eq!(
                scalar_key_body_width(&value, &ScalarStyle::DoubleQuoted, false),
                double.chars().count(),
                "{fill:?}"
            );
            // A single-quoted key whose text that style cannot hold (a break, a control,
            // a noncharacter) is demoted to double quotes by `write_scalar`, so the wide
            // spelling is the writer's own answer, not the raw single-quoted one.
            let mut single = String::new();
            if single_quoted_holds(&value) {
                write_single_quoted_scalar(&mut single, &value);
            } else {
                write_double_quoted_scalar(&mut single, &value);
            }
            assert_eq!(
                scalar_key_body_width(&value, &ScalarStyle::SingleQuoted, false),
                single.chars().count(),
                "{fill:?}"
            );
        }

        // Below it the answer is a bound, not the figure — it is only ever compared against
        // the window, and the widest escape keeps 102 content characters inside it.
        let all_escaped = "\u{1FFFE}".repeat(102);
        let mut rendered = String::new();
        write_double_quoted_scalar(&mut rendered, &all_escaped);
        assert!(rendered.chars().count() <= SIMPLE_KEY_WINDOW);
        assert!(
            scalar_key_body_width(&all_escaped, &ScalarStyle::DoubleQuoted, false)
                <= SIMPLE_KEY_WINDOW
        );
    }

    use crate::ast::Tag;
    use std::sync::Arc;

    #[test]
    fn a_tagged_empty_value_does_not_leave_a_trailing_space() {
        // Issue #339: `n: !!null` re-emitted as `n: !!null `. The value, the re-parse and the
        // idempotence all hold, so this is byte-exactness of emission - but a round trip that adds
        // a space the document never had is a round trip that is not lossless, and every tool that
        // diffs bytes sees it.
        for src in ["n: !!null\n", "n: !!str\n"] {
            let node = crate::parser::parse(src, crate::parser::yaml::YamlSchema::Core).unwrap();
            let one = crate::serializer::to_yaml(&node);
            assert_eq!(
                one, src,
                "emission moved bytes the document did not have: {src:?}"
            );
            let again = crate::parser::parse(&one, crate::parser::yaml::YamlSchema::Core).unwrap();
            assert_eq!(crate::serializer::to_yaml(&again), one, "not a fixed point");
        }
        // The separator used to collide with the note's own two-space lead, so the same defect
        // showed up as three spaces before the `#`.
        let node = crate::parser::parse("n: !!null  # c\n", crate::parser::yaml::YamlSchema::Core)
            .unwrap();
        let one = crate::serializer::to_yaml(&node);
        assert_eq!(
            one, "n: !!null  # c\n",
            "tag, separator and note lead doubled up: {one:?}"
        );
    }

    #[test]
    fn a_block_value_that_is_only_line_breaks_stays_itself() {
        // libFuzzer `yaml_roundtrip`, 6-byte input `>+8\r\r#`. The reader hands back a
        // block scalar whose value is a single line break with `Keep` and an explicit
        // indent of 8; the writer emitted `>+8\n\n`, which re-reads as the same value
        // but as `Clip` with no indicator (measured), and the next round then wrote
        // `>\n\n` — a value of `""`. So it was the VALUE that drifted, not just the
        // header: `">+8\r\r#" -> ">+8\n\n" -> ">\n\n" -> ""`.
        //
        // Clip strips trailing breaks, so a body made of nothing but breaks needs
        // `Keep` to survive, and an indentation indicator has no content line to act
        // on, so it must be dropped — the two rules the empty body already applies,
        // which an all-break body walked straight past.
        for src in [">+8\r\r#", "|+8\r\r#"] {
            let node = crate::parser::parse(src, crate::parser::yaml::YamlSchema::Core).unwrap();
            let before = block_value(&node).to_string();
            let one = crate::serializer::to_yaml(&node);
            let again = crate::parser::parse(&one, crate::parser::yaml::YamlSchema::Core).unwrap();
            let two = crate::serializer::to_yaml(&again);
            assert_eq!(one, two, "not idempotent for {src:?}: {one:?} vs {two:?}");
            assert_eq!(
                block_value(&again),
                before,
                "value changed across a round for {src:?}: {one:?}"
            );
        }
    }

    #[test]
    fn clip_cannot_carry_an_all_break_block_body() {
        // The predicate itself, pinned: one trailing break is the case the existing
        // `ends_with("\n\n")` promotion misses, and a value with real content plus one
        // final break must keep Clip exactly as before (that is what `|` means).
        //
        // The writers pass the cheap `first_text_line.is_empty()` flag rather than
        // scanning, so the equivalence of the two definitions is asserted here for
        // every shape that matters - a future refactor that decouples them would fail
        // this test rather than silently re-opening the drift.
        let semantic = |value: &str| value.is_empty() || value.bytes().all(|b| b == b'\n');
        let cheap = |value: &str| {
            value
                .lines()
                .find(|l| !l.is_empty())
                .unwrap_or("")
                .is_empty()
        };
        for value in [
            "", "\n", "\n\n", "x", "x\n", "x\n\n", "\nx", "a\nb", "\n \n",
        ] {
            assert_eq!(
                semantic(value),
                cheap(value),
                "flag disagrees for {value:?}"
            );
        }

        assert_eq!(
            effective_chomping("\n", &Chomping::Clip, true),
            Chomping::Keep
        );
        assert_eq!(
            effective_chomping("\n\n", &Chomping::Clip, true),
            Chomping::Keep
        );
        assert_eq!(
            effective_chomping("x\n", &Chomping::Clip, false),
            Chomping::Clip
        );
        assert_eq!(
            effective_chomping("x\n\n", &Chomping::Clip, false),
            Chomping::Keep
        );
        assert_eq!(
            effective_chomping("x", &Chomping::Strip, false),
            Chomping::Strip
        );
        // The other direction stays the caller's: `|-` is a header that spells "strip", so a value
        // ending in a break is dropped on purpose there - see
        // `a_strip_claim_survives_a_value_that_ends_in_a_break`.
        assert_eq!(
            effective_chomping("x\n", &Chomping::Strip, false),
            Chomping::Strip
        );
    }

    fn block_value(node: &CustomNode) -> &str {
        match node {
            CustomNode::Scalar { value, .. } => value,
            other => panic!("expected a scalar document root, got {other:?}"),
        }
    }

    /// A block scalar whose text ends without a break keeps its text.
    ///
    /// Clip *denotes* one trailing line break, so writing `|` for the value `abc` re-reads as
    /// `abc\n` — the document invents a byte the tree never held. The only faithful header for such a
    /// body is `|-`, which is what `effective_chomping` now derives. Found by the property tier's
    /// mismatch taxonomy: 255 of 4000 drawn trees, and every one of them the same shape — a value of
    /// length N read back as length N+1 ending in a break. The pinned block tests all carry a trailing
    /// `\n` in their fixture values, which is why none of them ever reached it.
    #[test]
    fn a_block_scalar_without_a_trailing_break_keeps_its_text() {
        for style in [ScalarStyle::Literal, ScalarStyle::Folded] {
            for value in ["abc", "a\nb", "line one\nline two"] {
                let node = CustomNode::Scalar {
                    value: Arc::from(value),
                    style,
                    chomping: Chomping::Clip,
                    block_indent: None,
                    meta: Default::default(),
                };
                let emitted = to_yaml(&node);
                let again = crate::parser::parse(&emitted, pyrs_schema::types::Schema::Core)
                    .unwrap_or_else(|error| panic!("{style:?} {value:?}: must re-parse: {error}"));
                assert_eq!(
                    block_value(&again),
                    value,
                    "{style:?} clip for {value:?} wrote {emitted:?}"
                );
            }
        }
    }

    /// A `Strip` claim survives even when the value ends in a break.
    ///
    /// The other direction from the rule above is *not* corrected, and the difference is whether the claim
    /// can be spelled at all: `|-` exists, and choosing it is exactly the edit a caller means when it sets
    /// the header to strip - the next read drops the break. Deriving it back to `|` would overrule a header
    /// the user just set, so the derivation stops at the claims no header can express. Pinned here as well
    /// as at the Python boundary, where `set_chomping("strip")` on a clipped value is the same promise.
    #[test]
    fn a_strip_claim_survives_a_value_that_ends_in_a_break() {
        assert_eq!(
            effective_chomping("abc\n", &Chomping::Strip, false),
            Chomping::Strip
        );
        for style in [ScalarStyle::Literal, ScalarStyle::Folded] {
            let node = CustomNode::Scalar {
                value: Arc::from("abc\n"),
                style,
                chomping: Chomping::Strip,
                block_indent: None,
                meta: Default::default(),
            };
            let emitted = to_yaml(&node);
            let indicator = match style {
                ScalarStyle::Literal => "|-",
                ScalarStyle::Folded => ">-",
                other => panic!("not a block style: {other:?}"),
            };
            assert!(
                emitted.contains(indicator),
                "{style:?} strip claim wrote {emitted:?}, expected {indicator:?} in it"
            );
        }
    }

    #[test]
    fn a_note_after_a_tag_only_value_settles_in_one_round() {
        // libFuzzer `yaml_roundtrip`, crash-cf49fe85: a block mapping's own inline note
        // was appended after the line its last pair ends on, and when that value is a
        // property-only scalar (a bare `!`) a reader reports the note as the *value's*
        // leading note. The container then loses it on re-read and the document settles
        // one round late — the idempotence assertion's exact shape:
        // `~: ! # -\n# -\n` -> `~:  # -\n  # -\n  ! \n` -> stable.
        //
        // The note is written where a reader will report it from, so the first emission
        // is the fixed point. Read from the committed seed so the test cannot drift from
        // the bytes that crashed; the extra shapes keep it from over-fitting to the
        // carriage returns.
        let artifact =
            include_bytes!("../../../fuzz/seeds/yaml_roundtrip/former-crash-cf49fe85.seed");
        let seed = String::from_utf8(artifact.to_vec()).expect("seed is valid utf-8");
        for src in [
            seed.as_str(),
            "a: 1\nb: !\n# tail\n",
            "p: ! # own\n",
            "q: !x\n# z\n",
        ] {
            let node = crate::parser::parse(src, crate::parser::yaml::YamlSchema::Core)
                .unwrap_or_else(|e| panic!("{src:?} does not parse: {e}"));
            let one = crate::serializer::to_yaml(&node);
            let re = crate::parser::parse(&one, crate::parser::yaml::YamlSchema::Core)
                .unwrap_or_else(|e| panic!("{src:?} emitted unparseable {one:?}: {e}"));
            let again = crate::serializer::to_yaml(&re);
            assert_eq!(
                again, one,
                "{src:?} did not settle in one round: {one:?} -> {again:?}"
            );
        }

        // Both `-` notes survive the re-homing (note survival as a class is owned by
        // `tests/note_survival.rs`, which replays this seed too; this pins the shape).
        let node = crate::parser::parse(":\t! #-\r... #-", crate::parser::yaml::YamlSchema::Core)
            .expect("seed parses");
        let one = crate::serializer::to_yaml(&node);
        assert_eq!(
            one.matches("# -").count(),
            2,
            "a note was dropped or duplicated by the re-homing: {one:?}"
        );

        // The rule is about the line, not the tag spelling. Measured over the shape
        // `crash-cf49fe85` came from, `!-`, `!:`, `!x` and `!!str` all drifted while
        // only `!` settled — which is what the tag whitelist got wrong.
        for tag in ["!", "!-", "!:", "!x", "!!str"] {
            let src = format!(":\t{tag} #-\r... #-\n");
            let node = crate::parser::parse(&src, crate::parser::yaml::YamlSchema::Core)
                .unwrap_or_else(|e| panic!("{src:?} does not parse: {e}"));
            let one = crate::serializer::to_yaml(&node);
            let again = crate::serializer::to_yaml(
                &crate::parser::parse(&one, crate::parser::yaml::YamlSchema::Core)
                    .unwrap_or_else(|e| panic!("{src:?} emitted unparseable {one:?}: {e}")),
            );
            assert_eq!(
                again, one,
                "tag {tag:?} did not settle in one round: {one:?} -> {again:?}"
            );
        }

        // The sorted writer emits in a different order than the source, so "the pair
        // that ends the body" is not "the last pair in insertion order": with the
        // tag-only value written first and `sort_keys` on, only the sorted view puts the
        // note where a reader will report it from. Taking the insertion-order last pair
        // here drifts.
        let src = "b: !\na: 1\n# tail\n";
        let opts = SerializeOptions {
            sort_keys: true,
            ..Default::default()
        };
        let node = crate::parser::parse(src, crate::parser::yaml::YamlSchema::Core)
            .unwrap_or_else(|e| panic!("{src:?} does not parse: {e}"));
        let one = crate::serializer::to_yaml_with_options(&node, &opts).expect("serialize");
        let re = crate::parser::parse(&one, crate::parser::yaml::YamlSchema::Core)
            .unwrap_or_else(|e| panic!("{src:?} emitted unparseable {one:?}: {e}"));
        let again = crate::serializer::to_yaml_with_options(&re, &opts).expect("serialize");
        assert_eq!(
            one.matches("# tail").count(),
            1,
            "the container note did not survive the sorted writer: {one:?}"
        );
        assert_eq!(
            again, one,
            "sorted emission did not settle: {one:?} -> {again:?}"
        );
    }

    /// An empty block body writes back the chomping the AST declares. It gets no body
    /// line, so every indicator re-reads the header as `""` and none has to be
    /// normalised — and normalising would spell two nodes that differ only in
    /// `chomping` identically, which map equality reads as two distinct keys (libFuzzer
    /// `yaml_roundtrip` crash-469125e3). The indentation indicator is still dropped
    /// (see the writer tests): it has no content line to act on.
    #[test]
    fn empty_block_body_writes_its_declared_chomping() {
        for claimed in [Chomping::Keep, Chomping::Strip, Chomping::Clip] {
            assert_eq!(
                effective_chomping("", &claimed, true),
                claimed,
                "an empty body must keep the chomping it claims"
            );
        }
        // Nothing else about the rule moves.
        assert_eq!(
            effective_chomping("\n", &Chomping::Clip, true),
            Chomping::Keep
        );
        assert_eq!(
            effective_chomping("x\n", &Chomping::Keep, false),
            Chomping::Keep
        );
        assert_eq!(
            effective_chomping("x\n\n", &Chomping::Clip, false),
            Chomping::Keep
        );
        assert_eq!(
            effective_chomping("x", &Chomping::Strip, false),
            Chomping::Strip
        );
    }

    /// The escaper's catch-all arm tested `is_control() || is_yaml_noncharacter()`.
    /// U+FEFF satisfies neither: it is a `Cf` format character, and the noncharacter
    /// mask `(c as u32) & 0xFFFE == 0xFFFE` is false for FEFF. It therefore fell
    /// through to the push-verbatim arm and a BOM was written raw even inside
    /// double quotes, where YAML does have an escape. The parser rejects a
    /// mid-document BOM on input, so this is reached through the edit API.
    #[test]
    fn double_quoted_scalar_escapes_a_bom() {
        let mut out = String::new();
        write_double_quoted_scalar(&mut out, "a\u{FEFF}b");
        assert_eq!(out, "\"a\\ufeffb\"", "BOM must be escaped, not written raw");
        assert!(
            !out.contains('\u{FEFF}'),
            "a raw BOM survived escaping: {out:?}"
        );

        // The escaped form must read back and re-emit byte-identically.
        let emitted = format!("key: {out}\n");
        let node = crate::parser::parse(&emitted, crate::parser::yaml::YamlSchema::Core)
            .expect("escaped BOM scalar must re-parse");
        assert_eq!(to_yaml(&node), emitted, "re-emit must be byte-identical");
    }

    /// libFuzzer `yaml_roundtrip` find: granit delivers double-quoted scalars
    /// already decoded, and the receiver's own unescape used to run a *second*
    /// decode over them — `a: "\\n"` (two literal chars `\` `n`) collapsed to
    /// LF, and the fuzz repro `!-# \\f"\t0:!` lost a backslash per round-trip.
    #[test]
    fn double_quoted_escapes_decode_exactly_once() {
        let node = crate::parser::parse(r#"a: "\\n""#, pyrs_schema::types::Schema::Core).unwrap();
        let CustomNode::Mapping { pairs, .. } = &node else {
            panic!()
        };
        let value = pairs.values().next().unwrap();
        assert!(
            matches!(value, CustomNode::Scalar { value, .. } if value.as_ref() == r"\n"),
            "double-decode regressed: {value:?}"
        );
        // And the full serialize loop is stable on the original fuzz input.
        let input = "!-# \\f\"\t0:!";
        let node = crate::parser::parse(input, pyrs_schema::types::Schema::Core).unwrap();
        let once = to_yaml(&node);
        let again = crate::parser::parse(&once, pyrs_schema::types::Schema::Core).unwrap();
        assert_eq!(once, to_yaml(&again), "first output: {once:?}");
    }

    /// libFuzzer `yaml_roundtrip` (12 bytes `&&&&:<LF>#&&&:&`): the raw anchor
    /// scanner took the `:` (followed by end-of-line, i.e. the value indicator)
    /// as name material and re-harvested phantom anchors from the `#&&&:&`
    /// comment, so the emitted `&&&&: v` re-parsed as anchor `&&&` plus an
    /// indicator — drifting one character per serialize round. Pinned here at
    /// the full parse -> to_yaml -> re-parse -> to_yaml loop the fuzz target
    /// exercises, not just the `anchor_name_before` unit.
    #[test]
    fn anchor_value_indicator_roundtrip_is_stable() {
        let input = "&&&&:\n#&&&:&";
        let node = crate::parser::parse(input, pyrs_schema::types::Schema::Core).unwrap();
        let once = to_yaml(&node);
        let again = crate::parser::parse(&once, pyrs_schema::types::Schema::Core)
            .unwrap_or_else(|e| panic!("fmt output failed to re-parse: {e}\n---\n{once}\n---"));
        assert_eq!(
            once,
            to_yaml(&again),
            "serialization not idempotent: {once:?}"
        );
    }

    /// libFuzzer `yaml_roundtrip` (crash-62bcff6f, 14 bytes `&f& !&&f&&&  :`): a
    /// mapping key carried an anchor and a tag and its scalar was the empty
    /// string. `write_scalar_for_key` emitted neither property and left the empty
    /// key bare, so ONCE was `: ~` (the empty key re-read as the null `~` scalar,
    /// dropping anchor + tag) and TWICE drifted to `~: ~`. The key emitter now
    /// writes the node's anchor/tag like a value and quotes an empty key, pinning
    /// idempotence for the crash shape plus adjacent simple-key / null-key /
    /// complex-key property shapes.
    #[test]
    fn key_anchor_tag_and_empty_key_roundtrip() {
        for input in [
            "&f& !&&f&&&  :",
            "&a !t k: v",
            "a: &k !t {}",
            "&q : val",
            "? &s !t k\n: v",
            "&a !tag anchored-key: value\nkey2: &b !!str anchored-value\n\"\": empty-string-key\n&c !type anchor-and-tag-key: v\n",
        ] {
            let node = crate::parser::parse(input, pyrs_schema::types::Schema::Core)
                .unwrap_or_else(|e| panic!("{input:?} must parse: {e}"));
            let once = to_yaml(&node);
            let again = crate::parser::parse(&once, pyrs_schema::types::Schema::Core)
                .unwrap_or_else(|e| panic!("output must re-parse: {e}\n---\n{once}\n---"));
            assert_eq!(
                once,
                to_yaml(&again),
                "key-metadata drift for {input:?}: {once:?}"
            );
        }
    }

    /// libFuzzer `yaml_roundtrip` (crash-d4ea8a23, 58 bytes): an empty block
    /// scalar carried an explicit indentation indicator (`|2`), which re-parse
    /// drops (there is no body to measure the indent against), so the emit
    /// drifted `|2` -> `|` each round. The block writers now omit the indicator
    /// for an empty body, making the empty shape idempotent. Pinned on the crash
    /// input plus bare empty literal / folded indicators followed by a dedent.
    /// (The raw BOM in the crash body is a separate concern: granit tolerates a
    /// BOM inside a block body, so it round-trips identically — only the
    /// indicator drifted.)
    #[test]
    fn empty_block_scalar_drops_indent_indicator_roundtrip() {
        for input in [
            "yaml: |2\nml: |2\n  >|2\n    MRRRRR\u{feff}st\n\n  \u{feff}st\n  lines\n \n\n",
            "k: |2\nz: 1\n",
            "k: >2\nz: 1\n",
            "a: |1\nb: 2\n",
        ] {
            let node = crate::parser::parse(input, pyrs_schema::types::Schema::Core)
                .unwrap_or_else(|e| panic!("{input:?} must parse: {e}"));
            let once = to_yaml(&node);
            let again = crate::parser::parse(&once, pyrs_schema::types::Schema::Core)
                .unwrap_or_else(|e| panic!("output must re-parse: {e}\n---\n{once}\n---"));
            assert_eq!(
                once,
                to_yaml(&again),
                "empty-block drift for {input:?}: {once:?}"
            );
        }
    }

    /// libFuzzer `yaml_roundtrip` (42 bytes `&"X-::::…:<CR>ba`): an anchor name
    /// ending in `:` was emitted as a plain `&name ` token, so the trailing
    /// colon merged with the following space into a value indicator and each
    /// serialize round dropped exactly one colon (drift). The serializer now
    /// wraps unsafe names in quotes; the emitted form must re-parse and stay
    /// byte-identical across rounds.
    #[test]
    fn anchor_name_with_trailing_colon_roundtrips() {
        let input = format!("&\"X-{}{}ba", ":".repeat(35), "\r");
        let node = crate::parser::parse(&input, pyrs_schema::types::Schema::Core).unwrap();
        let once = to_yaml(&node);
        let twice =
            to_yaml(&crate::parser::parse(&once, pyrs_schema::types::Schema::Core).unwrap());
        let thrice =
            to_yaml(&crate::parser::parse(&twice, pyrs_schema::types::Schema::Core).unwrap());
        assert_eq!(
            once, twice,
            "not idempotent (round1->2): {once:?} vs {twice:?}"
        );
        assert_eq!(twice, thrice, "not idempotent (round2->3): {twice:?}");
        // And the anchor name is genuinely preserved, not silently emptied.
        assert!(once.contains("X-"), "anchor lost: {once:?}");
    }

    /// libFuzzer `yaml_roundtrip` (49 bytes, crash-c18cb1fd; the 43-byte
    /// crash-cfb3fa83 rides the same writer rules): a Clip-chomped block whose
    /// value carries a trailing blank line round-trips only with the Keep
    /// indicator — granit's Clip read strips trailing newlines — and a block
    /// scalar's inline comment must ride the header line, never a line of its
    /// own (it would be absorbed as block content). Both closures hold by
    /// construction now; assert the exact crash inputs re-serialize stable.
    #[test]
    fn block_scalar_emission_is_closed_under_reparse() {
        for input in [
            "yaml: |2\n  filineam  first\n  lineaml: |-ml: |2\n  ",
            "base: &b\n  x: 2  f,1\n:&hcild:\n  <<: *b\n  y: |  # inlEEE\n",
            "y: |2\n  a\n  b\n  ",
            "y: |\n  a\n  ",
            "y: |1\n a\n ",
        ] {
            let node = crate::parser::parse(input, pyrs_schema::types::Schema::Core)
                .unwrap_or_else(|e| panic!("{input:?} must parse: {e}"));
            let once = to_yaml(&node);
            let again = crate::parser::parse(&once, pyrs_schema::types::Schema::Core)
                .unwrap_or_else(|e| panic!("output must re-parse: {e}\n---\n{once}\n---"));
            let twice = to_yaml(&again);
            assert_eq!(
                once, twice,
                "not idempotent for {input:?}: {once:?} vs {twice:?}"
            );
        }
    }

    /// libFuzzer `yaml_roundtrip` (14 bytes, crash-490c4beb): a folded scalar
    /// whose value carries a run of newlines between text lines. granit's
    /// folded read turns k blank lines into exactly k newlines, but the old
    /// line-splitting writer emitted one blank too few, so every run shrank a
    /// newline per round (4 -> 3 -> 2 -> ...). The fold-aware writer now closes
    /// every run length by construction; pin the crash input plus runs 1..=5.
    #[test]
    fn folded_newline_runs_roundtrip() {
        let input = ">\r,2C\u{f6bf}\r\r\r\r\r,";
        let node = crate::parser::parse(input, pyrs_schema::types::Schema::Core).unwrap();
        let once = to_yaml(&node);
        let again = crate::parser::parse(&once, pyrs_schema::types::Schema::Core)
            .unwrap_or_else(|e| panic!("output must re-parse: {e}\n---\n{once}\n---"));
        assert_eq!(once, to_yaml(&again), "crash input drift: {once:?}");
        for m in 1..=5usize {
            for value in [
                format!("a{}b\n", "\n".repeat(m)),
                format!("{}b\n", "\n".repeat(m)),
                format!("a{} b\n", "\n".repeat(m)),
                format!("{} b\n", "\n".repeat(m)),
            ] {
                let node = CustomNode::Scalar {
                    value: Arc::from(value.as_str()),
                    style: ScalarStyle::Folded,
                    chomping: Chomping::Clip,
                    block_indent: None,
                    meta: Default::default(),
                };
                let once = to_yaml(&node);
                let again = crate::parser::parse(&once, pyrs_schema::types::Schema::Core)
                    .unwrap_or_else(|e| panic!("{value:?}: must re-parse: {e}\n{once:?}"));
                assert_eq!(
                    once,
                    to_yaml(&again),
                    "folded run drifts for {value:?}: {once:?}"
                );
            }
        }
    }

    /// libFuzzer `yaml_roundtrip` (crash-b7a2285e): a folded scalar whose value
    /// has a MORE-INDENTED continuation line (leading tab/space) flanked by
    /// plain text lines. granit's fold rule keys on `leading_blank`: a
    /// more-indented line keeps the break *before* it and also suppresses the
    /// fold of the break *after* it, so an r-newline run touching a
    /// more-indented neighbour needs exactly r physical newlines — not r + 1.
    /// The writer previously padded every run to r + 1, so each round-trip
    /// gained a blank line (the ONCE/TWICE drift). Pin the crash input plus
    /// synthesized normal↔more-indented shapes and assert full value fidelity
    /// (re-parse preserves the scalar value), not just byte idempotency.
    #[test]
    fn folded_more_indented_continuation_roundtrip() {
        // crash-b7a2285e exact input.
        let crash = ">\n'\"\"\n\t<\t\t\t(\n(\t\t(\n([";
        for input in [crash, ">\na\n\tb\n", ">\n \tq\n r\n"] {
            let node = crate::parser::parse(input, pyrs_schema::types::Schema::Core)
                .unwrap_or_else(|e| panic!("{input:?} must parse: {e}"));
            let once = to_yaml(&node);
            let again = crate::parser::parse(&once, pyrs_schema::types::Schema::Core)
                .unwrap_or_else(|e| panic!("output must re-parse: {e}\n---\n{once}\n---"));
            assert_eq!(once, to_yaml(&again), "crash input drift: {once:?}");
            let scalar_value = |n: &CustomNode| match n {
                CustomNode::Scalar { value, .. } => value.as_ref().to_string(),
                other => panic!("expected scalar, got {other:?}"),
            };
            assert_eq!(
                scalar_value(&node),
                scalar_value(&again),
                "value not preserved for {input:?}: {once:?}"
            );
        }
    }

    /// libFuzzer `yaml_roundtrip` (crash-e432d4b8): a literal (`|`) block
    /// scalar whose first content line begins with a blank but a later line is
    /// shallower. The AST drops the source's explicit `|1` indicator, so the
    /// de-indented value (e.g. ` 1|l\n:t\n`) re-emitted with auto-detect lets
    /// granit read the deeper first line as the block indent and treat the
    /// shallower line as a dedent — the output no longer re-parses. The literal
    /// writer now forces an indentation indicator (mirroring the folded writer)
    /// so detection is skipped. Pin the crash input plus blank-first-line shapes
    /// with full value fidelity.
    #[test]
    fn literal_leading_blank_line_roundtrip() {
        for input in [
            "yaml: |1\n  1|l\n :t  ts  lins  lines\n\n",
            "k: |1\n   x\n  y\n",
            "k: |1\n  a\n  b\n c\n",
        ] {
            let node = crate::parser::parse(input, pyrs_schema::types::Schema::Core)
                .unwrap_or_else(|e| panic!("{input:?} must parse: {e}"));
            let once = to_yaml(&node);
            let again = crate::parser::parse(&once, pyrs_schema::types::Schema::Core)
                .unwrap_or_else(|e| panic!("output must re-parse: {e}\n---\n{once}\n---"));
            assert_eq!(
                once,
                to_yaml(&again),
                "literal drift for {input:?}: {once:?}"
            );
        }
    }

    /// libFuzzer `yaml_roundtrip` (crash-d0e84310): a block-style *empty*
    /// mapping/sequence used as a mapping value. An empty collection has no
    /// block form, so emitting `key:` then `  {}` on the next line re-reads as
    /// a FLOW mapping (flow_style flips), and the second round inlined it —
    /// ONCE `key:\n  {}` vs TWICE `key: {}` drift. Empty containers must always
    /// serialize inline. Pin the crash input plus empty-value shapes with tag.
    #[test]
    fn empty_container_value_is_inlined() {
        for input in [
            "base: &b\n  \n: 1xchi\n  \n!: 1xchild:\n  <<: *b\n: y: 2  # inline\n",
            "k:\n  {}\n",
            "k: !a {}\n",
            "? {}\n: !a {}\n",
            "a:\n  b: {}\n  c: []\n",
        ] {
            let node = crate::parser::parse(input, pyrs_schema::types::Schema::Core)
                .unwrap_or_else(|e| panic!("{input:?} must parse: {e}"));
            let once = to_yaml(&node);
            let again = crate::parser::parse(&once, pyrs_schema::types::Schema::Core)
                .unwrap_or_else(|e| panic!("output must re-parse: {e}\n---\n{once}\n---"));
            assert_eq!(once, to_yaml(&again), "drift for {input:?}: {once:?}");
        }
    }

    /// Print a unified diff when two YAML strings differ, then panic.
    macro_rules! assert_yaml_eq {
        ($expected:expr, $actual:expr) => {{
            let expected = $expected;
            let actual = $actual;
            let expected_str: &str = expected.as_ref();
            let actual_str: &str = actual.as_ref();
            if expected_str != actual_str {
                let diff = similar::TextDiff::from_lines(expected_str, actual_str);
                let out = diff
                    .unified_diff()
                    .context_radius(3)
                    .header("expected", "actual")
                    .to_string();
                panic!(
                    "YAML mismatch:\n\
                     expected ({} bytes):\n{expected_str:?}\n\
                     actual   ({} bytes):\n{actual_str:?}\n\n\
                     diff:\n{out}",
                    expected_str.len(),
                    actual_str.len()
                );
            }
        }};
    }

    /// Test fixture: core-schema parse with the standard options.
    fn parse_core(yaml: &str) -> CustomNode {
        crate::parser::parse_with_options(
            yaml,
            true,
            crate::parser::yaml::YamlSchema::Core,
            1000,
            crate::parser::DuplicateKeys::AsIs,
        )
        .unwrap()
    }

    /// libFuzzer `yaml_roundtrip` crash-c5b367d3 (68 bytes, minimised to 23):
    /// `bg: !:` TAB / `<<: #*b` / `  ::` TAB `!)`. The merge key is consumed and its
    /// note re-homed onto the pair it contributes, so the writer emits that note as a
    /// line right after `bg: !:` — a tag-only line with no scalar text, which the scanner
    /// still considers unfinished. It therefore handed the note to `bg`'s value, and the
    /// document settled only on the second round. Closing the pending line (writing the
    /// value's own `~`) makes the first emission the fixed point, and unlike re-routing
    /// the note it keeps the note on the node the AST says owns it.
    #[test]
    fn a_note_after_a_tag_only_line_keeps_its_owner_and_settles() {
        let raw = include_bytes!("../../../fuzz/seeds/yaml_roundtrip/former-crash-c5b367d3.seed");
        let src = std::str::from_utf8(raw).expect("seed is utf-8");
        let node = parse_core(src);
        let one = to_yaml(&node);
        assert_eq!(
            one.matches("# *").count(),
            1,
            "the re-homed note appears exactly once: {one:?}"
        );
        assert!(
            one.contains("bg: !: ~"),
            "the tag-only line is closed before the note line: {one:?}"
        );
        let again = to_yaml(&parse_core(&one));
        assert_eq!(
            again, one,
            "not a fixed point in one round: {one:?} -> {again:?}"
        );
    }

    /// libFuzzer `yaml_roundtrip` crash-08cf4fe4 (46 bytes): a pair follows a
    /// tag-only line and its key's inline note cannot ride the pair line (the value
    /// carries one of its own), so the note is inserted *above* the pair — directly
    /// under `bg: !:`. The scanner then reports it as `bg`'s value's leading note
    /// and the figure settles only on the second emission. The note is placed after
    /// the pair has been written, and every scalar write resets
    /// `pending_tag_insert_at`, so the close has to work from an offset captured at
    /// the pair's start (`close_captured_pending_line`) rather than the live field.
    #[test]
    fn a_key_note_below_a_pending_tag_only_line_keeps_its_owner() {
        let raw = include_bytes!("../../../fuzz/seeds/yaml_roundtrip/former-crash-08cf4fe4.seed");
        let src = std::str::from_utf8(raw).expect("seed is utf-8");
        let node = parse_core(src);
        let one = to_yaml(&node);
        assert!(
            one.contains("bg: !: ~"),
            "the tag-only line is closed before the note line: {one:?}"
        );
        assert_eq!(
            one.matches("# *b").count(),
            1,
            "the note appears exactly once: {one:?}"
        );
        let reparsed = parse_core(&one);
        let CustomNode::Mapping { pairs, .. } = &reparsed else {
            panic!("root is a mapping: {reparsed:#?}");
        };
        let (key, _) = pairs.iter().nth(1).expect("the crash input has two pairs");
        assert_eq!(
            key.leading_comments()
                .iter()
                .map(|c| c.text.as_ref())
                .collect::<Vec<_>>(),
            vec!["*b"],
            "the note still belongs to the `<<` key"
        );
        let again = to_yaml(&reparsed);
        assert_eq!(
            again, one,
            "not a fixed point in one round: {one:?} -> {again:?}"
        );
    }
    /// `write_mapping_pair` has a slot for it. The compact dash loop in
    /// `write_sequence_item` hand-rolls the same `key: value` line without that slot, so
    /// under a `- ` the note vanished on the *first* emission — silent data loss, not a
    /// relocation. Measured by holding everything else still: `a: !   # n` at the document
    /// root keeps its note, `- a: !   # n` dropped it; the tag-only value and the quoted
    /// key were both innocent.
    #[test]
    fn a_note_on_a_compact_dash_key_survives_the_first_emission() {
        for src in [
            "- a: !   # n\n",
            "- \"a\": !   # n\n",
            "- a: !   # ! - *:\n",
        ] {
            let node = parse_core(src);
            let one = to_yaml(&node);
            assert!(
                one.contains("# "),
                "{src:?} lost the key's note on the first emission: {one:?}"
            );
            let again = to_yaml(&parse_core(&one));
            assert_eq!(
                again, one,
                "not a fixed point in one round: {one:?} -> {again:?}"
            );
        }
    }

    /// granit 2.0 accepts an explicit key whose key or value is empty: `?`, `? `, `?\t` and
    /// `?\n:\n` are documents, not errors. The writer has no marker for an *empty* explicit key,
    /// so each re-emits as the null pair `~: ~` — the mapping the reader actually built, since an
    /// empty explicit key *is* the null key — and the second round is the first. Ruled
    /// 2026-10-14: accepted, with the re-emitted spelling recorded here and in
    /// `docs/dev/boundaries.md`, rather than the loader refusing input the pinned parser accepts.
    /// What is deliberately not preserved is the source's `?` layout: `? a` comes back compact as
    /// `a: b`, and only a key that needs the marker to round-trip at all (`? ?`) keeps it.
    #[test]
    fn a_degenerate_explicit_key_is_accepted_and_re_emits_the_null_pair() {
        for (src, emitted) in [
            ("?", "~: ~\n"),
            ("? ", "~: ~\n"),
            ("?\t", "~: ~\n"),
            ("?\n:\n", "~: ~\n"),
            ("? ?", "?\n  ~: ~\n:\n  ~\n"),
            ("? a\n: b", "a: b\n"),
        ] {
            let node = parse_core(src);
            let one = to_yaml(&node);
            assert_eq!(one, emitted, "{src:?} does not re-emit as measured");
            let again = to_yaml(&parse_core(&one));
            assert_eq!(
                again, one,
                "not a fixed point in one round: {one:?} -> {again:?}"
            );
        }
    }

    /// An alias in key position is a node the writer must spell, not one it may resolve away. The
    /// compact spelling `*x: v` is refused by this engine's own reader ("simple key expected ':'"),
    /// so the explicit marker is the only form that survives being read back here; ruamel.yaml
    /// agrees from 0.19 and read the compact form as an empty-tuple key on 0.18.16, which is why
    /// the version-scoped note lives in the cross-library test rather than in this rule.
    #[test]
    fn an_alias_key_is_written_with_the_explicit_marker_and_reads_back() {
        let src = "a: &x [1, 2]\n? *x\n: v\n";
        let one = to_yaml(&parse_core(src));
        assert_eq!(
            one, src,
            "the alias key must survive as an alias, not as `null`"
        );
        let again = to_yaml(&parse_core(&one));
        assert_eq!(again, one, "not a fixed point: {one:?} -> {again:?}");
    }

    /// The same node in a flow container, where the writer has no marker line to lean on. What
    /// must hold either way is that the emitted text re-reads into the tree it came from: an
    /// alias key resolved away is a different document, and dropped to `null` is a shorter one.
    #[test]
    fn an_alias_key_in_a_flow_mapping_reads_back_as_the_same_tree() {
        let src = "{a: &x [1, 2], ? *x : v}\n";
        let node = parse_core(src);
        let one = to_yaml(&node);
        assert_eq!(
            parse_core(&one),
            node,
            "alias key lost in one round: {one:?}"
        );
        let again = to_yaml(&parse_core(&one));
        assert_eq!(again, one, "not a fixed point: {one:?} -> {again:?}");
    }

    /// A note that ends a flow member's line is the one slot this engine's reader hands back to
    /// that member, measured over eight spellings: the value's note after the value, the key's
    /// note after the `:` (which forces the value onto the next line), an item's note after the
    /// item. Before this the writer answered none of them — the AST kept the note, `{A: x}` came
    /// out without it, and the note was gone for whoever read the text back.
    #[test]
    fn a_note_on_a_flow_member_is_written_and_reads_back() {
        for (src, expected) in [
            ("{A: x  # V\n}\n", "{A: x  # V\n }\n"),
            ("{A: # K\n  x}\n", "{A: # K\n x}\n"),
            ("[x  # V\n]\n", "[x  # V\n ]\n"),
            ("{A: 1, B: x  # V\n}\n", "{A: 1, B: x  # V\n }\n"),
            ("{A: x  # U\n, B: 2}\n", "{A: x  # U\n , B: 2}\n"),
        ] {
            let node = parse_core(src);
            let one = to_yaml(&node);
            assert_eq!(one, expected, "flow note emission for {src:?}");
            assert_eq!(
                parse_core(&one),
                node,
                "the note or the member changed shape on re-read: {one:?}"
            );
            let again = to_yaml(&parse_core(&one));
            assert_eq!(again, one, "not a fixed point: {one:?} -> {again:?}");
        }
    }

    /// A member note forces a line break, so the pair's continuation must not start at column 0
    /// when the container itself began mid-line: the reader reports `wrongly indented flow
    /// collection continuation` for that, both under a `k:` and under a `- `. The writer indents
    /// one past the bracket it wrote, which is measured to satisfy every context.
    #[test]
    fn a_flow_member_note_continues_deeper_than_the_block_that_holds_it() {
        for (src, expected) in [
            ("k:\n  {A: x  # V\n  }\n", "k: {A: x  # V\n    }\n"),
            ("- {A: x  # V\n}\n", "- {A: x  # V\n   }\n"),
            ("{A: [x  # V\n]}\n", "{A: [x  # V\n     ]}\n"),
        ] {
            let node = parse_core(src);
            let one = to_yaml(&node);
            assert_eq!(one, expected, "continuation column for {src:?}");
            let again = to_yaml(&parse_core(&one));
            assert_eq!(again, one, "not a fixed point: {one:?} -> {again:?}");
        }
    }

    /// A note the reader never hands to a flow member is a note the braces cannot hold: two on one
    /// member, and the second has no slot. Such a container goes block, where every note keeps its
    /// own line — the same answer the block path already gives.
    #[test]
    fn two_notes_on_one_flow_member_send_the_container_to_block() {
        let mut value = CustomNode::plain_scalar("x");
        value.push_leading_comment(Comment {
            text: "L1".into(),
            standalone: true,
        });
        value.push_leading_comment(Comment {
            text: "L2".into(),
            standalone: true,
        });
        value.set_comment(Comment {
            text: "T".into(),
            standalone: false,
        });
        let mut pairs = NodeMap::default();
        pairs.insert(CustomNode::plain_scalar("A"), value);
        let flow = CustomNode::Mapping {
            pairs,
            flow_style: true,
            meta: NodeMeta::default(),
        };
        let one = to_yaml(&flow);
        assert_eq!(one, "A:\n  # L1\n  # L2\n  x  # T\n");
        for text in ["L1", "L2", "T"] {
            assert!(one.contains(text), "note {text} missing from {one:?}");
        }
        let again = to_yaml(&parse_core(&one));
        assert_eq!(again, one, "not a fixed point: {one:?} -> {again:?}");
    }

    /// The other half of what the shrinking probe surfaced: a container used as a key inside a
    /// flow mapping. `write_scalar_for_key` has nothing to say about a mapping or a sequence, so
    /// the pair came back keyed by `null` — the same corruption PR #410 closed for an alias key,
    /// in the sibling branch of the same call. The marker form is measured readable for all three
    /// container shapes.
    #[test]
    fn a_container_key_in_a_flow_mapping_keeps_its_marker() {
        for src in ["{? {} : v}\n", "{? {A: 1} : v}\n", "{? [1, 2] : v}\n"] {
            let node = parse_core(src);
            let one = to_yaml(&node);
            assert!(one.contains("? "), "explicit-key marker dropped: {one:?}");
            assert_eq!(
                parse_core(&one),
                node,
                "container key lost in one round: {src:?} -> {one:?}"
            );
            let again = to_yaml(&parse_core(&one));
            assert_eq!(again, one, "not a fixed point: {one:?} -> {again:?}");
        }
    }

    /// A comment whose whole text is whitespace is not a note this engine's reader keeps: the line
    /// is a marker plus blanks, and the tree comes back with nothing attached. Recorded because the
    /// flow-note property in `pbt.rs` excludes exactly this case — an exclusion with no measurement
    /// beside it is where a blind spot goes back to sleep.
    #[test]
    fn a_comment_of_only_whitespace_is_not_a_note_the_reader_keeps() {
        fn carries_a_note(node: &CustomNode) -> bool {
            let own = node.comment().is_some() || !node.leading_comments().is_empty();
            own || match node {
                CustomNode::Mapping { pairs, .. } => pairs
                    .iter()
                    .any(|(k, v)| carries_a_note(k) || carries_a_note(v)),
                CustomNode::Sequence { items, .. } => items.iter().any(carries_a_note),
                _ => false,
            }
        }
        for src in ["{a: 1  #  \n}\n", "a: 1  #  \n", "[1  # \n]\n"] {
            let node = parse_core(src);
            assert!(
                !carries_a_note(&node),
                "a whitespace-only note survived: {src:?}"
            );
        }
    }

    /// A comment's trailing blanks are not part of its text: the reader hands `A ` back as `A`, and
    /// a comment of only blanks as no comment at all — in block style exactly as in flow, which is
    /// why the flow property normalizes the same way instead of the writer trying to fight it.
    #[test]
    fn a_comments_trailing_blanks_are_not_part_of_its_text() {
        let node = parse_core("a: 1  # A \n");
        let CustomNode::Mapping { pairs, .. } = &node else {
            panic!("expected a mapping");
        };
        let (_, value) = pairs.iter().next().unwrap_or_else(|| panic!("no pair"));
        let text = value
            .comment()
            .map(|c| c.text.to_string())
            .unwrap_or_else(|| "<none>".to_string());
        assert_eq!(text, "A", "trailing blank kept in the comment text");
    }

    /// A note whose whole text is blanks has no spelling this reader keeps, so the canonical
    /// emission writes none: `null  # ` re-reads as no note at all, and a second round would then
    /// differ from the first. Flow and block answer it the same way, from one rule.
    #[test]
    fn a_blank_note_is_written_nowhere_and_leaves_the_line_alone() {
        let build = |flow: bool| {
            let mut value = CustomNode::plain_scalar("x");
            value.set_comment(Comment {
                text: " ".into(),
                standalone: false,
            });
            let mut pairs = NodeMap::default();
            pairs.insert(CustomNode::plain_scalar("A"), value);
            CustomNode::Mapping {
                pairs,
                flow_style: flow,
                meta: NodeMeta::default(),
            }
        };
        assert_eq!(to_yaml(&build(true)), "{A: x}\n");
        assert_eq!(to_yaml(&build(false)), "A: x\n");
    }

    /// Each pair of a multi-pair compact item owns its own line, so each key note has to
    /// land on its own line — and a value that carries a note of its own keeps the slot,
    /// because one line has exactly one trailing note.
    #[test]
    fn each_compact_dash_line_keeps_its_own_key_note() {
        let src = "- a: !   # one\n  b: !   # two\n";
        let one = to_yaml(&parse_core(src));
        assert_eq!(one.matches("# one").count(), 1, "first note: {one:?}");
        assert_eq!(one.matches("# two").count(), 1, "second note: {one:?}");
        let again = to_yaml(&parse_core(&one));
        assert_eq!(again, one, "not a fixed point: {one:?} -> {again:?}");
    }

    /// The same loop also ignored the item's own leading stack: `  -` / `# z` / `a: 1`
    /// records the note on the item mapping, and the compact branch wrote only the pair,
    /// emitting `- a: 1` and dropping the note. Only the dash line can hold it, so it is
    /// hoisted above the dash — which is also where the sibling spelling (`- # z`) already
    /// puts it, so both inputs land on the same emission.
    #[test]
    fn a_leading_note_on_a_compact_dash_item_survives() {
        for src in [
            "-\n  # z\n  a: 1\n",
            "- # z\n  a: 1\n",
            "-\n  # z1\n  # z2\n  a: 1\n",
        ] {
            let one = to_yaml(&parse_core(src));
            assert!(
                one.contains("# z"),
                "{src:?} dropped the item's note: {one:?}"
            );
            let again = to_yaml(&parse_core(&one));
            assert_eq!(again, one, "not a fixed point: {one:?} -> {again:?}");
        }
    }

    /// A *later* pair can own a leading stack (`- a: 1` / `# z` / `b: 2` measures as
    /// `root[0][1].key.leading`), and its line begins at the pair indent, so the notes go on
    /// their own lines above it. The old loop wrote the indent and the key and skipped the
    /// stack, so the note was gone from the first emission.
    #[test]
    fn a_note_above_a_later_compact_dash_key_survives() {
        for src in [
            "- a: 1\n  # z\n  b: 2\n",
            "- a: 1\n  # z1\n  # z2\n  b: 2\n",
        ] {
            let one = to_yaml(&parse_core(src));
            assert_eq!(
                one, src,
                "the stack was dropped or the shape moved: {one:?}"
            );
            let again = to_yaml(&parse_core(&one));
            assert_eq!(again, one, "not a fixed point: {one:?} -> {again:?}");
        }
    }

    /// libFuzzer `yaml_roundtrip` crash-55c199ef (25 bytes, kept as found: the input no
    /// longer drifts, so `tmin` has nothing to take). `-` TAB `?"."` `:` TAB `!` CR ` #`
    /// CR CR `... #` TAB `! - *:` round-trips into a pair line whose note the reader hands
    /// to the **key**, and the compact dash loop had no slot for that, so the second
    /// emission dropped the note entirely — the class this fix closes.
    #[test]
    fn a_note_on_a_dash_key_from_the_ci_artifact_survives_one_round() {
        let raw = include_bytes!("../../../fuzz/seeds/yaml_roundtrip/former-crash-55c199ef.seed");
        let src = std::str::from_utf8(raw).expect("seed is utf-8");
        let one = to_yaml(&parse_core(src));
        assert!(
            one.contains("# ! - *:"),
            "the key's note vanished on the first emission: {one:?}"
        );
        let again = to_yaml(&parse_core(&one));
        assert_eq!(again, one, "not a fixed point: {one:?} -> {again:?}");
    }

    /// libFuzzer `yaml_roundtrip` crash-5561902a (88 bytes, minimised to 15: `b: ! #&`
    /// LF `#e` LF `? #!`). `close_pending_tag_line` remembers the tag-only line by an
    /// absolute offset; writing a simple key's inline note inserts text *before* that
    /// offset, and the remembered position was never shifted — so the closure checked the
    /// distance from the wrong place, decided the pending line was no longer adjacent, and
    /// left it open. The next round then read the following column-0 note line as the
    /// value's own leading note (`tree1` gains a second leading note), and the note moved
    /// from column 0 to indent 2. Shifting the marker on every earlier insertion keeps the
    /// line closed, the note on the key it belongs to, and the first emission the fixed point.
    #[test]
    fn a_key_note_inserted_before_a_pending_tag_line_keeps_the_closure() {
        let raw = include_bytes!("../../../fuzz/seeds/yaml_roundtrip/former-crash-5561902a.seed");
        let src = std::str::from_utf8(raw).expect("seed is utf-8");
        let one = to_yaml(&parse_core(src));
        assert!(
            one.contains("! ~\n"),
            "the tag-only line must be closed even after an earlier insertion: {one:?}"
        );
        assert_eq!(
            one.matches("# !").count() + one.matches("#!").count(),
            1,
            "the column-0 note survives exactly once: {one:?}"
        );
        let again = to_yaml(&parse_core(&one));
        assert_eq!(
            again, one,
            "not a fixed point in one round: {one:?} -> {again:?}"
        );
    }

    /// The value's own note has priority for the line's trailing slot; the key's note must
    /// not duplicate it into two notes on one line.
    #[test]
    fn a_value_note_still_owns_the_compact_dash_line_slot() {
        let src = "- a: 1  # own\n";
        let one = to_yaml(&parse_core(src));
        assert_eq!(one, src, "value-owned slot changed shape: {one:?}");
    }

    /// libFuzzer `yaml_roundtrip` crash-22cb5f67 (15 bytes): a `#` that is only *text*
    /// inside a quoted key used to refuse the note slot, stranding the document's own
    /// inline note on a line the reader hands to the next node, so the emission needed two
    /// rounds. The document's note now goes above the pair — `# -o` then `"+#": !- ` —
    /// which settles in one round and leaves the note on the container. The earlier spelling
    /// `"+#": !-   # -o` also settled, but re-read with the note on the key, so the
    /// container had silently lost it; see
    /// `a_containers_inline_note_after_a_text_less_value_settles_at_once` in `parser/mod.rs`
    /// for the ownership assertion on the unquoted key.
    #[test]
    fn a_quoted_hash_key_settles_the_containers_note_at_once() {
        let raw = include_bytes!("../../../fuzz/seeds/yaml_roundtrip/former-crash-22cb5f67.seed");
        let src = std::str::from_utf8(raw).expect("seed is utf-8");
        let one = to_yaml(&parse_core(src));
        assert_eq!(
            one, "# -o\n\"+#\": !-\n",
            "the container's note leads the pair, and the quoted `#` must not refuse it"
        );
        assert_eq!(
            one.matches('#').count(),
            2,
            "the quoted `#` in the key plus exactly one note, no duplication: {one:?}"
        );
        assert_eq!(
            to_yaml(&parse_core(&one)),
            one,
            "one emission is enough to reach the fixed point"
        );
    }

    /// libFuzzer `yaml_roundtrip` crash-7eb273bc (24 bytes) and crash-9733643a (27 bytes),
    /// each minimised to 13. A root mapping owns a note that sits on the line after its only
    /// value - a tag-only scalar that has a leading note of its own; the container's note
    /// used to be appended to that pending tag line, where the reader hands it to the value,
    /// so the second emission moved it. Asserted on both properties, because the earlier
    /// single-line spelling traded one for the other: it settles, but the key ends up
    /// owning a note the container was given.
    ///
    /// Both inputs break their lines with `\r`, so the ingest slot is the container's leading
    /// one now - what a `\n` spelling of the same document always gave, and the slot the
    /// emission is re-read into. `meta.comment()` holding the note was the CR-blind reading,
    /// and the writer had to route it; see
    /// `a_containers_inline_note_after_a_text_less_value_settles_at_once` for that history.
    #[test]
    fn a_note_above_a_pending_tag_line_keeps_its_owner() {
        for (name, raw) in [
            (
                "7eb273bc",
                include_bytes!("../../../fuzz/seeds/yaml_roundtrip/former-crash-7eb273bc.seed"),
            ),
            (
                "9733643a",
                include_bytes!("../../../fuzz/seeds/yaml_roundtrip/former-crash-9733643a.seed"),
            ),
        ] {
            let src = std::str::from_utf8(raw).expect("seed is utf-8");
            let tree = parse_core(src);
            let CustomNode::Mapping { meta, .. } = &tree else {
                panic!("{name}: {src:?} is not a mapping");
            };
            assert!(
                meta.comment().is_none(),
                "{name}: {src:?} breaks its lines with a CR, and a break separates the note \
                 from the container's inline slot"
            );
            let note = tree
                .leading_comments()
                .first()
                .map(|c| c.text.clone())
                .expect("the container owns the note as its leading note at the start");
            let one = to_yaml(&tree);
            assert!(
                one.starts_with("# "),
                "{name}: the container's note leads its pair instead of riding the tag line: {one:?}"
            );
            let again = parse_core(&one);
            let CustomNode::Mapping { pairs, .. } = &again else {
                panic!("{name}: {one:?} is not a mapping");
            };
            assert!(
                again.leading_comments().iter().any(|c| c.text == note),
                "{name}: the container no longer owns {note:?} after one round: {one:?}"
            );
            for (k, v) in pairs.iter() {
                assert!(
                    k.comment().is_none() && v.comment().is_none(),
                    "{name}: a node other than the container claimed {note:?}: {one:?}"
                );
            }
            assert_eq!(
                to_yaml(&again),
                one,
                "{name}: not a fixed point in one round: {one:?}"
            );
        }
    }

    /// An empty block container has no block spelling — `{}` and `[]` re-read as *flow*
    /// nodes — so giving one a line of its own below a `- ` made the next emission inline
    /// it: the first emission was never the fixed point. `pbt::tests::prop_mapping_order_preserved`
    /// found it on a Linux seed with a sequence-wrapped empty mapping used as a mapping key
    /// (`- ` / `    {}` then `- {}`), a tree no text input produces, so it is pinned from the
    /// AST here. The note and anchor variants matter because the exemption has to hold for
    /// them too: `- \n  {}  # cn` needed a round as well, and now settles on the dash line.
    #[test]
    fn an_empty_block_container_is_inlined_on_the_dash_line() {
        let empty_map = || CustomNode::plain_mapping(Default::default());

        let one = to_yaml(&CustomNode::plain_sequence(vec![empty_map()]));
        assert_eq!(
            one, "- {}\n",
            "an empty block mapping has no block spelling"
        );
        assert_eq!(
            to_yaml(&parse_core(&one)),
            one,
            "the dash line is where it settles: {one:?}"
        );

        let one = to_yaml(&CustomNode::plain_sequence(vec![
            CustomNode::plain_sequence(Vec::new()),
        ]));
        assert_eq!(one, "- []\n", "same for an empty block sequence");
        assert_eq!(to_yaml(&parse_core(&one)), one, "{one:?}");

        let mut noted = empty_map();
        if let CustomNode::Mapping { meta, .. } = &mut noted {
            meta.set_comment(Comment {
                text: Arc::from("cn"),
                standalone: true,
            });
        }
        let one = to_yaml(&CustomNode::plain_sequence(vec![noted]));
        assert_eq!(
            one, "- {}  # cn\n",
            "the note comes up to the dash line with its empty item"
        );
        assert_eq!(to_yaml(&parse_core(&one)), one, "{one:?}");

        let mut tagged = empty_map();
        if let CustomNode::Mapping { meta, .. } = &mut tagged {
            meta.set_anchor("a");
            meta.set_tag(Tag {
                handle: String::new(),
                suffix: "t".into(),
            });
        }
        let one = to_yaml(&CustomNode::plain_sequence(vec![tagged]));
        assert_eq!(one, "- &a !<t> {}\n", "anchor and tag ride along");
        assert_eq!(to_yaml(&parse_core(&one)), one, "{one:?}");

        // Control: a non-empty block mapping still takes its own lines under the dash.
        let one = to_yaml(&CustomNode::plain_sequence(vec![
            CustomNode::plain_mapping(
                [(CustomNode::plain_scalar("a"), CustomNode::plain_scalar("1"))]
                    .into_iter()
                    .collect(),
            ),
        ]));
        assert_eq!(one, "- a: 1\n", "the compact form is untouched: {one:?}");
    }

    /// A note carried by the item mapping itself had no slot on the dash line, so the mapping
    /// was pushed onto its own lines — and a note written after a block is filed by the reader
    /// with the pair that ends it, so the next emission compacted the line back and the text
    /// moved: `- \n  a: 1  # in` then `- a: 1  # in` (libFuzzer `edit_yaml` crash-61474da6,
    /// reached by a `set_comment` on `root[0]`). The compact line is where that note belongs.
    #[test]
    fn a_note_on_a_block_sequence_item_rides_its_dash_line() {
        let mut item = CustomNode::plain_mapping(
            [(CustomNode::plain_scalar("a"), CustomNode::plain_scalar("1"))]
                .into_iter()
                .collect(),
        );
        item.set_comment(Comment {
            text: "in".into(),
            standalone: false,
        });

        let one = to_yaml(&CustomNode::plain_sequence(vec![item]));
        assert_eq!(one, "- a: 1  # in\n", "the note has a dash line to sit on");
        assert_eq!(
            to_yaml(&parse_core(&one)),
            one,
            "not a fixed point: {one:?}"
        );
    }

    /// One YAML line has one trailing note, so when the pair line has claimed its slot the
    /// item's note takes the only other place the reader reports it back from: a line above
    /// the dash. Written inside the block instead it re-reads as the enclosing sequence's, and
    /// the next emission moves it up — the same second round as the single-pair shape, one
    /// branch over (`- \n  # in\n  a: 1  # vn` measured against `# in\n- a: 1  # vn`).
    #[test]
    fn an_item_note_with_no_room_on_the_dash_line_goes_above_it() {
        let mut value = CustomNode::plain_scalar("1");
        value.set_comment(Comment {
            text: "vn".into(),
            standalone: false,
        });
        let mut item = CustomNode::plain_mapping(
            [(CustomNode::plain_scalar("a"), value)]
                .into_iter()
                .collect(),
        );
        item.set_comment(Comment {
            text: "in".into(),
            standalone: false,
        });

        let one = to_yaml(&CustomNode::plain_sequence(vec![item]));
        assert_eq!(one, "# in\n- a: 1  # vn\n", "both notes keep their line");
        assert_eq!(
            to_yaml(&parse_core(&one)),
            one,
            "not a fixed point: {one:?}"
        );
    }

    /// The pending line this item may close belongs to the item *before* it. An empty tagged
    /// value in item 1 leaves `!t:` waiting for its own `~`, and when item 2's note has nowhere
    /// else to go it lands between that tag and the dash — a slot whose insertion silently made
    /// the pending marker stale, so the first emission kept a bare `!t:` and only the round
    /// after wrote its `~` (libFuzzer `edit_yaml` crash-beb3428d: `- &a0 !!ss:` / `# fuzz 47`
    /// settled as `- &a0 !!ss: ~` one round late).
    #[test]
    fn an_item_note_above_the_dash_pays_the_tag_only_line_it_sits_under() {
        let mut tagged_empty = NodeMeta::default();
        tagged_empty.set_anchor("a");
        tagged_empty.set_tag(Tag::primary("ss"));
        let empty = CustomNode::Scalar {
            value: String::new().into(),
            style: ScalarStyle::Plain,
            chomping: Chomping::Clip,
            block_indent: None,
            meta: tagged_empty,
        };
        let mut value = CustomNode::plain_scalar("1");
        value.set_comment(Comment {
            text: "vn".into(),
            standalone: false,
        });
        let mut item = CustomNode::plain_mapping(
            [(CustomNode::plain_scalar("a"), value)]
                .into_iter()
                .collect(),
        );
        item.set_comment(Comment {
            text: "in".into(),
            standalone: false,
        });

        let one = to_yaml(&CustomNode::plain_sequence(vec![empty, item]));
        assert_eq!(
            one, "- &a !!ss ~\n# in\n- a: 1  # vn\n",
            "the tag-only line pays its `~` before the note moves above the dash"
        );
        assert_eq!(
            to_yaml(&parse_core(&one)),
            one,
            "not a fixed point: {one:?}"
        );
    }

    /// A note that trails a *simple key* rode whatever line had just been
    /// written — which stopped being the pair line as soon as the value moved down
    /// to take a leading note of its own. On a tag-only value, a trailing note on
    /// that line re-reads as the *value's* leading note, so the note changed owner
    /// between rounds and the emission never settled: `b:\n  # ~\n  !   # &` then
    /// `b:\n  # ~\n  # &\n  ! ` (libFuzzer `yaml_roundtrip` crash-1b01ac3f, 93 bytes
    /// minimised to 11). The key's note has to stay on the `key:` line.
    #[test]
    fn a_keys_note_stays_on_the_key_line_when_the_value_moves_down() {
        let raw = include_bytes!("../../../fuzz/seeds/yaml_roundtrip/former-crash-1b01ac3f.seed");
        let src = std::str::from_utf8(raw).expect("seed is utf-8");
        let one = to_yaml(&parse_core(src));
        assert_eq!(
            one, "b:  # &\n  # ~\n  !\n",
            "the key's note belongs on the `key:` line, the value's own note below it"
        );
        assert_eq!(
            to_yaml(&parse_core(&one)),
            one,
            "one emission must already be the fixed point; first round was {one:?}"
        );
    }

    /// The predicate behind that fix, on its own terms: quoting and the
    /// whitespace rule decide whether a `#` on a written line is a marker.
    #[test]
    fn comment_marker_scan_respects_quoting() {
        assert!(line_has_comment_marker(b"a: 1  # note"));
        assert!(line_has_comment_marker(b"# whole line"));
        assert!(line_has_comment_marker(b"a: \"x#y\"  # real"));
        assert!(!line_has_comment_marker(b"\"+#\": !- "));
        assert!(!line_has_comment_marker(b"a: \"x#y\""));
        assert!(!line_has_comment_marker(b"a: 'x#y'"));
        assert!(!line_has_comment_marker(b"a: \"esc\\\"#still\""));
        assert!(!line_has_comment_marker(b"a: 'doubled''#still'"));
        assert!(
            !line_has_comment_marker(b"!-#tail"),
            "a `#` with no space before it is text, not a marker"
        );
    }

    /// libFuzzer `yaml_roundtrip` crash-e6551c75 (60 bytes) and crash-8f7085b0
    /// (43 bytes): the notes riding the marker spine inside a tagged container have
    /// to be lifted *with* the first key's own stack, or the header line is written
    /// first and the notes land under it — where the reader reports them as the
    /// tagged node's leading comments, so round 2 moves them above the header.
    /// Asserted exactly because the ordering *is* the fix.
    #[test]
    fn every_spine_note_clears_a_tagged_containers_header_line() {
        let cases = [
            (
                include_bytes!("../../../fuzz/seeds/yaml_roundtrip/former-crash-e6551c75.seed")
                    as &[u8],
                "# yrrrrrrrr!yrrrr%3c57\n# yrrrrrrrr!yrrrr%3c57%c\n!5j4? \n?\n  ~: ~\n:\n  ~\n",
            ),
            (
                include_bytes!("../../../fuzz/seeds/yaml_roundtrip/former-crash-8f7085b0.seed")
                    as &[u8],
                "# ycn-r\n# ?\n# y-r\n# r\n# yrrr\n!3b55?b55? \n?\n  ~: ~\n:\n  ~\n",
            ),
        ];
        for (raw, expected) in cases {
            let src = std::str::from_utf8(raw).expect("seed is utf-8");
            let one = to_yaml(&parse_core(src));
            assert_eq!(one, expected, "notes must sit above the header at once");
            assert_eq!(
                to_yaml(&parse_core(&one)),
                one,
                "one emission is enough to reach the fixed point"
            );
        }
    }

    #[test]
    fn test_pair_helper_matches_full_serialize() {
        let yaml = "a: 1\nb:\n  c: 2\n";
        let ast = parse_core(yaml);
        let full = crate::serializer::to_yaml(&ast);
        let mut s = Serializer::new(&SerializeOptions::default());
        let CustomNode::Mapping { pairs, .. } = &ast else {
            panic!()
        };
        for (k, v) in pairs.iter() {
            s.write_mapping_pair(k, v, 0, 0).unwrap();
        }
        assert_yaml_eq!(&full, &s.output);
    }

    #[test]
    fn test_item_helper_matches_full_serialize() {
        // mixed items: simple scalar + compact mapping (multi-key alignment) + block container
        let yaml = "- a\n- b: c\n  d: 1\n- - 1\n  - 2\n";
        let ast = parse_core(yaml);
        let full = crate::serializer::to_yaml(&ast);
        let mut s = Serializer::new(&SerializeOptions::default());
        let CustomNode::Sequence { items, .. } = &ast else {
            panic!()
        };
        for item in items.iter() {
            s.write_sequence_item(item, 0, 0, None).unwrap();
        }
        assert_yaml_eq!(&full, &s.output);
    }

    #[test]
    fn test_item_helper_preserves_compact_dash() {
        let yaml = "- host: a\n";
        let ast = parse_core(yaml);
        let mut s = Serializer::new(&SerializeOptions::default());
        let CustomNode::Sequence { items, .. } = &ast else {
            panic!()
        };
        s.write_sequence_item(&items[0], 0, 0, None).unwrap();
        assert_yaml_eq!(&s.output, "- host: a\n"); // P2: dash prefix must survive
    }

    #[test]
    fn test_serialize_plain_scalar() {
        let node = CustomNode::plain_scalar("hello");
        assert_yaml_eq!(to_yaml(&node), "hello\n");
    }

    #[test]
    fn test_serialize_scalar_with_comment() {
        let node = CustomNode::Scalar {
            value: Arc::from("value"),
            style: ScalarStyle::Plain,
            meta: NodeMeta::with_comment(crate::ast::Comment {
                text: Arc::from("a comment"),
                standalone: false,
            }),
            chomping: Chomping::Clip,
            block_indent: None,
        };
        assert_yaml_eq!(to_yaml(&node), "value  # a comment\n");
    }

    #[test]
    fn test_single_quoted_control_char_downgrades_to_double_quoted() {
        // Regression for the dialect re-parse fuzz (from_json5): a JSON5
        // single-quoted string holding a control char keeps SingleQuoted
        // style for fidelity, but `'\0'` is not re-parseable YAML. The
        // serializer must downgrade such values to double-quoted, which
        // escapes them losslessly.
        for value in ["\0", "a\u{1f}b", "line\nbreak", "\u{fffe}"] {
            let node = CustomNode::Scalar {
                value: Arc::from(value),
                style: ScalarStyle::SingleQuoted,
                meta: NodeMeta::default(),
                chomping: Chomping::Clip,
                block_indent: None,
            };
            let dumped = to_yaml(&node);
            let reparsed = parse_core(&dumped);
            let CustomNode::Scalar { value: got, .. } = reparsed else {
                panic!("re-parse of {dumped:?} did not yield a scalar")
            };
            assert_eq!(&*got, value, "round-trip via {dumped:?}");
        }
    }

    #[test]
    fn test_serialize_scalar_with_tag() {
        let node = CustomNode::Scalar {
            value: Arc::from("42"),
            style: ScalarStyle::Plain,
            meta: NodeMeta::with_tag(Tag::primary("int")),
            chomping: Chomping::Clip,
            block_indent: None,
        };
        assert_yaml_eq!(to_yaml(&node), "!!int 42\n");
    }

    #[test]
    fn test_serialize_mapping() {
        let key = CustomNode::plain_scalar("key");
        let value = CustomNode::plain_scalar("value");

        let mut pairs = NodeMap::default();
        pairs.insert(key, value);

        let node = CustomNode::Mapping {
            pairs,
            flow_style: false,
            meta: Default::default(),
        };

        assert_yaml_eq!(to_yaml(&node), "key: value\n");
    }

    #[test]
    fn test_serialize_complex_key() {
        let key = CustomNode::Sequence {
            items: vec![
                CustomNode::plain_scalar("key1"),
                CustomNode::plain_scalar("key2"),
            ],
            flow_style: false,
            meta: Default::default(),
        };
        let value = CustomNode::plain_scalar("value");

        let mut pairs = NodeMap::default();
        pairs.insert(key, value);

        let node = CustomNode::Mapping {
            pairs,
            flow_style: false,
            meta: Default::default(),
        };

        let output = to_yaml(&node);
        assert!(output.contains("?\n"));
        // The explicit-key spelling must re-parse.
        let reparsed = crate::parser::parse_with_options(
            &output,
            true,
            crate::parser::yaml::Schema::Core,
            1000,
            crate::parser::DuplicateKeys::AsIs,
        );
        assert!(reparsed.is_ok(), "{output:?} -> {reparsed:?}");
    }

    /// Serialize `node` and assert the emitted text re-parses; returns the
    /// text so callers can also pin the exact spelling.
    fn assert_reparses(node: &CustomNode) -> String {
        let out = to_yaml(node);
        let reparsed = crate::parser::parse_with_options(
            &out,
            true,
            crate::parser::yaml::Schema::Core,
            1000,
            crate::parser::DuplicateKeys::AsIs,
        );
        assert!(
            reparsed.is_ok(),
            "serialized output failed to re-parse: {out:?} -> {reparsed:?}"
        );
        out
    }

    fn literal_scalar(value: &str) -> CustomNode {
        let mut node = CustomNode::quoted_scalar(value);
        node.set_scalar_style(ScalarStyle::Literal);
        node
    }

    /// A literal scalar pinned to an explicit indentation indicator, as
    /// `|2` in the source would produce.
    fn literal_scalar_with_indent(value: &str, indent: u8) -> CustomNode {
        let mut node = literal_scalar(value);
        if let CustomNode::Scalar { block_indent, .. } = &mut node {
            *block_indent = Some(indent);
        }
        node
    }

    /// The `|2` header has to survive a round trip together with the body
    /// indentation it pins. Without it the reader re-detects the content
    /// indent from the *first* body line, so a body whose first line is
    /// deeper than the rest (`4RWC.yaml`) would come back as a dedent.
    ///
    /// The indicator is relative to the line carrying the header, so a
    /// top-level `yaml: |2` puts the body at column 2 — which then leaves the
    /// second line's own 2 leading spaces as content.
    #[test]
    fn explicit_block_indent_indicator_round_trips() {
        let mut pairs = NodeMap::default();
        pairs.insert(
            CustomNode::plain_scalar("yaml"),
            literal_scalar_with_indent("[1, 2, 3]  \n  \n", 2),
        );
        let node = CustomNode::Mapping {
            pairs,
            flow_style: false,
            meta: Default::default(),
        };
        let out = assert_reparses(&node);
        assert_yaml_eq!("yaml: |2\n  [1, 2, 3]  \n    \n", &out);

        // The indicator is the only thing that makes the shallower second
        // line part of the body rather than a dedent, so the re-parsed value
        // must be byte-identical to the original.
        let reparsed = crate::parser::parse_with_options(
            &out,
            true,
            crate::parser::yaml::Schema::Core,
            1000,
            crate::parser::DuplicateKeys::AsIs,
        )
        .expect("re-parse");
        let CustomNode::Mapping { pairs, .. } = &reparsed else {
            panic!("unexpected shape: {reparsed:?}");
        };
        let Some(CustomNode::Scalar { value, .. }) = pairs.get(&CustomNode::plain_scalar("yaml"))
        else {
            panic!("missing `yaml` key: {out:?}");
        };
        assert_eq!(value.as_ref(), "[1, 2, 3]  \n  \n");
    }

    /// Chomping precedes indentation in a block header (`c-b-block-header`),
    /// so the two indicators have to be emitted in that order.
    #[test]
    fn block_indent_indicator_follows_chomping_indicator() {
        let mut node = literal_scalar_with_indent("x\ny", 2);
        if let CustomNode::Scalar { chomping, .. } = &mut node {
            *chomping = Chomping::Strip;
        }
        let mut pairs = NodeMap::default();
        pairs.insert(CustomNode::plain_scalar("a"), node);
        let mapping = CustomNode::Mapping {
            pairs,
            flow_style: false,
            meta: Default::default(),
        };
        let out = assert_reparses(&mapping);
        assert_yaml_eq!("a: |-2\n  x\n  y\n", &out);
    }

    /// The pinned number must drive the body indent, not `indent_size`: at
    /// `a:\n  b: |-4` the header sits on the `b:` line (column 2), so the body
    /// lands at column 6. Deriving it from `indent_size` would emit a `|-4`
    /// header over a column-4 body, and the reader would believe the header.
    #[test]
    fn explicit_block_indent_is_relative_to_parent_line() {
        let mut inner = NodeMap::default();
        inner.insert(
            CustomNode::plain_scalar("b"),
            literal_scalar_with_indent("x\ny", 4),
        );
        let mut outer = NodeMap::default();
        outer.insert(
            CustomNode::plain_scalar("a"),
            CustomNode::Mapping {
                pairs: inner,
                flow_style: false,
                meta: Default::default(),
            },
        );
        let node = CustomNode::Mapping {
            pairs: outer,
            flow_style: false,
            meta: Default::default(),
        };
        let out = assert_reparses(&node);
        assert_yaml_eq!("a:\n  b: |-4\n      x\n      y\n", &out);
    }

    /// No indicator in, no indicator out: the writer must not invent one
    /// (it would pin a value the source never expressed).
    #[test]
    fn block_scalar_without_indicator_keeps_derived_indent() {
        let mut pairs = NodeMap::default();
        pairs.insert(CustomNode::plain_scalar("b"), literal_scalar("x\ny"));
        let node = CustomNode::Mapping {
            pairs,
            flow_style: false,
            meta: Default::default(),
        };
        let out = assert_reparses(&node);
        assert_yaml_eq!("b: |-\n  x\n  y\n", &out);
    }

    /// The block scalar's parent, reached through a sequence item whose mapping
    /// value was pushed onto its own line by a leading note.
    fn own_line_literal(value: &str) -> CustomNode {
        let mut scalar = CustomNode::quoted_scalar(value);
        scalar.set_scalar_style(ScalarStyle::Literal);
        scalar.set_comment(crate::ast::Comment {
            text: "A".into(),
            standalone: true,
        });
        let mut pairs = NodeMap::default();
        pairs.insert(CustomNode::plain_scalar("a"), scalar);
        CustomNode::Sequence {
            items: vec![CustomNode::Mapping {
                pairs,
                flow_style: false,
                meta: Default::default(),
            }],
            flow_style: false,
            meta: Default::default(),
        }
    }

    fn own_line_value_text(out: &str) -> String {
        let reparsed = crate::parser::parse_with_options(
            out,
            true,
            crate::parser::yaml::Schema::Core,
            1000,
            crate::parser::DuplicateKeys::AsIs,
        )
        .expect("re-parse");
        let CustomNode::Sequence { items, .. } = &reparsed else {
            panic!("unexpected shape: {reparsed:?}");
        };
        let CustomNode::Mapping { pairs, .. } = &items[0] else {
            panic!("expected a block mapping item: {reparsed:?}");
        };
        let Some(CustomNode::Scalar { value, .. }) = pairs.get(&CustomNode::plain_scalar("a"))
        else {
            panic!("missing `a` in {out:?}");
        };
        value.as_ref().to_string()
    }

    /// A block scalar pushed onto its own line by a leading note still takes its
    /// indentation indicator from the **parent node**, not from the header line.
    ///
    /// Here the pair sits at column 2 and the header at column 4. The writer
    /// invented `|-2` for the value `" "` and then laid the body out at
    /// `header(4) + 2`, but the reader — granit, PyYAML and ruamel alike, all
    /// measured on this shape — strips `parent(2) + 2 = 4` columns and hands back
    /// `"   "`. The emitted document therefore changed the value the tree held.
    /// Found by the property tier's residue attribution: 434 of 4000 drawn trees,
    /// every one of them this same two-column shift.
    /// A note line above the pair's own line, at the pair's indent.
    ///
    /// Measured against the reader: a note line written directly above a key that is not
    /// the mapping's first belongs to **that key**, so the pair line's single trailing
    /// slot is not the only place a key's note can live.
    /// A key carrying a standalone note of its own.
    fn noted_key(key: CustomNode) -> CustomNode {
        let mut key = key;
        key.set_comment(crate::ast::Comment {
            text: "2".into(),
            standalone: true,
        });
        key
    }

    /// The compact sequence form prints the first key's notes on no line at all.
    ///
    /// `write_mapping_pair` puts a simple key's leading notes above the pair, and the compact
    /// `- key: value` loop does the same for every pair *but the first* — that one shares the
    /// dash line, so nothing ever printed its notes. The shape the shrinker minimised to is a
    /// `null` key over a one-space value: `- null: " "`, the key's `# 2` gone. Same for a
    /// scalar key, and it is why the round-trip tier still cannot assert unconditionally.
    #[test]
    fn a_standalone_note_above_a_compact_first_key_reaches_the_document() {
        for key in [
            noted_key(CustomNode::Null {
                meta: Default::default(),
            }),
            noted_key(CustomNode::plain_scalar("a")),
        ] {
            let mut pairs = NodeMap::default();
            pairs.insert(key, CustomNode::quoted_scalar("x"));
            let node = CustomNode::Sequence {
                items: vec![CustomNode::Mapping {
                    pairs,
                    flow_style: false,
                    meta: Default::default(),
                }],
                flow_style: false,
                meta: Default::default(),
            };
            let out = assert_reparses(&node);
            assert!(out.contains("# 2"), "the key's note vanished: {out:?}");
            // A note promoted to a line has to settle on the first emission: the reader hands a
            // line above a mapping's first pair to the mapping, and the writer prints a
            // container's notes above it too, so the shape must not keep moving.
            let again = crate::parser::parse_with_options(
                &out,
                true,
                crate::parser::yaml::Schema::Core,
                1000,
                crate::parser::DuplicateKeys::AsIs,
            )
            .expect("re-parse");
            let twice = to_yaml(&again);
            assert_eq!(twice, out, "second emission drifted: {out:?} -> {twice:?}");
        }
    }

    #[test]
    fn a_key_note_with_no_room_on_the_pair_line_is_written_above_it() {
        let mut key = CustomNode::plain_scalar("b");
        key.set_comment(crate::ast::Comment {
            text: "K".into(),
            standalone: false,
        });
        let mut value = CustomNode::plain_scalar("2");
        value.set_comment(crate::ast::Comment {
            text: "V".into(),
            standalone: false,
        });
        let mut pairs = NodeMap::default();
        pairs.insert(CustomNode::plain_scalar("a"), CustomNode::plain_scalar("1"));
        pairs.insert(key, value);
        let node = CustomNode::Mapping {
            pairs,
            flow_style: false,
            meta: Default::default(),
        };
        let out = assert_reparses(&node);
        assert!(out.contains("# K"), "the key note vanished: {out:?}");
        assert!(out.contains("# V"), "the value note vanished: {out:?}");

        // And it stayed the key's own: the note is not merely present in the text.
        let reparsed = crate::parser::parse_with_options(
            &out,
            true,
            crate::parser::yaml::Schema::Core,
            1000,
            crate::parser::DuplicateKeys::AsIs,
        )
        .expect("re-parse");
        let CustomNode::Mapping { pairs, .. } = &reparsed else {
            panic!("unexpected shape: {reparsed:?}");
        };
        let owned = pairs
            .iter()
            .find(|(k, _)| matches!(k, CustomNode::Scalar { value, .. } if &**value == "b"))
            .expect("`b` survived the round trip");
        let notes: Vec<String> = owned
            .0
            .leading_comments()
            .iter()
            .map(|c| c.text.to_string())
            .collect();
        assert_eq!(
            notes,
            vec!["K".to_string()],
            "the note moved off its key: {out:?}"
        );
    }

    /// The same collision on the first pair of a mapping, where the reader gives the note
    /// line to the container rather than the key: the text still has to reach the document.
    #[test]
    fn a_first_pair_key_note_with_no_room_still_reaches_the_text() {
        let mut key = CustomNode::plain_scalar("a");
        key.set_comment(crate::ast::Comment {
            text: "K".into(),
            standalone: false,
        });
        let mut value = CustomNode::plain_scalar("1");
        value.set_comment(crate::ast::Comment {
            text: "V".into(),
            standalone: false,
        });
        let mut pairs = NodeMap::default();
        pairs.insert(key, value);
        let node = CustomNode::Mapping {
            pairs,
            flow_style: false,
            meta: Default::default(),
        };
        let out = assert_reparses(&node);
        assert!(out.contains("# K"), "the key note vanished: {out:?}");
        assert!(out.contains("# V"), "the value note vanished: {out:?}");
    }

    /// The compact sequence form hand-rolls the same pair line, and drops the same note.
    #[test]
    fn a_compact_item_key_note_with_no_room_is_written_above_it() {
        let mut key = CustomNode::plain_scalar("b");
        key.set_comment(crate::ast::Comment {
            text: "K".into(),
            standalone: false,
        });
        let mut value = CustomNode::plain_scalar("2");
        value.set_comment(crate::ast::Comment {
            text: "V".into(),
            standalone: false,
        });
        let mut pairs = NodeMap::default();
        pairs.insert(CustomNode::plain_scalar("a"), CustomNode::plain_scalar("1"));
        pairs.insert(key, value);
        let node = CustomNode::Sequence {
            items: vec![CustomNode::Mapping {
                pairs,
                flow_style: false,
                meta: Default::default(),
            }],
            flow_style: false,
            meta: Default::default(),
        };
        let out = assert_reparses(&node);
        assert!(out.contains("# K"), "the key note vanished: {out:?}");
        assert!(out.contains("# V"), "the value note vanished: {out:?}");
    }

    /// A key's note may ride only its own pair's line.
    ///
    /// `block_header_break` records the last block header the writer put down - anywhere. The slot
    /// rule took it without asking whose line that was, so for a pair whose value is a *container*
    /// the outer key's note was inserted into a **nested** pair's header line: two comments merged
    /// into one text, and with an indentation indicator the header was commented away entirely,
    /// leaving a body no block declares. The shape the property tier minimized to - a key `" "`
    /// carrying a note over a mapping whose last value is a folded block - does not re-parse at
    /// all (`misplaced bracket`).
    #[test]
    fn a_key_note_never_rides_a_nested_pairs_header_line() {
        let mut folded = CustomNode::quoted_scalar("]$$2.RzM*yl>");
        folded.set_scalar_style(ScalarStyle::Folded);
        if let CustomNode::Scalar {
            block_indent, meta, ..
        } = &mut folded
        {
            *block_indent = Some(5);
            meta.set_comment(crate::ast::Comment {
                text: "%note".into(),
                standalone: false,
            });
        }
        let mut inner = NodeMap::default();
        inner.insert(CustomNode::plain_scalar("a"), CustomNode::plain_scalar(" "));
        let mut key_a = CustomNode::plain_scalar("A");
        key_a.set_comment(crate::ast::Comment {
            text: "%inner".into(),
            standalone: false,
        });
        inner.insert(key_a, folded);
        let mut outer_key = CustomNode::plain_scalar(" ");
        outer_key.set_comment(crate::ast::Comment {
            text: "a".into(),
            standalone: false,
        });
        let mut outer = NodeMap::default();
        outer.insert(outer_key, CustomNode::plain_mapping(inner));
        let node = CustomNode::plain_mapping(outer);

        let out = assert_reparses(&node);
        assert!(out.contains("# a"), "the key note vanished: {out:?}");
        assert!(out.contains("# %note"), "the block note vanished: {out:?}");
        assert!(
            !out.contains("# a  #") && !out.contains("# a >"),
            "two notes were merged onto one header line: {out:?}"
        );
        assert!(
            out.lines()
                .any(|line| line.starts_with("\" \":") && line.contains("# a")),
            "the key note belongs to its own pair line: {out:?}"
        );
    }

    /// The same rule with no block scalar in sight.
    ///
    /// The reader's span, not the body's style, is what decides this: a nested container's
    /// note line written below its last entry lands outside the span, so the shape here is a
    /// sequence item carrying a note over a single `null` entry that has a note of its own -
    /// the tier minimized to it after the block-scalar case closed, which is why the rule is
    /// stated by indent rather than by "the tail is a block body".
    #[test]
    fn a_nested_container_note_is_written_above_its_own_line() {
        let mut entry = CustomNode::Null {
            meta: Default::default(),
        };
        entry.set_comment(crate::ast::Comment {
            text: "0".into(),
            standalone: false,
        });
        let mut item = CustomNode::Sequence {
            items: vec![entry],
            flow_style: false,
            meta: Default::default(),
        };
        item.set_comment(crate::ast::Comment {
            text: "$".into(),
            standalone: false,
        });
        let mut root = CustomNode::Sequence {
            items: vec![
                item,
                CustomNode::Sequence {
                    items: vec![],
                    flow_style: false,
                    meta: Default::default(),
                },
            ],
            flow_style: false,
            meta: Default::default(),
        };
        root.set_comment(crate::ast::Comment {
            text: "0".into(),
            standalone: false,
        });

        let once = assert_reparses(&root);
        let parsed = crate::parser::parse_with_options(
            &once,
            true,
            crate::parser::yaml::Schema::Core,
            1000,
            crate::parser::DuplicateKeys::AsIs,
        )
        .expect("the first emission re-parses");
        let twice = assert_reparses(&parsed);
        assert!(
            twice.contains('$'),
            "the container note vanished on the second emission: {once:?} -> {twice:?}"
        );
        assert_eq!(
            once, twice,
            "the emission needs a second round to settle: {once:?} -> {twice:?}"
        );
    }

    /// A sequence item whose subtree ends in a block scalar, carrying a note of its own,
    /// plus a sibling that ends the outer sequence, and a note on that outer sequence.
    fn noted_item_over_block_body() -> CustomNode {
        let mut body = CustomNode::quoted_scalar("A");
        body.set_scalar_style(ScalarStyle::Literal);
        body.set_chomping(crate::ast::Chomping::Strip);
        let mut item = CustomNode::Sequence {
            items: vec![body],
            flow_style: false,
            meta: Default::default(),
        };
        item.set_comment(crate::ast::Comment {
            text: "$".into(),
            standalone: false,
        });
        let mut root = CustomNode::Sequence {
            items: vec![
                item,
                CustomNode::Sequence {
                    items: vec![],
                    flow_style: false,
                    meta: Default::default(),
                },
            ],
            flow_style: false,
            meta: Default::default(),
        };
        root.set_comment(crate::ast::Comment {
            text: "0".into(),
            standalone: false,
        });
        root
    }

    /// The shape the round-trip tier named last: 1 tree in ~20 000.
    ///
    /// A container's own note falls back to a bare comment line at that container's indent
    /// when its tail line cannot host one, and for an item whose body is a block scalar that
    /// line lands *below* the body. The reader files a note line below a block with the node
    /// that ended the block - the same fact `note_line_above_last_pair` records for a pending
    /// tag line - so the container had already lost `$` by the time the second emission ran,
    /// and the text "settled" by dropping it. Survival and the fixed point are asserted
    /// together on purpose: a placement that loses the note is also stable.
    #[test]
    fn a_container_note_below_a_block_body_survives_the_second_emission() {
        let node = noted_item_over_block_body();
        let once = assert_reparses(&node);
        let parsed = crate::parser::parse_with_options(
            &once,
            true,
            crate::parser::yaml::Schema::Core,
            1000,
            crate::parser::DuplicateKeys::AsIs,
        )
        .expect("the first emission re-parses");
        let twice = assert_reparses(&parsed);
        assert!(
            twice.contains('$'),
            "the item note vanished on the second emission: {once:?} -> {twice:?}"
        );
        assert_eq!(
            once, twice,
            "the emission needs a second round to settle: {once:?} -> {twice:?}"
        );
    }

    #[test]
    fn an_own_line_block_header_measures_its_indicator_from_the_parent() {
        let node = own_line_literal(" ");
        let out = assert_reparses(&node);
        assert_eq!(own_line_value_text(&out), " ", "{out:?}");
    }

    /// The same rule when the indicator came from the source rather than from the
    /// writer: `|4` under a header at column 4 means content at `parent(2) + 4`.
    #[test]
    fn an_own_line_block_header_keeps_a_source_indicator_parent_relative() {
        let mut scalar = literal_scalar_with_indent("x", 4);
        scalar.set_comment(crate::ast::Comment {
            text: "A".into(),
            standalone: true,
        });
        let mut pairs = NodeMap::default();
        pairs.insert(CustomNode::plain_scalar("a"), scalar);
        let node = CustomNode::Sequence {
            items: vec![CustomNode::Mapping {
                pairs,
                flow_style: false,
                meta: Default::default(),
            }],
            flow_style: false,
            meta: Default::default(),
        };
        let out = assert_reparses(&node);
        assert_eq!(own_line_value_text(&out), "x", "{out:?}");
    }

    /// A block scalar's body has to survive the key's note.
    ///
    /// A simple key's inline note has no slot between the key and its `:`, so the
    /// writer rides it on "the pair line, at the end" — and when the value is a
    /// block scalar that end is its **last body line**, where `#` is not a comment.
    /// The note therefore became content: `- a: |-` + `    a  # a` re-read the value
    /// as `"a  # a"`, inventing bytes the tree never held. Found by the property
    /// tier's residue attribution, and the shape the tier had been filtering. The
    /// note now rides the header line, where a reader hands it to the value and the
    /// body keeps its bytes.
    fn key_note_over_block_scalar(compact: bool) -> CustomNode {
        let mut key = CustomNode::plain_scalar("a");
        key.set_comment(crate::ast::Comment {
            text: "n".into(),
            standalone: false,
        });
        let mut pairs = NodeMap::default();
        pairs.insert(key, literal_scalar("abc"));
        let mapping = CustomNode::Mapping {
            pairs,
            flow_style: false,
            meta: Default::default(),
        };
        if compact {
            CustomNode::Sequence {
                items: vec![mapping],
                flow_style: false,
                meta: Default::default(),
            }
        } else {
            mapping
        }
    }

    fn block_value_of(out: &str) -> String {
        let reparsed = crate::parser::parse_with_options(
            out,
            true,
            crate::parser::yaml::Schema::Core,
            1000,
            crate::parser::DuplicateKeys::AsIs,
        )
        .expect("re-parse");
        let root = match &reparsed {
            CustomNode::Sequence { items, .. } => &items[0],
            other => other,
        };
        let CustomNode::Mapping { pairs, .. } = root else {
            panic!("expected a block mapping: {reparsed:?}");
        };
        let Some(CustomNode::Scalar { value, .. }) = pairs.get(&CustomNode::plain_scalar("a"))
        else {
            panic!("missing `a` in {out:?}");
        };
        value.as_ref().to_string()
    }

    #[test]
    fn a_key_note_rides_the_block_header_not_the_body() {
        for compact in [false, true] {
            let node = key_note_over_block_scalar(compact);
            let out = assert_reparses(&node);
            assert_eq!(block_value_of(&out), "abc", "{out:?}");
            assert!(out.contains("# n"), "the note vanished: {out:?}");
        }
    }

    #[test]
    fn nested_literal_block_scalar_body_follows_parent_indent() {
        let mut inner = NodeMap::default();
        inner.insert(CustomNode::plain_scalar("b"), literal_scalar("x\ny"));
        let mut outer = NodeMap::default();
        outer.insert(
            CustomNode::plain_scalar("a"),
            CustomNode::Mapping {
                pairs: inner,
                flow_style: false,
                meta: Default::default(),
            },
        );
        let node = CustomNode::Mapping {
            pairs: outer,
            flow_style: false,
            meta: Default::default(),
        };
        let out = assert_reparses(&node);
        assert_yaml_eq!("a:\n  b: |-\n    x\n    y\n", &out);
    }

    #[test]
    fn seq_item_literal_block_scalar_body_hangs_off_dash() {
        let seq = CustomNode::Sequence {
            items: vec![literal_scalar("x\ny")],
            flow_style: false,
            meta: Default::default(),
        };
        let out = assert_reparses(&seq);
        assert_yaml_eq!("- |-\n  x\n  y\n", &out);
    }

    #[test]
    fn compact_dash_literal_block_scalar_body_indents_past_key() {
        let mut pairs = NodeMap::default();
        pairs.insert(CustomNode::plain_scalar("b"), literal_scalar("x\ny"));
        let seq = CustomNode::Sequence {
            items: vec![CustomNode::Mapping {
                pairs,
                flow_style: false,
                meta: Default::default(),
            }],
            flow_style: false,
            meta: Default::default(),
        };
        let out = assert_reparses(&seq);
        assert_yaml_eq!("- b: |-\n    x\n    y\n", &out);
    }

    #[test]
    fn literal_block_scalar_in_flow_demotes_to_double_quoted() {
        let seq = CustomNode::Sequence {
            items: vec![literal_scalar("x")],
            flow_style: true,
            meta: Default::default(),
        };
        let out = assert_reparses(&seq);
        assert_eq!(&out, "[\"x\"]\n");
    }

    #[test]
    fn plain_scalar_with_edge_spaces_is_quoted() {
        let mut pairs = NodeMap::default();
        pairs.insert(
            CustomNode::plain_scalar("k"),
            CustomNode::plain_scalar(" %"),
        );
        let node = CustomNode::Mapping {
            pairs,
            flow_style: false,
            meta: Default::default(),
        };
        let out = assert_reparses(&node);
        assert_eq!(&out, "k: \" %\"\n");
    }

    #[test]
    fn plain_scalar_with_comma_in_flow_is_quoted() {
        let seq = CustomNode::Sequence {
            items: vec![CustomNode::plain_scalar("a,b")],
            flow_style: true,
            meta: Default::default(),
        };
        let out = assert_reparses(&seq);
        assert_eq!(&out, "[\"a,b\"]\n");
    }

    #[test]
    fn tagged_empty_block_container_puts_header_on_braces_line() {
        let seq = CustomNode::Sequence {
            items: vec![],
            flow_style: false,
            meta: NodeMeta::with_tag(Tag {
                handle: "!".into(),
                suffix: "a".into(),
            }),
        };
        let out = assert_reparses(&seq);
        assert_eq!(&out, "!a []\n");
    }

    #[test]
    fn seq_item_value_with_standalone_comment_is_not_compacted() {
        let mut pairs = NodeMap::default();
        pairs.insert(
            CustomNode::plain_scalar("0"),
            CustomNode::Null {
                meta: NodeMeta::with_comment(crate::ast::Comment {
                    text: "note".into(),
                    standalone: true,
                }),
            },
        );
        let seq = CustomNode::Sequence {
            items: vec![CustomNode::Mapping {
                pairs,
                flow_style: false,
                meta: Default::default(),
            }],
            flow_style: false,
            meta: Default::default(),
        };
        assert_reparses(&seq);
    }

    #[test]
    fn test_serialize_max_depth_exceeded() {
        let inner = CustomNode::plain_scalar("leaf");
        let mut current = inner;
        for _ in 0..200 {
            let mut m = NodeMap::default();
            m.insert(CustomNode::plain_scalar("a"), current);
            current = CustomNode::plain_mapping(m);
        }
        let options = SerializeOptions {
            indent_size: 2,
            explicit_start: false,
            explicit_end: false,
            sort_keys: false,
            max_depth: 50,
            ..Default::default()
        };
        let result = to_yaml_with_options(&current, &options);
        assert!(result.is_err());
        assert!(matches!(
            result,
            Err(SerializeError::MaxDepthExceeded(DepthError(50)))
        ));
    }

    #[test]
    fn test_serialize_indent_mapping() {
        let mut inner = NodeMap::default();
        inner.insert(CustomNode::plain_scalar("b"), CustomNode::plain_scalar("1"));
        let inner_map = CustomNode::Mapping {
            pairs: inner,
            flow_style: false,
            meta: Default::default(),
        };
        let mut pairs = NodeMap::default();
        pairs.insert(CustomNode::plain_scalar("a"), inner_map);
        let node = CustomNode::Mapping {
            pairs,
            flow_style: false,
            meta: Default::default(),
        };
        let options = SerializeOptions {
            indent_mapping: 4,
            ..Default::default()
        };
        assert_eq!(
            to_yaml_with_options(&node, &options).unwrap(),
            "a:\n    b: 1\n"
        );
    }

    #[test]
    fn test_serialize_indent_sequence() {
        let inner_seq = CustomNode::Sequence {
            items: vec![CustomNode::plain_scalar("1"), CustomNode::plain_scalar("2")],
            flow_style: false,
            meta: Default::default(),
        };
        let node = CustomNode::Sequence {
            items: vec![inner_seq],
            flow_style: false,
            meta: Default::default(),
        };
        let options = SerializeOptions {
            indent_sequence: 4,
            ..Default::default()
        };
        assert_eq!(
            to_yaml_with_options(&node, &options).unwrap(),
            "- \n    - 1\n    - 2\n"
        );
    }

    #[test]
    fn test_serialize_indent_offset() {
        let mut pairs = NodeMap::default();
        pairs.insert(CustomNode::plain_scalar("a"), CustomNode::plain_scalar("1"));
        let node = CustomNode::Mapping {
            pairs,
            flow_style: false,
            meta: Default::default(),
        };
        let options = SerializeOptions {
            indent_offset: 2,
            ..Default::default()
        };
        assert_yaml_eq!(to_yaml_with_options(&node, &options).unwrap(), "  a: 1\n");
    }

    #[test]
    fn test_standalone_comment_before_simple_key() {
        let yaml = "a: 1\n# c1\nb: 2\n";
        let ast = crate::parser::parse_with_options(
            yaml,
            true,
            crate::parser::yaml::YamlSchema::Core,
            1000,
            crate::parser::DuplicateKeys::AsIs,
        )
        .unwrap();
        assert_yaml_eq!(crate::serializer::to_yaml(&ast), "a: 1\n# c1\nb: 2\n");
    }

    #[test]
    fn test_standalone_comment_before_nested_key() {
        let yaml = "top:\n  x: 1\n  # c2\n  y: 2\n";
        let ast = crate::parser::parse_with_options(
            yaml,
            true,
            crate::parser::yaml::YamlSchema::Core,
            1000,
            crate::parser::DuplicateKeys::AsIs,
        )
        .unwrap();
        assert_yaml_eq!(
            crate::serializer::to_yaml(&ast),
            "top:\n  x: 1\n  # c2\n  y: 2\n"
        );
    }

    /// A note written *under* a container's own anchor/tag header line re-reads as
    /// that container's leading comment, so one emission step never reached a fixed
    /// point: the writer put the tag line first, and the next round moved the note
    /// above it (libFuzzer `yaml_roundtrip` crash-77a8039b, 28 bytes). Such a note is
    /// now lifted above the header — the one line the reader hands it back from.
    #[test]
    fn a_note_under_a_tag_header_is_lifted_above_it() {
        let yaml = "!5b4?\n ? \n#yrrrrrrrrrrrr%3c ";
        let ast = crate::parser::parse_with_options(
            yaml,
            true,
            crate::parser::yaml::YamlSchema::Core,
            1000,
            crate::parser::DuplicateKeys::AsIs,
        )
        .unwrap();
        let one = crate::serializer::to_yaml(&ast);
        assert!(
            one.starts_with("# yrrrrrrrrrrrr%3c\n!5b4? \n"),
            "the note must be lifted above the tag line: {one:?}"
        );
        let again = crate::parser::parse_with_options(
            &one,
            true,
            crate::parser::yaml::YamlSchema::Core,
            1000,
            crate::parser::DuplicateKeys::AsIs,
        )
        .unwrap();
        assert_eq!(
            crate::serializer::to_yaml(&again),
            one,
            "one emission step must reach the fixed point: {one:?}"
        );
    }

    /// Both note stacks go above a block container's tag header, and the first
    /// emission is already the fixed point. This shape used to be pinned as the
    /// deliberate *cost* of a guard, because a node owned one leading slot and a
    /// second stack there would have overwritten the first; the slot is a `Vec`
    /// now, so refusing the lift only made the emission take an extra round to
    /// arrive at the same spelling (measured before the change: round 0 kept
    /// `# b` under the header, round 1 hoisted it, round 2 was the fixed point).
    /// Re-derived rather than quietly kept, and pinned in both directions: the
    /// order the reader agrees on, and that no note is lost or duplicated.
    #[test]
    fn notes_stack_above_a_tagged_containers_own_note() {
        let yaml = "# a\n!5b4?\n?\n# b\nk: v\n";
        let ast = crate::parser::parse_with_options(
            yaml,
            true,
            crate::parser::yaml::YamlSchema::Core,
            1000,
            crate::parser::DuplicateKeys::AsIs,
        )
        .unwrap();
        let one = crate::serializer::to_yaml(&ast);
        assert_eq!(
            one.lines().filter(|line| line.starts_with("# ")).count(),
            2,
            "both stacks survive above the header: {one:?}"
        );
        assert_eq!(one, "# a\n# b\n!5b4? \n~: ~\nk: v\n", "and in source order");
        let again = crate::parser::parse_with_options(
            &one,
            true,
            crate::parser::yaml::YamlSchema::Core,
            1000,
            crate::parser::DuplicateKeys::AsIs,
        )
        .unwrap();
        assert_eq!(
            crate::serializer::to_yaml(&again),
            one,
            "one emission step must reach the fixed point: {one:?}"
        );
    }

    /// A note in the first key's inline slot, under a header inside a header, lifts in one round.
    ///
    /// `"k": !s:  # n` leaves the note in the *key's* inline slot - a tag-only value occupies no
    /// line-end slot of its own. Under one header the reader hands that lifted note to the mapping
    /// and returns it there, which is already a fixed point; under a second header (`&a0` over
    /// `&a3`) it belongs one level further out, so the lift has to go all the way in the emission
    /// that saw it. The guard on the lift asked only the leading stacks, skipped the lift the walk
    /// makes, and the note then climbed one header per round: libFuzzer `edit_yaml`
    /// crash-db718a7e.
    #[test]
    fn a_first_key_inline_note_climbs_a_chain_of_headers_in_one_round() {
        let yaml = "- &a0\n  - &a3\n    \"k\": !s:  # n\n";
        let ast = crate::parser::parse_with_options(
            yaml,
            true,
            crate::parser::yaml::YamlSchema::Core,
            1000,
            crate::parser::DuplicateKeys::AsIs,
        )
        .unwrap();
        let one = crate::serializer::to_yaml(&ast);
        assert_eq!(one, "- \n  # n\n  &a0 \n  - \n    &a3 \n    \"k\": !s:\n");
        let again = crate::parser::parse_with_options(
            &one,
            true,
            crate::parser::yaml::YamlSchema::Core,
            1000,
            crate::parser::DuplicateKeys::AsIs,
        )
        .unwrap();
        assert_eq!(
            crate::serializer::to_yaml(&again),
            one,
            "one emission step must reach the fixed point: {one:?}"
        );
    }

    /// An empty container offers one inline slot, so a stack of notes above it used
    /// to keep only one: the comment-only document `# d1` + `# d2` came back as
    /// `{}  # d1` with the rest gone. The earlier notes are now written above the
    /// token — which is also where a reader reports them from — so a single emission
    /// is already stable.
    #[test]
    fn notes_above_an_empty_container_all_survive() {
        let mut node = CustomNode::Mapping {
            pairs: NodeMap::default(),
            flow_style: false,
            meta: NodeMeta::default(),
        };
        for text in ["d1", "d2", "d3"] {
            node.push_leading_comment(crate::ast::Comment {
                text: text.into(),
                standalone: true,
            });
        }
        let one = to_yaml(&node);
        assert_eq!(one, "# d1\n# d2\n{}  # d3\n", "{one:?}");
        let again = to_yaml(
            &crate::parser::parse(&one, crate::parser::yaml::YamlSchema::Core)
                .expect("emitted document re-parses"),
        );
        assert_eq!(again, one, "{one:?} must be a fixed point: {again:?}");
    }

    #[test]
    fn test_wrap_plain_scalar_does_not_split_multibyte() {
        // A value longer than the wrap width with a 4-byte char straddling the
        // continuation slice (byte 78). `wrap_plain_scalar` must floor the
        // slice to a char boundary instead of panicking, and must never split
        // inside the multi-byte character.
        let value =
            format!("x {}y", "y".repeat(75)) + &char::from_u32(0x10a09b).unwrap().to_string();
        let mut out = String::new();
        wrap_plain_scalar(&mut out, &value, 80, 2);
        assert!(out.contains('\u{10a09b}'), "multibyte char lost: {out:?}");
        assert!(out.contains("yyy"), "wrapped output incomplete: {out:?}");
    }

    /// Issue #336, ruled: the write path does not look for keys its reader resolves alike.
    ///
    /// Folding such a pair — or refusing it — needs a pass over every key of every mapping, and
    /// that was measured rather than estimated: +31…33% on the five `serialize_*` scenarios on the
    /// branch that tried it (`docs/dev/perf.md`), structural rather than incidental, so no
    /// implementation of it fits the committed 0.5% floor. The boundary that already touches each
    /// key once is the edit layer, and it does resolve by identity: see
    /// `tests/test_edit.py::TestKeyIdentityAcrossSpellings` and the construction case pinned with
    /// this ruling. What stays unsupervised is a caller who builds a `NodeMap` by hand.
    ///
    /// So this test pins the shape of that unsupervised path instead of a fix: the writer writes
    /// both lines and the reader is the one that refuses them, or answers with one entry. Anyone who
    /// later folds at emission, or reports it, must edit this test and say what moved the price.
    #[test]
    fn the_write_path_keeps_both_lines_of_a_pair_its_reader_resolves_as_one() {
        use crate::parser::yaml::Schema;
        use crate::parser::{ParseError, parse_with_options};

        let nul = |tag: Option<&str>, comment: Option<&str>| {
            let mut meta = NodeMeta::default();
            if let Some(t) = tag {
                meta.set_tag(Tag::primary(t));
            }
            if let Some(c) = comment {
                meta.set_comment(Comment {
                    text: c.into(),
                    standalone: false,
                });
            }
            CustomNode::Null { meta }
        };
        let plain = |value: &str| CustomNode::Scalar {
            value: value.into(),
            style: ScalarStyle::Plain,
            chomping: Chomping::Clip,
            block_indent: None,
            meta: NodeMeta::default(),
        };
        let two = |a: CustomNode, b: CustomNode| {
            let mut pairs = NodeMap::default();
            // Distinct values, so a dropped entry shows up as a lost line rather than an overwrite.
            pairs.insert(a, plain("one"));
            pairs.insert(b, plain("two"));
            CustomNode::plain_mapping(pairs)
        };

        // Row 1 of the issue's table: the pair the property tier minimised to.
        let text = to_yaml(&two(nul(Some("E"), Some("0")), nul(Some("E"), None)));
        assert_eq!(
            text.lines().count(),
            2,
            "the writer folded a line it was ruled not to fold: {text:?}"
        );
        let err = parse_with_options(
            &text,
            true,
            Schema::Core,
            1000,
            crate::parser::DuplicateKeys::AsIs,
        )
        .expect_err("two `!E null` keys are the shape the reader refuses");
        assert!(
            matches!(err, ParseError::DuplicateKey(_)),
            "expected a duplicate-key refusal, got {err}"
        );

        // Row 2: a null node beside a plain `null` reads as one key without saying so, and the
        // document that comes back is one entry shorter than the tree that produced it.
        let text = to_yaml(&two(nul(None, None), plain("null")));
        assert_eq!(
            text.lines().count(),
            2,
            "the writer dropped a line: {text:?}"
        );
        let CustomNode::Mapping { pairs: read, .. } = parse_with_options(
            &text,
            true,
            Schema::Core,
            1000,
            crate::parser::DuplicateKeys::AsIs,
        )
        .expect("re-parses") else {
            panic!("{text:?} did not re-read as a mapping");
        };
        assert_eq!(read.len(), 1, "the silent shortening, as ruled: {text:?}");
    }
}
