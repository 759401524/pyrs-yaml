"""XML 1.0 well-formedness clauses, asked of two implementations.

One row per clause this engine exercises. ElementTree is the second
implementation: where XML 1.0 gives a reader no repair to make, the two must
refuse the same document. The DTD/entity rows are engine-only by design —
ElementTree expands internal entities, so it is never given those inputs (the
engine's structural refusal is measured in the Rust security fixtures and in
`tests/test_xml_api.py`).
"""

from __future__ import annotations

import xml.etree.ElementTree as ET

import pytest

import pyrs_yaml

# (clause, document). Every document here is refused by ElementTree too, so
# the second implementation is a real check rather than a rubber stamp.
WELL_FORMEDNESS = [
    ("matching end tag", "<a></b>"),
    ("single root element", "<a/><b/>"),
    ("quoted attribute values", "<a x=1/>"),
    ("no duplicate attributes", "<a x='1' x='2'/>"),
    ("legal Name start character", "<1a/>"),
    ("no double hyphen in comments", "<!-- a -- b --><a/>"),
    ("no xml PI target", "<?XML?><a/>"),
    ("no undeclared entity", "<a>&foo;</a>"),
]


@pytest.mark.parametrize("clause,source", WELL_FORMEDNESS)
def test_engine_and_elementtree_refuse_the_same_well_formedness_defect(clause: str, source: str) -> None:
    with pytest.raises(pyrs_yaml.YamlParseError):
        pyrs_yaml.from_xml(source)
    with pytest.raises(ET.ParseError):
        ET.fromstring(source)


@pytest.mark.parametrize("clause,source", WELL_FORMEDNESS)
def test_load_xml_refuses_the_same_defects(clause: str, source: str) -> None:
    with pytest.raises(pyrs_yaml.YamlParseError):
        pyrs_yaml.load_xml(source)


@pytest.mark.parametrize(
    "source",
    [
        "<!DOCTYPE root [<!ENTITY x 'boom'>]><root>&x;</root>",
        "<!ENTITY x 'boom'>",
    ],
)
def test_dtd_and_entity_declarations_are_engine_only_refusals(source: str) -> None:
    """No oracle call here: ElementTree expands internal entities."""
    with pytest.raises(pyrs_yaml.YamlParseError) as caught:
        pyrs_yaml.from_xml(source)
    assert "E-XML-00" in str(caught.value)


def test_declaration_accepts_only_1_0_and_utf8() -> None:
    assert pyrs_yaml.from_xml("<?xml version='1.0' encoding='UTF-8'?><a/>") == "a: null\n"
    with pytest.raises(pyrs_yaml.YamlParseError):
        pyrs_yaml.from_xml("<?xml version='1.1'?><a/>")
    assert ET.fromstring("<?xml version='1.0'?><a/>").tag == "a"


# Writer spelling obligations: (clause, hub value graph, stable write code).
# Every refusal is a write refusal, so it must surface as xml-serialize-error
# and carry a code from the 015-018 write family - never a parse error.
WRITER_REFUSALS = [
    ("legal Name start character", {"1a": "x"}, "E-XML-017"),
    ("one root element", {"a": None, "b": None}, "E-XML-015"),
    ("no double hyphen in comments", {"root": {"+content": [{"+c_0": "a--b"}]}}, "E-XML-018"),
    (
        "no xml PI target",
        {"root": {"+content": [{"+p_0": {"target": "xml", "data": "go"}}]}},
        "E-XML-018",
    ),
    ("declared namespace prefix", {"p:root": {"p:c": "x"}}, "E-XML-017"),
]


@pytest.mark.parametrize("clause,value,code", WRITER_REFUSALS)
def test_writer_refuses_shapes_xml_cannot_spell(clause: str, value: object, code: str) -> None:
    with pytest.raises(pyrs_yaml.YamlSerializeError) as caught:
        pyrs_yaml.to_xml(pyrs_yaml.safe_dump(value))
    assert code in str(caught.value), f"{clause}: {caught.value}"


@pytest.mark.parametrize(
    "clause,value,expected",
    [
        ("empty element spelling", {"root": None}, "<root/>"),
        ("attribute quoting", {"root": {"+@a": "1"}}, '<root a="1"/>'),
        (
            "character-data escaping",
            {"root": {"+content": "a<b&c>d"}},
            "<root>a&lt;b&amp;c&gt;d</root>",
        ),
        (
            "legal Name characters",
            {"r-o_o.t": "x"},
            "<r-o_o.t>x</r-o_o.t>",
        ),
    ],
)
def test_writer_spells_the_unambiguous_subset_once(clause: str, value: object, expected: str) -> None:
    written = pyrs_yaml.to_xml(pyrs_yaml.safe_dump(value))
    assert written == expected, clause
    # The spelling obligation is only meaningful if the second implementation
    # reads exactly the same infoset back.
    assert ET.fromstring(written).tag == ET.fromstring(expected).tag, clause
