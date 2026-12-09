//! Direct JSON5 -> Python-object fast path for `load_json5`.
//!
//! The scanner extends the byte-walking shape of [`super::json_fast`] to the
//! bounded, ASCII configuration subset of JSON5: line/block comments, both
//! quote styles, ASCII identifier keys, trailing commas, and the JSON5 number
//! spellings (`.5`, `5.`, `+7`, `0x1f`, `Infinity`, `NaN`).
//!
//! Correctness is *only* by whole-document bail: anything the scanner cannot
//! prove equivalent to the AST route — non-ASCII text, `\u` escapes, surrogate
//! pairs, line continuations, exotic whitespace (NBSP/Zs/LS/PS/BOM), malformed
//! tokens, over-deep nesting — returns `None` and the caller runs the existing
//! `pyrs_json::from_json5` path. The fast path must never widen or shift
//! `load_json5`'s grammar; see `docs/dev/perf.md` for the measured case.

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyList, PyNone, PyString};

/// Owned reference to any Python object (pyo3 0.29 dropped the `PyObject`
/// alias from the prelude).
type PyObject = Py<PyAny>;

/// Depth cap matching the JSON parser's default; deeper input falls back to the
/// general path (which raises the identical depth error).
const MAX_DEPTH: usize = 1000;

struct Scanner<'a> {
    src: &'a [u8],
    text: &'a str,
    pos: usize,
}

type Bail<T> = Option<T>;

impl<'a> Scanner<'a> {
    fn new(s: &'a str) -> Self {
        Scanner {
            src: s.as_bytes(),
            text: s,
            pos: 0,
        }
    }

