//! The direct-load surface: which documents the value-only fast path can answer.
//!
//! The fast path materializes a YAML value straight from granit's event stream, without
//! building the round-trip AST. That is sound only for documents whose *value* the event
//! stream determines completely. Anchors, aliases, tags, merge keys, multi-document
//! streams and parse errors have to fall back to the AST pipeline, which owns the
//! authoritative diagnostics.
//!
//! The decision belongs to the engine rather than to the Python binding: it is a property
//! of the document and the grammar, not of the object the value is materialized into. The
//! binding crate supplies the materialization and asks this module whether the document is
//! inside the surface.
//!
//! Two cheap pre-vetoes run before the event stream is collected, because bailing late
//! costs a full collection pass plus the follow-up AST parse:
//!
//! - a single `&` byte flags anchored documents. An alias cannot exist without an anchor
//!   definition, so the anchor marker covers both.
//! - a separator *line* after the first line flags multi-document streams. A leading
//!   `---` (an explicit single-document start) stays on the fast path.
//!
//! Both scans are cheap *filters*, not the decision. An `&` inside a quoted/plain scalar or a
//! comment, and a lone `...` that only closes one document, used to cost those documents the
//! fast path for no correctness reason. A byte-level lexical shape check now decides whether an
//! `&` can be an anchor at all; only suspicious shapes pay for a granit `Scanner` confirmation
//! (a full scan on every `&` document was measured slower than the fast path it saved). A
//! separator-line hit is likewise confirmed by the scanner. Implicit keys get their own cheap
//! guard: the direct builder and the AST disagree on their key order, so they stay on the AST
//! path regardless of the performance filters. The event-layer vetoes below remain the
//! correctness boundary even if a scanner check is ever too permissive.

use alloc::vec::Vec;
use granit_parser::{
    Event, Parser as SaphyrParser, Scanner, Span, SpannedEventReceiver, StrInput, TokenType,
};

/// A collected event with the span position granit reports at.
pub struct DirectEvent<'a> {
    /// The event itself; its scalar text borrows from the source.
    pub event: Event<'a>,
    /// Where granit reported the event.
    pub span: Span,
}

/// Phase 1: drain the parser into a Vec, bailing on anything the direct surface cannot
/// reproduce. Parse errors also bail: the AST path reruns and produces the authoritative,
/// byte-identical diagnostic.
struct Collector<'a> {
    events: Vec<DirectEvent<'a>>,
    bail: bool,
    docs: usize,
}

impl<'a> Collector<'a> {
    fn push(&mut self, event: Event<'a>, span: Span) {
        self.events.push(DirectEvent { event, span });
    }
}

impl<'a> SpannedEventReceiver<'a> for Collector<'a> {
    fn on_event(&mut self, event: Event<'a>, span: Span) {
        if self.bail {
            return;
        }
        match &event {
            Event::StreamStart | Event::StreamEnd | Event::Comment(..) => {}
            Event::DocumentStart(..) => {
                self.docs += 1;
                if self.docs > 1 {
                    self.bail = true;
                }
            }
            Event::DocumentEnd => {}
            // Anchors and aliases stay on the AST surface: measured
            // event-span replay never beat parse+to_dict (anchored docs
            // regressed ~+48% paying collection overhead *plus* the AST
            // fallback), and a byte-level pre-veto is impossible since
            // aliases reference anchors by id. Revisit with parser-level
            // integration, not stream-level.
            Event::Alias(_) => self.bail = true,
            Event::Scalar(value, _, anchor_id, tag) => {
                if tag.is_some() || *anchor_id != 0 {
                    self.bail = true;
                    return;
                }
                // Merge keys veto the fast path (the AST layer owns `<<`
                // semantics). Rejected regardless of position: a literal
                // "<<" scalar is vanishingly rare outside merge keys, and
                // losing the fast path there is harmless.
                if value == "<<" {
                    self.bail = true;
                    return;
                }
                self.push(event, span);
            }
            Event::MappingStart(_, anchor_id, tag) | Event::SequenceStart(_, anchor_id, tag) => {
                if tag.is_some() || anchor_id != &0 {
                    self.bail = true;
                    return;
                }
                self.push(event, span);
            }
            Event::MappingEnd | Event::SequenceEnd => self.push(event, span),
            _ => self.bail = true, // granit Event is #[non_exhaustive]
        }
    }
}

