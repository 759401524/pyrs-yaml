#!/usr/bin/env python3
"""Derive GitHub Release notes from the root CHANGELOG.md's released block.

`publish.yml` used `gh release create --generate-notes`, which stitches PR titles into a
changelog nobody would publish: v0.20.3 got 36 PR titles and none of the C0/C1/C2 layered
round-trip contract, the E-INI/E-XML error codes, or the v0.20.1 BREAKING migration. The
release notes belong to the same canonical English source as the deployed docs and the PyPI
description, so this script extracts that version's folded block verbatim.

Exit codes: 0 = notes on stdout; 2 = unmeasurable (missing tag, block, fold, summary or body),
so a malformed changelog stops the Release job rather than silently publishing an empty note.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
HEADING = re.compile(r"^## \[v?(?P<version>\d+\.\d+\.\d+)\](?:\s+—\s+(?P<date>\d{4}-\d{2}-\d{2}))?\s*$")
FOLD_OPEN = '<details markdown="1">'
FOLD_CLOSE = "</details>"
SUMMARY = re.compile(r"^<summary>(?P<label>.+)</summary>$")
FORMATS_COMMENT = re.compile(r"^<!--\s*released-formats:.*?-->$")


def extract_notes(text: str, tag: str) -> str:
    """Return the Markdown release notes for `tag` (accepts `vX.Y.Z` or `X.Y.Z`)."""
    version = tag[1:] if tag.startswith("v") else tag
    lines = text.splitlines()
    start = None
    for idx, line in enumerate(lines):
        match = HEADING.match(line.strip())
        if match and match.group("version") == version:
            start = idx
            break
    if start is None:
        raise ValueError(f"no released block for v{version} in CHANGELOG.md")

    end = len(lines)
    for idx in range(start + 1, len(lines)):
        if lines[idx].startswith("## ["):
            end = idx
            break
    block = lines[start + 1 : end]

    fold_at = next((i for i, line in enumerate(block) if line.strip() == FOLD_OPEN), None)
    close_at = next((i for i, line in enumerate(block) if line.strip() == FOLD_CLOSE), None)
    if fold_at is None or close_at is None or close_at <= fold_at:
        raise ValueError(f"v{version} released block is not folded with {FOLD_OPEN}")

    inner = block[fold_at + 1 : close_at]
    label = None
    body: list[str] = []
    for line in inner:
        stripped = line.strip()
        match = SUMMARY.match(stripped)
        if match and label is None:
            label = match.group("label").strip()
            continue
        if FORMATS_COMMENT.match(stripped):
            continue
        body.append(line)
    if not label:
        raise ValueError(f"v{version} released fold has no <summary> label")

    notes = "\n".join(body).strip()
    if not re.search(r"^### ", notes, re.MULTILINE) or not re.search(r"^- ", notes, re.MULTILINE):
        raise ValueError(f"v{version} released block has no section headings or entries")

    return f"### Summary\n\n{label}\n\n{notes}\n"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tag", required=True, help="release tag (vX.Y.Z or X.Y.Z)")
    parser.add_argument("--changelog", type=Path, default=REPO / "CHANGELOG.md")
    args = parser.parse_args(argv)
    try:
        notes = extract_notes(args.changelog.read_text(encoding="utf-8"), args.tag)
    except (OSError, ValueError) as exc:
        print(f"cannot derive release notes: {exc}", file=sys.stderr)
        return 2
    # Windows' cp1252 console cannot encode the arrows and em dashes used in the changelog.
    # Publish UTF-8 bytes so the script behaves identically on every runner and Python 3.8.
    sys.stdout.buffer.write(notes.encode("utf-8"))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
