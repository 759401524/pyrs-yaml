//! Alias nodes carry `NodeMeta` since the alias-span change, but identity
//! stays name-only (design ruling D7). This file pins both halves:
//!
//! 1. the metadata accessors (`set_source_range` / `set_comment` / `set_tag`
//!    / `set_anchor`) are effective on `Alias` — they used to be no-ops when
//!    `meta()` returned `None` for the variant;
//! 2. `Hash` and `PartialEq` ignore that metadata — alias-as-key folds by its
//!    spelled name, and a field `Eq` ignores but `Hash` reads is the one rule
//!    a `Hash` impl may not break (`ast.rs` documents it at the `Hash` impl).

use core::hash::{Hash, Hasher};

use pyrs_ast::ast::{Comment, CustomNode, NodeMeta, Tag};

fn plain_alias(name: &str) -> CustomNode {
    CustomNode::Alias {
        name: name.to_string(),
        meta: NodeMeta::default(),
    }
}

#[test]
fn an_alias_node_records_and_reports_its_metadata() {
    let mut alias = plain_alias("x");
    assert_eq!(
        alias.source_range(),
        None,
        "a programmatic alias starts bare"
    );

    alias.set_source_range(3..5);
    assert_eq!(alias.source_range(), Some(&(3..5)));

    alias.set_comment(Comment {
        text: "note".into(),
        standalone: false,
    });
    assert_eq!(alias.comment().map(|c| c.text.as_ref()), Some("note"));

    alias.set_tag(Tag::primary("int"));
    assert_eq!(alias.tag().map(|t| t.suffix.as_ref()), Some("int"));

    alias.set_anchor("x");
    assert_eq!(alias.anchor(), Some("x"));
    alias.remove_anchor();
    assert_eq!(alias.anchor(), None, "remove_anchor reaches the alias meta");
}

#[test]
fn alias_equality_ignores_the_metadata() {
    let mut decorated = plain_alias("x");
    decorated.set_comment(Comment {
        text: "note".into(),
        standalone: false,
    });
    decorated.set_source_range(0..2);
    decorated.set_tag(Tag::primary("int"));

    assert_eq!(
        plain_alias("x"),
        decorated,
        "meta is decoration, not identity"
    );
    assert_ne!(
        plain_alias("y"),
        decorated,
        "the name still separates aliases"
    );
}

#[test]
fn alias_hash_agrees_with_its_name_only_equality() {
    // Equal nodes must hash equal: `IndexMap` routes by hash before it ever
    // calls `eq`, so a `Hash` that read `meta` would split one alias across
    // two table slots.
    let digest = |node: &CustomNode| {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        node.hash(&mut hasher);
        hasher.finish()
    };

    let mut decorated = plain_alias("x");
    decorated.set_comment(Comment {
        text: "note".into(),
        standalone: false,
    });
    decorated.set_source_range(9..11);

    assert_eq!(digest(&plain_alias("x")), digest(&decorated));
    assert_ne!(digest(&plain_alias("x")), digest(&plain_alias("y")));
}

#[test]
fn a_node_map_folds_two_aliases_of_one_name_onto_one_key() {
    // The behavioural reason D7 keeps name-only: two spellings of the same
    // alias with different decoration are one key to the node map.
    let mut map: pyrs_ast::ast::NodeMap<CustomNode, u8> = pyrs_ast::ast::NodeMap::default();
    let mut decorated = plain_alias("x");
    decorated.set_source_range(1..3);
    map.insert(plain_alias("x"), 1);
    map.insert(decorated, 2);
    assert_eq!(map.len(), 1, "same name, different meta: one entry");
    assert_eq!(map[&plain_alias("x")], 2);
}