/// Cheap line filter for streams that may hold more than one document: a separator at column
/// zero after the first line. Only a whole line equal to `---` / `...`, or one starting with
/// that marker and a space, matches; indented block-scalar content never does. A hit is only a
/// *candidate* — [`document_separator_is_real`] decides whether it is an actual second document
/// or merely the `...` closing a single one.
fn has_later_document_separator(src: &str) -> bool {
    let mut lines = src.lines();
    lines.next();
    lines.any(|l| l == "---" || l == "..." || l.starts_with("--- ") || l.starts_with("... "))
}

/// Conservative, independent filter for implicit (empty) keys: a line whose first non-blank
/// character is `:` or `?` may open one.
///
/// The direct builder inserts an implicit key in event order while the AST mapping reorders it,
/// so the two readers disagree on key order for those documents. That is an independent,
/// pre-existing limitation of the builder — not something caused by widening the `&` filter —
/// so its guard must run for *every* document and must never be skippable by another filter.
/// Indented block-scalar content and document markers are excluded. The line scan is deliberately
/// coarse: a false positive only costs one document its fast path.
fn has_implicit_key_candidate(src: &str) -> bool {
    src.lines().any(|line| {
        let stripped = line.trim_start();
        if stripped.starts_with("---") || stripped.starts_with("...") {
            return false;
        }
        stripped.starts_with(':') || stripped.starts_with('?')
    })
}

/// Byte-level pre-check: is there an `&` that could be an anchor definition?
///
/// A full scanner pass over every `&` document was measured to cost more than the fast path saves
/// on larger documents, so the scanner is only reached from here. Quoted scalars (including
/// multi-line ones), comments and block-scalar bodies are skipped; a plain `x&y` or a URL's
/// `?a=1&b=2` has no node-property boundary and is skipped as well. An `&` at a node-property
/// boundary with an anchor-name first character is *suspicious* and goes to
/// [`anchor_bytes_are_real`] for the authoritative token decision. Anything ambiguous keeps the
/// veto rather than risking a false allow.
fn ampersand_could_be_anchor(src: &str) -> bool {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut block_indent: Option<usize> = None;

    for line in src.lines() {
        let indent = line.len() - line.trim_start().len();
        let stripped = line.trim_start();
        if quote.is_none() {
            if let Some(parent) = block_indent {
                if stripped.is_empty() || indent > parent {
                    continue;
                }
                block_indent = None;
            }
            let header = stripped.split('#').next().unwrap_or("").trim_end();
            if header
                .split_whitespace()
                .next_back()
                .is_some_and(|word| word.starts_with('|') || word.starts_with('>'))
            {
                block_indent = Some(indent);
                continue;
            }
        }

        let mut commented = false;
        let mut previous: Option<char> = None;
        let mut chars = line.chars().peekable();
        while let Some(ch) = chars.next() {
            if let Some(mark) = quote {
                if mark == '"' && escaped {
                    escaped = false;
                } else if mark == '"' && ch == '\\' {
                    escaped = true;
                } else if ch == mark {
                    if mark == '\'' && chars.peek() == Some(&'\'') {
                        chars.next(); // doubled quote stays inside the single-quoted scalar
                    } else {
                        quote = None;
                    }
                }
                previous = Some(ch);
                continue;
            }
            if commented {
                previous = Some(ch);
                continue;
            }
            match ch {
                '#' if previous.is_none() || previous.is_some_and(char::is_whitespace) => {
                    commented = true;
                    previous = Some(ch);
                }
                '\'' | '"' => {
                    quote = Some(ch);
                    previous = Some(ch);
                }
                '&' => {
                    let at_property = previous.is_none()
                        || previous.is_some_and(char::is_whitespace)
                        || matches!(previous, Some('[' | '{' | ','));
                    if !at_property {
                        previous = Some(ch);
                        continue;
                    }
                    let has_name = chars.peek().is_some_and(|next| {
                        next.is_ascii_alphanumeric() || *next == '_' || *next == '-'
                    });
                    if !has_name {
                        return true; // ambiguous (`v: &`) — keep the veto
                    }
                    return true; // suspicious — the scanner has the final word
                }
                _ => previous = Some(ch),
            }
        }
        escaped = false; // escapes never survive a line break
    }
    false
}

