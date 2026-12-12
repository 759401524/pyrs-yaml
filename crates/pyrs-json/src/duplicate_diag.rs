//! Error-path-only recovery of a duplicate key's JSON path and position.
//!
//! The tree parser must not pay for diagnostics on the default route, so it
//! keeps no path stack at all. When `duplicate_keys = error` actually refuses
//! a member, this module re-scans the document prefix that the parser already
//! walked and reconstructs the path from the container tokens. Nothing here
//! runs on a successful parse, and nothing here can change which documents
//! are accepted: the result is attached to an error the tree parser already
//! decided to return.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use pyrs_ast::error::DuplicateKeyInfo;

/// One open container during the diagnostic scan.
enum Frame {
    Mapping {
        keys: Vec<String>,
        last_key: Option<String>,
        /// A key has been read but its value is still pending.
        pending: bool,
    },
    Sequence {
        index: usize,
    },
}

impl Frame {
    fn end_value(&mut self) {
        match self {
            Self::Mapping { pending, .. } => *pending = false,
            Self::Sequence { index } => *index += 1,
        }
    }
}

/// Render `$`-rooted path with the duplicate key as its final segment.
fn render(stack: &[Frame], name: &str) -> String {
    let mut out = String::from("$");
    for frame in stack.iter().take(stack.len().saturating_sub(1)) {
        match frame {
            Frame::Mapping { last_key, .. } => {
                if let Some(key) = last_key {
                    out.push('.');
                    out.push_str(key);
                }
            }
            Frame::Sequence { index } => {
                out.push('[');
                out.push_str(&index.to_string());
                out.push(']');
            }
        }
    }
    out.push('.');
    out.push_str(name);
    out
}

/// 0-indexed `(line, char column)` of a byte offset, using the same conversion
/// the parser's syntax errors use.
pub(crate) fn position(text: &str, offset: usize) -> (usize, usize) {
    let mut cut = offset.min(text.len());
    while cut > 0 && !text.is_char_boundary(cut) {
        cut -= 1;
    }
    let consumed = &text[..cut];
    let line = consumed.bytes().filter(|byte| *byte == b'\n').count();
    let col = match consumed.rfind('\n') {
        Some(nl) => consumed[nl + 1..].chars().count(),
        None => consumed.chars().count(),
    };
    (line, col)
}

/// Decode one quoted string token, leaving `pos` just past its closing quote.
fn decode_string(text: &str, pos: &mut usize, single: bool) -> String {
    let bytes = text.as_bytes();
    let quote = if single { b'\'' } else { b'"' };
    *pos += 1;
    let mut out = String::new();
    while *pos < bytes.len() {
        let byte = bytes[*pos];
        if byte == quote {
            *pos += 1;
            break;
        }
        if byte == b'\\' && *pos + 1 < bytes.len() {
            *pos += 1;
            let escape = bytes[*pos];
            *pos += 1;
            match escape {
                b'"' => out.push('"'),
                b'\'' => out.push('\''),
                b'\\' => out.push('\\'),
                b'/' => out.push('/'),
                b'b' => out.push('\u{0008}'),
                b'f' => out.push('\u{000C}'),
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'x' => {
                    // JSON5 two-digit hex escape.
                    let mut value = 0u32;
                    for _ in 0..2 {
                        if *pos >= bytes.len() {
                            break;
                        }
                        value = value * 16 + (bytes[*pos] as char).to_digit(16).unwrap_or(0);
                        *pos += 1;
                    }
                    if let Some(ch) = char::from_u32(value) {
                        out.push(ch);
                    }
                }
                b'u' => {
                    let first = hex4(bytes, pos);
                    let code = if (0xD800..0xDC00).contains(&first)
                        && *pos + 1 < bytes.len()
                        && bytes[*pos] == b'\\'
                        && bytes[*pos + 1] == b'u'
                    {
                        *pos += 2;
                        let second = hex4(bytes, pos);
                        if (0xDC00..0xE000).contains(&second) {
                            0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
                        } else {
                            first
                        }
                    } else {
                        first
                    };
                    if let Some(ch) = char::from_u32(code) {
                        out.push(ch);
                    }
                }
                other => out.push(other as char),
            }
            continue;
        }
        let Some(ch) = text[*pos..].chars().next() else {
            break;
        };
        out.push(ch);
        *pos += ch.len_utf8();
    }
    out
}

