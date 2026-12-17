"""Property tier for the bidirectional XML spoke.

The old read-only tier asked only whether the two readers agreed on a value
graph. With a writer present, the claims are stronger:

* **C1**: for every tree the writer accepts, `load_xml(to_xml(t)) == C(t)`,
  where `C` is the closed N1-N8 enumeration implemented below. No assertion is
  hidden in an `if parsed is not None` / `if ok` guard — a generated tree that
  cannot be written is a failed sample, not a skipped one.
* **C2**: `to_xml(load_xml(to_xml(load_xml(x)))) == to_xml(load_xml(x))`, and
  every writer output is accepted by its own reader.
* **Option matrix**: the public Python API has no option arguments, so the
  `comments=false` / `pi=false` cells are driven by dropping the corresponding
  parts from the tree before writing and reading back with the matching
  `load_xml` flags. Those cells assert the narrowed contract (same-options
  re-acceptance and idempotence), never the default `C`.

The generator only produces shapes the writer accepts by construction, which
is what makes an unguarded `to_xml(...)` call the right assertion form.
"""

from __future__ import annotations

import copy
from typing import Any

import pytest
from hypothesis import HealthCheck, given, settings
from hypothesis import strategies as st

import pyrs_yaml

pytestmark = pytest.mark.slow

MAX = dict(max_examples=100, deadline=None, suppress_health_check=[HealthCheck.too_slow])

name = st.from_regex(r"[A-Za-z][A-Za-z0-9_-]{0,8}", fullmatch=True)
# No XML metacharacters here: escaping is covered by the spec-table tier.
text = st.from_regex(r"[A-Za-z0-9 ._/-]{0,24}", fullmatch=True)


def spellable_comment(value: str) -> str:
    """Fold runs of hyphens so a generated comment body is XML-spellable.

    XML forbids `--` inside a comment, and the writer correctly refuses it with
    E-XML-018. Generators must stay inside the writer's accepted domain so that
    an unguarded `to_xml` call remains an assertion rather than a skip; the
    refusal itself is pinned positively in `writer.rs`'s write-code table.
    """
    while "--" in value:
        value = value.replace("--", "-")
    return value


comment_body = text.map(spellable_comment)
CONTENT = "+content"


# --------------------------------------------------------------------------
# Closed canonicalisation C (N1-N8) on Python value graphs
# --------------------------------------------------------------------------


def is_whitespace_text(value: Any) -> bool:
    return isinstance(value, str) and bool(value) and value.strip(" \t\r\n") == ""


def is_element_part(part: Any) -> bool:
    return isinstance(part, dict) and not next(iter(part)).startswith("+")


def canon_element(value: Any, counter: list[int], comments: bool, pi: bool) -> Any:
    """The eight closed normalisations, applied to one element value."""
    if value is None:
        return None
    if isinstance(value, str):
        return None if value == "" else value  # N8
    assert isinstance(value, dict), "bare sequences are outside the C domain"

    attrs = {key: val for key, val in value.items() if key.startswith("+@") and key != CONTENT}
    elements = {key: val for key, val in value.items() if not key.startswith("+")}
    if CONTENT not in value:
        out = dict(attrs)
        for key, val in elements.items():
            out[key] = canon_child(val, counter, comments, pi)
        return out

    content = value[CONTENT]
    assert not elements, "element keys plus +content are refused by the writer"
    if content is None:  # N5
        return attrs or None
    if isinstance(content, str):  # N1 / N6 / N8
        if content == "":
            return attrs or None  # N8 then N5
        if not attrs:
            return content
        return {**attrs, CONTENT: content}  # N6

    assert isinstance(content, list), "+content must be scalar, null or sequence"
    parts: list[Any] = []
    for item in content:
        if item is None:
            continue  # a plain YAML null in a part list is the same shape as N8
        if isinstance(item, str):  # N3a / N3b / N8
            if item == "":
                continue
            if parts and isinstance(parts[-1], str):
                parts[-1] += item
            else:
                parts.append(item)
            continue
        assert isinstance(item, dict) and len(item) == 1, "bad +content part"
        key, val = next(iter(item.items()))
        if key.startswith("+c_"):
            if comments:
                parts.append({f"+c_{counter[0]}": val})
                counter[0] += 1
        elif key.startswith("+p_"):
            if pi:
                data = val["data"].lstrip(" \t\r\n")  # N7
                parts.append({f"+p_{counter[0]}": {"target": val["target"], "data": data}})
                counter[0] += 1
        else:
            parts.append({key: canon_element(val, counter, comments, pi)})

    if any(is_element_part(part) for part in parts):
        parts = [part for part in parts if not is_whitespace_text(part)]  # N3b

    if parts and all(is_element_part(part) for part in parts):
        out = dict(attrs)  # N2
        for part in parts:
            key, val = next(iter(part.items()))
            if key in out:
                previous = out[key]
                out[key] = [*previous, val] if isinstance(previous, list) else [previous, val]
            else:
                out[key] = val
        return out
    if not parts:  # N5
        return attrs or None
    if len(parts) == 1 and isinstance(parts[0], str):  # N1
        return parts[0] if not attrs else {**attrs, CONTENT: parts[0]}
    return {**attrs, CONTENT: parts}


