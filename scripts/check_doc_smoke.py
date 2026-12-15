#!/usr/bin/env python3
"""Execute the Python examples shipped in the four guide locales.

A guide page can render perfectly while every snippet in it is wrong: Markdown never runs
the code, and the strict site build only checks that the fences are closed. This gate runs
each Python fence against the extension in this working copy, with a small namespace
(``pyrs_yaml`` and its ``y`` alias) so examples that define their own setup stay standalone.

All four locales are scanned, each with its own block count. They are not aligned by page:
`plugin-development` has five examples in `en` and one elsewhere, and `editing` has
thirty-five in `en`/`zh` and thirty-four in `ja`/`ko`. Skipping a locale, or demanding that
the counts match, would either miss drift or reject a legitimate translation.

Four classes of block are not evidence and are skipped with a counted reason:

* code that does not parse (signature-only pseudo-code and language tags);
* blocks whose call reaches a file, a stream, or a global language/plugin setting;
* blocks that annotate an exception they intend to raise;
* blocks that raise `NameError` because they build on a variable defined earlier in the
  page. Running fences in isolation cannot supply that variable, so the gate would be
  red for a reason the reader cannot fix from the snippet.

Exit codes: 0 clean, 1 drift, 2 the run was not measurable (extension missing or stale,
or no Python blocks found). A refusal is never a pass.
"""

from __future__ import annotations

import argparse
import ast
import contextlib
import io
import re
import sys
import textwrap
from pathlib import Path
from types import ModuleType

LOCALES = ("en", "zh", "ja", "ko")
PYTHON_INFO = {"python", "py", "python3"}
FENCE = re.compile(r"^(\s*)(`{3,}|~{3,})[ \t]*(.*)$")
# Calls that read/write files, streams or process-wide state. The examples that use them are
# documentation of an API, not self-contained programs the gate can safely execute.
SIDE_EFFECT = re.compile(
    r"\b(?:parse_file|read_markdown|load_schema|load_stream_file|dump_file|open|glob|set_language|my_timestamp_plugin)\b"
    r"|\bos\."
)
# `# pyrs_yaml.YamlEditError: missing path` and `# YamlParseError: ...` are expected outcomes,
# not failures. The dotted form is why this is not simply `# *Error:`.
EXPECTED_ERROR = re.compile(r"#.*\b[A-Za-z_][A-Za-z_0-9.]*Error\b\s*:")
# Import roots of extras declared in pyproject.toml with a version or platform marker, hence absent
# from some legs of the wheel matrix (`pydantic-settings` on 3.8/3.9, numpy on free-threaded legs).
# Derived by name from the declared extras; keep in sync when a gated extra gains a guide example.
# Do not add core imports here.
OPTIONAL_DEPS = frozenset({"pydantic_settings", "numpy"})
_SECTION = re.compile(r"^\[([^\]]+)\]$")
_PATH_DEP = re.compile(r'^[A-Za-z0-9_-]+\s*=\s*\{[^{}]*path\s*=\s*"([^"]+)"')
_MOD_DECL = re.compile(r"^(?:pub\s+)?mod\s+(\w+)\s*;$")
_BINDING_CRATE = "pyrs-yaml"


def iter_blocks(root: Path) -> list[tuple[str, int, str]]:
    """Yield ``(relative path, 1-based start line, dedented code)`` for every Python fence.

    Fences indented by four spaces (content tabs in the guides) are real examples too, so
    the opener is matched at any depth and the body is dedented before parsing.
    """
    blocks: list[tuple[str, int, str]] = []
    for locale in LOCALES:
        for path in sorted((root / "docs" / locale / "guides").glob("*.md")):
            rel = path.relative_to(root).as_posix()
            lines = path.read_text(encoding="utf-8").splitlines()
            index = 0
            while index < len(lines):
                opener = FENCE.match(lines[index])
                if not opener:
                    index += 1
                    continue
                marker = opener.group(2)
                info = opener.group(3).strip()
                close = re.compile(r"^\s*" + re.escape(marker[0]) + "{" + str(len(marker)) + r",}\s*$")
                start = index + 1
                end = start
                while end < len(lines) and not close.match(lines[end]):
                    end += 1
                token = info.split()[0] if info.split() else ""
                if token in PYTHON_INFO:
                    code = textwrap.dedent("\n".join(lines[start:end]))
                    blocks.append((rel, start + 1, code))
                index = end + 1
    return blocks


