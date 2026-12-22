#!/usr/bin/env python3
"""Assert that the measured memory-safety boundary matches the declared registry.

Why this exists, named: `rustc` and the review process do not stop a new `unsafe` block
from landing in a parser, and neither asks whether the SAFETY rationale beside the three
non-compiler-checked invariants still holds. `scripts/quality_matrix.py` already measures
the quality defence in both directions through `.ci/quality-holes.json`, so the one
dimension left outside the gate was the boundary that makes the unsafe in this tree sound.

The rule is narrow and structural. Every `unsafe {` block in `crates/**/*.rs` outside
`tests/` is anchored by `(file, enclosing fn, 1-based ordinal)` rather than a line number,
so editing a function must not break the gate while adding or removing a block inside it
must. `.ci/memory-boundary.json` declares the expected set together with each block's
primitive, SAFETY rationale and coverage; the checker fails when the measured set differs
in EITHER direction. It also measures the source-level invariants that justify unsafe
elsewhere in the tree (the opt-in mmap boundary, the `'static` parser lifetime proof,
the strong reference that prevents ABA on validator-cache identity keys, and the GIL
bound of `direct_dump`'s address identity tables), and forbids address-derived identity
keys inside any `py.detach` closure.

Strict exit 0/1/2: 0 = measured boundary matches the registry; 1 = drift (an unregistered
unsafe block, a disappeared registered block, a broken invariant, or an identity key used
detached); 2 = nothing was measured (missing root, missing crates dir, malformed registry),
which is never allowed to read as a pass.

Usage:
    python scripts/check_memory_boundary.py
    python scripts/check_memory_boundary.py --root <path>
    python scripts/check_memory_boundary.py --registry <path>
    python scripts/check_memory_boundary.py --json
"""

from __future__ import annotations

import argparse
import json
import pathlib
import re
import sys

DEFAULT_ROOT = pathlib.Path(__file__).resolve().parent.parent
DEFAULT_REGISTRY = DEFAULT_ROOT / ".ci" / "memory-boundary.json"

FN_RE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:unsafe\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)")
UNSAFE_RE = re.compile(r"\bunsafe\s*\{")
DETACH_RE = re.compile(r"\bpy\.detach\s*\(")
PTR_ID_RE = re.compile(r"\bas_ptr\s*\(\s*\)\s*as\s+usize\b")


class ScopeError(Exception):
    """The checker could not measure the boundary; must be reported as exit 2."""


def rust_files(root: pathlib.Path) -> list[pathlib.Path]:
    crates = root / "crates"
    if not crates.is_dir():
        raise ScopeError(f"no crates directory under {root}")
    return sorted(path for path in crates.rglob("*.rs") if "tests" not in path.relative_to(root).parts)


def read_lines(path: pathlib.Path) -> list[str]:
    try:
        return path.read_text(encoding="utf-8").splitlines()
    except (OSError, UnicodeError) as error:
        raise ScopeError(f"cannot read {path}: {error}") from error


def scan_unsafe_blocks(root: pathlib.Path) -> list[dict]:
    """Return every non-test `unsafe {` block with a drift-resistant anchor."""
    blocks: list[dict] = []
    for path in rust_files(root):
        lines = read_lines(path)
        fn: str | None = None
        ordinals: dict[str, int] = {}
        in_block_comment = False
        for number, line in enumerate(lines, 1):
            match = FN_RE.match(line)
            if match and not in_block_comment:
                fn = match.group(1)
            stripped = line.strip()
            if in_block_comment:
                if "*/" in stripped:
                    in_block_comment = False
                continue
            if stripped.startswith("/*"):
                in_block_comment = "*/" not in stripped
                continue
            if stripped.startswith("//"):
                continue
            if UNSAFE_RE.search(line):
                if fn is None:
                    raise ScopeError(f"unsafe block outside any fn at {path}:{number}")
                ordinals[fn] = ordinals.get(fn, 0) + 1
                blocks.append(
                    {
                        "file": path.relative_to(root).as_posix(),
                        "function": fn,
                        "ordinal": ordinals[fn],
                        "line": number,
                    }
                )
    return blocks