def canon_child(value: Any, counter: list[int], comments: bool, pi: bool) -> Any:
    if isinstance(value, list):
        return [canon_element(item, counter, comments, pi) for item in value]
    return canon_element(value, counter, comments, pi)


def canonicalize(tree: dict[str, Any], comments: bool = True, pi: bool = True) -> dict[str, Any]:
    assert len(tree) == 1, "a document has exactly one root key"
    root_name, value = next(iter(tree.items()))
    return {root_name: canon_element(value, [0], comments, pi)}


def drop_parts(value: Any, comments: bool, pi: bool) -> Any:
    """Mirror the writer's options switches before handing the tree to W_opts."""
    if not isinstance(value, dict):
        return value
    out = {}
    for key, val in value.items():
        if key.startswith("+c_") and not comments:
            continue
        if key.startswith("+p_") and not pi:
            continue
        if key == CONTENT and isinstance(val, list):
            parts = []
            for part in val:
                if isinstance(part, dict) and len(part) == 1:
                    inner = next(iter(part))
                    if inner.startswith("+c_") and not comments:
                        continue
                    if inner.startswith("+p_") and not pi:
                        continue
                parts.append(drop_parts(part, comments, pi))
            out[key] = parts
        else:
            out[key] = drop_parts(val, comments, pi)
    return out


# --------------------------------------------------------------------------
# Writer-accepted tree generator
# --------------------------------------------------------------------------

atom = st.one_of(st.just(None), text)


@st.composite
def element_value(draw: st.DrawFn, depth: int = 0) -> Any:
    """One element body. Depth is bounded so the generated XML stays finite."""
    if depth >= 2:
        return draw(atom)

    shape = draw(st.sampled_from(("scalar", "empty", "attrs", "content", "mixed", "children")))
    if shape == "scalar":
        return draw(text)
    if shape == "empty":
        return None
    if shape == "attrs":
        return {f"+@{draw(name)}": draw(text)}
    if shape == "content":
        value: dict[str, Any] = {CONTENT: draw(atom)}
        if draw(st.booleans()):
            value[f"+@{draw(name)}"] = draw(text)
        return value
    if shape == "mixed":
        parts: list[Any] = []
        for _ in range(draw(st.integers(min_value=1, max_value=4))):
            kind = draw(st.sampled_from(("text", "comment", "pi", "element")))
            if kind == "text":
                parts.append(draw(text))
            elif kind == "comment":
                parts.append({f"+c_{draw(st.integers(0, 99))}": draw(comment_body)})
            elif kind == "pi":
                parts.append(
                    {
                        f"+p_{draw(st.integers(0, 99))}": {
                            "target": draw(name),
                            "data": draw(text),
                        }
                    }
                )
            else:
                parts.append({draw(name): draw(atom)})
        return {CONTENT: parts}
    children: dict[str, Any] = {}
    for _ in range(draw(st.integers(min_value=1, max_value=3))):
        children[draw(name)] = draw(element_value(depth + 1))
    return children


