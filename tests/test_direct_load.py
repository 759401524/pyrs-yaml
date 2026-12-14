"""Path-transparency tests for the direct event->Python load fast path.

The alias cases double as the behavioral SPEC for anchored documents:
anchors currently take the AST pipeline (event-span replay was measured
slower than parse+to_dict and reverted), and these literals must agree with
PyYAML on every one of these shapes. Documents on the fast path must agree
with the AST path too. If a future change alters ANY line here, it is a
behavior break on one of the two paths.

The widened-surface cases below cover documents that used to be refused by the two cheap
byte/line filters in `pyrs-yaml-core`'s `replicable_events`: non-anchor `&` and a lone `...`
closing one document. Their *eligibility* is pinned by Rust unit tests in that crate; this
file pins that the Python object built from them is unchanged. It deliberately does NOT observe
which route the binding selected: that would need instrumentation we decided not to add.
"""

from __future__ import annotations

import pytest

import pyrs_yaml


def _ordered(value: object) -> object:
    """An order-sensitive view of a Python value: mapping order is part of the contract."""
    if isinstance(value, dict):
        return [(key, _ordered(item)) for key, item in value.items()]
    if isinstance(value, (list, tuple)):
        return [_ordered(item) for item in value]
    return value


class TestAliasParity:
    def test_scalar_anchor_referenced_twice(self):
        # issue #163: both references must expand. The pre-fix cycle guard
        # was a global accumulation set, so the second `*x` saw the anchor
        # address already marked and silently degraded to `None`.
        d = pyrs_yaml.safe_load("a: &x 1\nb: *x\nc: *x\n")
        assert d == {"a": 1, "b": 1, "c": 1}

    def test_map_anchor_referenced_twice_gets_independent_copies(self):
        d = pyrs_yaml.safe_load("base: &b {k: 1}\none: *b\ntwo: *b\n")
        assert d == {"base": {"k": 1}, "one": {"k": 1}, "two": {"k": 1}}
        # Each expansion is a fresh object, never a shared reference. This is
        # the load half of a decided asymmetry: `safe_dump(..., share_aliases=True)`
        # anchors a genuinely shared Python graph as `&id001`/`*id001`
        # (tests/test_safe_dump.py), but dump-side fidelity creates no
        # load-side obligation — re-reading an anchored document still yields
        # fresh objects, equal but not identical.
        assert d["base"] is not d["one"]
        assert d["one"] is not d["two"]

    def test_same_anchor_repeated_within_one_container(self):
        # Sibling references inside a single mapping must not poison
        # each other - the old guard leaked across sibling iterations.
        d = pyrs_yaml.safe_load("a: &x 1\nb: {p: *x, q: *x}\n")
        assert d == {"a": 1, "b": {"p": 1, "q": 1}}

    def test_anchor_referenced_many_times_in_a_sequence(self):
        d = pyrs_yaml.safe_load("a: &x [1, 2]\nb: [*x, *x, *x]\n")
        assert d == {"a": [1, 2], "b": [[1, 2], [1, 2], [1, 2]]}

    def test_nested_anchor_replay(self):
        d = pyrs_yaml.safe_load("x: &a {p: 1}\ny: &b {q: *a}\nz: *b\n")
        assert d == {
            "x": {"p": 1},
            "y": {"q": {"p": 1}},
            "z": {"q": {"p": 1}},
        }

    def test_self_referential_container_terminates(self):
        # A genuine cycle must still terminate. The guard is path-scoped, so
        # `*x` re-entering the anchor body while it is still being expanded
        # yields `None`; PyYAML yields a recursive `[...]` object, which
        # cannot be reproduced with an acyclic Python object graph.
        d = pyrs_yaml.safe_load("a: &x [1, *x]\n")
        assert d == {"a": [1, [1, None]]}

    def test_root_alias_stays_on_ast_path(self):
        # A root-level document that is just an alias has no anchored value
        # to replay; the AST pipeline owns the (error) diagnostics.
        with pytest.raises(ValueError):
            pyrs_yaml.safe_load("a: 1\nb: *missing\n")

    def test_anchor_with_merge_still_resolves_via_ast_fallback(self):
        # `<<` vetoes the fast path; behavior must match pre-direct exactly.
        d = pyrs_yaml.safe_load("base: &b {x: 1, y: 2}\nuse: {<<: *b, y: 3}\n")
        assert d["use"] == {"x": 1, "y": 3}

    def test_yaml_instance_same_semantics(self):
        y = pyrs_yaml.YAML()
        assert y.safe_load("a: &x 1\nb: *x\nc: *x\n") == {
            "a": 1,
            "b": 1,
            "c": 1,
        }
        assert y.safe_loads("a: &x 1\nb: *x\n") == [{"a": 1, "b": 1}]

    def test_redefined_anchor_binds_each_alias_to_the_definition_before_it(self):
        # Suite 3GZX, YAML 1.2 spec Example 7.1. The projection used to keep one node per anchor
        # *name*, and filling that table finished before the walk started, so both aliases read
        # `Bar`: a later definition rewrote what an earlier reference had already resolved to.
        d = pyrs_yaml.safe_load(
            "First occurrence: &anchor Foo\n"
            "Second occurrence: *anchor\n"
            "Override anchor: &anchor Bar\n"
            "Reuse anchor: *anchor\n"
        )
        assert d == {
            "First occurrence": "Foo",
            "Second occurrence": "Foo",
            "Override anchor": "Bar",
            "Reuse anchor": "Bar",
        }

    def test_redefined_container_anchor_binds_by_position_too(self):
        d = pyrs_yaml.safe_load("a: &p {v: 1}\nb: *p\nc: &p {v: 2}\nd: *p\n")
        assert d == {"a": {"v": 1}, "b": {"v": 1}, "c": {"v": 2}, "d": {"v": 2}}

    def test_replaying_a_container_does_not_re_register_its_anchors(self):
        # Expanding `*outer` walks a subtree that carries `&x 1` a second time. A table filled
        # *during* the conversion walk would redefine `x` at the alias's own position, and the
        # `f` below would then read 1. Deciding every binding by document order, before the
        # conversion starts, is what keeps this answer at 2.
        src = "a: &outer {inner: &x 1}\nc: &x 2\nd: *x\ne: *outer\nf: *x\n"
        d = pyrs_yaml.safe_load(src)
        assert d["d"] == 2
        assert d["f"] == 2
        assert d["e"] == {"inner": 1}

    def test_a_reused_anchor_name_is_read_and_not_refused(self):
        # PyYAML is not the oracle for this shape: its composer raises `found duplicate anchor` at
        # the second `&anchor`, so it never reaches a reading. Measured on this tree against the
        # two that do: the suite's own event tree for `3GZX` spells both aliases against the
        # definition in front of them, and ruamel reads the same values (with a
        # `ReusedAnchorWarning`). pyrs reads the document the spec writes instead of refusing it.
        yaml = pytest.importorskip("yaml")
        src = "a: &p {v: 1}\nb: *p\nc: &p {v: 2}\nd: *p\n"
        assert pyrs_yaml.safe_load(src) == {"a": {"v": 1}, "b": {"v": 1}, "c": {"v": 2}, "d": {"v": 2}}
        with pytest.raises(yaml.composer.ComposerError):
            yaml.safe_load(src)


