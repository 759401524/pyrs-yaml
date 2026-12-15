"""INI rules, clause by clause, against an implementation this repository does not own.

INI has no official grammar and no official conformance corpus: there is no RFC whose
clauses could be replayed here, and a corpus committed to `Reference/` would only record
what this repository already believes. The authority for this table is `iniconfig` 2.1.x,
an independent PyPI package whose tokenizer neither imports `configparser` nor any module
of this repository. Calling it is a second opinion, not a self-certificate.

`load_ini` is this repository's `configparser` wrapper, and the CLI's `ini_to_node` is a
mirror of that wrapper's output, so neither can serve as the outside reader: three checks
that share one rule set cannot disagree with it. The CLI mirror is explicitly outside
this round's dual-read claim - this table judges the Python `load_ini` surface only.

Every row is evaluated against three sources: the external reader, this engine, and the
`expected` / boundary value written into the table. An agreed rule asserts that all three
say the same thing; a divergence never gets smoothed into an agreement - each of the five
boundaries pins both readers' concrete results, including exception types and full
messages, so a future "fix" that makes one reader silently adopt the other's behaviour
turns this table red instead of quietly passing.

The reader is called as `iniconfig.IniConfig(path, data=text)`; 2.1.x has no classmethod
parse entry point, and 2.3.x strips inline trailing comments that 2.1.x keeps. The two
inline-comment rows are therefore version-bound agreements: this table pins `<2.2`, and
upgrading iniconfig requires re-deriving the whole rule table rather than letting those
rows flip silently.

The module imports the outside reader outright and runs every comparison on every leg.
A rule table that skips itself on the leg where the reader is least available measures
nothing there, and that is exactly the leg this table exists to judge.
"""

from __future__ import annotations

import configparser
from typing import NamedTuple

import iniconfig
import pytest
from iniconfig import ParseError

from pyrs_yaml import load_ini


class Rule(NamedTuple):
    """One rule both readers agree on, in 2.1.x, with the value both must produce."""

    rule: str
    text: str
    expected: dict[str, dict[str, str]]


#: Eight agreements measured against iniconfig 2.1.0 and `load_ini`. A1-A6 are stable
#: configparser/tokenizer overlaps; A7-A8 are version-bound and must be re-derived on a bump.
AGREED_RULES: tuple[Rule, ...] = (
    Rule("basic", "[s]\na=1\nb:2\n", {"s": {"a": "1", "b": "2"}}),
    Rule("case", "[s]\nKey=1\nkey=2\n", {"s": {"Key": "1", "key": "2"}}),
    Rule("multiline", "[s]\na=one\n  two\n", {"s": {"a": "one\ntwo"}}),
    Rule("value_colon", "[s]\nurl=http://x:80\n", {"s": {"url": "http://x:80"}}),
    Rule("hash_cmt", "[s]\n# note\na=1\n", {"s": {"a": "1"}}),
    Rule("empty_val", "[s]\na=\n", {"s": {"a": ""}}),
    Rule("inline_cmt", "[s]\na=1 # tail\n", {"s": {"a": "1 # tail"}}),
    Rule("semicolon", "[s]\na=1 ; tail\n", {"s": {"a": "1 ; tail"}}),
)


class Boundary(NamedTuple):
    """A refusal shape where the two readers must stay different.

    Both messages are asserted verbatim: a broad `Exception` check would let either
    reader grow a new, laxer rule without this table noticing.
    """

    rule: str
    text: str
    reference_exc: type[Exception]
    reference_msg: str
    engine_exc: type[Exception]
    engine_msg: str
    engine_cause: type[Exception]


#: B2-B5: four refusals with different types and messages on each side. `load_ini` wraps
#: a configparser failure in `ValueError`, so the configparser type is asserted on
#: `__cause__`, while the outer type and the whole message are pinned on the exception
#: the public API actually raises.
BOUNDARIES: tuple[Boundary, ...] = (
    Boundary(
        "dup_section",
        "[s]\na=1\n[s]\nb=2\n",
        ParseError,
        "case.ini:3: duplicate section 's'",
        ValueError,
        "INI parse error: While reading from '<string>' [line  3]: section 's' already exists",
        configparser.DuplicateSectionError,
    ),
    Boundary(
        "dup_key",
        "[s]\na=1\na=2\n",
        ParseError,
        "case.ini:3: duplicate name 'a'",
        ValueError,
        "INI parse error: While reading from '<string>' [line  3]: option 'a' in section 's' already exists",
        configparser.DuplicateOptionError,
    ),
    Boundary(
        "keyless",
        "[s]\nonlytext\n",
        ParseError,
        "case.ini:2: unexpected line: 'onlytext'",
        ValueError,
        "INI parse error: Source contains parsing errors: '<string>'\n\t[line  2]: 'onlytext\\n'",
        configparser.ParsingError,
    ),
    Boundary(
        "no_section",
        "a=1\n[s]\n",
        ParseError,
        "case.ini:1: no section header defined",
        ValueError,
        "INI parse error: File contains no section headers.\nfile: '<string>', line: 1\n'a=1\\n'",
        configparser.MissingSectionHeaderError,
    ),
)

#: B1 is an accepted text rather than a refusal: the two readers return different trees.
DEFAULT_TEXT = "[DEFAULT]\na=1\n[s]\nb=2\n"
DEFAULT_REFERENCE = {"DEFAULT": {"a": "1"}, "s": {"b": "2"}}
DEFAULT_ENGINE = {"s": {"a": "1", "b": "2"}, "DEFAULT": {"a": "1"}}


@pytest.mark.parametrize("row", AGREED_RULES, ids=[row.rule for row in AGREED_RULES])
def test_agreed_rules(row: Rule) -> None:
    """Read 1 and read 2 must both equal read 3, the value the rule table declares."""
    reference = {
        name: dict(section) for name, section in iniconfig.IniConfig("case.ini", data=row.text).sections.items()
    }
    assert reference == row.expected
    assert load_ini(row.text) == row.expected


def test_boundary_default_inheritance() -> None:
    """B1: configparser inherits DEFAULT into a section; iniconfig treats it as a plain section."""
    reference = {
        name: dict(section) for name, section in iniconfig.IniConfig("case.ini", data=DEFAULT_TEXT).sections.items()
    }
    assert reference == DEFAULT_REFERENCE
    assert load_ini(DEFAULT_TEXT) == DEFAULT_ENGINE


@pytest.mark.parametrize("row", BOUNDARIES, ids=[row.rule for row in BOUNDARIES])
def test_boundary_refusals(row: Boundary) -> None:
    """B2-B5: both readers refuse, with their own concrete type and full message."""
    with pytest.raises(row.reference_exc) as reference:
        iniconfig.IniConfig("case.ini", data=row.text)
    assert str(reference.value) == row.reference_msg

    with pytest.raises(row.engine_exc) as engine:
        load_ini(row.text)
    assert str(engine.value) == row.engine_msg
    assert isinstance(engine.value.__cause__, row.engine_cause)
