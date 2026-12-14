"""Unified JSON engine parity: `pyq --input json|jsonc` vs the Python API.

The equivalence baseline is the Python **API** (`pyrs_yaml.load_json`),
following the R14 decision. One text, one policy, three entrances:

    (a) pyq to-json --input json|jsonc --duplicate-keys <policy>
    (b) pyq from-json [--jsonc] --duplicate-keys <policy>   (the R12 path)
    (c) pyrs_yaml.load_json / load_jsonc(text, duplicate_keys=<policy>)

Accepted cases compare `json.loads(stdout)` with the API's return value;
refusals compare the accept/refuse decision and the CLI's JSON-style
diagnostic. This file is **new**: no R12/R14 gate assertion, threshold or
sample is touched by the unified-engine change.

N6 (known difference, deliberately excluded): `load_json` has a fast path
that falls back to the AST for very large integers, where it returns a
Python `str`; the native CLI keeps the source spelling as a bare number.
Big integers beyond that boundary are therefore not parity samples here.
Likewise a 39-digit double is rounded to a Python `float` by the API while
the CLI preserves the spelling verbatim. Neither side is altered to hide
the difference; the CLI family's verbatim contract is pinned by the Rust
integration test `json_input_preserves_number_spellings_across_the_family`.
"""

from __future__ import annotations

import json
import os
import pathlib
import shutil
import subprocess
from typing import Any, Callable

import pytest

import pyrs_yaml
from pyrs_yaml import YamlDuplicateKeyError, YamlParseError

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
POLICIES = ("as_is", "error", "last_wins", "first_wins")


def _pyq_binary() -> pathlib.Path:
    """Locate the built CLI, building it once when a fresh checkout has none."""
    override = os.environ.get("PYQ_BIN")
    if override:
        binary = pathlib.Path(override)
        assert binary.is_file(), f"PYQ_BIN does not exist: {binary}"
        return binary
    exe = "pyq.exe" if os.name == "nt" else "pyq"
    binary: pathlib.Path = REPO_ROOT / "target" / "debug" / exe
    if not binary.is_file():
        if shutil.which("cargo") is None:
            pytest.skip(
                "cargo is unavailable in this wheel leg; CLI parity needs the built pyq binary",
                allow_module_level=True,
            )
        subprocess.run(
            ["cargo", "build", "-p", "pyrs-yaml-cli", "--quiet"],
            cwd=REPO_ROOT,
            check=True,
        )
    assert binary.is_file(), f"cargo build did not produce {binary}"
    return binary


PYQ = _pyq_binary()


def _cli(argv_prefix: list[str], policy: str, text: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [str(PYQ), *argv_prefix, "--duplicate-keys", policy, "-"],
        input=text,
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
    )


def _cli_result(argv_prefix: list[str], policy: str, text: str) -> tuple[bool, Any, subprocess.CompletedProcess[str]]:
    """Return `(refused, json.loads(stdout), process)` for one CLI entrance."""
    proc = _cli(argv_prefix, policy, text)
    if proc.returncode == 1 and proc.stdout.strip() == "":
        assert "JSON parse error" in proc.stderr, proc.stderr
        return True, None, proc
    assert proc.returncode == 0, f"{argv_prefix} {policy}: {proc.stderr}"
    return False, json.loads(proc.stdout), proc


def _api_result(loader: Callable[..., Any], text: str, policy: str) -> tuple[bool, Any]:
    """Return `(refused, value)` for the Python API under one policy."""
    try:
        return False, loader(text, duplicate_keys=policy)
    except YamlDuplicateKeyError:
        return True, None


