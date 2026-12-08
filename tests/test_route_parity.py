"""Route parity: the two YAML writers must emit the same bytes for the same data.

YAML text is produced by two implementations that mirror each other by design instead of
sharing code: `Serializer::write_*` over parsed nodes, and `py/direct_dump.rs` over Python
objects. That duplication is why #287 had to fix the same empty-container spelling at both
sites, and why a reviewer had to *notice* the second site — nothing compared them. The
defence-matrix measurement registered that as `route-parity:node-writer-vs-direct-dump`;
this file closes it.

Every row below is a measurement, not an expectation: the pinned text is what the node
writer emits, and the assertion is that the direct writer emits the same bytes for the
equivalent Python object. Rows whose text was written from a guess about "the obvious
spelling" failed on the first run (`- a:\n    b: 1` is not how a non-compact mapping under
a dash is spelled; `a: '1'` is not the quote style either writer chooses) and were
corrected from output rather than relaxed.
"""

from __future__ import annotations

import pytest

import pyrs_yaml

# (label, canonical text both writers must emit, the object the direct route is given)
PARITY_TABLE = [
    ("scalar value", "a: 1\n", {"a": 1}),
    ("string value", "a: text\n", {"a": "text"}),
    ("int-like string is quoted", 'a: "1"\n', {"a": "1"}),
    ("string with a colon", 'a: "x: y"\n', {"a": "x: y"}),
    ("empty string", 'a: ""\n', {"a": ""}),
    ("null value", "a: null\n", {"a": None}),
    ("bool value", "a: true\n", {"a": True}),
    ("float value", "a: 1.5\n", {"a": 1.5}),
    ("nested mapping", "a:\n  b: 1\n", {"a": {"b": 1}}),
    ("three levels", "a:\n  b:\n    c: 1\n", {"a": {"b": {"c": 1}}}),
    ("sequence of scalars", "a:\n  - 1\n  - 2\n", {"a": [1, 2]}),
    ("empty mapping value", "a: {}\n", {"a": {}}),
    ("empty sequence value", "a: []\n", {"a": []}),
    ("empty containers nested", "a:\n  b: {}\n  c: []\n", {"a": {"b": {}, "c": []}}),
    ("three levels of empty", "a:\n  b:\n    c: {}\n", {"a": {"b": {"c": {}}}}),
    ("empty mapping under a dash", "- {}\n", [{}]),
    ("empty sequence under a dash", "- []\n", [[]]),
    ("empty mapping then scalar", "- {}\n- 1\n", [{}, 1]),
    ("compact mapping item", "- a: 1\n  b: 2\n", [{"a": 1, "b": 2}]),
    ("compact mapping with empty value", "- a: {}\n  b: 1\n", [{"a": {}, "b": 1}]),
    ("compact mapping with empty second", "- b: 1\n  a: {}\n", [{"b": 1, "a": {}}]),
    ("non-compact mapping under a dash", "- \n  a:\n    b: 1\n", [{"a": {"b": 1}}]),
    ("sequence under a dash", "- \n  - 1\n  - 2\n", [[1, 2]]),
    ("nested sequences under keys", "a:\n  - \n    - 1\n  - \n    - 2\n    - 3\n", {"a": [[1], [2, 3]]}),
    ("mapping of a sequence", "- \n  a:\n    - 1\n    - 2\n", [{"a": [1, 2]}]),
    ("empty at top", "{}\n", {}),
    ("empty list at top", "[]\n", []),
    ("multiple keys", "a: 1\nb: 2\nc: 3\n", {"a": 1, "b": 2, "c": 3}),
    ("unicode value", "a: 中文 \U0001f600\n", {"a": "中文 \U0001f600"}),
    ("quoted key", '"1": a\n', {"1": "a"}),
    # Keys are nodes like any other, and both writers resolve them by the value rules: these
    # three shapes were pinned as a known defect until #292 landed, and the promise written
    # there was that they would move into this table - which is the strongest form of the
    # claim, because every row here is asserted against both writers and a fixed point.
    ("integer key", "1: a\n", {1: "a"}),
    ("bool key", "true: a\n", {True: "a"}),
    ("null key", "null: 1\n", {None: 1}),
    ("deep mix", "a:\n  b:\n    c:\n      - 1\n      - d: {}\n", {"a": {"b": {"c": [1, {"d": {}}]}}}),
    # A tuple is the shape the loader hands back for a YAML sequence key, so it is an input the
    # writers have to accept: `safe_dump(safe_load("? [a, b]"))` raised until this row pair
    # existed, which broke the round trip through the one object view the package sells. The texts
    # are measured from the node route, and the explicit-key spelling is the node serializer's own
    # - the direct writer hands a complex pair over rather than mirroring `? `.
    ("tuple value", 'a:\n  - x\n  - "y"\n', {"a": ("x", "y")}),
    ("empty tuple value", "a: []\n", {"a": ()}),
    ("nested tuple value", 'a:\n  - \n    - x\n  - \n    - "y"\n', {"a": (("x",), ("y",))}),
    ("tuple at top", "- a\n- 1\n", ("a", 1)),
    ("tuple key", "?\n  - a\n  - b\n:\n  v\n", {("a", "b"): "v"}),
    ("integer tuple key", "?\n  - 1\n  - 2\n:\n  v\n", {(1, 2): "v"}),
    ("empty tuple key", "?\n  []\n:\n  1\n", {(): 1}),
    ("tuple key among scalars", "?\n  - a\n:\n  1\nb: 2\n", {("a",): 1, "b": 2}),
    ("tuple under a dash", "- \n  k:\n    - a\n    - b\n", [{"k": ("a", "b")}]),
    # The reader stops accepting a simple key once its `:` is more than 1024 characters from
    # the key's own first character, so a longer simple spelling is text the writer would
    # emit and its own reader refuses ("mapping values are not allowed in this context",
    # measured at 1200). Both writers carry such a key at the `?` marker; the direct one has
    # no node style to measure ahead of time and counts the characters it just emitted.
    ("key at the simple-key window", "k" * 1024 + ": 1\n", {"k" * 1024: 1}),
    ("key one past the simple-key window", "?\n  " + "k" * 1025 + "\n:\n  1\n", {"k" * 1025: 1}),
    # The window counts characters, not bytes: 1024 CJK characters are 3072 bytes and still
    # read back as a simple key.
    ("wide key counted in characters", "键" * 1024 + ": 1\n", {"键" * 1024: 1}),
    ("key past the window nested", "a:\n  ?\n    " + "k" * 1025 + "\n  :\n    1\n", {"a": {"k" * 1025: 1}}),
    ("key past the window in a compact item", "- \n  ?\n    " + "k" * 1025 + "\n  :\n    1\n", [{"k" * 1025: 1}]),
    (
        "compact item whose second key is past the window",
        "- \n  a: 1\n  ?\n    " + "k" * 1025 + "\n  :\n    2\n",
        [{"a": 1, "k" * 1025: 2}],
    ),
]

