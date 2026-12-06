"""Minimal property tier for the read-only XML spoke.

There is no writer in this slice, so a byte round trip is not a claim this engine makes. What can
be asked of an arbitrary well-formed document is that the two readers agree on the value graph
they project: `from_xml` emits YAML text and `load_xml` emits Python values from the same source,
so a divergence between them is a real defect even without a writer. The refusal half asks that a
malformed document is refused by both readers, not only by the one a caller happened to choose.
"""

from __future__ import annotations

import pytest
from hypothesis import HealthCheck, given, settings
from hypothesis import strategies as st

import pyrs_yaml

pytestmark = pytest.mark.slow

MAX = dict(max_examples=100, deadline=None, suppress_health_check=[HealthCheck.too_slow])

name = st.from_regex(r"[A-Za-z][A-Za-z0-9_-]{0,8}", fullmatch=True)
# No XML metacharacters: escaping rules belong to the spec table, not to this invariant.
text = st.from_regex(r"[A-Za-z0-9 ._-]{0,30}", fullmatch=True)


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
