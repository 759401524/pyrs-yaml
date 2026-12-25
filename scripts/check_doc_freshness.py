#!/usr/bin/env python3
"""Assert that the outward-facing format story is still true of the tree and of the last release.

The failure this closes is a docs-only drift that every existing gate let through. v0.20.0 shipped
`pyrs-csv` and `pyrs-xml`, but `README.md` and `README.zh-CN.md` still said "Five formats" and the
`ROADMAP.md` Planned table still carried CSV/TSV as `In progress` and XML as `Shipped in slice 2`
under a "No scope is open for v0.20.0" line. `check_doc_wrapping` and `check_doc_metadata` measure a
page's *shape*, and `check_changelog_mirrors` compares version headers between the five mirrors;
nothing compared what a page *claims* about the format set with what the code owns or what the
changelog released. This checker does, with explicit markers so it parses declarations rather than
prose:

    <!-- formats: YAML, TOML, JSON, JSONC, JSON5, CSV/TSV, XML -->        (both READMEs)
    <!-- released-formats: YAML, TOML, JSON, JSONC, JSON5, CSV/TSV, XML -->  (latest release block)

Five rules, each a relation between a declaration and a derived truth:

1. The format families named in both READMEs equal the families the code owns. The truth source is
   `scripts/quality_matrix.py:FORMAT_ROWS`, filtered to real format engines (a crate plus either a
   cross-library reader or the explicit `outward_format` flag for a shipped engine with no
   cross-library reader; the two capability rows are excluded) and expanded to the dialect names
   the docs use. A new engine that lands without a README update reddens the gate.
2. The families in the latest release block explain every family the README advertises. A README
   may never claim a format no release shipped, and every released engine must be named once.
3. `ROADMAP.md` does not carry a shipped format as pending scope. The `## Planned` section may keep
   a historical "Shipped in vX.Y.Z" record, but a row whose text marks a released family as
   `In progress` / a not-yet state is stale. The `No scope is open for vX.Y.Z` line must name a
   version at least as new as the latest released version.
4. The storefront descriptions — PyPI (`pyproject.toml`), the docs site (`zensical.toml`), the
   crate (`crates/pyrs-yaml/Cargo.toml`), the Rust crate doc and the Python package docstring —
   name every family the code owns. These are prose, not markers, so the checker extracts each
   description and requires the canonical spelling of every owned family to appear in it. The
   family set is still derived from `FORMAT_ROWS`; only the files that carry a storefront are
   enumerated, and a missing or unreadable one is a refusal, not a pass.
5. The outward capability claims agree with `FORMAT_ROWS.writer` for every family that owns a
   writer. The five storefronts, the two READMEs and the four-locale home and architecture pages
   may not call a `writer=True` family read-only or writerless, and each page that names a writer
   family must carry a positive bidirectional claim. v0.20.3 shipped `to_ini` / `to_xml` while
   these pages still said "read-only INI and read-only XML" under all four earlier rules; this
   rule closes that contradiction without hand-listing any format family.

Exit codes follow the house convention: 0 = every declaration matches its truth source; 1 = a
stale declaration; 2 = the checker could not measure (a marker is missing, a source is unreadable,
or a version cannot be parsed), which is never allowed to read as a pass.

Usage:
    python scripts/check_doc_freshness.py                 # the governed pages in this tree
    python scripts/check_doc_freshness.py --root DIR      # an alternate tree, for tests
"""

from __future__ import annotations

import argparse
import importlib.util
import pathlib
import re
import sys

REPO = pathlib.Path(__file__).resolve().parent.parent

FORMATS_MARKER = re.compile(r"<!--\s*formats:\s*(?P<list>[^>]*?)\s*-->")
RELEASED_MARKER = re.compile(r"<!--\s*released-formats:\s*(?P<list>[^>]*?)\s*-->")
RELEASE_HEADING = re.compile(r"^##\s*\[v(?P<version>\d+\.\d+\.\d+)\]", re.M)
NO_SCOPE = re.compile(r"No scope is open for v(?P<version>\d+\.\d+\.\d+)")
PLANNED = re.compile(r"^##\s+Planned\s*$")

# The dialect spellings the outward docs use, mapped to the family FORMAT_ROWS owns. Keeping the
# expansion here means the checker compares families, not strings: `JSON / JSONC / JSON5` in the
# matrix is three names in a README but one engine, and `CSV/TSV` is one crate with two spellings.
FAMILY_ALIASES = {
    "yaml": "yaml",
    "toml": "toml",
    "json": "json",
    "jsonc": "json",
    "json5": "json",
    "csv": "csv",
    "tsv": "csv",
    "csv/tsv": "csv",
    "xml": "xml",
    "ini": "ini",
}
# A row is a format engine when it owns a crate and either a cross-library reader or the explicit
# `outward_format` flag (INI owns no crosslib module). Rows predating the flag keep the crate +
# crosslib test; the two capability rows have no crate and stay excluded.
PENDING_WORDS = re.compile(r"\b(?:in progress|not started|planned|upcoming|slice\s*\d+|todo)\b", re.I)

