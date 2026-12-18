"""Tests for the INI write-back Python surface (`pyrs_yaml.to_ini`).

`to_ini(yaml)` is the writer counterpart of the YAML hub: the input is the
document shape the INI reader produces (a mapping of sections, each a mapping
of string keys to string values), and the output is canonical INI text. It is
deliberately byte-level lossy (C0) - the round-trip promise is the tree, from
`load_ini` / `pyq from-ini`, not the original bytes.
"""

from __future__ import annotations

import pytest

import pyrs_yaml


def test_to_ini_is_exported_as_a_module_function() -> None:
    assert callable(pyrs_yaml.to_ini)
    assert "to_ini" in pyrs_yaml.__all__


def test_to_ini_writes_the_hub_shape_and_reads_back() -> None:
    # Quoting the scalars keeps the YAML core schema from retyping them: every
    # INI value is a string, so the hub carries strings in and out.
    yaml_text = 's:\n  a: "1"\n  b: "two words"\n'
    written = pyrs_yaml.to_ini(yaml_text)
    assert written == "[s]\na = 1\nb = two words\n"
    # The canonical output is readable by the Python INI reader (no DEFAULT
    # section, so no inherited keys are added on the read-back).
    assert pyrs_yaml.load_ini(written) == {"s": {"a": "1", "b": "two words"}}
    # A second write of the reader's tree is a fixed point (C2 at the API edge).
    hub = pyrs_yaml.safe_dump(pyrs_yaml.load_ini(written))
    assert pyrs_yaml.to_ini(hub) == written


def test_to_ini_keeps_section_and_key_order() -> None:
    yaml_text = 'zeta:\n  z: "1"\n  a: "2"\nalpha:\n  m: "3"\n'
    written = pyrs_yaml.to_ini(yaml_text)
    assert written == "[zeta]\nz = 1\na = 2\n[alpha]\nm = 3\n"
    assert list(pyrs_yaml.load_ini(written)) == ["zeta", "alpha"]


def test_to_ini_reports_write_refusals_as_serialize_errors() -> None:
    # A sequence root is not a mapping of sections (E-INI-001).
    with pytest.raises(pyrs_yaml.YamlSerializeError) as caught:
        pyrs_yaml.to_ini("- 1\n- 2\n")
    assert "E-INI-001" in str(caught.value)

    # A sequence body is not a mapping/null section (E-INI-001).
    with pytest.raises(pyrs_yaml.YamlSerializeError) as caught:
        pyrs_yaml.to_ini("s: [a, b]\n")
    assert "E-INI-001" in str(caught.value)

    # A key holding `=` cannot be spelled: the reader splits there (E-INI-002).
    with pytest.raises(pyrs_yaml.YamlSerializeError) as caught:
        pyrs_yaml.to_ini('s:\n  "a=b": "1"\n')
    assert "E-INI-002" in str(caught.value)

    # A value with a line break would need a continuation (A3, out of domain).
    with pytest.raises(pyrs_yaml.YamlSerializeError) as caught:
        pyrs_yaml.to_ini('s:\n  a: "one\\ntwo"\n')
    assert "E-INI-003" in str(caught.value)

    # A section name with edge whitespace cannot round-trip (E-INI-004).
    with pytest.raises(pyrs_yaml.YamlSerializeError) as caught:
        pyrs_yaml.to_ini('" s":\n  a: "1"\n')
    assert "E-INI-004" in str(caught.value)


def test_to_ini_does_not_write_a_bom_or_crlf() -> None:
    written = pyrs_yaml.to_ini('s:\n  a: "1"\n')
    assert not written.startswith("\ufeff")
    assert "\r" not in written
    assert written.endswith("\n")