IDS = [label for label, _text, _obj in PARITY_TABLE]
CASES = [(text, obj) for _label, text, obj in PARITY_TABLE]

# Differences that are intended: the node route preserves what the source spelled, the
# direct route has no source. Pinned at their actual values with the reason, so a future
# "let's make them agree" that throws away quoting, flow style, block scalars, anchors or
# tags has to be an argument rather than an accident.
STYLE_PRESERVATION = [
    ("single quotes survive", "a: 'text'\n", {"a": "text"}),
    ("flow style survives", "a: [1, 2]\n", {"a": [1, 2]}),
    ("literal block survives", "a: |\n  l1\n  l2\n", {"a": "l1\nl2\n"}),
    # The writer re-wraps a folded block: `a: >` + `  f1` + `  f2` reads as the text
    # "f1 f2\n" and is emitted on one folded line. The pinned form is what the writer
    # settles on, not what the author typed, because this table's first run caught the
    # guess and the data is identical either way.
    ("folded block survives", "a: >\n  f1 f2\n", {"a": "f1 f2\n"}),
    # The direct writer keeps the identity of a *genuinely shared* container only behind
    # `safe_dump`'s `share_aliases=True` opt-in, and this row's object holds two separate
    # equal ints — nothing shares an id, so no anchor exists and the duplicated sequence
    # stands in every mode. The shared graph is pinned by
    # `test_the_direct_writer_anchors_a_shared_container_when_asked_...` below, which also
    # records why that graph cannot join `PARITY_TABLE`.
    ("anchor and alias survive", "- &x 1\n- *x\n", [1, 1]),
    ("tag survives", "a: !custom 1\n", {"a": 1}),
    ("tilde null keeps its spelling", "a: ~\n", {"a": None}),
]