# R5: the outward capability surface. The five storefronts are the same files rule 4 reads, plus
# the two READMEs and the four-locale home and architecture pages — every place a reader is told
# what the library can write. `FORMAT_ROWS.writer` is the truth source, so no family name is
# hard-coded here.
LOCALES = ("en", "zh", "ja", "ko")
BIDIRECTIONAL = re.compile(
    r"\b(?:bidirectional|two-way|write-back|writes back)\b|双向|双方向|書き戻し|양방향|쓰기 복원|读写",
    re.I,
)
READONLY_BEFORE = re.compile(
    r"(?:read[ -]?only|只读|読み取り専用|읽기 전용)\s*(?:the\s+)?"
    r"(?<![a-z0-9])(?P<family>[a-z0-9/]+)"
)
READONLY_AFTER = (
    r"(?P<family>{pattern})[^.!?\u3002\uff01\uff1f;\n]{{0,40}}"
    r"(?:is read[- ]only|只读|は読み取り専用|은 읽기 전용|는 읽기 전용)"
)
NO_WRITER = (
    r"(?P<family>{pattern})[^.!?\u3002\uff01\uff1f;\n]{{0,90}}"
    r"(?:has no writer|with no writer|without a writer|no writer in this slice|no writer|"
    r"没有写入器|无写入器|にはライターがなく|にはライターがない|에는 기록기가 없)"
)
NO_TO_VERB = re.compile(r"(?:本切片无|没有|no|without)\s*`(?:to[_-](?P<family>[a-z0-9_]+))`")

# Storefront prose that tells a reader what the library parses. Each entry names the file and a
# regex whose first group is the description text to inspect. Marker-based rules above compare
# declarations; these are the human-facing sentences a marker cannot police. A new storefront is
# one entry here, not a new checker.
FACE_DESCRIPTIONS = (
    ("pyproject.toml", re.compile(r'^description\s*=\s*"([^"]+)"', re.M), False),
    ("zensical.toml", re.compile(r'^site_description\s*=\s*"([^"]+)"', re.M), False),
    ("crates/pyrs-yaml/Cargo.toml", re.compile(r'^description\s*=\s*"([^"]+)"', re.M), False),
    # A Rust crate doc is many `//!` lines; join them so the format list spread across lines
    # is still one description to inspect.
    ("crates/pyrs-yaml/src/lib.rs", re.compile(r"^//!\s?(.*)$", re.M), True),
    ("python/pyrs_yaml/__init__.py", re.compile(r'^"""\s*\n?\s*pyrs-yaml:\s*(.+?)\n', re.M), False),
)
# Canonical outward spellings per family, the inverse of FAMILY_ALIASES. A storefront must name
# at least one spelling of every family; `CSV/TSV` therefore satisfies both csv and tsv readers.
FACE_PATHS = tuple(rel for rel, _, _ in FACE_DESCRIPTIONS)
CAPABILITY_PATHS = (
    *FACE_PATHS,
    "README.md",
    "README.zh-CN.md",
    *(f"docs/{locale}/index.md" for locale in LOCALES),
    *(f"docs/{locale}/contributing/architecture.md" for locale in LOCALES),
)

FAMILY_SPELLINGS: dict[str, tuple[str, ...]] = {}
for _spelling, _family in FAMILY_ALIASES.items():
    FAMILY_SPELLINGS.setdefault(_family, (_family,))
    if _spelling not in FAMILY_SPELLINGS[_family]:
        FAMILY_SPELLINGS[_family] = (*FAMILY_SPELLINGS[_family], _spelling)


def load_matrix_module(root: pathlib.Path):
    """Load `quality_matrix.py` from the tree under test without importing the package."""
    script = root / "scripts" / "quality_matrix.py"
    if not script.is_file():
        raise RuntimeError(f"{script} is missing, so the format truth source cannot be read")
    spec = importlib.util.spec_from_file_location("quality_matrix_for_freshness", script)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load {script}")
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def owned_families(root: pathlib.Path) -> set[str]:
    """The format families the code owns, derived from FORMAT_ROWS rather than a hand list."""
    matrix = load_matrix_module(root)
    rows = getattr(matrix, "FORMAT_ROWS", None)
    if not rows:
        raise RuntimeError("quality_matrix.py exposes no FORMAT_ROWS")
    families: set[str] = set()
    for row in rows:
        # `getattr` keeps three-field stubs (the gate's own tests) on the legacy crate + crosslib
        # rule; `or row.crosslib_stem` keeps the seven rows that predate the new flag in the set.
        if not row.crate or not (getattr(row, "outward_format", False) or row.crosslib_stem):
            continue
        # INI has no crosslib module, so its family comes from the row's format fragment. Rows
        # without that field (the stubs) still take the family from their crosslib stem.
        stem = row.crosslib_stem or getattr(row, "fragment", None)
        if not stem:
            raise RuntimeError(f"a FORMAT_ROWS row has no family stem: {row.label}")
        # An engine whose reader is not a known alias is still a family: fall back to its own
        # name, so a new engine moves the truth source without a code edit to this checker.
        families.add(FAMILY_ALIASES.get(stem, stem))
    if not families:
        raise RuntimeError("FORMAT_ROWS yielded no format families")
    return families