/// Authoritative scanner check for a suspicious `&`: a real `TokenType::Anchor` whose span
/// covers one of the source's `&` bytes. A scan error keeps the veto so the AST path can produce
/// the diagnostic. This runs only after [`ampersand_could_be_anchor`] found a candidate.
fn anchor_bytes_are_real(src: &str) -> bool {
    for token in Scanner::new(StrInput::new(src)) {
        match token {
            Ok(token) if matches!(token.token_type(), TokenType::Anchor(_)) => {
                if token
                    .span()
                    .slice(src)
                    .is_some_and(|text| text.as_bytes().contains(&b'&'))
                {
                    return true;
                }
            }
            Ok(_) => {}
            Err(_) => return true,
        }
    }
    false
}

/// Whether a separator line found by the cheap filter really denotes more than one document.
///
/// Granit emits no `DocumentStart` for an *implicit* first document, so "a second document" is
/// operationalized as a `DocumentStart` after any document content, or after a `DocumentEnd`.
/// A lone `DocumentEnd` (`a: 1\n...\n`, with trailing comments) closes one document and stays on
/// the fast path. Scan errors keep the veto for the AST to diagnose.
fn document_separator_is_real(src: &str) -> bool {
    let mut seen_content = false;
    let mut seen_document_end = false;
    for token in Scanner::new(StrInput::new(src)) {
        let token = match token {
            Ok(token) => token,
            Err(_) => return true,
        };
        match token.token_type() {
            TokenType::DocumentStart if seen_content || seen_document_end => return true,
            TokenType::DocumentEnd => {
                if seen_document_end {
                    return true;
                }
                seen_document_end = true;
                seen_content = true;
            }
            // Stream/document framing and directives are not document *content*: an explicit
            // `---` opening the first document is still a single-document stream.
            TokenType::StreamStart
            | TokenType::StreamEnd
            | TokenType::Comment(_)
            | TokenType::VersionDirective(..)
            | TokenType::TagDirective(..)
            | TokenType::ReservedDirective(..) => {}
            _ => seen_content = true,
        }
    }
    false
}