@pytest.mark.parametrize("text,obj", CASES, ids=IDS)
def test_the_node_writer_settles_on_the_pinned_text(text, obj):
    """Reference half: the node route emits the pinned text and stops moving."""
    assert pyrs_yaml.parse(text).to_yaml() == text


@pytest.mark.parametrize("text,obj", CASES, ids=IDS)
def test_the_direct_writer_emits_the_same_bytes(text, obj):
    """The mirrored half — the comparison that did not exist until this file did."""
    assert pyrs_yaml.safe_dump(obj) == text


@pytest.mark.parametrize("text,obj", CASES, ids=IDS)
def test_the_two_routes_agree_with_each_other(text, obj):
    """Stated separately, because a failure here names the class precisely.

    `#287` reached a fuzzer instead of a test: `safe_dump([{}])` produced `"- \\n  {}\\n"`,
    which re-reads as a *flow* node, so the next dump inlined it. The data was never wrong;
    the text kept moving, and the two writers disagreed about where an empty container
    belongs. The same class was still open at the mapping-value site when this table was
    first run — `safe_dump({"a": {}})` produced `"a:\\n  {}\\n"` — and is fixed in
    `direct_dump.rs` alongside `is_compact_mapping`, which had been forfeiting the compact
    dash form for any item holding an empty container.
    """
    assert pyrs_yaml.safe_dump(obj) == pyrs_yaml.parse(text).to_yaml()


@pytest.mark.parametrize("text,obj", CASES, ids=IDS)
def test_dumping_through_the_other_route_is_a_fixed_point(text, obj):
    """Object → text → object → text must not move, whichever writer produced step one."""
    once = pyrs_yaml.safe_dump(obj)
    assert pyrs_yaml.safe_dump(pyrs_yaml.safe_load(once)) == once
    node_once = pyrs_yaml.parse(once).to_yaml()
    assert pyrs_yaml.safe_dump(pyrs_yaml.safe_load(node_once)) == node_once


@pytest.mark.parametrize("text,obj", [case[1:] for case in STYLE_PRESERVATION], ids=[c[0] for c in STYLE_PRESERVATION])
def test_style_preservation_diverges_on_purpose(text, obj):
    """The node route keeps the author's spelling; the direct route has no author to keep.

    Asserted as a divergence in both directions: the pinned text must settle under the node
    writer, and the direct writer must *not* reproduce it (it emits its own canonical form),
    while both must carry the same data.
    """
    assert pyrs_yaml.safe_load(text) == obj
    assert pyrs_yaml.parse(text).to_yaml() == text
    assert pyrs_yaml.safe_dump(obj) != text
    assert pyrs_yaml.safe_load(pyrs_yaml.safe_dump(obj)) == obj