fn hex4(bytes: &[u8], pos: &mut usize) -> u32 {
    let mut value = 0u32;
    for _ in 0..4 {
        if *pos >= bytes.len() {
            break;
        }
        let digit = (bytes[*pos] as char).to_digit(16).unwrap_or(0);
        value = value * 16 + digit;
        *pos += 1;
    }
    value
}

fn is_identifier_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte == b'$'
}

fn is_identifier_rest(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$' || byte == b'-'
}

/// Find the duplicate of `name` in `text[..limit]` and return its diagnostics.
///
/// `None` only means the scanner could not recover the location; the caller
/// then falls back to the legacy key-only payload, so this can never turn an
/// accepted document into a refusal or change the reported key.
pub(crate) fn diagnose(
    text: &str,
    limit: usize,
    allow_comments: bool,
    allow_single_quoted: bool,
    allow_unquoted_keys: bool,
    name: &str,
) -> Option<DuplicateKeyInfo> {
    let bytes = text.as_bytes();
    let limit = limit.min(bytes.len());
    let mut pos = 0usize;
    let mut stack: Vec<Frame> = Vec::new();

    while pos < limit {
        // Notes and whitespace never contribute a path segment.
        match bytes[pos] {
            b' ' | b'\t' | b'\r' | b'\n' => {
                pos += 1;
                continue;
            }
            b'/' if allow_comments && pos + 1 < limit && bytes[pos + 1] == b'/' => {
                pos += 2;
                while pos < limit && bytes[pos] != b'\n' {
                    pos += 1;
                }
                continue;
            }
            b'/' if allow_comments && pos + 1 < limit && bytes[pos + 1] == b'*' => {
                pos += 2;
                while pos + 1 < limit && !(bytes[pos] == b'*' && bytes[pos + 1] == b'/') {
                    pos += 1;
                }
                pos = (pos + 2).min(limit);
                continue;
            }
            _ => {}
        }

        match bytes[pos] {
            b'{' => {
                stack.push(Frame::Mapping {
                    keys: Vec::new(),
                    last_key: None,
                    pending: false,
                });
                pos += 1;
            }
            b'[' => {
                stack.push(Frame::Sequence { index: 0 });
                pos += 1;
            }
            b'}' | b']' => {
                stack.pop();
                if let Some(frame) = stack.last_mut() {
                    frame.end_value();
                }
                pos += 1;
            }
            b',' | b':' => pos += 1,
            quote @ (b'"' | b'\'') if quote == b'"' || (allow_single_quoted && quote == b'\'') => {
                let start = pos;
                let decoded = decode_string(text, &mut pos, quote == b'\'');
                if let Some(frame) = stack.last_mut() {
                    match frame {
                        Frame::Mapping {
                            keys,
                            last_key,
                            pending,
                        } if !*pending => {
                            if keys.iter().any(|seen| seen == &decoded) {
                                let (line, col) = position(text, start);
                                return Some(DuplicateKeyInfo::at(
                                    decoded,
                                    Some(render(&stack, name)),
                                    Some(line),
                                    Some(col),
                                ));
                            }
                            keys.push(decoded.clone());
                            *last_key = Some(decoded);
                            *pending = true;
                        }
                        other => other.end_value(),
                    }
                }
            }
            byte if allow_unquoted_keys && is_identifier_start(byte) => {
                let start = pos;
                while pos < limit && is_identifier_rest(bytes[pos]) {
                    pos += 1;
                }
                let decoded = text[start..pos].to_string();
                if let Some(frame) = stack.last_mut() {
                    match frame {
                        Frame::Mapping {
                            keys,
                            last_key,
                            pending,
                        } if !*pending => {
                            if keys.iter().any(|seen| seen == &decoded) {
                                let (line, col) = position(text, start);
                                return Some(DuplicateKeyInfo::at(
                                    decoded,
                                    Some(render(&stack, name)),
                                    Some(line),
                                    Some(col),
                                ));
                            }
                            keys.push(decoded.clone());
                            *last_key = Some(decoded);
                            *pending = true;
                        }
                        other => other.end_value(),
                    }
                }
            }
            _ => {
                // A bare scalar value (number, keyword, JSON5 literal).
                let start = pos;
                while pos < limit
                    && !matches!(
                        bytes[pos],
                        b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n'
                    )
                {
                    pos += 1;
                }
                if pos == start {
                    pos += 1;
                }
                if let Some(frame) = stack.last_mut() {
                    frame.end_value();
                }
            }
        }
    }
    None
}