    /// Consume ASCII whitespace and JSON5 comments. Non-ASCII whitespace
    /// (NBSP, LS, PS, …) is deliberately outside this subset: the general
    /// path owns those bytes and their resolution rules.
    ///
    /// An unterminated block comment rewinds to its opening `/`, which makes
    /// the next value (or the trailing-content check) bail rather than
    /// silently accepting a malformed document.
    #[inline]
    fn skip_ws(&mut self) {
        loop {
            while let Some(&b) = self.src.get(self.pos) {
                if b.is_ascii_whitespace() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if self.src[self.pos..].starts_with(b"//") {
                self.pos += 2;
                while let Some(&b) = self.src.get(self.pos) {
                    if b == b'\n' || b == b'\r' {
                        break;
                    }
                    self.pos += 1;
                }
                continue;
            }
            if self.src[self.pos..].starts_with(b"/*") {
                let slash = self.pos;
                self.pos += 2;
                let mut closed = false;
                while let Some(&b) = self.src.get(self.pos) {
                    if b == b'*' && self.src.get(self.pos + 1) == Some(&b'/') {
                        self.pos += 2;
                        closed = true;
                        break;
                    }
                    self.pos += 1;
                }
                if !closed {
                    self.pos = slash;
                    break;
                }
                continue;
            }
            break;
        }
    }

    #[inline]
    fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    /// Parse the top-level value; returns `None` to signal "use the AST path".
    fn value(&mut self, py: Python<'a>, depth: usize) -> Bail<PyObject> {
        // The AST reader refuses at depth 1000, so the scanner must bail at
        // the same boundary; otherwise a 1000-deep document would be accepted
        // here while the fallback rejects it. `depth` counts nested containers
        // already entered, starting at zero for the root value.
        if depth >= MAX_DEPTH {
            return None;
        }
        match self.peek()? {
            b'{' => self.object(py, depth),
            b'[' => self.array(py, depth),
            b'"' => self.string(py, b'"'),
            b'\'' => self.string(py, b'\''),
            b't' => self.lit(
                b"true",
                PyBool::new(py, true).to_owned().into_any().unbind(),
            ),
            b'f' => self.lit(
                b"false",
                PyBool::new(py, false).to_owned().into_any().unbind(),
            ),
            b'n' => self.lit(b"null", PyNone::get(py).to_owned().into_any().unbind()),
            b'I' => self.lit(
                b"Infinity",
                PyFloat::new(py, f64::INFINITY)
                    .to_owned()
                    .into_any()
                    .unbind(),
            ),
            b'N' => self.lit(
                b"NaN",
                PyFloat::new(py, f64::NAN).to_owned().into_any().unbind(),
            ),
            b'+' | b'-' | b'.' | b'0'..=b'9' => self.number(py),
            _ => None,
        }
    }

    fn lit(&mut self, word: &[u8], out: PyObject) -> Bail<PyObject> {
        if self.src[self.pos..].starts_with(word) {
            self.pos += word.len();
            Some(out)
        } else {
            None
        }
    }

    /// A JSON5 string, either quote style. Only ASCII bodies are taken: a
    /// non-ASCII byte bails so the AST route keeps Unicode/surrogate/key
    /// resolution semantics. Of the escape productions only the unambiguous
    /// one-byte and `\xHH` forms are handled; `\u`, line continuations and
    /// unknown escapes bail.
    fn string(&mut self, py: Python<'a>, quote: u8) -> Bail<PyObject> {
        debug_assert!(matches!(self.peek(), Some(b'"') | Some(b'\'')));
        self.pos += 1; // opening quote
        let start = self.pos;
        let bytes = self.src;
        let mut i = self.pos;
        let mut first_escape: Option<usize> = None;
        loop {
            let b = *bytes.get(i)?;
            if b == quote {
                break;
            }
            if b >= 0x80 || b == b'\n' || b == b'\r' {
                return None;
            }
            if b == b'\\' {
                if first_escape.is_none() {
                    first_escape = Some(i);
                }
                let kind = *bytes.get(i + 1)?;
                if matches!(
                    kind,
                    b'"' | b'\'' | b'/' | b'\\' | b'b' | b'f' | b'n' | b'r' | b't' | b'v' | b'0'
                ) {
                    i += 2;
                } else if kind == b'x'
                    && matches!(
                        bytes.get(i + 2),
                        Some(b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F')
                    )
                    && matches!(
                        bytes.get(i + 3),
                        Some(b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F')
                    )
                {
                    i += 4;
                } else {
                    return None;
                }
            } else {
                i += 1;
            }
        }
        let end = i;
        let Some(esc) = first_escape else {
            let s = self.text.get(start..end)?;
            self.pos = end + 1; // consume closing quote
            return Some(PyString::new(py, s).into_any().unbind());
        };
        let mut buf = String::with_capacity(end - start);
        buf.push_str(self.text.get(start..esc)?);
        let mut j = esc;
        while j < end {
            if bytes.get(j) == Some(&b'\\') {
                let kind = *bytes.get(j + 1)?;
                let c = match kind {
                    b'"' => '"',
                    b'\'' => '\'',
                    b'/' => '/',
                    b'\\' => '\\',
                    b'b' => '\u{8}',
                    b'f' => '\u{c}',
                    b'n' => '\n',
                    b'r' => '\r',
                    b't' => '\t',
                    b'v' => '\u{b}',
                    b'0' => '\0',
                    b'x' => {
                        let hi = (*bytes.get(j + 2)? as char).to_digit(16)?;
                        let lo = (*bytes.get(j + 3)? as char).to_digit(16)?;
                        char::from_u32(hi * 16 + lo)?
                    }
                    _ => return None,
                };
                buf.push(c);
                j += if kind == b'x' { 4 } else { 2 };
            } else {
                let run = j;
                while j < end && bytes[j] != b'\\' {
                    j += 1;
                }
                buf.push_str(self.text.get(run..j)?);
            }
        }
        self.pos = end + 1; // consume closing quote
        Some(PyString::new(py, &buf).into_any().unbind())
    }

    /// A JSON5 number literal. Accepted spellings are the ones the repository's
    /// `resolve_json5_type` maps to the same Python value as a direct parse:
    /// signed decimals, `.5`, `5.`, hex integers and the non-finite words.
    /// Any other form bails; in particular a decimal integer outside `i64`
    /// bails because the resolver turns it into a *string*.
    fn number(&mut self, py: Python<'a>) -> Bail<PyObject> {
        let start = self.pos;
        let mut negative = false;
        if matches!(self.peek(), Some(b'+') | Some(b'-')) {
            negative = self.peek() == Some(b'-');
            self.pos += 1;
        }
        // Signed `Infinity` is dispatched here because it starts with a sign.
        if self.src[self.pos..].starts_with(b"Infinity") {
            self.pos += b"Infinity".len();
            let f = if negative {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            };
            return Some(PyFloat::new(py, f).to_owned().into_any().unbind());
        }
        // Hex integer. The resolver parses the digits with `i64::from_str_radix`
        // and only then applies the sign, so an overflowing magnitude bails.
        if self.peek() == Some(b'0') && matches!(self.src.get(self.pos + 1), Some(b'x' | b'X')) {
            self.pos += 2;
            let ds = self.pos;
            while matches!(self.peek(), Some(b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F')) {
                self.pos += 1;
            }
            if self.pos == ds {
                self.pos = start;
                return None;
            }
            let magnitude = i64::from_str_radix(self.text.get(ds..self.pos)?, 16).ok()?;
            let n = if negative { -magnitude } else { magnitude };
            return Some(n.into_pyobject(py).ok()?.into_any().unbind());
        }
        let digits_start = self.pos;
        let mut saw_leading_dot = false;
        if self.peek() == Some(b'.') {
            saw_leading_dot = true;
            self.pos += 1;
            let fs = self.pos;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
            if self.pos == fs {
                self.pos = start;
                return None;
            }
        } else {
            match self.peek() {
                Some(b'0') => {
                    self.pos += 1;
                    if matches!(self.peek(), Some(b'0'..=b'9')) {
                        self.pos = start; // leading zero -> AST rejects / resolves differently
                        return None;
                    }
                }
                Some(b'1'..=b'9') => {
                    while matches!(self.peek(), Some(b'0'..=b'9')) {
                        self.pos += 1;
                    }
                }
                _ => {
                    self.pos = start;
                    return None;
                }
            }
        }
        let mut is_float = saw_leading_dot;
        if !saw_leading_dot && self.peek() == Some(b'.') {
            is_float = true;
            self.pos += 1;
            // JSON5 allows a trailing dot (`5.`), so no digits are required.
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            let es = self.pos;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
            if self.pos == es {
                self.pos = start;
                return None;
            }
        }
        if is_float {
            // Rust's `f64` parser accepts every JSON5 float spelling we emit
            // here: `.5`, `5.`, `+7.5`, and exponents with a sign.
            let token = self.text.get(start..self.pos)?;
            let f = token.parse::<f64>().ok()?;
            return Some(PyFloat::new(py, f).to_owned().into_any().unbind());
        }
        let mut acc: u64 = 0;
        for &b in &self.src[digits_start..self.pos] {
            acc = acc.checked_mul(10)?.checked_add(u64::from(b - b'0'))?;
            if acc > i64::MAX as u64 {
                self.pos = start;
                return None;
            }
        }
        let magnitude = i64::try_from(acc).ok()?;
        let n = if negative { -magnitude } else { magnitude };
        Some(n.into_pyobject(py).ok()?.into_any().unbind())
    }

    /// An ASCII ES5-ish identifier key: `[A-Za-z_$][A-Za-z0-9_$]*`. Escaped,
    /// Unicode and keyword-shaped keys stay on the AST route.
    fn identifier_key(&mut self, py: Python<'a>) -> Bail<PyObject> {
        let first = self.peek()?;
        if !matches!(first, b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'$') {
            return None;
        }
        let start = self.pos;
        self.pos += 1;
        while matches!(
            self.peek(),
            Some(b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'$')
        ) {
            self.pos += 1;
        }
        let s = self.text.get(start..self.pos)?;
        Some(PyString::new(py, s).into_any().unbind())
    }

    fn object(&mut self, py: Python<'a>, depth: usize) -> Bail<PyObject> {
        self.pos += 1; // '{'
        let dict = PyDict::new(py);
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Some(dict.into_any().unbind());
        }
        loop {
            self.skip_ws();
            let key = match self.peek()? {
                b'"' => self.string(py, b'"')?,
                b'\'' => self.string(py, b'\'')?,
                _ => self.identifier_key(py)?,
            };
            self.skip_ws();
            if self.peek() != Some(b':') {
                return None;
            }
            self.pos += 1;
            self.skip_ws();
            let val = self.value(py, depth + 1)?;
            // Duplicate keys: last value wins, first position kept — PyDict's
            // set_item has the same observable order as the AST's NodeMap.
            dict.set_item(key.bind(py), val).ok()?;
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                    self.skip_ws();
                    if self.peek() == Some(b'}') {
                        self.pos += 1;
                        return Some(dict.into_any().unbind());
                    }
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Some(dict.into_any().unbind());
                }
                _ => return None,
            }
        }
    }

    fn array(&mut self, py: Python<'a>, depth: usize) -> Bail<PyObject> {
        self.pos += 1; // '['
        let mut items: Vec<PyObject> = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            let empty: Vec<PyObject> = Vec::new();
            return Some(PyList::new(py, empty).ok()?.into_any().unbind());
        }
        loop {
            self.skip_ws();
            let val = self.value(py, depth + 1)?;
            items.push(val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                    self.skip_ws();
                    if self.peek() == Some(b']') {
                        self.pos += 1;
                        return Some(PyList::new(py, items).ok()?.into_any().unbind());
                    }
                }
                Some(b']') => {
                    self.pos += 1;
                    return Some(PyList::new(py, items).ok()?.into_any().unbind());
                }
                _ => return None,
            }
        }
    }
}

/// Attempt the JSON5 fast path. `Some(obj)` = produced a value identical to
/// the AST route; `None` = caller must use the AST path.
pub(crate) fn try_load(py: Python<'_>, json_str: &str) -> Option<Py<PyAny>> {
    let mut sc = Scanner::new(json_str);
    sc.skip_ws();
    let val = sc.value(py, 0)?;
    sc.skip_ws();
    // Reject trailing content: the AST path validates the document fully.
    if sc.pos != sc.src.len() {
        return None;
    }
    Some(val)
}
