"""Minimal property tier for the INI spoke.

The committed corpus compares fixed bytes and `tests/test_ini_spec_table.py` replays eight agreed
rules and five explicitly pinned divergences, but neither asks whether an arbitrary INI text inside
the region where the two readers agree still agrees with them and survives the YAML hub. This file
supplies that missing invariant: any generated text must parse to the same tree under `load_ini`
and under an implementation this repository does not own (`iniconfig` 2.1.x), and that tree must be
a fixed point of `safe_dump` / `safe_load`.

The generator is deliberately narrower than "any legal INI". It draws sections and keys from an
identifier grammar and values from a letter-led atom, and covers A1 (`=` and `:`), A2 (case-kept
keys), A3 (one indented continuation), A4 (`:` inside a value) and A6 (empty value). It leaves out
A5 (whole-line comments, whose tokenize behaviour next to a continuation is not pinned here) and
A7/A8 (version-bound trailing `#` / `;` text: upgrading iniconfig must re-derive the spec table,
not silently flip a property). A continuation line is only generated with a non-empty first line:
A3's agreed sample has one and A6's sample has no continuation, while their cross product is not an
agreed rule and the two readers disagree on it (`'two'` versus `'\\ntwo'`). B1-B5 are excluded by
construction - `filter`, `unique_by` and the three template line shapes - not by an after-the-fact
assert. The CLI `ini_to_node` mirror is outside this round's dual-read claim, as in the spec table.
"""

from __future__ import annotations

import re

import iniconfig
import pytest
from hypothesis import HealthCheck, given, settings
from hypothesis import strategies as st

import pyrs_yaml

pytestmark = pytest.mark.slow

MAX = dict(max_examples=100, deadline=None, suppress_health_check=[HealthCheck.too_slow])

# Letter-led so a generated value cannot spell a YAML core-schema number or boolean; no `#`/`;`,
# no CR/LF, no leading whitespace. Spaces and `:` stay in for A3 and A4.
atom = st.from_regex(r"[A-Za-z][A-Za-z0-9 _.:/-]{0,9}", fullmatch=True)
section_name = st.from_regex(r"[A-Za-z][A-Za-z0-9_-]{0,9}", fullmatch=True).filter(
    lambda name: name.lower() != "default"  # B1: excluded while generating, not asserted afterwards
)
key = st.from_regex(r"[A-Za-z][A-Za-z0-9_-]{0,9}", fullmatch=True)
sep = st.sampled_from(("=", ":"))


def _pair():
    """Draw ``(key, value, separator, continuation)``, never an empty value with a continuation.

    A continuation requires a non-empty first line: that is the shape A3 pins, and the empty-first
    line variant is outside the agreed subset because iniconfig 2.1.0 reads it as ``'two'`` where
    load_ini reads it as ``'\\ntwo'``. The branch is chosen in the strategy, not repaired in a test.
    """
    return (st.none() | atom).flatmap(
        lambda continuation: st.tuples(
            key,
            atom if continuation is not None else (st.none() | atom),
            sep,
            st.just(continuation),
        )
    )


def _section(name: str, pairs: list) -> str:
    """Render one section from the three allowed line templates."""
    lines = [f"[{name}]"]
    for k, value, separator, continuation in pairs:
        lines.append(f"{k}{separator}{'' if value is None else value}")
        if continuation is not None:
            lines.append(f"  {continuation}")  # A3
    return "\n".join(lines) + "\n"


ini_text = st.lists(
    st.tuples(
        section_name,
        st.lists(_pair(), min_size=1, max_size=4, unique_by=lambda pair: pair[0]),  # B3
    ),
    min_size=1,
    max_size=3,
    unique_by=lambda pair: pair[0],  # B2
).map(lambda sections: "\n".join(_section(*section) for section in sections))  # B4, B5


def _reference_tree(text: str) -> dict:
    """The outside reader's tree, called exactly as the spec table calls it."""
    return {name: dict(section) for name, section in iniconfig.IniConfig("case.ini", data=text).sections.items()}


@settings(**MAX)
@given(ini_text)
def test_both_ini_readers_agree(text: str) -> None:
    """I1: whatever the generator accepts, both independent readers must parse identically."""
    assert pyrs_yaml.load_ini(text) == _reference_tree(text)


@settings(**MAX)
@given(ini_text)
def test_ini_tree_survives_yaml_hub(text: str) -> None:
    """I2: the tree is pure strings, so it must be a fixed point of the hub."""
    tree = pyrs_yaml.load_ini(text)
    assert pyrs_yaml.safe_load(pyrs_yaml.safe_dump(tree)) == tree


@settings(**MAX)
@given(ini_text)
def test_generator_stays_inside_the_agreed_subset(text: str) -> None:
    """Meta-test (OQ5): the generator, not the implementation, owns the A/B boundary.

    Every line must be one of the three templates the generator is allowed to emit, no section may
    be named DEFAULT, and names must be unique within a section. A leak that reaches this test is a
    generator bug and the message points there; the first invariant would also catch the same leak
    as a disagreement between the readers, but here it is named for the thing that needs fixing.
    """
    sections: dict[str, set[str]] = {}
    current = ""
    for line in text.splitlines():
        if not line:
            continue  # blank separator between two sections
        if line.startswith("["):
            name = line[1:-1]
            assert name.lower() != "default", f"generator leaked B1 (DEFAULT): {text!r}"  # B1
            assert name not in sections, f"generator leaked B2 (duplicate section): {text!r}"  # B2
            sections[name] = set()
            current = name
        elif line.startswith("  "):
            assert current, f"generator leaked B5 (continuation before a section): {text!r}"
            assert re.fullmatch(r"[A-Za-z][A-Za-z0-9 _.:/-]{0,9}", line[2:]), (
                f"generator leaked a non-atom continuation: {text!r}"
            )
        else:
            assert current, f"generator leaked B5 (no section header): {text!r}"
            match = re.fullmatch(r"([A-Za-z][A-Za-z0-9_-]{0,9})(=|:)([A-Za-z][A-Za-z0-9 _.:/-]{0,9})?", line)
            assert match is not None, f"generator leaked B4 (bare line): {text!r}"
            assert match.group(1) not in sections[current], f"generator leaked B3 (duplicate key): {text!r}"
            sections[current].add(match.group(1))
    assert 1 <= len(sections) <= 3, f"generator emitted the wrong number of sections: {text!r}"
    assert all(1 <= len(keys) <= 4 for keys in sections.values()), f"generator emitted wrong keys: {text!r}"
