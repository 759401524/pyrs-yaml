#!/usr/bin/env python3
"""Gate the verb surface the two CLIs share, measured from what each side registers.

`pyrs-yaml` (Python, cyclopts) and `pyq` (Rust, clap) grew side by side and drifted
silently: `docs/*/guides/pyq.md` documented a `pyq validate --schema` flag pyq has
never had (JSON Schema validation exists only in the Python CLI), and the Scope table
credited the Python CLI with `append`/`insert`, which only pyq implements. Nothing
compared the two verb surfaces, so the drift shipped while every documentation gate
stayed green. This gate measures both surfaces from their sources of truth - never
from a list copied into the comparison logic - against three deliberately declared
sets:

  SHARED       verbs both CLIs must register. A verb missing on either side is a
               finding: implement it on the absent side, or move it out of SHARED on
               purpose.
  PYTHON_ONLY  verbs deliberately absent from pyq. Declaring one is a claim about both
               surfaces, so it is checked in both directions: the verb must be
               registered on the Python side, absent from pyq, and not sitting in
               RUST_ONLY.
  RUST_ONLY    verbs deliberately absent from the Python CLI, checked the same way.

Derivation sources, and what happens when a source cannot be read:

- Python, static: `python/pyrs_yaml/cli/app.py` is parsed for `@app.command(name="...")`
  decorators and for bare `@app.command` decorators, which cyclopts names after the
  following function (underscores become hyphens). This is the measurement the prek
  hook can always take, because it is stdlib only - CI's hooks job installs no project
  package (the same reason `check_doc_smoke.py` is deliberately not a hook).
- Python, live: when cyclopts and `pyrs_yaml.cli` import (the dev venv, `uv run`), the
  verbs are also read off the cyclopts `App._commands` table exactly the way
  `tests/test_cli_binding_parity.py` reads them. When both Python measurements are
  available and disagree, the decorator source and what cyclopts actually registers
  have drifted apart: exit 1. The cross-check runs only on the default root, because
  a synthetic `--root` tree is not the tree the installed package was built from.
- Rust: `crates/pyrs-yaml-cli/src/lib.rs` is parsed for the variants of its
  `pub enum Command`, kebab-cased the way clap derives subcommand names. The enum is
  the anchor, not the `DIALECT_HELP` prose: the help string is documentation a future
  edit could leave stale, while clap turns the variants into the real subcommands. The
  gate never builds the crate and never runs the binary - a prek hook must stay light.
- A side that cannot be measured at all (file missing, no enum, no registrations, an
  enum that never closes) is a refusal, not a smaller comparison: exit 2, which never
  reads as a pass. One measurable side alone still refuses, because a comparison
  against half the surfaces would be a guess wearing a green coat.

Exit code 0 = the surfaces match the registration; 1 = a finding, listed on stderr;
2 = the gate could not measure.

Usage:
    python scripts/check_cli_parity.py            # this repository
    python scripts/check_cli_parity.py --root R   # another tree (synthetic trees in tests)
"""

from __future__ import annotations

import argparse
import importlib
import importlib.util
import pathlib
import re
import sys

REPO = pathlib.Path(__file__).resolve().parent.parent

APP_PY = "python/pyrs_yaml/cli/app.py"
LIB_RS = "crates/pyrs-yaml-cli/src/lib.rs"

SHARED = frozenset(
    {
        "fmt",
        "get",
        "set",
        "delete",
        "rename",
        "sort-keys",
        "move",
        "frontmatter",
        "validate",
        "to-json",
        "from-json",
        "to-toml",
        "from-toml",
    }
)
PYTHON_ONLY = frozenset({"to-jsonc", "from-jsonc", "to-json5", "from-json5", "compliance"})
RUST_ONLY = frozenset(
    {
        "append",
        "insert",
        "diff",
        "merge",
        "to-csv",
        "to-xml",
        "to-ini",
        "from-csv",
        "from-ini",
        "from-xml",
        "completion",
    }
)