def detach_bodies(root: pathlib.Path) -> list[tuple[str, int, str]]:
    """Extract each `py.detach(...)` call by balanced parentheses.

    A detach closure can be brace-less (`py.detach(|| helper(path))`), so the
    argument span, not the first `{`, is the boundary that never lies.
    """
    bodies: list[tuple[str, int, str]] = []
    for path in rust_files(root):
        text = "\n".join(read_lines(path))
        rel = path.relative_to(root).as_posix()
        for match in DETACH_RE.finditer(text):
            open_paren = match.end() - 1
            depth = 0
            close_paren = -1
            for index in range(open_paren, len(text)):
                if text[index] == "(":
                    depth += 1
                elif text[index] == ")":
                    depth -= 1
                    if depth == 0:
                        close_paren = index
                        break
            if close_paren < 0:
                raise ScopeError(f"unbalanced py.detach call in {rel}")
            line = text.count("\n", 0, match.start()) + 1
            bodies.append((rel, line, text[open_paren + 1 : close_paren]))
    return bodies


def load_registry(path: pathlib.Path) -> dict:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as error:
        raise ScopeError(f"cannot read registry {path}: {error}") from error
    if (
        not isinstance(data, dict)
        or not isinstance(data.get("unsafe_blocks"), list)
        or not isinstance(data.get("invariants"), list)
    ):
        raise ScopeError(f"registry {path} lacks unsafe_blocks/invariants lists")
    for entry in data["unsafe_blocks"]:
        for key in ("id", "file", "function", "ordinal", "primitive", "safety", "covered_by"):
            if key not in entry:
                raise ScopeError(f"registry entry missing {key}: {entry!r}")
    for entry in data["invariants"]:
        for key in ("id", "checks", "why", "exit"):
            if key not in entry:
                raise ScopeError(f"invariant entry missing {key}: {entry!r}")
    return data


def anchor(block: dict) -> tuple[str, str, int]:
    return (block["file"], block["function"], int(block["ordinal"]))


def measure(root: pathlib.Path, registry: dict) -> dict:
    blocks = scan_unsafe_blocks(root)
    measured = {anchor(block) for block in blocks}
    declared = {anchor(entry) for entry in registry["unsafe_blocks"]}
    unregistered = sorted(f"{f}:{fn}#{n}" for f, fn, n in measured - declared)
    missing = sorted(f"{f}:{fn}#{n}" for f, fn, n in declared - measured)

    invariant_failures: list[str] = []
    for invariant in registry["invariants"]:
        for check in invariant["checks"]:
            path = root / check["file"]
            if not path.is_file():
                invariant_failures.append(f"{invariant['id']}: missing file {check['file']}")
                continue
            if check["token"] not in "\n".join(read_lines(path)):
                invariant_failures.append(f"{invariant['id']}: {check['file']} no longer contains {check['token']!r}")

    detached_identity = [f"{rel}:{line}" for rel, line, body in detach_bodies(root) if PTR_ID_RE.search(body)]
    return {
        "measured_blocks": len(measured),
        "declared_blocks": len(declared),
        "measured_invariants": len(registry["invariants"]),
        "unregistered": unregistered,
        "missing": missing,
        "invariant_failures": invariant_failures,
        "detached_identity": detached_identity,
    }


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--root", default=None, help="repository root (default: this script's parent)")
    parser.add_argument("--registry", default=None, help="boundary registry (default: .ci/memory-boundary.json)")
    parser.add_argument("--json", action="store_true", help="print the measurement as JSON")
    args = parser.parse_args(argv[1:])

    try:
        root = pathlib.Path(args.root).resolve() if args.root else DEFAULT_ROOT
        registry_path = (
            pathlib.Path(args.registry).resolve() if args.registry else root / ".ci" / "memory-boundary.json"
        )
        registry = load_registry(registry_path)
        data = measure(root, registry)
    except ScopeError as error:
        print(f"cannot measure memory boundary: {error}", file=sys.stderr)
        return 2

    if args.json:
        print(json.dumps(data, indent=2, sort_keys=True))
    else:
        print(
            f"measured blocks {data['measured_blocks']} / declared {data['declared_blocks']}, "
            f"invariants {data['measured_invariants']}"
        )
        for label, key in (
            ("unregistered unsafe block", "unregistered"),
            ("declared block no longer present", "missing"),
            ("broken invariant", "invariant_failures"),
            ("identity key inside py.detach", "detached_identity"),
        ):
            for item in data[key]:
                print(f"  {label}: {item}", file=sys.stderr)

    problems = sum(len(data[key]) for key in ("unregistered", "missing", "invariant_failures", "detached_identity"))
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
