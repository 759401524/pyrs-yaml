//! Decision 7a: the container events report the notation the producer was
//! handed, rather than making a consumer infer it from the tree or the text.
//!
//! `pyrs-event`'s `flow` flag is a source fact. Granit opens every mapping and
//! sequence with a `StructureStyle`; the YAML adapter used to discard it, so
//! a stream could not say whether `{a: 1}` or `a: 1` had been written. The
//! tree knows (`flow_style`), and now the stream does too. This suite asks the
//! two walks the same question on both notations, including nesting, so a
//! producer that answered from the wrong depth cannot pass it.

use pyrs_yaml_core::ast::CustomNode;
use pyrs_yaml_core::parser::yaml::Schema;
use pyrs_yaml_core::parser::{StreamEventType, parse, parse_stream};

/// The notation of every container in tree order, from the stream and from
/// the tree; the two must agree on every opening event.
fn notations(text: &str) -> (Vec<bool>, Vec<bool>) {
    let events = parse_stream(text).unwrap_or_else(|e| panic!("{text:?} must stream: {e}"));
    let from_stream: Vec<bool> = events
        .iter()
        .filter_map(|event| match &event.event_type {
            StreamEventType::MappingStart { flow, .. }
            | StreamEventType::SequenceStart { flow, .. } => Some(*flow),
            _ => None,
        })
        .collect();

    fn from_tree(node: &CustomNode, out: &mut Vec<bool>) {
        match node {
            CustomNode::Mapping {
                flow_style, pairs, ..
            } => {
                out.push(*flow_style);
                for (key, value) in pairs {
                    from_tree(key, out);
                    from_tree(value, out);
                }
            }
            CustomNode::Sequence {
                flow_style, items, ..
            } => {
                out.push(*flow_style);
                for item in items {
                    from_tree(item, out);
                }
            }
            _ => {}
        }
    }
    let tree = parse(text, Schema::Core).expect("the document parses");
    let mut tree_flow = Vec::new();
    from_tree(&tree, &mut tree_flow);
    (from_stream, tree_flow)
}

#[test]
fn flow_notations_match_the_tree_in_both_spellings() {
    for text in [
        "a: 1\nb: 2\n",
        "{a: 1, b: [2, 3]}\n",
        "a:\n  - b: 1\n  - [2, {c: 3}]\n",
        "? [a, b]\n: {c: [1]}\n",
    ] {
        let (stream, tree) = notations(text);
        assert_eq!(stream, tree, "the stream and the tree disagree on {text:?}");
    }
}

#[test]
fn the_flag_names_the_notation_actually_written() {
    assert_eq!(notations("a: 1\n"), (vec![false], vec![false]));
    assert_eq!(notations("{a: 1}\n"), (vec![true], vec![true]));
    assert_eq!(notations("- 1\n- 2\n"), (vec![false], vec![false]));
    assert_eq!(notations("[1, 2]\n"), (vec![true], vec![true]));
    // A flow container inside a block one, and the reverse: a producer that
    // reported the root's notation for every nested opener would fail here.
    assert_eq!(notations("a: [1, {b: 2}]\n").0, vec![false, true, true]);
    assert_eq!(notations("{a: [1, {b: 2}]}\n").0, vec![true, true, true]);
}
