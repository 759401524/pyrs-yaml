"""Writer round-trip fixtures: input XML -> hub YAML -> canonical XML.

Each case is a triple under ``tests/fixtures/xml_roundtrip``:

* ``<case>.xml``       the source document as a user would write it;
* ``<case>.yaml``      the hub shape (the reader's YAML text, before any edit);
* ``<case>.expected.xml`` the writer's single canonical spelling, or a stable
  ``E-XML-xxx`` code when the hub shape is deliberately unwritable.

``expected_xml_output`` is a spelling, not a byte copy of the input. The
``empty_elements`` case is the constructive C0 counterexample: two different
byte spellings of an empty element produce one canonical ``<a/>``.
"""

from __future__ import annotations

from pathlib import Path

import pytest

import pyrs_yaml

FIXTURES = Path(__file__).resolve().parent / "fixtures" / "xml_roundtrip"
# Cases whose hub YAML is an intentional *edit* of the reader's shape, not a
# byte copy of it: mixed_parts renumbers comment/PI subscripts (N4), and
# refusal_shape adds a +content key next to an element key (E-XML-016).
EDITED_HUBS = frozenset({"mixed_parts", "refusal_shape"})


def cases() -> list[tuple[str, str, str, str]]:
    out = []
    for source in sorted(FIXTURES.glob("*.xml")):
        if source.name.endswith(".expected.xml"):
            continue
        stem = source.stem
        out.append(
            (
                stem,
                source.read_text(encoding="utf-8"),
                (FIXTURES / f"{stem}.yaml").read_text(encoding="utf-8"),
                (FIXTURES / f"{stem}.expected.xml").read_text(encoding="utf-8"),
            )
        )
    return out


@pytest.mark.parametrize("name,source,hub,expected", cases(), ids=lambda v: v if isinstance(v, str) else "")
def test_every_writer_fixture_holds_its_triple(name: str, source: str, hub: str, expected: str) -> None:
    reader_hub = pyrs_yaml.from_xml(source)
    if name in EDITED_HUBS:
        assert reader_hub != hub, name
    if expected.startswith("E-XML-"):
        # The write-refusal case records a deliberate hub *edit* away from the
        # reader's shape: element keys plus +content have no XML spelling.
        with pytest.raises(pyrs_yaml.YamlSerializeError) as caught:
            pyrs_yaml.to_xml(hub)
        assert expected in str(caught.value), f"{name}: {caught.value}"
        return

    if name not in EDITED_HUBS:
        assert reader_hub == hub, name
    written = pyrs_yaml.to_xml(hub)
    assert written == expected, name
    assert pyrs_yaml.to_xml(pyrs_yaml.from_xml(written)) == written, name


def test_c0_counterexample_is_committed() -> None:
    source, _, expected = next((src, hub, out) for name, src, hub, out in cases() if name == "empty_elements")
    assert "<b></b>" in source
    assert "<b></b>" not in expected
    assert expected == "<root><a/><b/></root>"