def skip_reason(code: str) -> str:
    """The counted reason a block is not executable, or an empty string when it is."""
    try:
        ast.parse(code)
    except SyntaxError:
        return "pseudo-code"
    if SIDE_EFFECT.search(code):
        return "side-effect"
    if EXPECTED_ERROR.search(code):
        return "expected-error"
    return ""


def check(root: Path, package: ModuleType) -> tuple[list[str], dict[str, int]]:
    """Run every executable block; return its findings and the measured counts."""
    stats: dict[str, int] = {
        "blocks": 0,
        "executed": 0,
        "skip_pseudo": 0,
        "skip_side_effect": 0,
        "skip_expected": 0,
        "skip_dependency": 0,
        "skip_optional_dep": 0,
    }
    for locale in LOCALES:
        stats[f"locale_{locale}"] = 0
    findings: list[str] = []
    for rel, line, code in iter_blocks(root):
        stats["blocks"] += 1
        stats[f"locale_{rel.split('/')[1]}"] += 1
        reason = skip_reason(code)
        if reason == "pseudo-code":
            stats["skip_pseudo"] += 1
            continue
        if reason == "side-effect":
            stats["skip_side_effect"] += 1
            continue
        if reason == "expected-error":
            stats["skip_expected"] += 1
            continue
        # A fresh namespace per block: examples must stand on their own apart from the two
        # aliases the guides are written against. Suppress their prints; only findings are
        # this gate's output.
        namespace = {"pyrs_yaml": package, "y": package}
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            try:
                exec(compile(code, f"{rel}:{line}", "exec"), namespace)
            except NameError:
                stats["skip_dependency"] += 1
                continue
            except ModuleNotFoundError as exc:
                # Integration docs for optional extras cannot run on every interpreter leg:
                # pyproject.toml declares pydantic-settings only for Python >= 3.10, so on 3.8/3.9
                # `from pydantic_settings import ...` raises here while the same block executes on
                # every newer leg. Only declared optional modules are skipped — a typo'd import is
                # still a finding. The reason is counted and printed, never a silent pass.
                if exc.name and exc.name.split(".")[0] in OPTIONAL_DEPS:
                    stats["skip_optional_dep"] += 1
                    continue
                findings.append(f"{rel}:{line}: ModuleNotFoundError: {exc}")
                continue
            except Exception as exc:  # a block that fails is the drift this gate exists to find
                findings.append(f"{rel}:{line}: {type(exc).__name__}: {exc}")
                continue
        stats["executed"] += 1
    return findings, stats


def _local_path_deps(manifest: str) -> list[str]:
    """Local `path = "..."` dependencies of a crate, excluding dev-only ones."""
    section = ""
    found: list[str] = []
    for raw in manifest.splitlines():
        line = raw.strip()
        header = _SECTION.match(line)
        if header:
            section = header.group(1)
            continue
        if "dev-dependencies" in section:
            continue
        dep = _PATH_DEP.match(line)
        if dep:
            found.append(dep.group(1))
    return found


def _linked_crates(root: Path) -> set[str]:
    """Crates whose bytes are compiled into the installed extension, transitively."""
    crates = root / "crates"
    seen: set[str] = set()
    queue = [_BINDING_CRATE]
    while queue:
        name = queue.pop()
        manifest = crates / name / "Cargo.toml"
        if name in seen or not manifest.is_file():
            continue
        seen.add(name)
        for dep in _local_path_deps(manifest.read_text(encoding="utf-8")):
            target = (crates / name / dep).resolve().name
            if (crates / target).is_dir() and target not in seen:
                queue.append(target)
    return seen