/// The events of a document the direct surface can answer, or `None` when the document is
/// outside it.
///
/// `None` is the whole answer for the caller: the AST pipeline owns the diagnostic, so the
/// fast path has nothing to say about *why* a document was refused.
pub fn replicable_events(src: &str) -> Option<Vec<DirectEvent<'_>>> {
    // The implicit-key guard is independent of the performance filters: the builder's key order
    // disagrees with the AST's for those documents, so they must never take the fast path.
    if has_implicit_key_candidate(src) {
        return None;
    }
    // Anchored documents stay on the AST path. The byte scan and the lexical shape check are
    // nanosecond-scale and skip quoted/plain/comment `&` entirely; only a shape that could be a
    // real anchor pays for the scanner confirmation. Aliases cannot exist without an anchor
    // definition, and tags/merge keys are vetoed precisely at the event layer.
    if src.as_bytes().contains(&b'&')
        && ampersand_could_be_anchor(src)
        && anchor_bytes_are_real(src)
    {
        return None;
    }
    // Cheap structural filter for multi-document streams: bailing only when the collector
    // reaches the second DocumentStart wastes a full collection pass plus the AST rerun
    // (measured +58% on multi-document loads). Only a line-start separator hit triggers the
    // scanner check, which distinguishes a lone `...` closing one document from a real second
    // document. A leading `---` (explicit single-doc start) never reaches this check.
    if has_later_document_separator(src) && document_separator_is_real(src) {
        return None;
    }
    let mut collector = Collector {
        events: Vec::new(),
        bail: false,
        docs: 0,
    };
    let mut parser = SaphyrParser::new_from_str(src);
    match parser.load(&mut collector, true) {
        Ok(()) if !collector.bail => Some(collector.events),
        // A parse error bails here and the AST path reruns for the authoritative diagnostic.
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use granit_parser::{Scanner, StrInput, TokenType};

    /// The veto exactly as [`replicable_events`] reaches it: the two cheap byte/line filters,
    /// the scanner confirmation on a filter hit, then the collector's own answer.
    ///
    /// Pinned here rather than only in `tests/test_reader_parity.py`, which mirrors these rules
    /// to floor its corpus: a mirror is only trustworthy next to the decision it mirrors. The
    /// decision lives in this crate, so its test does too — and this crate's test tier builds
    /// no Python runtime, so the surface the fast path answers on is asserted without one.
    fn would_bail(src: &str) -> bool {
        replicable_events(src).is_none()
    }

    /// The scanner is the new precision layer; pin its token span before pinning the decisions
    /// built on it, so a granit upgrade that stops including `&` in an Anchor span is caught here
    /// instead of silently degrading the early veto into the collector's late one.
    #[test]
    fn anchor_token_span_covers_the_source_ampersand() {
        let src = "a: &x 1\n";
        let anchors: Vec<_> = Scanner::new(StrInput::new(src))
            .filter_map(Result::ok)
            .filter(|token| matches!(token.token_type(), TokenType::Anchor(_)))
            .collect();
        assert_eq!(anchors.len(), 1);
        assert_eq!(anchors[0].span().slice(src), Some("&x"));
    }

    #[test]
    fn implicit_key_guard_is_independent_of_the_ampersand_filter() {
        for src in [":\ng& b b x: 1\n", "? [a, b]\n: x&y\n", "a: 1\n: 2\n"] {
            assert!(
                has_implicit_key_candidate(src),
                "{src:?} may hold an implicit key"
            );
            assert!(would_bail(src), "{src:?} must stay on the AST path");
        }
        for src in ["a: 1\n", "---\na: 1\n...\n", "a: x&y\n"] {
            assert!(
                !has_implicit_key_candidate(src),
                "{src:?} has no implicit key candidate"
            );
        }
        // Accepted false positive: indented block-scalar text starting with `:` or `?`.
        assert!(has_implicit_key_candidate("note: |\n  : not a key\n"));
    }

    #[test]
    fn cheap_ampersand_shape_check_skips_innocuous_bytes() {
        for src in ["a: &x 1\n", "a: &x 1\nb: *x\n", "- &x [1]\n", "v: &\n"] {
            assert!(
                ampersand_could_be_anchor(src),
                "{src:?} has an anchor-shaped ampersand"
            );
        }
        for src in [
            "a: \"x & y\"\n",
            "a: 'x & y'\n",
            "a: x&y\n",
            "# see & note\na: 1\n",
            "note: |\n  header & tail\n",
            "\"a&b\": 1\n",
            "text: \"first\n  second & third\"\n",
            "url: \"https://example.com/cb?a=1&b=2\"\n",
        ] {
            assert!(
                !ampersand_could_be_anchor(src),
                "{src:?} has no anchor-shaped ampersand"
            );
        }
    }

    #[test]
    fn the_scanner_confirms_only_real_anchors() {
        assert!(anchor_bytes_are_real("a: &x 1\n"));
        assert!(anchor_bytes_are_real("a: &x 1\nb: *x\n"));
        for src in [
            "a: \"x & y\"\n",
            "a: x&y\n",
            "# see & note\na: 1\n",
            "\"a&b\": 1\n",
        ] {
            assert!(!anchor_bytes_are_real(src), "{src:?} has no anchor token");
        }
    }

    #[test]
    fn only_a_second_document_is_a_real_separator() {
        assert!(!document_separator_is_real("a: 1\n...\n"));
        assert!(!document_separator_is_real("---\na: 1\n...\n"));
        assert!(!document_separator_is_real("a: 1\n...\n# tail\n"));
        // A directive on line 1 followed by an explicit `---` on line 2 is still one document.
        assert!(!document_separator_is_real("%YAML 1.2\n---\na: 1\n"));
        assert!(!document_separator_is_real(
            "note: |\n  header\n  ---\n  footer\n"
        ));
        for src in [
            "a: 1\n---\nb: 2\n",
            "a: 1\n...\n---\nb: 2\n",
            "a: 1\n--- \nb: 2\n",
        ] {
            assert!(
                document_separator_is_real(src),
                "{src:?} has a second document"
            );
        }
    }

    #[test]
    fn value_only_documents_stay_on_the_direct_surface() {
        for (src, reason) in [
            ("a: 1\n", "plain mapping"),
            ("a:\n  b: [1, 2]\n  c: {d: e}\n", "nested collections"),
            ("list:\n  - one\n  - two\n", "block sequence"),
            ("block: |\n  line\n  more\n", "block scalar"),
            ("quoted: \"an exclamation mark!\"\n", "quoted punctuation"),
            (
                "url: \"https://example.com/cb?a=1&b=2\"\n",
                "double-quoted &",
            ),
            ("url: 'https://example.com/cb?a=1&b=2'\n", "single-quoted &"),
            ("v: x&y\n", "plain scalar x&y"),
            ("# see & note\na: 1\n", "comment &"),
            ("text: \"first\n  second & third\"\n", "multi-line quoted &"),
            ("\"a&b\": 1\n", "quoted key &"),
            ("a: 1\n...\n", "single document end"),
            ("---\na: 1\n...\n", "explicit start + single document end"),
            (
                "a: 1\n...\n# tail\n",
                "single document end + trailing comment",
            ),
            // Former US2 premise, disproved by measurement: indented `---` is block-scalar
            // content, never a separator line. It was always eligible; this pins the control.
            (
                "note: |\n  header\n  ---\n  footer\n",
                "indented --- in a block scalar",
            ),
        ] {
            assert!(
                !would_bail(src),
                "{src:?} ({reason}) is replicable and must not bail"
            );
            assert!(
                replicable_events(src).is_some(),
                "{src:?} ({reason}) lost eligibility"
            );
        }
    }

    #[test]
    fn everything_outside_the_replicable_surface_bails() {
        for (src, reason) in [
            ("a: &x 1\n", "anchor definition"),
            ("a: &x 1\nb: *x\n", "alias"),
            (
                "x: &a {p: 1}\ny: &b {q: *a}\nz: *b\n",
                "nested anchor and alias",
            ),
            ("a: !!str 1\n", "tag on a scalar"),
            ("a: !!seq [1]\n", "tag on a collection"),
            ("a: 1\n<<: {b: 2}\n", "merge key"),
            ("a: 1\n---\nb: 2\n", "second document"),
            ("a: 1\n...\n---\nb: 2\n", "second document after end marker"),
            ("a: [1\n", "parse error"),
            ("v: &\n", "incomplete anchor"),
            ("a: *missing\n", "undefined alias"),
            (
                "a: \"l1\n---\nl3\"\n",
                "separator-looking text inside a quoted scalar",
            ),
            (
                ":\ng& b b x: 1\n",
                "implicit key with an ampersand (direct/AST key order diverges)",
            ),
        ] {
            assert!(would_bail(src), "{src:?} ({reason}) must bail");
        }
    }
}