class UnmeasurableErrorError(Exception):
    """A verb surface this reader cannot measure. Raised, never guessed at."""


_NAMED_COMMAND = re.compile(r'^@app\.command\(\s*name\s*=\s*"([^"]+)"', re.M)
_BARE_COMMAND = re.compile(r"@app\.command\s*\n+def\s+([a-z][a-z0-9_]*)\s*\(", re.M)
_COMMAND_ENUM = re.compile(r"pub\s+enum\s+Command\s*\{")
_ENUM_VARIANT = re.compile(r"^    ([A-Z][A-Za-z0-9]*)\s*(?:\{|,)?\s*$", re.M)
_CAMEL_HUMP = re.compile(r"(?<=[a-z0-9])([A-Z])")


def _kebab(name: str) -> str:
    """`SortKeys` -> `sort-keys`: the subcommand name clap derives from a variant."""
    return _CAMEL_HUMP.sub(r"-\1", name).lower()


def python_verbs_from_source(text: str) -> frozenset:
    """Derive the Python CLI verbs from app.py's registration decorators."""
    verbs = set(_NAMED_COMMAND.findall(text))
    verbs.update(name.replace("_", "-") for name in _BARE_COMMAND.findall(text))
    if not verbs:
        raise UnmeasurableErrorError("no @app.command registration found in app.py")
    return frozenset(verbs)


def python_verbs_from_app() -> frozenset:
    """Derive the Python CLI verbs from the live cyclopts App (needs the cli extra).

    Mirrors the fixture in `tests/test_cli_binding_parity.py`: `app` is both a submodule
    name and, once anything has imported the app object, a package attribute, so only an
    object carrying a command table is the App.
    """
    if importlib.util.find_spec("cyclopts") is None:
        raise UnmeasurableErrorError("cyclopts is not installed in this interpreter")
    try:
        mod = importlib.import_module("pyrs_yaml.cli")
        app = getattr(mod, "app", None)
        if not hasattr(app, "_commands"):
            app = getattr(importlib.import_module("pyrs_yaml.cli.app"), "app", None)
    except ImportError as exc:
        raise UnmeasurableErrorError(f"pyrs_yaml.cli is not importable: {exc}") from exc
    if app is None or not hasattr(app, "_commands"):
        raise UnmeasurableErrorError("pyrs_yaml.cli.app exposes no cyclopts App object")
    commands = getattr(app, "_commands", None)
    if not commands:
        raise UnmeasurableErrorError("cyclopts App._commands is empty")
    return frozenset(name for name in commands if not name.startswith("-"))


def rust_verbs_from_source(text: str) -> frozenset:
    """Derive the pyq verbs from the clap `Command` enum in lib.rs."""
    match = _COMMAND_ENUM.search(text)
    if match is None:
        raise UnmeasurableErrorError("no `pub enum Command` found in lib.rs")
    body = text[match.end() :]
    # Walk to the enum's closing brace: a variant body may hold braces of its own.
    depth = 1
    end = len(body)
    for index, char in enumerate(body):
        if char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                end = index
                break
    if depth != 0:
        raise UnmeasurableErrorError("`pub enum Command` never closes")
    verbs = {_kebab(name) for name in _ENUM_VARIANT.findall(body[:end])}
    if not verbs:
        raise UnmeasurableErrorError("no variants parsed from `pub enum Command`")
    return frozenset(verbs)