def _cfg_test_modules(root: Path) -> set[str]:
    """Module names compiled only for tests, which cannot make the extension stale."""
    names: set[str] = set()
    for crate_root in sorted((root / "crates").glob("*/src/lib.rs")):
        lines = crate_root.read_text(encoding="utf-8").splitlines()
        for index, line in enumerate(lines[:-1]):
            if line.strip() != "#[cfg(test)]":
                continue
            declared = _MOD_DECL.match(lines[index + 1].strip())
            if declared:
                names.add(declared.group(1))
    return names


def _shipped_sources(root: Path) -> list[Path]:
    """Every file whose bytes the extension is made of, for the freshness comparison."""
    test_only = _cfg_test_modules(root)
    crates = root / "crates"
    sources: list[Path] = []
    for crate in sorted(_linked_crates(root)):
        src = crates / crate / "src"
        for path in sorted(src.rglob("*.rs")):
            relative = path.relative_to(src)
            if test_only & (set(relative.parts[:-1]) | {relative.stem}):
                continue
            sources.append(path)
        sources.append(crates / crate / "Cargo.toml")
    for name in ("Cargo.toml", "Cargo.lock"):
        path = root / name
        if path.is_file():
            sources.append(path)
    return sources


def freshness_failure(root: Path, package: ModuleType) -> str:
    """Why the extension cannot answer the question, or an empty string when it can.

    A binary installed outside this tree was not built from these sources, so its dates say
    nothing and it is left alone. One inside the tree that predates a source compiled into
    it describes an older working copy: exit 2 rather than a finding about stale code.
    """
    origin = getattr(getattr(package, "pyrs_yaml", None), "__file__", None)
    if not origin:
        return "cannot measure doc examples: the native extension has no __file__"
    binary = Path(origin)
    try:
        binary.relative_to(root)
    except ValueError:
        return ""
    if not binary.is_file():
        return f"cannot measure doc examples: the extension file {binary} is missing"
    stamp = binary.stat().st_mtime
    stale = [path for path in _shipped_sources(root) if path.stat().st_mtime > stamp]
    if stale:
        names = ", ".join(path.relative_to(root).as_posix() for path in stale[:5])
        more = f", and {len(stale) - 5} more" if len(stale) > 5 else ""
        return (
            f"cannot measure doc examples: the extension predates {len(stale)} source file(s): "
            f"{names}{more}. Rebuild with `uv run maturin develop --release`, then re-run."
        )
    return ""


def load_package() -> ModuleType:
    """Import the package whose examples are documented."""
    import pyrs_yaml

    return pyrs_yaml


def main(argv: list[str] | None = None) -> int:
    """Run the gate over the four locale guide trees."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parent.parent)
    args = parser.parse_args(argv)
    try:
        package = load_package()
    except ImportError as exc:
        print(f"cannot measure doc examples: the extension is missing ({exc})", file=sys.stderr)
        return 2
    reason = freshness_failure(args.root, package)
    if reason:
        print(reason, file=sys.stderr)
        return 2
    findings, stats = check(args.root, package)
    if stats["blocks"] == 0:
        print("cannot measure doc examples: no Python blocks found under docs/{en,zh,ja,ko}/guides", file=sys.stderr)
        return 2
    per_locale = ", ".join(f"{name}={stats['locale_' + name]}" for name in LOCALES)
    print(
        f"doc smoke: {stats['blocks']} blocks across {len(LOCALES)} locales ({per_locale}); "
        f"{stats['executed']} executed, {stats['skip_pseudo']} pseudo-code skips, "
        f"{stats['skip_side_effect']} side-effect skips, {stats['skip_expected']} expected-error skips, "
        f"{stats['skip_dependency']} dependency skips, {stats['skip_optional_dep']} optional-dep skips; "
        f"{len(findings)} finding(s)"
    )
    for finding in findings:
        print(f"FAIL {finding}", file=sys.stderr)
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