class TestAliasParityPyYaml:
    """Bit-for-bit agreement with PyYAML on non-cyclic alias documents.

    Keys stay strings throughout: pyrs types a mapping key by its scalar
    text (``dict.set_item(value.as_ref())`` in ``convert.rs``) while PyYAML
    additionally schema-resolves keys (``1:`` -> ``1``), so an integer key
    would compare unequal for a reason unrelated to alias expansion.
    """

    @pytest.mark.parametrize(
        ("src", "expected"),
        [
            ("a: &x 1\nb: *x\nc: *x\n", {"a": 1, "b": 1, "c": 1}),
            ("a: &x [1, 2]\nb: *x\nc: *x\n", {"a": [1, 2], "b": [1, 2], "c": [1, 2]}),
            ("a: &x 1\nb: [*x, *x]\n", {"a": 1, "b": [1, 1]}),
            (
                "r: &x {p: 1}\nk1: *x\nk2: *x\nk3: *x\n",
                {"r": {"p": 1}, "k1": {"p": 1}, "k2": {"p": 1}, "k3": {"p": 1}},
            ),
            ("a: &x 1\nb: {p: *x, q: *x}\n", {"a": 1, "b": {"p": 1, "q": 1}}),
            ("x: &a {p: 1}\ny: &b {q: *a}\nz: *b\n", {"x": {"p": 1}, "y": {"q": {"p": 1}}, "z": {"q": {"p": 1}}}),
        ],
    )
    def test_matches_pyyaml(self, src, expected):
        yaml = pytest.importorskip("yaml")
        assert pyrs_yaml.safe_load(src) == expected
        assert pyrs_yaml.safe_load(src) == yaml.safe_load(src)