def test_the_direct_writer_anchors_a_shared_container_when_asked_and_the_node_route_settles_on_it():
    """Shared-object fidelity is opt-in; the node route settles on its output.

    `safe_dump(graph, share_aliases=True)` emits `&id001`/`*id001` — the shape PyYAML and
    ruamel emit for the same graph — and the node route re-emits that text byte-for-byte.
    The default emits the duplicated subtree (pinned in `test_safe_dump.py`), so this is the
    one graph whose two modes differ, and the reason it cannot join `PARITY_TABLE`: the
    fixed-point test reads the document back, and the load side is a decided design that
    hands back fresh objects (`tests/test_direct_load.py`) — the shared graph's fixed point
    is the duplicated spelling, asserted here instead of being passed over in silence.
    """
    shared = {"b": 1}
    text = pyrs_yaml.safe_dump({"a": shared, "c": shared}, share_aliases=True)
    assert text == "a: &id001\n  b: 1\nc: *id001\n"
    assert pyrs_yaml.parse(text).to_yaml() == text
    # The load-side fixed point: fresh objects, so the duplicated spelling.
    assert pyrs_yaml.safe_dump(pyrs_yaml.safe_load(text)) == "a:\n  b: 1\nc:\n  b: 1\n"


def test_a_key_holding_another_sequence_is_refused_by_both_writers():
    """The one shape the tuple support cannot promise, stated as a refusal on both routes.

    The dict projection converts only the *outer* sequence of a key to a tuple — the assertion
    below, on the loader's side, is what pins that. So `("a", ("b",))` has no text this project
    can write and read back: whatever spelling is emitted, the inner sequence re-projects as a
    list and Python raises before the pair lands. Refusing is the honest answer, and both writers
    give it, because `from_dict` is the reference the direct route is checked against.
    """
    obj = {("a", ("b",)): 1}
    with pytest.raises(pyrs_yaml.YamlTypeError):
        pyrs_yaml.safe_dump(obj)
    with pytest.raises(pyrs_yaml.YamlTypeError):
        pyrs_yaml.from_dict(obj)


def test_the_reader_projects_only_the_outer_sequence_of_a_key():
    """The load-side fact the refusal above rests on, measured rather than asserted in a comment."""
    assert pyrs_yaml.safe_load("? [a, b]\n: v\n") == {("a", "b"): "v"}
    assert pyrs_yaml.safe_load("? []\n: 1\n") == {(): 1}
    with pytest.raises(TypeError, match="unhashable type: 'list'"):
        pyrs_yaml.safe_load("? [[a], [b]]\n: v\n")
    with pytest.raises(pyrs_yaml.YamlTypeError):
        pyrs_yaml.safe_load("? {a: 1}\n: v\n")


def test_non_string_keys_survive_the_object_view():
    """The pin this file kept for a defect is now a pin for the fix, on the load side.

    `PARITY_TABLE` compares the two *writers*. What the table cannot express is the reader:
    a scalar used to mean one thing as a value and another as a key (`1: a` loaded as
    `{"1": "a"}` while `a: 1` loaded as `{"a": 1}`), so a document keyed by an integer, bool
    or null could not be reached by lookup. Every value below is measured output, including
    the YAML 1.1 spelling, which resolves under that profile alone - and quoting stays the
    marker for "this key is a string" on both sides, which is the half that must not move.
    """
    assert pyrs_yaml.safe_load("1: a\n") == {1: "a"}
    assert pyrs_yaml.safe_load("true: a\n") == {True: "a"}
    assert pyrs_yaml.safe_load("~: 1\n") == {None: 1}
    assert pyrs_yaml.safe_load(".inf: 1\n") == {float("inf"): 1}
    assert pyrs_yaml.safe_load("y: 1\n", schema="yaml1.1") == {True: 1}
    assert pyrs_yaml.safe_load('"1": a\n') == {"1": "a"}
    assert pyrs_yaml.safe_dump({"1": "a"}) == '"1": a\n'
    # The object view sits on a fixed point: a second dump reproduces the first text.
    for obj in ({1: "a"}, {True: "a"}, {None: 1}, {float("inf"): 1}):
        once = pyrs_yaml.safe_dump(obj)
        assert pyrs_yaml.safe_dump(pyrs_yaml.safe_load(once)) == once, obj