def dump(tree: dict[str, Any]) -> str:
    """Quote typed-looking strings so the YAML parse in to_xml keeps them strings."""
    return pyrs_yaml.safe_dump(tree)


def settled(source: str) -> str:
    """W(R(W(R(x)))) with no guard: a refusal here is a failed sample."""
    first = pyrs_yaml.to_xml(source)
    second = pyrs_yaml.to_xml(pyrs_yaml.from_xml(first))
    third = pyrs_yaml.to_xml(pyrs_yaml.from_xml(second))
    assert second == third, f"XML text did not settle:\n{second}\n{third}"
    return first


@settings(**MAX)
@given(document_value=st.one_of(st.just(None), text, element_value()))
def test_c1_reader_of_writer_equals_closed_canonicalisation(document_value: Any) -> None:
    tree = {"root": document_value}
    written = pyrs_yaml.to_xml(dump(tree))
    read = pyrs_yaml.load_xml(written)
    assert read == canonicalize(tree), f"tree={tree!r} xml={written!r}"


@settings(**MAX)
@given(name, name, text)
def test_xml_readers_agree_on_the_projected_value_graph(element, attribute, content):
    source = f'<{element} id="{attribute}"><child>{content}</child></{element}>'
    assert pyrs_yaml.safe_load(pyrs_yaml.from_xml(source)) == pyrs_yaml.load_xml(source)


@settings(**MAX)
@given(name, st.sampled_from(("unclosed", "mismatch", "dtd", "duplicate-attribute")))
def test_xml_refusals_agree_between_the_two_readers(element, shape):
    sources = {
        "unclosed": f"<{element}>",
        "mismatch": f"<{element}></other>",
        "dtd": "<!DOCTYPE r [<!ENTITY x 'y'>]><r>&x;</r>",
        "duplicate-attribute": "<r a='1' a='2'/>",
    }
    source = sources[shape]
    with pytest.raises(pyrs_yaml.YamlParseError):
        pyrs_yaml.from_xml(source)
    with pytest.raises(pyrs_yaml.YamlParseError):
        pyrs_yaml.load_xml(source)


@settings(**MAX)
@given(tree=element_value())
def test_c2_writer_output_is_accepted_and_settles(tree: Any) -> None:
    source = dump({"root": tree})
    first = settled(source)
    parsed_first = pyrs_yaml.load_xml(first)
    parsed_second = pyrs_yaml.load_xml(settled(pyrs_yaml.from_xml(first)))
    assert parsed_first == parsed_second, f"tree did not settle: {tree!r}"


@settings(**MAX)
@given(tree=element_value())
def test_write_refusals_are_typed_serialize_errors(tree: Any) -> None:
    for bad_root in ("- 1\n- 2\n", "plain text\n", "? [a, b]\n: 1\n"):
        with pytest.raises(pyrs_yaml.YamlSerializeError) as caught:
            pyrs_yaml.to_xml(bad_root)
        assert "E-XML-015" in str(caught.value), str(caught.value)
    # A generated tree must be writable; a generator escape is a failed sample.
    pyrs_yaml.to_xml(dump({"root": tree}))


@settings(**MAX)
@given(tree=element_value())
def test_options_matrix_settles_with_the_matching_reader(tree: Any) -> None:
    for comments, pi in ((True, True), (False, True), (True, False), (False, False)):
        lean = drop_parts(copy.deepcopy(tree), comments, pi)
        first = pyrs_yaml.to_xml(dump({"root": lean}))  # W_opts
        read = pyrs_yaml.load_xml(first, comments=comments, pi=pi)
        assert read == canonicalize({"root": lean}, comments, pi), (
            f"options {comments}/{pi}: tree={lean!r} xml={first!r}"
        )
        second = pyrs_yaml.to_xml(pyrs_yaml.from_xml(first, comments=comments, pi=pi))
        third = pyrs_yaml.to_xml(pyrs_yaml.from_xml(second, comments=comments, pi=pi))
        assert second == third, f"options {comments}/{pi}: {second!r} != {third!r}"
        assert read == pyrs_yaml.load_xml(second, comments=comments, pi=pi)
