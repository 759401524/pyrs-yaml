//! The INI writer: a deterministic reverse projection of the shared AST.
//!
//! # What the writer writes
//!
//! The input is an all-quoted `CustomNode` tree (the shape `ini_to_node`
//! produces, or the YAML hub's parse of a `{section: {key: value}}` document).
//! Every section is `[` + name + `]` (one extra space is inserted before the
//! closing bracket when `name` ends in `]`, so the reader reads the name back
//! unchanged), every pair is `key = value`, both followed by a single LF.
//! Scalar *styles* are decoration and are stripped: the `.value` is the data.
//! There is no escaping, no BOM, no comment, no blank separator line, and no
//! continuation line. `DEFAULT` is an ordinary section.
//!
//! # What the writer refuses
//!
//! A shape the reader could not read back byte-for-byte is refused with an
//! `IniError` (never skipped, never "written as best it can"): see W1–W6 in
//! `.workbuddy/ini-writer-design.md` §2.4. In particular a key holding `=` /
//! `:`, a key starting with `[` / `;` / `#`, an unspellable edge blank, and
//! a value or name holding `\n`. Internal `\r`, `]` in the middle of a key,
//! and a non-leading `[` are **data** and are written verbatim (charter
//! D2/D3). An empty section name is spellable as `[]` (charter D1), and a
//! name ending in `]` is spelled with a trailing space (`a]` → `[a] ]`) so
//! the reader returns the original name (charter D4).

use pyrs_ast::ast::{CustomNode, NodeMap};

use crate::error::IniError;

/// Render an all-quoted tree as canonical INI text.
///
/// The result is deterministic: section and key order follow the `NodeMap`
/// insertion order, the separator is exactly `" = "`, and every line ends in
/// LF. Re-reading the output with [`crate::reader::ini_to_node`] yields [`canonicalize`] of
/// the input tree (contract C1).
///
/// ```
/// use pyrs_ini::{ini_to_node, to_ini};
/// let node = ini_to_node("[s]\na=1\n").unwrap();
/// assert_eq!(to_ini(&node).unwrap(), "[s]\na = 1\n");
/// ```
pub fn to_ini(node: &CustomNode) -> Result<String, IniError> {
    let CustomNode::Mapping { pairs, .. } = node else {
        return Err(IniError::UnsupportedRoot {
            path: "$".to_string(),
            detail: "the document root must be a mapping of sections".to_string(),
        });
    };

    let mut out = String::new();
    for (section_key, body) in pairs.iter() {
        let name = section_name(section_key)?;
        emit_section(&mut out, name, body)?;
    }
    Ok(out)
}

/// The scalar text of a section key, ignoring its style (C_R N1).
fn section_name(key: &CustomNode) -> Result<&str, IniError> {
    match key {
        CustomNode::Scalar { value, .. } => Ok(value.as_ref()),
        CustomNode::Mapping { .. }
        | CustomNode::Sequence { .. }
        | CustomNode::Null { .. }
        | CustomNode::Alias { .. } => Err(IniError::UnsupportedSection {
            path: "$".to_string(),
            detail: "a section name must be a scalar".to_string(),
        }),
    }
}

/// Spell a section header so that the reader returns `name` unchanged.
///
/// The reader strips *trailing* `]` characters off a header (`trim_end_matches`
/// followed by `trim`). A name that already ends in `]` therefore needs one
/// separating space before the closing bracket: `a]` → `[a] ]`, `a]]` →
/// `[a]] ]`, `]` → `[] ]`. An empty name stays `[]` (D1), and a name that
/// does not end in `]` uses the ordinary `[name]` form.
fn section_header(name: &str) -> String {
    if name.ends_with(']') {
        format!("[{name} ]\n")
    } else {
        format!("[{name}]\n")
    }
}

/// Emit one `[section]` and all of its pairs.
fn emit_section(out: &mut String, name: &str, body: &CustomNode) -> Result<(), IniError> {
    let path = format!("$.{name}");
    check_section_name(name, &path)?;

    out.push_str(&section_header(name));

    match body {
        CustomNode::Mapping { pairs, .. } => {
            for (key, value) in pairs.iter() {
                emit_pair(out, key, value, &path)?;
            }
            Ok(())
        }
        // A null body is an empty section: the reader reads it back as an
        // empty mapping, which is the C_R N2 normalization of Null.
        CustomNode::Null { .. } => Ok(()),
        CustomNode::Scalar { .. } | CustomNode::Sequence { .. } | CustomNode::Alias { .. } => {
            Err(IniError::UnsupportedRoot {
                path,
                detail: "a section body must be a mapping or null".to_string(),
            })
        }
    }
}

