#!/usr/bin/env python3
"""Lock the musllinux wheel leg's apk dependencies to what the container suite calls.

The v0.20.0 tag failed because `alpine:latest` moved underneath an unchanged workflow:
`py3-virtualenv 21.14.13-r0` began importing `packaging` at runtime without declaring it. The
repair was one extra package in `publish.yml`, but the failure class stays: a floating image can
move again, and the release workflow only runs on a tag. This checker makes the package set a
daemon-free contract, and `.github/workflows/image-drift-sentinel.yml` probes the same set against
the floating image once a week so a move is reported before a tag depends on it.

The checker reads the workflow as text, not as YAML: that is how the release leg is written, and it
keeps the script usable on a host with no Python packages installed beyond the standard library.

Usage:
    python scripts/check_musllinux_apk_deps.py          # check the recipe and the suite
    python scripts/check_musllinux_apk_deps.py --apk    # print the package set for the sentinel
    python scripts/check_musllinux_apk_deps.py --image  # print the image the sentinel probes

Exit code 0 = the recipe covers the suite; 1 = a finding; 2 = the checker could not measure.
"""

from __future__ import annotations

import argparse
import pathlib
import re
import sys

REPO = pathlib.Path(__file__).resolve().parent.parent
PUBLISH = REPO / ".github" / "workflows" / "publish.yml"
SUITE = REPO / ".ci" / "pytest-wheel.sh"

IMAGE = "alpine:latest"

# `git` and `py3-pip` are called directly by the suite; `py3-virtualenv` creates the venv; and
# `py3-packaging` is the transitive dependency whose absence reddened every musllinux leg on the
# v0.20.0 tag. Keeping it explicit is the point: an upstream package gaining a dependency must be a
# deliberate change here, not a release-day discovery.
REQUIRED = ("py3-pip", "py3-virtualenv", "py3-packaging", "git")

# The right-hand side is the apk package that must be installed when the left-hand side appears in
# the suite. A suite that stops calling one of them must update REQUIRED in the same change.
SUITE_CALLS = (
    ("git config", "git"),
    ("python3 -m virtualenv", "py3-virtualenv"),
    (".venv/bin/pip", "py3-pip"),
)


def apk_packages(text: str) -> set[str]:
    """The packages in the musllinux leg's `apk add` line; empty when the line is missing."""
    match = re.search(r"^\s*apk add\s+([^\n]+)$", text, re.M)
    return set(match.group(1).split()) if match else set()


def findings(text: str, suite: str) -> list[str]:
    """Everything that would make the wheel suite fail in the floating image."""
    found: list[str] = []
    packages = apk_packages(text)
    missing = [package for package in REQUIRED if package not in packages]
    if missing:
        found.append("the musllinux apk line is missing: " + ", ".join(missing))
    if IMAGE not in text:
        found.append(f"the musllinux leg no longer probes {IMAGE}; update the sentinel with it")
    for call, package in SUITE_CALLS:
        if call not in suite:
            found.append(f"the suite no longer calls `{call}`; drop {package} from REQUIRED")
    return found


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    output = parser.add_mutually_exclusive_group()
    output.add_argument("--apk", action="store_true", help="print the required apk packages")
    output.add_argument("--image", action="store_true", help="print the image the sentinel probes")
    args = parser.parse_args(argv)

    if args.apk:
        print(" ".join(REQUIRED))
        return 0
    if args.image:
        print(IMAGE)
        return 0

    try:
        text = PUBLISH.read_text(encoding="utf-8")
        suite = SUITE.read_text(encoding="utf-8")
    except OSError as exc:
        print(f"cannot read the release recipe: {exc}", file=sys.stderr)
        return 2

    found = findings(text, suite)
    for item in found:
        print(item, file=sys.stderr)
    return 1 if found else 0


if __name__ == "__main__":
    raise SystemExit(main())
