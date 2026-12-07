#!/usr/bin/env python3
"""Gate the four architecture pages' crate declaration against the workspace manifest.

The four `docs/<locale>/contributing/architecture.md` pages are a machine-readable claim in
prose: a `workspace-crates:` marker enumerates the crates the page describes. The claim went
unchecked while the workspace grew from two crates to ten, so every page still described a
two-crate tree and nothing but a human reading all four languages would notice. The format
markers in the READMEs are a different declaration family with a different gate
(`check_doc_freshness.py`); this one owns only the architecture declaration.

Two rules, both derived from the tree rather than from a list kept beside the prose:

  R1  Each locale's marker set equals the set of names derived from the root `Cargo.toml`'s
      `workspace.members`. There is no separate "four locales agree" rule: equality with one
      truth source makes agreement a consequence, and a rule that compared only the locales
      would pass when all four were stale in the same way. Missing and extra names are reported
      per locale.

  R2  Each name in a marker appears as a whole name in that page's body, with the marker line
      removed. This is
      the "marker edited, diagram not" case: R1 goes green the moment the declaration is
      updated while the ten-crate tree the reader sees is still the old two-crate one. Fenced
      code counts as body - a crate tree is usually drawn in a ```text fence - but a marker
      inside a fence is not a declaration, so a quoted example cannot satisfy R1.

The member names come from `scripts/check_rust_python_decoupling.py::workspace_members`, the same
reader the decoupling gate uses, loaded from this repository regardless of `--root`. There is no
second TOML parser here: `tomllib` is 3.11+ and this package supports 3.8, and a second reader
would let the two gates disagree about what the workspace contains. Only the leaf of each member
path is used (`PurePosixPath(member).name`), never `[package] name`, because the declaration is
about the directory tree the page draws.

Usage:
    python scripts/check_architecture_freshness.py                 # this repository
    python scripts/check_architecture_freshness.py --root DIR      # another tree

Exit codes: 0 = the declaration matches; 1 = a rule is broken; 2 = the gate could not measure
anything (missing/unreadable/unparsable manifest, missing page, or a marker count other than
exactly one per page). 2 never reads as a pass.
"""

from __future__ import annotations

import argparse
import importlib.util
import pathlib
import re
import sys

REPO = pathlib.Path(__file__).resolve().parent
READER = REPO / "check_rust_python_decoupling.py"

WORKSPACE_MARKER = re.compile(r"<!--\s*workspace-crates:\s*(?P<list>[^>]*?)\s*-->")
LOCALES = ("en", "zh", "ja", "ko")
ARCH_REL = "docs/{loc}/contributing/architecture.md"


class RefusalError(Exception):
    """The tree cannot be measured, so no verdict is available."""


def _reader():
    """Load the manifest reader from this repository, never from the tree under test."""
    spec = importlib.util.spec_from_file_location("check_rust_python_decoupling", READER)
    if spec is None or spec.loader is None:
        raise RefusalError(f"cannot load the workspace reader at {READER}")
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def expected_crates(root: pathlib.Path, reader) -> list:
    """The crate names the root manifest declares, in manifest order."""
    manifest = root / "Cargo.toml"
    try:
        members = reader.workspace_members(root)
    except reader.ManifestError as exc:
        raise RefusalError(f"cannot measure {manifest.as_posix()}: {exc}") from exc
    names = []
    for member in members:
        if not isinstance(member, str):
            raise RefusalError(f"cannot measure {manifest.as_posix()}: a workspace member is not a string: {member!r}")
        name = pathlib.PurePosixPath(member).name
        if not name:
            raise RefusalError(f"cannot measure {manifest.as_posix()}: no crate name in member {member!r}")
        names.append(name)
    return names


def declared_crates(root: pathlib.Path, locale: str) -> tuple:
    """The page's one marker declaration, and its body with the marker line removed."""
    path = root / ARCH_REL.format(loc=locale)
    try:
        lines = path.read_text(encoding="utf-8").splitlines()
    except OSError as exc:
        raise RefusalError(f"cannot read {path.as_posix()}: {exc}") from exc
    in_fence = False
    markers = []
    body = []
    for line in lines:
        if line.lstrip().startswith("```"):
            in_fence = not in_fence
            body.append(line)
            continue
        if not in_fence:
            found = list(WORKSPACE_MARKER.finditer(line))
            if found:
                markers.extend(match.group("list") for match in found)
                continue
        body.append(line)
    if len(markers) != 1:
        raise RefusalError(
            f"{path.as_posix()}: expected exactly one workspace-crates marker outside code fences, found {len(markers)}"
        )
    names = [part.strip() for part in markers[0].split(",")]
    if not names or any(not name for name in names):
        raise RefusalError(f"{path.as_posix()}: the workspace-crates marker holds an empty crate name")
    return names, "\n".join(body)


def named_in_body(name: str, body: str) -> bool:
    """Whether the body names a crate as a whole token, not as a prefix of another name.

    `pyrs-yaml` is a prefix of both `pyrs-yaml-core` and `pyrs-yaml-cli`, so a substring
    test would let a page that drops the binding crate entirely pass R2 by borrowing the
    other two names. `::` and path separators are not token characters, so the usual
    `pyrs-ast::CustomNode` and `crates/<name>/src/lib.rs` spellings still count.
    """
    return re.search(r"(?<![A-Za-z0-9_-])" + re.escape(name) + r"(?![A-Za-z0-9_-])", body) is not None


def find_violations(root: pathlib.Path) -> tuple:
    """The findings and the number of crates the truth source declared."""
    expected = expected_crates(root, _reader())
    truth = set(expected)
    findings = []
    for locale in LOCALES:
        rel = ARCH_REL.format(loc=locale)
        declared, body = declared_crates(root, locale)
        claimed = set(declared)
        missing = sorted(truth - claimed)
        extra = sorted(claimed - truth)
        if missing:
            findings.append(f"R1 {rel}: missing {missing}")
        if extra:
            findings.append(f"R1 {rel}: extra {extra}")
        unmentioned = sorted(name for name in claimed if not named_in_body(name, body))
        if unmentioned:
            findings.append(f"R2 {rel}: body does not name {unmentioned}")
    return findings, len(expected)


def main(argv: list | None = None) -> int:
    argv = sys.argv[1:] if argv is None else argv
    parser = argparse.ArgumentParser(description="Check the four architecture pages against the workspace")
    parser.add_argument("--root", default=str(REPO.parent), help="the tree to check; the reader stays in this repo")
    args = parser.parse_args(argv)
    root = pathlib.Path(args.root).resolve()
    try:
        findings, count = find_violations(root)
    except (RefusalError, OSError, UnicodeError) as exc:
        print(f"cannot measure: {exc}", file=sys.stderr)
        return 2
    if findings:
        print(f"the architecture declaration family is stale ({count} workspace crate(s)):", file=sys.stderr)
        for finding in findings:
            print(f"  {finding}", file=sys.stderr)
        print(
            "\nRemedy: edit both the workspace-crates marker and the crate table/diagram in all four\n"
            "docs/{en,zh,ja,ko}/contributing/architecture.md pages. This is the architecture\n"
            "declaration family; README/roadmap format markers belong to check_doc_freshness.py.\n"
            "R1 each locale's marker set equals the workspace members in the root Cargo.toml.\n"
            "R2 each declared crate is named in that page's body, with the marker line removed.",
            file=sys.stderr,
        )
        return 1
    print(f"OK: {count} workspace crate(s) declared identically in the four architecture pages and named in each body")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