/// W5: reject a section name the reader could not return unchanged.
///
/// D1: an empty name is fine (`[]` reads back as `""`). D3: an internal `\r`
/// is data, so only *edge* whitespace is refused. D4: a trailing `]` is no
/// longer a refusal — [`section_header`] spells it with a separating space
/// and the reader returns the original name.
fn check_section_name(name: &str, path: &str) -> Result<(), IniError> {
    if name.contains('\n') {
        return Err(IniError::UnsupportedSection {
            path: path.to_string(),
            detail: "a section name cannot hold a line break".to_string(),
        });
    }
    if has_edge_blank(name) {
        return Err(IniError::UnsupportedSection {
            path: path.to_string(),
            detail: "a section name cannot have leading or trailing whitespace".to_string(),
        });
    }
    Ok(())
}

/// Emit one `key = value` line.
fn emit_pair(
    out: &mut String,
    key: &CustomNode,
    value: &CustomNode,
    section_path: &str,
) -> Result<(), IniError> {
    let CustomNode::Scalar {
        value: key_text, ..
    } = key
    else {
        return Err(IniError::UnsupportedKey {
            path: section_path.to_string(),
            detail: "a key must be a scalar".to_string(),
        });
    };
    let path = format!("{section_path}.{key_text}");
    check_key(key_text.as_ref(), &path)?;
    let value_text = pair_value(value, &path)?;

    out.push_str(key_text.as_ref());
    out.push_str(" = ");
    out.push_str(value_text);
    out.push('\n');
    Ok(())
}

/// W3: reject a key that would be truncated, split, or read as a section.
///
/// D2 narrows the old "contains `[` or `]`" rule: only a **leading** `[` is
/// section syntax; `x]y` and `a[b` are spellable and are written verbatim.
fn check_key(key: &str, path: &str) -> Result<(), IniError> {
    if key.contains('=') || key.contains(':') {
        return Err(IniError::UnsupportedKey {
            path: path.to_string(),
            detail: "a key cannot hold `=` or `:` (the reader splits there)".to_string(),
        });
    }
    if key.contains('\n') {
        return Err(IniError::UnsupportedKey {
            path: path.to_string(),
            detail: "a key cannot hold a line break".to_string(),
        });
    }
    if key.starts_with('[') || key.starts_with(';') || key.starts_with('#') {
        return Err(IniError::UnsupportedKey {
            path: path.to_string(),
            detail: "a key cannot start with `[`, `;` or `#`".to_string(),
        });
    }
    if has_edge_blank(key) {
        return Err(IniError::UnsupportedKey {
            path: path.to_string(),
            detail: "a key cannot have leading or trailing whitespace".to_string(),
        });
    }
    Ok(())
}

/// W4: the value text, with Null spelled as the empty string (C_R N4).
fn pair_value<'a>(value: &'a CustomNode, path: &str) -> Result<&'a str, IniError> {
    match value {
        CustomNode::Scalar { value, .. } => {
            check_value(value.as_ref(), path)?;
            Ok(value.as_ref())
        }
        CustomNode::Null { .. } => Ok(""),
        CustomNode::Mapping { .. } | CustomNode::Sequence { .. } | CustomNode::Alias { .. } => {
            Err(IniError::UnsupportedValue {
                path: path.to_string(),
                detail: "a value must be a scalar or null".to_string(),
            })
        }
    }
}

/// W4: reject a value the reader would trim or split across lines.
///
/// D3: internal `\r` is data (the reader's `lines()` only consumes a `\r`
/// immediately before a `\n`), so it is not a refusal.
fn check_value(value: &str, path: &str) -> Result<(), IniError> {
    if value.contains('\n') {
        return Err(IniError::UnsupportedValue {
            path: path.to_string(),
            detail: "a value cannot hold a line break (continuations are outside the domain)"
                .to_string(),
        });
    }
    if has_edge_blank(value) {
        return Err(IniError::UnsupportedValue {
            path: path.to_string(),
            detail: "a value cannot have leading or trailing whitespace".to_string(),
        });
    }
    Ok(())
}

