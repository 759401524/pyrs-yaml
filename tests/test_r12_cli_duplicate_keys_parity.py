"""R12 parity gate: Rust `pyq from-json --duplicate-keys` vs the Python loaders.

The equivalence baseline is the Python **API** (`load_json`, `load_jsonc`,
`load_json5`), not the Python CLI: `pyrs-yaml from-json*` has no policy flag.
For each accepted case this compares `json.loads(pyq ... --json stdout)` with
the API's return value; for refusals it compares the accept/refuse boolean
(CLI exit status vs `YamlDuplicateKeyError`). Both sides get the exact same
input text and the exact same policy spelling.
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


def _cli_value(flags: tuple[str, ...], policy: str, text: str) -> subprocess.CompletedProcess[str]:
    """Run the CLI with one policy and read back its serialized result."""
    return subprocess.run(
        [str(PYQ), "from-json", *flags, "--duplicate-keys", policy, "--json", "-"],
        input=text,
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
    )


def _api_result(loader: Callable[..., Any], text: str, policy: str) -> tuple[bool, Any]:
    """Return `(refused, value)` for the Python API under one policy."""
    try:
        return False, loader(text, duplicate_keys=policy)
    except YamlDuplicateKeyError:
        return True, None


def _assert_parity(flags: tuple[str, ...], loader: Callable[..., Any], text: str, policy: str) -> None:
    """Both entrances accept/refuse together, and agree on the accepted value."""
    proc = _cli_value(flags, policy, text)
    refused, expected = _api_result(loader, text, policy)
    if refused:
        assert proc.returncode != 0, f"{policy} {text}: CLI accepted a refused document"
        assert proc.stdout.strip() == "", f"{policy} {text}: refusal emitted stdout"
        assert "duplicate key" in proc.stderr, proc.stderr
    else:
        assert proc.returncode == 0, f"{policy} {text}: {proc.stderr}"
        actual = json.loads(proc.stdout)
        assert actual == expected, f"{policy} {text}: CLI {actual!r} vs API {expected!r}"


DIALECT_CASES: tuple[tuple[str, tuple[str, ...], Callable[..., Any], str], ...] = (
    ("strict", (), pyrs_yaml.load_json, r'{"a":1,"a":2}'),
    ("jsonc", ("--jsonc",), pyrs_yaml.load_jsonc, r'{"a":1, /*c*/ "a":2}'),
    ("json5", ("--json5",), pyrs_yaml.load_json5, r"{a:1, '\x61':2,}"),
)


@pytest.mark.parametrize("dialect", [case[0] for case in DIALECT_CASES])
@pytest.mark.parametrize("policy", POLICIES)
def test_four_policies_match_python_api_in_every_dialect(dialect: str, policy: str) -> None:
    """The 4 x 3 matrix: values agree and only `error` refuses a repeat."""
    _, flags, loader, text = next(case for case in DIALECT_CASES if case[0] == dialect)
    _assert_parity(flags, loader, text, policy)
    _, expected = _api_result(loader, text, policy)
    # The matrix documents all contain a repeated name: refusal is exactly
    # the `error` policy on both sides, not a CLI-only quirk.
    assert (expected is None) == (policy == "error")


@pytest.mark.parametrize("dialect", [case[0] for case in DIALECT_CASES])
def test_error_policy_accepts_a_clean_document_like_the_api(dialect: str) -> None:
    _, flags, loader, _ = next(case for case in DIALECT_CASES if case[0] == dialect)
    text = {
        "strict": r'{"a":1,"b":2}',
        "jsonc": r'{"a":1, /*c*/ "b":2}',
        "json5": "{a:1, b:'x',}",
    }[dialect]
    _assert_parity(flags, loader, text, "error")


@pytest.mark.parametrize(
    ("flags", "loader", "text"),
    [
        ((), pyrs_yaml.load_json, r'{"outer":{"k":1,"k":2}}'),
        ((), pyrs_yaml.load_json, r'{"a":1,"\u0061":2}'),
        ((), pyrs_yaml.load_json, r'{"a":1,"b":2,"a":3}'),
        ((), pyrs_yaml.load_json, r'{"a":{"k":1},"b":{"k":2}}'),
        (("--jsonc",), pyrs_yaml.load_jsonc, r'{"a":/*x*/1,"a":2}'),
        (("--json5",), pyrs_yaml.load_json5, "{a:1, '\\x61':2,}"),
    ],
)
def test_nested_escaped_and_position_cases_match_the_api(
    flags: tuple[str, ...], loader: Callable[..., Any], text: str
) -> None:
    """Diagnostics-bearing shapes still produce identical values and refusals."""
    for policy in POLICIES:
        _assert_parity(flags, loader, text, policy)