def measure(root: pathlib.Path, default_root: bool):
    """Measure both verb surfaces.

    Returns ``(python_verbs, rust_verbs, cross_findings)``. Raises `UnmeasurableErrorError` naming
    the side that could not be read. `cross_findings` carries the static-vs-live drift,
    which is a finding rather than a refusal: both measurements succeeded and disagree.
    """
    app_py = root / APP_PY
    if not app_py.is_file():
        raise UnmeasurableErrorError(f"missing {APP_PY}")
    py_verbs = python_verbs_from_source(app_py.read_text(encoding="utf-8"))

    cross_findings: list[str] = []
    if default_root:
        try:
            live_verbs = python_verbs_from_app()
        except UnmeasurableErrorError:
            # A bare interpreter (CI's hooks job installs no project package) measures
            # through the static parse alone; that path is exercised by every synthetic
            # run, so the gate is never unmeasured for lack of an extra.
            live_verbs = None
        if live_verbs is not None and live_verbs != py_verbs:
            cross_findings.append(
                "app.py decorators and the registered cyclopts App disagree: "
                f"static={sorted(py_verbs)} live={sorted(live_verbs)}"
            )

    lib_rs = root / LIB_RS
    if not lib_rs.is_file():
        raise UnmeasurableErrorError(f"missing {LIB_RS}")
    rust_verbs = rust_verbs_from_source(lib_rs.read_text(encoding="utf-8"))
    return py_verbs, rust_verbs, cross_findings


def findings_for(py_verbs: frozenset, rust_verbs: frozenset) -> list[str]:
    """Every way the measured surfaces violate the declared registration, as sentences."""
    findings: list[str] = []
    registered = SHARED | PYTHON_ONLY | RUST_ONLY
    for verb in sorted((py_verbs | rust_verbs) - registered):
        sides = []
        if verb in py_verbs:
            sides.append("Python CLI")
        if verb in rust_verbs:
            sides.append("pyq")
        findings.append(
            f"unregistered verb `{verb}` (seen on: {', '.join(sides)}): "
            "register it in PYTHON_ONLY or RUST_ONLY, or implement it on the other side"
        )
    for verb in sorted(SHARED - py_verbs):
        findings.append(
            f"shared verb `{verb}` missing from the Python CLI (pyq registers it): "
            "implement it there, or move it out of SHARED on purpose"
        )
    for verb in sorted(SHARED - rust_verbs):
        findings.append(
            f"shared verb `{verb}` missing from pyq (the Python CLI registers it): "
            "implement it there, or move it out of SHARED on purpose"
        )
    for verb in sorted(PYTHON_ONLY - py_verbs):
        findings.append(f"whitelist drift: `{verb}` is declared python-only but the Python CLI does not register it")
    for verb in sorted(RUST_ONLY - rust_verbs):
        findings.append(f"whitelist drift: `{verb}` is declared pyq-only but pyq does not define it")
    for verb in sorted(PYTHON_ONLY & rust_verbs):
        findings.append(f"`{verb}` is declared python-only but pyq implements it: move it to SHARED or RUST_ONLY")
    for verb in sorted(RUST_ONLY & py_verbs):
        findings.append(
            f"`{verb}` is declared pyq-only but the Python CLI registers it: move it to SHARED or PYTHON_ONLY"
        )
    return findings


def main(argv: list | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--root",
        default=None,
        help="repository root to measure (default: this repository; "
        "the live cyclopts cross-check runs only on the default root)",
    )
    args = parser.parse_args(argv)
    root = pathlib.Path(args.root).resolve() if args.root else REPO
    try:
        py_verbs, rust_verbs, cross_findings = measure(root, args.root is None)
    except UnmeasurableErrorError as exc:
        print(f"cannot measure: {exc}", file=sys.stderr)
        return 2

    findings = cross_findings + findings_for(py_verbs, rust_verbs)
    if findings:
        print("CLI verb parity findings:", file=sys.stderr)
        for finding in findings:
            print(f"  - {finding}", file=sys.stderr)
        return 1

    shared = len(SHARED & py_verbs & rust_verbs)
    print(
        f"OK: {shared} shared verbs aligned; "
        f"{len(py_verbs - rust_verbs)} python-only; "
        f"{len(rust_verbs - py_verbs)} pyq-only"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