def writer_families(root: pathlib.Path) -> set[str]:
    """The format families whose `FORMAT_ROWS` row declares `writer=True`.

    Derived on every run rather than transcribed into a list: a new engine with a writer inherits
    the capability contract, and a writer that is switched off stops demanding a bidirectional
    claim. Capability rows (`writer=False`) are excluded by the flag itself.
    """
    matrix = load_matrix_module(root)
    rows = getattr(matrix, "FORMAT_ROWS", None)
    if not rows:
        raise RuntimeError("quality_matrix.py exposes no FORMAT_ROWS")
    families: set[str] = set()
    for row in rows:
        if not getattr(row, "crate", None) or not getattr(row, "writer", True):
            continue
        stem = row.crosslib_stem or getattr(row, "fragment", None)
        if not stem:
            raise RuntimeError(f"a FORMAT_ROWS row has no family stem: {row.label}")
        families.add(FAMILY_ALIASES.get(stem, stem))
    if not families:
        raise RuntimeError("FORMAT_ROWS yielded no writer families")
    return families


def family_regex(family: str) -> str:
    """A boundary-safe matching pattern for every canonical spelling of one family."""
    spellings = sorted(FAMILY_SPELLINGS.get(family, (family,)), key=len, reverse=True)
    return r"(?<![a-z0-9])(?:" + "|".join(re.escape(spelling) for spelling in spellings) + r")(?![a-z0-9])"


def capability_findings(root: pathlib.Path, writers: set[str]) -> list[str]:
    """R5: no read-only/writerless qualifier on a writer family, and a positive bidirectional claim."""
    findings: list[str] = []
    for rel in CAPABILITY_PATHS:
        path = root / rel
        if not path.is_file():
            raise RuntimeError(f"{rel} is missing")
        low = path.read_text(encoding="utf-8").lower()
        named = sorted(family for family in writers if re.search(family_regex(family), low))
        if not named:
            continue
        bad: set[str] = set()
        for family in named:
            pattern = family_regex(family)
            if re.search(READONLY_AFTER.format(pattern=pattern), low):
                bad.add(f"{family} is called read-only")
            if re.search(NO_WRITER.format(pattern=pattern), low):
                bad.add(f"{family} is said to have no writer")
        for match in READONLY_BEFORE.finditer(low):
            if match.group("family") in writers:
                bad.add(f"{match.group('family')} is called read-only")
        for match in NO_TO_VERB.finditer(low):
            if match.group("family") in writers:
                bad.add(f"{match.group('family')} is said to have no to_{match.group('family')} writer")
        if bad:
            findings.append(f"{rel} contradicts writer capabilities: {', '.join(sorted(bad))}")
        if BIDIRECTIONAL.search(low) is None:
            findings.append(f"{rel} omits a positive bidirectional claim for {named}")
    return findings


def parse_marker(text: str, pattern: re.Pattern[str]) -> set[str] | None:
    """The normalised family set of the first marker, or None when the page has no such marker."""
    match = pattern.search(text)
    if match is None:
        return None
    families: set[str] = set()
    for token in match.group("list").split(","):
        token = token.strip().lower()
        if not token:
            continue
        # Keep an unseen name rather than refusing it: a marker that names a format the code does
        # not own is a finding ("claims formats the code does not own"), not a measurement refusal.
        families.add(FAMILY_ALIASES.get(token, token))
    return families


def version_tuple(version: str) -> tuple[int, int, int]:
    return tuple(int(part) for part in version.split("."))  # type: ignore[return-value]


def latest_release(text: str) -> tuple[str, str]:
    """`(version, body)` of the newest dated release block in a changelog."""
    matches = list(RELEASE_HEADING.finditer(text))
    if not matches:
        raise RuntimeError("no dated release block in CHANGELOG.md")
    first = matches[0]
    end = matches[1].start() if len(matches) > 1 else len(text)
    return first.group("version"), text[first.start() : end]


