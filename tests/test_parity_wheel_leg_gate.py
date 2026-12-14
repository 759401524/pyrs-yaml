"""Wheel-leg counter-evidence for the three CLI parity modules.

A `run-on-arch` wheel leg has no cargo and no `target/debug/pyq`. Importing the
parity modules there used to build the CLI unconditionally, so collection died
with `FileNotFoundError: cargo` before a single test could be reported. Each
module now skips at import time in that shape; this file proves both halves of
the contract on every host, independently of whether this host has cargo.

No parity assertion, threshold or sample is touched here: these tests only
replay the module's binary-lookup preface in a temporary empty checkout.
"""

from __future__ import annotations

import pathlib
import runpy
import shutil

import pytest

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
PARITY_FILES = (
    "test_json_engine_parity.py",
    "test_r12_cli_duplicate_keys_parity.py",
    "test_r14_convert_duplicate_keys_parity.py",
)


def empty_leg_copy(tmp_path: pathlib.Path, name: str) -> pathlib.Path:
    """Copy one parity module into an empty wheel-leg checkout with no built CLI."""
    root = tmp_path / "leg"
    (root / "target" / "debug").mkdir(parents=True, exist_ok=True)
    destination = root / "tests" / name
    destination.parent.mkdir(parents=True, exist_ok=True)
    source = REPO_ROOT / "tests" / name
    destination.write_text(source.read_text(encoding="utf-8"), encoding="utf-8")
    return destination


def without_cargo(monkeypatch: pytest.MonkeyPatch) -> None:
    """Make `shutil.which('cargo')` report the arch container, leaving other probes alone."""
    real_which = shutil.which

    def fake_which(command: str, *args: object, **kwargs: object) -> str | None:
        if command == "cargo":
            return None
        return real_which(command, *args, **kwargs)  # type: ignore[arg-type]

    monkeypatch.setattr(shutil, "which", fake_which)


@pytest.mark.parametrize("name", PARITY_FILES)
def test_parity_module_skips_without_cargo(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch, name: str) -> None:
    copied = empty_leg_copy(tmp_path, name)
    monkeypatch.delenv("PYQ_BIN", raising=False)
    without_cargo(monkeypatch)
    with pytest.raises(pytest.skip.Exception, match="cargo is unavailable in this wheel leg"):
        runpy.run_path(str(copied), run_name="_parity_wheel_leg")


@pytest.mark.parametrize("name", PARITY_FILES)
def test_explicit_binary_still_wins_without_cargo(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch, name: str
) -> None:
    copied = empty_leg_copy(tmp_path, name)
    binary = tmp_path / "pyq-from-export"
    binary.write_text("stub binary for the override path\n", encoding="utf-8")
    monkeypatch.setenv("PYQ_BIN", str(binary))
    without_cargo(monkeypatch)
    namespace = runpy.run_path(str(copied), run_name="_parity_wheel_leg")
    assert namespace["PYQ"] == binary
