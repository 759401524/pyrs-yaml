"""R14 parity gate: `pyq --input jsonc|json5 --duplicate-keys` vs R12 and the API.

The equivalence baseline is the Python **API** (`load_jsonc` / `load_json5`),
not the Python CLI command. Each case sends the exact same text down three
entrances with the exact same policy spelling:

    (a) pyq to-json|get --input <dialect> --duplicate-keys <policy>
    (b) pyq from-json --<dialect> --duplicate-keys <policy>   (R12 path)
    (c) pyrs_yaml.load_<dialect>(text, duplicate_keys=<policy>)

Accepted cases compare `json.loads(stdout)` with the API's return value;
refusals compare the accept/refuse boolean (CLI exit status vs the API's
`YamlDuplicateKeyError`). The policy literals are deliberately snake_case:
kebab-case aliases are not accepted by any of the three entrances.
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
from pyrs_yaml import YamlDuplicateKeyError

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
POLICIES = ("as_is", "error", "last_wins", "first_wins")
SHAPES = ("dup", "clean", "nested", "escaped", "position")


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


def _cli(argv: list[str], text: str) -> subprocess.CompletedProcess[str]:
    """Run one CLI entrance with a stdin document."""
    return subprocess.run(
        [str(PYQ), *argv, "-"],
        input=text,
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
    )


def _cli_result(argv_prefix: list[str], policy: str, text: str) -> tuple[bool, Any, subprocess.CompletedProcess[str]]:
    """Return `(refused, decoded value, process)` for one CLI entrance."""
    proc = _cli([*argv_prefix, "--duplicate-keys", policy], text)
    if proc.returncode == 1 and proc.stdout.strip() == "":
        assert "duplicate key" in proc.stderr, proc.stderr
        return True, None, proc
    assert proc.returncode == 0, f"{argv_prefix} {policy}: {proc.stderr}"
    return False, json.loads(proc.stdout), proc


def _api_result(loader: Callable[..., Any], text: str, policy: str) -> tuple[bool, Any]:
    """Return `(refused, value)` for the Python API under one policy."""
    try:
        return False, loader(text, duplicate_keys=policy)
    except YamlDuplicateKeyError:
        return True, None


# Each dialect owns its source spellings and its API counterpart. The JSON5
# text uses an escaped key (`\x61`) that normalizes to `a`, so duplicate
# detection is checked after decoding, not on raw bytes.
DIALECT_CASES: dict[str, dict[str, Any]] = {
    "jsonc": {
        "flags": ("--jsonc",),
        "loader": pyrs_yaml.load_jsonc,
        "dup": r'{"a":1, /*c*/ "a":2}',
        "clean": r'{"a":1, /*c*/ "b":2}',
        "nested": r'{"outer":{"k":1,"k":2}}',
        "escaped": r'{"a":1,"\u0061":2}',
        "position": r'{"a":1,"b":2,"a":3}',
    },
    "json5": {
        "flags": ("--json5",),
        "loader": pyrs_yaml.load_json5,
        "dup": "{a:1, '\\x61':2,}",
        "clean": "{a:1, b:'x',}",
        "nested": "{outer:{k:1,'k':2,},}",
        "escaped": "{a:1, '\\x61':2,}",
        "position": "{a:1, b:2, 'a':3,}",
    },
}


def _input_argv(dialect: str) -> list[str]:
    """(a) the new InputOpts path, on both representative commands."""
    return ["to-json", "--input", dialect, "--indent", "0"]


def _get_argv(dialect: str) -> list[str]:
    return ["get", "$", "--input", dialect, "--json"]


def _from_json_argv(dialect: str) -> list[str]:
    """(b) the R12 path this feature must match."""
    return ["from-json", *DIALECT_CASES[dialect]["flags"], "--json"]


@pytest.mark.parametrize("dialect", sorted(DIALECT_CASES))
@pytest.mark.parametrize("shape", SHAPES)
@pytest.mark.parametrize("policy", POLICIES)
def test_three_way_equivalence(dialect: str, shape: str, policy: str) -> None:
    """All three entrances accept/refuse together and agree on the value."""
    case = DIALECT_CASES[dialect]
    text: str = case[shape]
    loader: Callable[..., Any] = case["loader"]

    cli_refused, cli_value, _ = _cli_result(_input_argv(dialect), policy, text)
    get_refused, get_value, _ = _cli_result(_get_argv(dialect), policy, text)
    r12_refused, r12_value, _ = _cli_result(_from_json_argv(dialect), policy, text)
    api_refused, api_value = _api_result(loader, text, policy)

    # The Python API is the baseline; both CLI paths must mirror its decision.
    assert cli_refused == api_refused, f"{dialect}/{shape}/{policy}: CLI refused {cli_refused}, API {api_refused}"
    assert r12_refused == api_refused, f"{dialect}/{shape}/{policy}: from-json refused {r12_refused}, API {api_refused}"
    assert get_refused == api_refused, f"{dialect}/{shape}/{policy}: get refused {get_refused}, API {api_refused}"
    if api_refused:
        return
    assert cli_value == api_value, f"{dialect}/{shape}/{policy}: CLI {cli_value!r} vs API {api_value!r}"
    assert r12_value == api_value, f"{dialect}/{shape}/{policy}: from-json {r12_value!r} vs API {api_value!r}"
    assert get_value == api_value, f"{dialect}/{shape}/{policy}: get {get_value!r} vs API {api_value!r}"


@pytest.mark.parametrize("dialect", sorted(DIALECT_CASES))
@pytest.mark.parametrize("policy", POLICIES)
def test_only_error_refuses_a_duplicate_and_clean_documents_always_pass(dialect: str, policy: str) -> None:
    """The refusal behaviour is exactly the API's, not a CLI-only quirk."""
    case = DIALECT_CASES[dialect]
    _, expected = _api_result(case["loader"], case["dup"], policy)
    assert (expected is None) == (policy == "error")
    clean_refused, _ = _api_result(case["loader"], case["clean"], policy)
    assert clean_refused is False
    cli_refused, _, _ = _cli_result(_input_argv(dialect), policy, case["clean"])
    assert cli_refused is False


@pytest.mark.parametrize("dialect", sorted(DIALECT_CASES))
@pytest.mark.parametrize("command", ("input", "get", "from-json"))
def test_error_diagnostic_contract_on_both_cli_paths(dialect: str, command: str) -> None:
    """AC6: exit 1, empty stdout, stderr with key/path/position on refusals."""
    text = DIALECT_CASES[dialect]["dup"]
    argv = {
        "input": _input_argv(dialect),
        "get": _get_argv(dialect),
        "from-json": _from_json_argv(dialect),
    }[command]
    refused, _, proc = _cli_result(argv, "error", text)
    assert refused is True
    assert proc.stdout.strip() == ""
    assert proc.stderr.startswith("pyq: JSON parse error: duplicate key: a at $.a ")
    assert "(line " in proc.stderr and "0-indexed" in proc.stderr


@pytest.mark.parametrize("dialect", sorted(DIALECT_CASES))
@pytest.mark.parametrize("policy", ("as_is", "last_wins"))
def test_default_is_byte_identical_to_the_two_last_wins_spellings(dialect: str, policy: str) -> None:
    """AC2/AC5: omitting the flag is the same output as either spelling."""
    text = DIALECT_CASES[dialect]["dup"]
    plain = _cli(_input_argv(dialect), text)
    explicit = _cli([*_input_argv(dialect), "--duplicate-keys", policy], text)
    assert (plain.returncode, plain.stdout, plain.stderr) == (
        explicit.returncode,
        explicit.stdout,
        explicit.stderr,
    )