def planned_section(text: str) -> str:
    """The body of the `## Planned` section up to the next same-or-higher heading."""
    lines = text.splitlines()
    start = next((i for i, line in enumerate(lines) if PLANNED.match(line)), None)
    if start is None:
        raise RuntimeError("ROADMAP.md has no `## Planned` section")
    end = next(
        (i for i in range(start + 1, len(lines)) if re.match(r"^##\s+", lines[i])),
        len(lines),
    )
    return "\n".join(lines[start + 1 : end])


def scan(root: pathlib.Path) -> list[str]:
    """Every stale declaration in the tree, as one-line messages; [] means the story is current."""
    findings: list[str] = []
    readme_paths = (root / "README.md", root / "README.zh-CN.md")
    readmes: dict[str, set[str]] = {}
    for path in readme_paths:
        if not path.is_file():
            raise RuntimeError(f"{path} is missing")
        families = parse_marker(path.read_text(encoding="utf-8"), FORMATS_MARKER)
        if families is None:
            raise RuntimeError(f"{path.name} has no `<!-- formats: ... -->` marker")
        readmes[path.name] = families

    changelog = root / "CHANGELOG.md"
    if not changelog.is_file():
        raise RuntimeError(f"{changelog} is missing")
    version, block = latest_release(changelog.read_text(encoding="utf-8"))
    released = parse_marker(block, RELEASED_MARKER)
    if released is None:
        raise RuntimeError(f"the v{version} block has no `<!-- released-formats: ... -->` marker")

    owned = owned_families(root)
    for name, families in readmes.items():
        missing = sorted(owned - families)
        extra = sorted(families - owned)
        if missing or extra:
            findings.append(
                f"{name} formats disagree with FORMAT_ROWS (missing {missing or 'none'}, extra {extra or 'none'})"
            )
    if readmes["README.md"] != readmes["README.zh-CN.md"]:
        findings.append("the two README format markers disagree")

    unshipped = sorted(set().union(*readmes.values()) - released)
    unreleased_here = sorted(released - owned)
    if unshipped:
        findings.append(f"README advertises formats no release shipped: {unshipped}")
    if unreleased_here:
        findings.append(f"v{version} claims formats the code does not own: {unreleased_here}")

    roadmap = root / "ROADMAP.md"
    if not roadmap.is_file():
        raise RuntimeError(f"{roadmap} is missing")
    roadmap_text = roadmap.read_text(encoding="utf-8")
    section = planned_section(roadmap_text)
    for line in section.splitlines():
        if PENDING_WORDS.search(line) and any(family in line.lower() for family in readmes["README.md"]):
            findings.append(f"ROADMAP Planned still marks a shipped format pending: {line.strip()[:90]}")
    scope = NO_SCOPE.search(roadmap_text)
    if scope is None:
        raise RuntimeError("ROADMAP.md has no `No scope is open for vX.Y.Z` line")
    if version_tuple(scope.group("version")) <= version_tuple(version):
        findings.append(
            f"ROADMAP says 'No scope is open for v{scope.group('version')}' but v{version} is already released"
        )

    for rel, pattern, join_all in FACE_DESCRIPTIONS:
        path = root / rel
        if not path.is_file():
            raise RuntimeError(f"{rel} is missing")
        text = path.read_text(encoding="utf-8")
        if join_all:
            parts = pattern.findall(text)
            if not parts:
                raise RuntimeError(f"{rel} has no extractable storefront description")
            description = " ".join(parts).lower()
        else:
            match = pattern.search(text)
            if match is None:
                raise RuntimeError(f"{rel} has no extractable storefront description")
            description = match.group(1).lower()
        missing = sorted(
            family
            for family in owned
            # A brand-new engine has no alias entry yet; its own stem is the spelling to look
            # for, so adding a format reddens both the marker and the storefront rules.
            if not any(spelling in description for spelling in FAMILY_SPELLINGS.get(family, (family,)))
        )
        if missing:
            findings.append(f"{rel} description omits shipped formats: {missing}")

    findings.extend(capability_findings(root, writer_families(root)))
    return findings


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=pathlib.Path, default=REPO, help="tree to inspect (tests pass a temp dir)")
    args = parser.parse_args(argv)
    try:
        findings = scan(args.root)
    except (OSError, RuntimeError, ValueError) as exc:
        print(f"cannot measure: {exc}", file=sys.stderr)
        return 2
    if findings:
        print(f"{len(findings)} stale documentation declaration(s):", file=sys.stderr)
        for finding in findings:
            print(f"  - {finding}", file=sys.stderr)
        print(
            "Remedy: update the README/released-formats markers, the storefront descriptions and\n"
            "the outward capability claims from FORMAT_ROWS and the latest release, and move any\n"
            "shipped format out of the ROADMAP Planned table.",
            file=sys.stderr,
        )
        return 1
    print("OK: README, release, ROADMAP, storefront descriptions and writer capabilities agree with the tree")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