# Only strict-JSON samples: they are legal under both --input json and
# --input jsonc, so a difference can only come from the engine, not the
# dialect grammar. Big integers / long doubles are excluded (see N6 above).
CASES: dict[str, dict[str, Any]] = {
    "json": {
        "input": ["to-json", "--input", "json", "--indent", "0"],
        "from": ["from-json", "--json"],
        "loader": pyrs_yaml.load_json,
        "texts": (
            r'{"a":1,"a":2}',
            r'{"a":1,"b":2,"a":3}',
            r'{"outer":{"k":1,"k":2}}',
            r'{"a":1,"\u0061":2}',
            r'{"v":1e3,"w":1.0,"z":-0}',
        ),
    },
    "jsonc": {
        "input": ["to-json", "--input", "jsonc", "--indent", "0"],
        "from": ["from-json", "--jsonc", "--json"],
        "loader": pyrs_yaml.load_jsonc,
        "texts": (
            r'{"a":1, /*c*/ "a":2}',
            r'{"a":1,"b":2,"a":3}',
            r'{"outer":{"k":1,"k":2}}',
            r'{"a":1,"\u0061":2}',
            r'{"v":1e3,"w":1.0,"z":-0}',
        ),
    },
}


@pytest.mark.parametrize("dialect", sorted(CASES))
@pytest.mark.parametrize("policy", POLICIES)
@pytest.mark.parametrize("text_index", range(5))
def test_three_way_equivalence(dialect: str, policy: str, text_index: int) -> None:
    """CLI --input, CLI from-json and the Python API agree on every sample."""
    case = CASES[dialect]
    text: str = case["texts"][text_index]
    input_refused, input_value, _ = _cli_result(case["input"], policy, text)
    from_refused, from_value, _ = _cli_result(case["from"], policy, text)
    api_refused, api_value = _api_result(case["loader"], text, policy)

    assert input_refused == api_refused, f"{dialect}/{text_index}/{policy}: input refused"
    assert from_refused == api_refused, f"{dialect}/{text_index}/{policy}: from-json refused"
    if api_refused:
        return
    assert input_value == api_value, f"{dialect}/{text_index}/{policy}: input {input_value!r}"
    assert from_value == api_value, f"{dialect}/{text_index}/{policy}: from {from_value!r}"


@pytest.mark.parametrize("dialect", sorted(CASES))
def test_default_is_last_wins_and_matches_the_api(dialect: str) -> None:
    """Omitting the flag is byte-identical to explicit `as_is` and to the API."""
    case = CASES[dialect]
    text = case["texts"][0]
    bare = subprocess.run(
        [str(PYQ), *case["input"], "-"],
        input=text,
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
    )
    explicit = _cli(case["input"], "as_is", text)
    assert (bare.returncode, bare.stdout, bare.stderr) == (
        explicit.returncode,
        explicit.stdout,
        explicit.stderr,
    )
    _, api_value = _api_result(case["loader"], text, "as_is")
    assert json.loads(bare.stdout) == api_value


@pytest.mark.parametrize("dialect", sorted(CASES))
def test_error_policy_diagnostic_contract(dialect: str) -> None:
    """exit 1, empty stdout, and key/path/0-indexed position on stderr."""
    case = CASES[dialect]
    refused, _, proc = _cli_result(case["input"], "error", case["texts"][0])
    assert refused is True
    assert proc.stdout.strip() == ""
    assert proc.stderr.startswith("pyq: JSON parse error: duplicate key: a at $.a ")
    assert "(line " in proc.stderr and "0-indexed" in proc.stderr


@pytest.mark.parametrize("dialect", sorted(CASES))
@pytest.mark.parametrize(
    "text",
    (
        r'{"v":0x1F}',
        r'{"v":010}',
        r'{"v":.5}',
        r'{"a":1,}',
        "{a:1}",
    ),
)
def test_non_json_syntax_is_refused_by_cli_and_api(dialect: str, text: str) -> None:
    """N5: the old YAML-loophole acceptance is gone on every JSON path."""
    case = CASES[dialect]
    proc = subprocess.run(
        [str(PYQ), *case["input"], "-"],
        input=text,
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
    )
    assert proc.returncode == 1, f"{dialect}/{text}: {proc.stdout}"
    assert proc.stdout == ""
    assert proc.stderr.startswith("pyq: JSON parse error: "), proc.stderr
    with pytest.raises(YamlParseError):
        case["loader"](text)