/// Whether the text has whitespace at either edge.
///
/// This is exactly the predicate `str::trim()` uses (`char::is_whitespace`),
/// so a shape passing this check survives the reader's `trim()` unchanged.
fn has_edge_blank(text: &str) -> bool {
    text.chars().next().is_some_and(char::is_whitespace)
        || text.chars().next_back().is_some_and(char::is_whitespace)
}

/// The closed normalization `C_R`: the unique tree `R(W(t))` produces.
///
/// This is an independent oracle for contract C1, *not* a call to the
/// write/read cycle. It implements N1–N6 directly:
///
/// - N1: section keys become `plain_scalar(value)`, style/meta ignored.
/// - N2: a section body becomes `plain_mapping(pairs)`; Null becomes empty.
/// - N3: keys and values become `double_quoted_scalar(value)`.
/// - N4: a Null value becomes the empty string.
/// - N5: repeated names/keys are last-wins at the first insertion position
///   (`NodeMap::insert` semantics).
/// - N6: insertion order is preserved; nothing is sorted.
///
/// Shapes the writer refuses are reported as `Err` with the same refusal
/// code, so the oracle stays closed — no open guard, no silent tolerance.
pub fn canonicalize(node: &CustomNode) -> Result<CustomNode, IniError> {
    let CustomNode::Mapping { pairs, .. } = node else {
        return Err(IniError::UnsupportedRoot {
            path: "$".to_string(),
            detail: "the document root must be a mapping of sections".to_string(),
        });
    };

    let mut sections: NodeMap<CustomNode, CustomNode> = NodeMap::default();
    for (section_key, body) in pairs.iter() {
        let name = section_name(section_key)?;
        let path = format!("$.{name}");
        check_section_name(name, &path)?;
        let canon_body = canonical_body(body, &path)?;
        sections.insert(CustomNode::plain_scalar(name), canon_body);
    }
    Ok(CustomNode::plain_mapping(sections))
}