# Each document here used to be refused by a cheap byte/line filter even though its value is
# completely determined by the event stream. The Rust inline tests assert the widened eligibility
# (and that real anchors / real second documents remain refused); these cases assert that the
# Python value is untouched by that change.
WIDENED_SURFACE_CASES = [
    pytest.param(
        'url: "https://example.com/cb?a=1&b=2"\n',
        {"url": "https://example.com/cb?a=1&b=2"},
        id="double-quoted-amp",
    ),
    pytest.param(
        "url: 'https://example.com/cb?a=1&b=2'\n",
        {"url": "https://example.com/cb?a=1&b=2"},
        id="single-quoted-amp",
    ),
    pytest.param("v: x&y\n", {"v": "x&y"}, id="plain-x-and-y"),
    pytest.param("# see & note\na: 1\n", {"a": 1}, id="comment-amp"),
    pytest.param(
        'text: "first\n  second & third"\n',
        {"text": "first second & third"},
        id="multiline-quoted-amp",
    ),
    pytest.param('"a&b": 1\n', {"a&b": 1}, id="quoted-key-amp"),
    pytest.param("a: 1\n...\n", {"a": 1}, id="single-document-end"),
    pytest.param("---\na: 1\n...\n", {"a": 1}, id="explicit-start-and-end"),
    pytest.param("a: 1\n...\n# tail\n", {"a": 1}, id="single-end-then-comment"),
    pytest.param(
        "note: |\n  header\n  ---\n  footer\n",
        {"note": "header\n---\nfooter\n"},
        id="indented-separator-in-block-scalar-control",
    ),
]


