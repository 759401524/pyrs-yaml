//! The INI reader, migrated verbatim from `crates/pyrs-yaml-cli/src/lib.rs`.
//!
//! Hard constraint (charter §5.2 / AC-7): parsing rules, dedup semantics, and
//! **error strings** are byte-for-byte the originals. This module owns no new
//! behavior; the writer's normalization lives in [`crate::writer`].

use pyrs_ast::ast::{CustomNode, NodeMap};

/// `{section: {key: str}}` as an all-quoted AST, mirroring `load_ini`
/// output (strings must never re-resolve).
pub fn ini_to_node(src: &str) -> Result<CustomNode, Box<dyn std::error::Error>> {
    let mut sections: Vec<(String, Vec<(String, String)>)> = Vec::new();
    let mut current: Option<usize> = None;
    for line in src.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with(';') || t.starts_with('#') {
            continue;
        }
        if let Some(rest) = t.strip_prefix('[') {
            let name = rest.trim_end_matches(']').trim();
            sections.push((name.to_string(), Vec::new()));
            current = Some(sections.len() - 1);
            continue;
        }
        let Some(idx) = current else {
            return Err(format!("INI key before any section: {t}").into());
        };
        let Some((k, v)) = t.split_once(['=', ':']) else {
            return Err(format!("malformed INI line: {t}").into());
        };
        sections[idx]
            .1
            .push((k.trim().to_string(), v.trim().to_string()));
    }
    let mut map: NodeMap<CustomNode, CustomNode> = NodeMap::default();
    for (name, pairs) in sections {
        let mut vals: NodeMap<CustomNode, CustomNode> = NodeMap::default();
        for (k, v) in pairs {
            vals.insert(
                CustomNode::double_quoted_scalar(k),
                CustomNode::double_quoted_scalar(v),
            );
        }
        map.insert(
            CustomNode::plain_scalar(name),
            CustomNode::plain_mapping(vals),
        );
    }
    Ok(CustomNode::plain_mapping(map))
}

#[cfg(test)]
mod tests {
    use super::ini_to_node;
    use pyrs_ast::ast::CustomNode;

    /// Flatten a reader tree back to `(section, [(key, value)])` pairs.
    fn flatten(node: &CustomNode) -> Vec<(String, Vec<(String, String)>)> {
        let CustomNode::Mapping { pairs, .. } = node else {
            panic!("the reader always produces a top-level mapping");
        };
        pairs
            .iter()
            .map(|(section, body)| {
                let CustomNode::Scalar { value: name, .. } = section else {
                    panic!("a section name is a scalar");
                };
                let CustomNode::Mapping { pairs: kv, .. } = body else {
                    panic!("a section body is a mapping");
                };
                let entries = kv
                    .iter()
                    .map(|(k, v)| {
                        let (
                            CustomNode::Scalar { value: key, .. },
                            CustomNode::Scalar { value: val, .. },
                        ) = (k, v)
                        else {
                            panic!("keys and values are scalars");
                        };
                        (key.to_string(), val.to_string())
                    })
                    .collect();
                (name.to_string(), entries)
            })
            .collect()
    }

    #[test]
    fn golden_single_section_and_pair() {
        let tree = ini_to_node("[s]\na=1\n").expect("a valid INI document");
        assert_eq!(
            flatten(&tree),
            vec![("s".to_string(), vec![("a".to_string(), "1".to_string())])]
        );
    }

    #[test]
    fn golden_error_strings_are_unchanged() {
        let before = ini_to_node("a=1\n").expect_err("a key before a section is refused");
        assert_eq!(before.to_string(), "INI key before any section: a=1");
        let malformed = ini_to_node("[s]\nno-separator\n").expect_err("a line without a separator");
        assert_eq!(malformed.to_string(), "malformed INI line: no-separator");
    }

    #[test]
    fn golden_comments_blanks_and_crlf_are_skipped() {
        let tree = ini_to_node("; comment\n\n# comment\r\n[s]\r\na =  1  \r\n")
            .expect("comments, blanks and CRLF are accepted");
        assert_eq!(
            flatten(&tree),
            vec![("s".to_string(), vec![("a".to_string(), "1".to_string())])]
        );
    }

    #[test]
    fn golden_default_does_not_inherit() {
        let tree = ini_to_node("[DEFAULT]\nx=1\n[s]\ny=2\n").expect("DEFAULT is a plain section");
        assert_eq!(flatten(&tree).len(), 2);
        assert_eq!(flatten(&tree)[0].0, "DEFAULT");
        assert_eq!(
            flatten(&tree)[1].1,
            vec![("y".to_string(), "2".to_string())]
        );
    }

    #[test]
    fn golden_empty_section_name_is_accepted() {
        // D1: `[]` is reader-accepted, so the writer must be able to spell it.
        let tree = ini_to_node("[]\na=1\n").expect("an empty section name is accepted");
        assert_eq!(flatten(&tree)[0].0, "");
    }

    #[test]
    fn golden_bracket_and_carriage_return_data_is_kept() {
        // D2/D3: `]` and a non-leading `[` in a key, and an internal `\r`,
        // are data the reader produces and the writer must round-trip.
        let tree =
            ini_to_node("[a\rb]\nx]y=1\na[b=2\nx\ry=3\n").expect("bracket and CR data is accepted");
        let flat = flatten(&tree);
        assert_eq!(flat[0].0, "a\rb");
        assert_eq!(flat[0].1[0], ("x]y".to_string(), "1".to_string()));
        assert_eq!(flat[0].1[1], ("a[b".to_string(), "2".to_string()));
        assert_eq!(flat[0].1[2], ("x\ry".to_string(), "3".to_string()));
    }

    #[test]
    fn golden_duplicate_keys_and_sections_are_last_wins_at_first_index() {
        let tree = ini_to_node("[s]\na=1\na=2\n[s]\nb=3\n").expect("duplicates are accepted");
        let flat = flatten(&tree);
        assert_eq!(flat.len(), 1, "a repeated section name folds into one pair");
        assert_eq!(
            flat[0].1,
            vec![("b".to_string(), "3".to_string())],
            "a repeated section name replaces the whole earlier section \
             at the first insertion position"
        );
    }

    #[test]
    fn golden_continuation_line_is_refused() {
        // A3 is outside the closed loop: the reader never accepts a bare
        // indented continuation line.
        let err = ini_to_node("[s]\na=one\n  two\n").expect_err("a continuation is malformed");
        assert_eq!(err.to_string(), "malformed INI line: two");
    }
}
