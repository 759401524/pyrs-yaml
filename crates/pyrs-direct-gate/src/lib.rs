//! The widened-surface filters for YAML direct load, physically isolated from the engine.
//!
//! Keeping these filters in their own crate keeps the shipped engine's code generation
//! stable: adding live code to `pyrs-yaml-core` shifted unrelated instruction-count gate
//! scenarios through LTO. The engine calls these predicates from `replicable_events`.
#![no_std]
// `#![no_std]` drops `std` from the extern prelude, so the host test harness (which builds on a
// std host even with no features) needs it named explicitly here.
#[cfg(test)]
extern crate std;

use granit_parser::{Scanner, StrInput, TokenType};

/// Conservative, independent filter for implicit (empty) keys: a line whose first non-blank
/// character is `:` or `?` may open one.
///
/// The direct builder inserts an implicit key in event order while the AST mapping reorders it,
/// so the two readers disagree on key order for those documents. That is an independent,
/// pre-existing limitation of the builder — not something caused by widening the `&` filter —
/// so its guard must run for *every* document and must never be skippable by another filter.
/// Indented block-scalar content and document markers are excluded. The line scan is deliberately
/// coarse: a false positive only costs one document its fast path.
pub fn has_implicit_key_candidate(src: &str) -> bool {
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
pub fn ampersand_could_be_anchor(src: &str) -> bool {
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
pub fn anchor_bytes_are_real(src: &str) -> bool {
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
pub fn document_separator_is_real(src: &str) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The gate is the engine's only check for these shapes, so pin one case of each kind here
    /// instead of relying solely on the engine crate's integration tests.
    #[test]
    fn filters_keep_innocuous_ampersands_and_real_single_document_ends() {
        assert!(has_implicit_key_candidate(":\na: 1\n"));
        assert!(!has_implicit_key_candidate("a: 1\n"));
        assert!(!ampersand_could_be_anchor("url: \"?a=1&b=2\"\n"));
        assert!(ampersand_could_be_anchor("a: &x 1\n"));
        assert!(!document_separator_is_real("a: 1\n...\n"));
        assert!(document_separator_is_real("a: 1\n---\nb: 2\n"));
    }
}