class TestWidenedDirectSurface:
    """AC1/AC2: the new surfaces answer exactly what the AST answers.

    AC2 *inference* (chosen over a route probe): Rust tests assert `replicable_events().is_some()`
    for every case, and each case has scalar, hashable keys plus no trailing content, so the
    builder's Bail conditions (non-scalar/unhashable key, PyErr, trailing content) cannot fire.
    Eligibility + no Bail therefore implies `Done`. This is an inference, not an observation of
    the binding's actual selection, and it is NOT evidence for a performance number; the twin
    timing comparison lives in `.workbuddy/p1_microbench.py` with raw samples recorded in the
    design report.
    """

    @pytest.mark.parametrize(("src", "expected"), WIDENED_SURFACE_CASES)
    def test_default_load_matches_forced_ast_in_value_and_key_order(self, src, expected):
        default = pyrs_yaml.safe_load(src)
        forced_ast = pyrs_yaml.safe_load(src, honor_version_directive=True)
        assert default == expected
        assert forced_ast == expected
        assert _ordered(default) == _ordered(forced_ast)
        assert _ordered(pyrs_yaml.parse(src).to_dict()) == _ordered(forced_ast)

    @pytest.mark.parametrize(("src", "expected"), WIDENED_SURFACE_CASES)
    def test_all_three_value_entry_points_agree(self, src, expected):
        yaml = pyrs_yaml.YAML()
        assert pyrs_yaml.safe_load(src) == expected
        assert pyrs_yaml.safe_loads(src) == [expected]
        assert yaml.safe_load(src) == expected
        assert yaml.safe_loads(src) == [expected]

    @pytest.mark.parametrize("policy", ["as_is", "last_wins", "first_wins", "error"])
    def test_duplicate_key_policies_are_unchanged(self, policy):
        src = 'url: "https://example.com/cb?a=1&b=2"\nurl: "https://example.com/cb?a=1&b=3"\n'

        def answer(**kwargs):
            try:
                return ("ok", pyrs_yaml.safe_load(src, duplicate_keys=policy, **kwargs))
            except pyrs_yaml.YamlDuplicateKeyError as error:
                return ("error", str(error))

        default = answer()
        ast = answer(honor_version_directive=True)
        assert default == ast
        if policy == "first_wins":
            assert default == ("ok", {"url": "https://example.com/cb?a=1&b=2"})
        elif policy == "last_wins":
            assert default == ("ok", {"url": "https://example.com/cb?a=1&b=3"})
        else:
            # This build's default and explicit "as_is" both refuse duplicates.
            assert default[0] == "error"
            assert "url" in default[1]

    def test_null_key_stays_a_null_key(self):
        src = '"a&b": 1\n~: 2\n'
        default = pyrs_yaml.safe_load(src)
        forced_ast = pyrs_yaml.safe_load(src, honor_version_directive=True)
        assert None in default
        assert _ordered(default) == _ordered(forced_ast)

    def test_non_scalar_key_still_falls_back_with_the_same_refusal(self):
        src = "? [a, b]\n: x&y\n"

        def answer(**kwargs):
            try:
                return ("ok", pyrs_yaml.safe_load(src, **kwargs))
            except Exception as error:
                return (type(error).__name__, str(error))

        assert answer() == answer(honor_version_directive=True)


class TestNonExpandableVetoesStillFallBack:
    """AC4: every excluded veto keeps its old answer, including authoritative diagnostics."""

    @pytest.mark.parametrize(
        ("src", "expected"),
        [
            ("a: &x 1\nb: *x\nc: *x\n", {"a": 1, "b": 1, "c": 1}),
            ("a: !!str 1\n", {"a": "1"}),
            ("base: &b {x: 1}\nuse: {<<: *b, y: 3}\n", {"base": {"x": 1}, "use": {"x": 1, "y": 3}}),
        ],
        ids=["anchor-and-alias", "scalar-tag", "merge-key"],
    )
    def test_ast_only_values_are_unchanged(self, src, expected):
        assert pyrs_yaml.safe_load(src) == expected
        assert pyrs_yaml.safe_load(src, honor_version_directive=True) == expected

    def test_implicit_key_with_ampersand_keeps_ast_key_order(self):
        # A document with an implicit key and an innocuous `&` must not be widened: the direct
        # builder inserts an implicit key in event order while the AST mapping reorders it.
        src = ":\ng& b b x: 1\n"
        default = pyrs_yaml.safe_load(src)
        ast = pyrs_yaml.safe_load(src, honor_version_directive=True)
        assert _ordered(default) == _ordered(ast)

    @pytest.mark.parametrize(
        "src",
        [
            "a: 1\n---\nb: 2\n",
            "a: 1\n...\n---\nb: 2\n",
            "a: [1\n",
            "v: &\n",
        ],
        ids=["true-multi-doc", "second-doc-after-end", "parse-error", "incomplete-anchor"],
    )
    def test_rejections_keep_the_ast_diagnostic(self, src):
        def answer(**kwargs):
            try:
                return ("ok", pyrs_yaml.safe_load(src, **kwargs))
            except Exception as error:
                return (type(error).__name__, str(error))

        default = answer()
        assert default[0] != "ok"
        assert default == answer(honor_version_directive=True)