/// C_R N2/N3/N4/N5 for one section body.
fn canonical_body(body: &CustomNode, path: &str) -> Result<CustomNode, IniError> {
    match body {
        CustomNode::Null { .. } => Ok(CustomNode::plain_mapping(NodeMap::default())),
        CustomNode::Mapping { pairs, .. } => {
            let mut values: NodeMap<CustomNode, CustomNode> = NodeMap::default();
            for (key, value) in pairs.iter() {
                let CustomNode::Scalar {
                    value: key_text, ..
                } = key
                else {
                    return Err(IniError::UnsupportedKey {
                        path: path.to_string(),
                        detail: "a key must be a scalar".to_string(),
                    });
                };
                let key_path = format!("{path}.{key_text}");
                check_key(key_text.as_ref(), &key_path)?;
                let value_text = pair_value(value, &key_path)?;
                values.insert(
                    CustomNode::double_quoted_scalar(key_text.as_ref()),
                    CustomNode::double_quoted_scalar(value_text),
                );
            }
            Ok(CustomNode::plain_mapping(values))
        }
        CustomNode::Scalar { .. } | CustomNode::Sequence { .. } | CustomNode::Alias { .. } => {
            Err(IniError::UnsupportedRoot {
                path: path.to_string(),
                detail: "a section body must be a mapping or null".to_string(),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{canonicalize, section_header, to_ini};
    use crate::error::IniError;
    use crate::reader::ini_to_node;
    use pyrs_ast::ast::{Chomping, CustomNode, NodeMap, NodeMeta, ScalarStyle};
    use std::sync::Arc;

    /// A scalar with an explicit style.
    fn scalar(text: &str, style: ScalarStyle) -> CustomNode {
        CustomNode::Scalar {
            value: Arc::from(text),
            style,
            chomping: Chomping::Clip,
            block_indent: None,
            meta: NodeMeta::default(),
        }
    }

    fn plain(text: &str) -> CustomNode {
        scalar(text, ScalarStyle::Plain)
    }

    fn quoted(text: &str) -> CustomNode {
        scalar(text, ScalarStyle::DoubleQuoted)
    }

    fn literal(text: &str) -> CustomNode {
        scalar(text, ScalarStyle::Literal)
    }

    fn null() -> CustomNode {
        CustomNode::Null {
            meta: NodeMeta::default(),
        }
    }

    /// A mapping from explicit key nodes, preserving duplicates with
    /// different styles as distinct pairs (that is what N5 folds).
    fn mapping(entries: Vec<(CustomNode, CustomNode)>) -> CustomNode {
        let mut pairs: NodeMap<CustomNode, CustomNode> = NodeMap::default();
        for (key, value) in entries {
            pairs.insert(key, value);
        }
        CustomNode::Mapping {
            pairs,
            flow_style: false,
            meta: NodeMeta::default(),
        }
    }

    /// A section body from plain text keys.
    fn body(entries: &[(&str, CustomNode)]) -> CustomNode {
        mapping(
            entries
                .iter()
                .map(|(key, value)| (plain(key), value.clone()))
                .collect(),
        )
    }

    /// A document with plain section-name keys.
    fn doc(sections: &[(&str, CustomNode)]) -> CustomNode {
        mapping(
            sections
                .iter()
                .map(|(name, value)| (plain(name), value.clone()))
                .collect(),
        )
    }

    /// The shape `R(W(t))` has: plain section names, double-quoted keys.
    /// Use these for C1/C_R expectations; `doc`/`body` build input trees.
    fn quoted_body(entries: &[(&str, CustomNode)]) -> CustomNode {
        mapping(
            entries
                .iter()
                .map(|(key, value)| (quoted(key), value.clone()))
                .collect(),
        )
    }

    fn quoted_doc(sections: &[(&str, CustomNode)]) -> CustomNode {
        mapping(
            sections
                .iter()
                .map(|(name, value)| (plain(name), value.clone()))
                .collect(),
        )
    }

    /// The section names of a reader result, in insertion order.
    fn section_names(node: &CustomNode) -> Vec<String> {
        let CustomNode::Mapping { pairs, .. } = node else {
            panic!("the reader always produces a top-level mapping");
        };
        pairs
            .iter()
            .map(|(key, _)| {
                let CustomNode::Scalar { value, .. } = key else {
                    panic!("a section name is a scalar");
                };
                value.to_string()
            })
            .collect()
    }

    /// Invariant 1: the writer's own reader accepts and reproduces the tree.
    fn assert_c1(tree: &CustomNode) {
        let written = to_ini(tree).expect("the tree is writable");
        let reread = ini_to_node(&written).expect("writer output is readable");
        assert_eq!(
            reread,
            canonicalize(tree).expect("the tree is canonicalizable")
        );
    }

    // ---- emit shapes (§2.2) ------------------------------------------------

    #[test]
    fn a_section_and_pair_use_canonical_spacing() {
        let tree = doc(&[("s", body(&[("a", quoted("1"))]))]);
        assert_eq!(to_ini(&tree).unwrap(), "[s]\na = 1\n");
        assert_c1(&tree);
    }

    #[test]
    fn section_name_style_is_stripped() {
        for name in [plain("s"), quoted("s"), literal("s")] {
            let tree = mapping(vec![(name, body(&[]))]);
            assert_eq!(to_ini(&tree).unwrap(), "[s]\n");
            assert_c1(&tree);
        }
    }

    #[test]
    fn key_and_value_styles_are_stripped() {
        for value in [plain("007"), quoted("007"), literal("007")] {
            let tree = doc(&[("s", body(&[("k", value)]))]);
            assert_eq!(to_ini(&tree).unwrap(), "[s]\nk = 007\n");
            assert_c1(&tree);
        }
    }

    #[test]
    fn a_null_value_is_an_empty_assignment() {
        let tree = doc(&[("s", body(&[("k", null())]))]);
        assert_eq!(to_ini(&tree).unwrap(), "[s]\nk = \n");
        let reread = ini_to_node(&to_ini(&tree).unwrap()).unwrap();
        let canonical = canonicalize(&tree).unwrap();
        assert_eq!(reread, canonical);
    }

    #[test]
    fn empty_and_null_section_bodies_write_only_the_header() {
        for empty in [body(&[]), null()] {
            let tree = doc(&[("s", empty)]);
            assert_eq!(to_ini(&tree).unwrap(), "[s]\n");
            assert_c1(&tree);
        }
    }

    #[test]
    fn value_separators_and_markers_are_data() {
        let tree = doc(&[("s", body(&[("k", quoted("a=b:c # ; \" ' [ ]"))]))]);
        assert_eq!(to_ini(&tree).unwrap(), "[s]\nk = a=b:c # ; \" ' [ ]\n");
        assert_c1(&tree);
    }

    #[test]
    fn insertion_order_is_preserved() {
        let tree = doc(&[
            ("z", body(&[("b", quoted("2")), ("a", quoted("1"))])),
            ("a", body(&[("y", quoted("3"))])),
        ]);
        assert_eq!(to_ini(&tree).unwrap(), "[z]\nb = 2\na = 1\n[a]\ny = 3\n");
        assert_c1(&tree);
    }

    #[test]
    fn default_is_an_ordinary_section() {
        let tree = doc(&[
            ("DEFAULT", body(&[("x", quoted("1"))])),
            ("s", body(&[("y", quoted("2"))])),
        ]);
        assert_eq!(to_ini(&tree).unwrap(), "[DEFAULT]\nx = 1\n[s]\ny = 2\n");
        assert_c1(&tree);
    }

    // ---- refusal W1 / W2 (E-INI-001 / E-INI-004) ----------------------------

    #[test]
    fn non_mapping_roots_are_refused() {
        for root in [plain("x"), null()] {
            let error = to_ini(&root).expect_err("a non-mapping root has no sections");
            assert_eq!(error.code(), "E-INI-001");
            assert_eq!(error.path(), "$");
        }
        assert_eq!(to_ini(&mapping(vec![])).unwrap(), "");
        let alias = CustomNode::Alias {
            name: "a".to_string(),
            meta: NodeMeta::default(),
        };
        assert_eq!(to_ini(&alias).unwrap_err().code(), "E-INI-001");
        let sequence = CustomNode::Sequence {
            items: Vec::new(),
            flow_style: false,
            meta: NodeMeta::default(),
        };
        assert_eq!(to_ini(&sequence).unwrap_err().code(), "E-INI-001");
    }

    #[test]
    fn a_non_scalar_section_key_is_refused() {
        // W2's `E-INI-001` was a typo: the ruling unifies this shape with W5
        // as `E-INI-004` / `UnsupportedSection` (charter §0, design §5.1).
        let tree = mapping(vec![(body(&[]), body(&[]))]);
        let error = to_ini(&tree).expect_err("a section name must be a scalar");
        assert_eq!(error.code(), "E-INI-004");
        assert!(matches!(&error, IniError::UnsupportedSection { .. }));
    }

    #[test]
    fn non_mapping_non_null_section_bodies_are_refused() {
        let scalar_body = doc(&[("s", plain("not a section body"))]);
        let error = to_ini(&scalar_body).unwrap_err();
        assert_eq!(error.code(), "E-INI-001");
        assert_eq!(error.path(), "$.s");

        let sequence = CustomNode::Sequence {
            items: Vec::new(),
            flow_style: false,
            meta: NodeMeta::default(),
        };
        let sequence_body = doc(&[("s", sequence)]);
        assert_eq!(to_ini(&sequence_body).unwrap_err().code(), "E-INI-001");
    }

    // ---- refusal W3 (E-INI-002) --------------------------------------------

    #[test]
    fn a_non_scalar_key_is_refused() {
        let tree = doc(&[("s", mapping(vec![(null(), quoted("1"))]))]);
        let error = to_ini(&tree).unwrap_err();
        assert_eq!(error.code(), "E-INI-002");
    }

    #[test]
    fn keys_with_separators_are_refused() {
        for key in ["a=b", "a:b"] {
            let tree = doc(&[("s", body(&[(key, quoted("1"))]))]);
            assert_eq!(to_ini(&tree).unwrap_err().code(), "E-INI-002", "{key}");
        }
    }

    #[test]
    fn a_key_with_a_newline_is_refused() {
        let tree = doc(&[("s", body(&[("a\nb", quoted("1"))]))]);
        assert_eq!(to_ini(&tree).unwrap_err().code(), "E-INI-002");
    }

    #[test]
    fn a_leading_bracket_in_a_key_is_refused() {
        // D2: only a *leading* `[` is refused.
        let tree = doc(&[("s", body(&[("[a]", quoted("1"))]))]);
        assert_eq!(to_ini(&tree).unwrap_err().code(), "E-INI-002");
    }

    #[test]
    fn inner_right_bracket_and_non_leading_bracket_are_data() {
        // D2: `x]y` and `a[b` are reader-produced and must be writable.
        for key in ["x]y", "a[b", "x[y]z"] {
            let tree = doc(&[("s", body(&[(key, quoted("1"))]))]);
            let written = to_ini(&tree).expect("the key is spellable");
            assert_eq!(written, format!("[s]\n{key} = 1\n"));
            assert_c1(&tree);
        }
    }

    #[test]
    fn keys_starting_with_a_comment_marker_are_refused() {
        for key in [";a", "#a"] {
            let tree = doc(&[("s", body(&[(key, quoted("1"))]))]);
            assert_eq!(to_ini(&tree).unwrap_err().code(), "E-INI-002", "{key}");
        }
    }

    #[test]
    fn keys_with_edge_blanks_are_refused() {
        for key in [" a", "a ", "\ta", "a\r"] {
            let tree = doc(&[("s", body(&[(key, quoted("1"))]))]);
            assert_eq!(to_ini(&tree).unwrap_err().code(), "E-INI-002", "{key:?}");
        }
    }

    // ---- refusal W4 (E-INI-003) --------------------------------------------

    #[test]
    fn a_value_with_a_newline_is_refused() {
        let tree = doc(&[("s", body(&[("k", quoted("one\ntwo"))]))]);
        let error = to_ini(&tree).unwrap_err();
        assert_eq!(error.code(), "E-INI-003");
        assert_eq!(error.path(), "$.s.k");
    }

    #[test]
    fn values_with_edge_blanks_are_refused() {
        for value in [" a", "a ", "\ta", "a\r"] {
            let tree = doc(&[("s", body(&[("k", quoted(value))]))]);
            assert_eq!(to_ini(&tree).unwrap_err().code(), "E-INI-003", "{value:?}");
        }
    }

    #[test]
    fn alias_mapping_and_sequence_values_are_refused() {
        let alias = CustomNode::Alias {
            name: "a".to_string(),
            meta: NodeMeta::default(),
        };
        let sequence = CustomNode::Sequence {
            items: Vec::new(),
            flow_style: false,
            meta: NodeMeta::default(),
        };
        for value in [alias, body(&[("nested", quoted("1"))]), sequence] {
            let tree = doc(&[("s", body(&[("k", value)]))]);
            assert_eq!(to_ini(&tree).unwrap_err().code(), "E-INI-003");
        }
    }

    // ---- refusal W5 (E-INI-004) + D1 / D3 regressions -----------------------

    #[test]
    fn section_names_with_newlines_or_edge_blanks_are_refused() {
        for name in ["a\nb", " a", "a ", "a\r"] {
            let tree = doc(&[(name, body(&[]))]);
            assert_eq!(to_ini(&tree).unwrap_err().code(), "E-INI-004", "{name:?}");
        }
    }

    #[test]
    fn d4_trailing_bracket_section_names_are_spelled_and_read_back() {
        // D4: the reader produces these names, so the writer spells them
        // instead of refusing them (charter §0 D4, design §9.1).
        for name in ["a]", "a]]", "]"] {
            let tree = doc(&[(name, body(&[("x", quoted("1"))]))]);
            let written = to_ini(&tree).expect("a trailing bracket is spellable");
            assert_eq!(written, format!("[{name} ]\nx = 1\n"), "{name:?}");
            let reread = ini_to_node(&written).expect("the spelling is readable");
            assert_eq!(section_names(&reread), vec![name.to_string()], "{name:?}");
            assert_c1(&tree);
        }
    }

    #[test]
    fn d1_empty_section_name_is_writable_and_reads_back() {
        let tree = doc(&[("", body(&[("a", quoted("1"))]))]);
        assert_eq!(to_ini(&tree).unwrap(), "[]\na = 1\n");
        let reread = ini_to_node(&to_ini(&tree).unwrap()).unwrap();
        assert_eq!(section_names(&reread), vec![String::new()]);
        assert_c1(&tree);
    }

    #[test]
    fn d3_internal_carriage_returns_are_data() {
        let tree = doc(&[("a\rb", body(&[("x\ry", quoted("1\r2"))]))]);
        assert_eq!(to_ini(&tree).unwrap(), "[a\rb]\nx\ry = 1\r2\n");
        assert_c1(&tree);
    }

    // ---- C_R N1–N6 ---------------------------------------------------------

    #[test]
    fn n1_section_style_is_dropped_in_canonicalization() {
        let tree = mapping(vec![(quoted("s"), body(&[]))]);
        let canonical = canonicalize(&tree).unwrap();
        let expected = doc(&[("s", body(&[]))]);
        assert_eq!(canonical, expected);
    }

    #[test]
    fn n2_and_n3_null_bodies_and_value_styles_are_normalized() {
        let tree = doc(&[("s", null()), ("t", body(&[("k", literal("v"))]))]);
        let canonical = canonicalize(&tree).unwrap();
        let expected = quoted_doc(&[("s", body(&[])), ("t", quoted_body(&[("k", quoted("v"))]))]);
        assert_eq!(canonical, expected);
    }

    #[test]
    fn n4_null_values_become_empty_quoted_strings() {
        let tree = doc(&[("s", body(&[("k", null())]))]);
        let canonical = canonicalize(&tree).unwrap();
        let expected = quoted_doc(&[("s", quoted_body(&[("k", quoted(""))]))]);
        assert_eq!(canonical, expected);
    }

    #[test]
    fn n5_repeated_keys_are_last_wins_at_the_first_index() {
        let section = mapping(vec![
            (quoted("k"), quoted("first")),
            (plain("k"), quoted("second")),
        ]);
        let tree = doc(&[("s", section)]);
        let written = to_ini(&tree).expect("both spellings are writable");
        assert_eq!(written, "[s]\nk = first\nk = second\n");
        let expected = quoted_doc(&[("s", quoted_body(&[("k", quoted("second"))]))]);
        assert_eq!(ini_to_node(&written).unwrap(), expected);
        assert_eq!(canonicalize(&tree).unwrap(), expected);
    }

    #[test]
    fn n5_repeated_sections_are_last_wins_at_the_first_index() {
        let tree = mapping(vec![
            (plain("s"), body(&[("a", quoted("1"))])),
            (quoted("s"), body(&[("b", quoted("2"))])),
        ]);
        let written = to_ini(&tree).expect("both spellings are writable");
        assert_eq!(written, "[s]\na = 1\n[s]\nb = 2\n");
        let expected = quoted_doc(&[("s", quoted_body(&[("b", quoted("2"))]))]);
        assert_eq!(ini_to_node(&written).unwrap(), expected);
        assert_eq!(canonicalize(&tree).unwrap(), expected);
    }

    #[test]
    fn n6_order_is_preserved_by_normalization() {
        let tree = doc(&[
            ("z", body(&[("b", quoted("2")), ("a", quoted("1"))])),
            ("a", body(&[])),
        ]);
        let expected = quoted_doc(&[
            ("z", quoted_body(&[("b", quoted("2")), ("a", quoted("1"))])),
            ("a", quoted_body(&[])),
        ]);
        assert_eq!(canonicalize(&tree).unwrap(), expected);
    }

    #[test]
    fn canonicalization_rejects_the_same_shapes_as_the_writer() {
        assert_eq!(canonicalize(&plain("x")).unwrap_err().code(), "E-INI-001");
        let bad_key = doc(&[("s", body(&[("a=b", quoted("1"))]))]);
        assert_eq!(canonicalize(&bad_key).unwrap_err().code(), "E-INI-002");
        let bad_value = doc(&[("s", body(&[("k", quoted("a\nb"))]))]);
        assert_eq!(canonicalize(&bad_value).unwrap_err().code(), "E-INI-003");
        // D4: a trailing `]` is spellable, so the E-INI-004 case here is a
        // non-scalar section name (the W2/W5 unified shape).
        let bad_section = mapping(vec![(body(&[]), body(&[]))]);
        assert_eq!(canonicalize(&bad_section).unwrap_err().code(), "E-INI-004");
    }

    // ---- property tier: C1 and C2 -----------------------------------------

    use proptest::prelude::*;

    /// Which part of a pair is being sanitized for a generated tree.
    #[derive(Clone, Copy)]
    enum Role {
        Section,
        Key,
        Value,
    }

    /// Make an arbitrary string spellable in the given role.
    ///
    /// Sanitizing (rather than filtering the generated cases) keeps the C1
    /// assertion unconditional: every generated tree is inside the writer's
    /// domain, so no `if ok` guard can hide a failure.
    fn sanitize(raw: &str, role: Role) -> String {
        let no_newline: String = raw.chars().filter(|ch| *ch != '\n').collect();
        let mut text = no_newline.trim().to_string();
        match role {
            // D1/D4: `""` and names ending in `]` are spellable, so they stay
            // inside the generated domain instead of being filtered out.
            Role::Section => {}
            Role::Key => {
                text = text
                    .chars()
                    .filter(|ch| *ch != '=' && *ch != ':')
                    .collect::<String>()
                    .trim()
                    .to_string();
                if text.starts_with('[') || text.starts_with(';') || text.starts_with('#') {
                    text.insert(0, 'x');
                }
            }
            Role::Value => {}
        }
        text
    }

    type Generated = Vec<(String, Vec<(String, String)>)>;

    /// Build an arbitrary in-domain tree with mixed styles and Null values.
    fn generated_tree(sections: Generated) -> CustomNode {
        let mut top: NodeMap<CustomNode, CustomNode> = NodeMap::default();
        for (raw_name, pairs) in sections {
            let name = sanitize(&raw_name, Role::Section);
            let name_node = if raw_name.len() % 2 == 0 {
                plain(&name)
            } else {
                quoted(&name)
            };
            let mut kv: NodeMap<CustomNode, CustomNode> = NodeMap::default();
            for (raw_key, raw_value) in pairs {
                let key = sanitize(&raw_key, Role::Key);
                let value = sanitize(&raw_value, Role::Value);
                let key_node = if raw_key.len() % 3 == 0 {
                    plain(&key)
                } else {
                    quoted(&key)
                };
                let value_node = if raw_value.len() % 3 == 0 {
                    null()
                } else if raw_value.len() % 2 == 0 {
                    plain(&value)
                } else {
                    literal(&value)
                };
                kv.insert(key_node, value_node);
            }
            top.insert(name_node, CustomNode::plain_mapping(kv));
        }
        CustomNode::plain_mapping(top)
    }

    /// Build arbitrary valid INI text from the same generator (for C2).
    fn generated_text(sections: Generated) -> String {
        let mut out = String::new();
        for (raw_name, pairs) in sections {
            out.push_str(&section_header(&sanitize(&raw_name, Role::Section)));
            for (raw_key, raw_value) in pairs {
                out.push_str(&sanitize(&raw_key, Role::Key));
                out.push_str(" = ");
                out.push_str(&sanitize(&raw_value, Role::Value));
                out.push('\n');
            }
        }
        out
    }

    fn generated() -> impl Strategy<Value = Generated> {
        prop::collection::vec(
            (
                any::<String>(),
                prop::collection::vec((any::<String>(), any::<String>()), 0..4),
            ),
            0..4,
        )
    }

    proptest! {
        /// C1: `R(W(t)) == C_R(t)` for every generated in-domain tree.
        #[test]
        fn prop_ini_c1(sections in generated()) {
            let tree = generated_tree(sections);
            let written = to_ini(&tree).expect("a sanitized tree is writable");
            let reread = ini_to_node(&written).expect("writer output is readable");
            let expected = canonicalize(&tree).expect("a sanitized tree is canonicalizable");
            prop_assert_eq!(reread, expected);
        }

        /// C2: `W(R(W(R(x)))) == W(R(x))` for every generated text.
        #[test]
        fn prop_ini_c2(sections in generated()) {
            let text = generated_text(sections);
            let first = to_ini(&ini_to_node(&text).expect("generated text is valid"))
                .expect("reader output is writable");
            let second = to_ini(&ini_to_node(&first).expect("first output is readable"))
                .expect("reread tree is writable");
            let third = to_ini(&ini_to_node(&second).expect("second output is readable"))
                .expect("reread tree is writable");
            prop_assert_eq!(second, third);
        }
    }
}
