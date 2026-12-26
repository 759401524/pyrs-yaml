"""Gate the doc-freshness gate: the exact v0.20.0 drift must bite, and a current tree must pass.

The failure this locks is measured, not hypothetical. v0.20.0 shipped `pyrs-csv` and `pyrs-xml`,
while `README.md` / `README.zh-CN.md` still advertised five formats and `ROADMAP.md` Planned still
carried CSV/TSV as `In progress` and XML as `Shipped in slice 2` below a "No scope is open for
v0.20.0" line. Every shape gate was green through that release. These tests reconstruct that tree
in miniature and assert each stale relation reddens, plus the refusal shapes that must never read
as a pass.
"""

from __future__ import annotations

import importlib.util
import pathlib
import subprocess
import sys
import textwrap

import pytest

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
SCRIPT = REPO_ROOT / "scripts" / "check_doc_freshness.py"

MARKER = "<!-- formats: YAML, TOML, JSON, JSONC, JSON5, CSV/TSV, XML -->"
RELEASED = "<!-- released-formats: YAML, TOML, JSON, JSONC, JSON5, CSV/TSV, XML -->"
FIVE = "<!-- formats: YAML, TOML, JSON, JSONC, JSON5 -->"

# One storefront text per file type, each naming every owned family. The generator below picks
# the shape that the checker's FACE_DESCRIPTIONS regex can extract from that file type.
FACE_PATHS = (
    "pyproject.toml",
    "zensical.toml",
    "crates/pyrs-yaml/Cargo.toml",
    "crates/pyrs-yaml/src/lib.rs",
    "python/pyrs_yaml/__init__.py",
)
SEVEN_PROSE = "YAML, TOML, JSON, JSONC, JSON5, CSV/TSV and bidirectional XML with perfect round-trip support"
INI_PROSE = (
    "YAML, TOML, JSON, JSONC, JSON5, CSV/TSV, bidirectional INI and bidirectional XML with perfect round-trip support"
)
INI_MARKER = "<!-- formats: YAML, TOML, JSON, JSONC, JSON5, CSV/TSV, INI, XML -->"
INI_RELEASED = "<!-- released-formats: YAML, TOML, JSON, JSONC, JSON5, CSV/TSV, INI, XML -->"


def storefront_text(rel: str, prose: str = SEVEN_PROSE) -> str:
    if rel.endswith("pyproject.toml"):
        return f'[project]\nname = "pyrs-yaml"\ndescription = "{prose}"\n'
    if rel.endswith("zensical.toml"):
        return f'[project]\nsite_description = "{prose}"\n'
    if rel.endswith("Cargo.toml"):
        return f'[package]\nname = "pyrs-yaml"\ndescription = "{prose}"\n'
    if rel.endswith("lib.rs"):
        return f"//! # pyrs-yaml\n//!\n//! {prose}\n"
    return f'"""\npyrs-yaml: {prose}.\n\nbody\n"""\n'


def capability_text(rel: str, prose: str = SEVEN_PROSE) -> str:
    """A minimal outward capability page for R5's controlled scope."""
    if rel.startswith("docs/"):
        return f"---\ntitle: {rel}\ndescription: {prose}\n---\n\n{prose}\n"
    return f"# {rel}\n\n{prose}\n"


FAKE_MATRIX = textwrap.dedent(
    """\
    # The suite supports 3.8, where `str | None` in an annotation is evaluated at class
    # creation and raises TypeError. Keep the future import: without it every leg below 3.10
    # fails on this stub before the gate under test is even reached.
    from __future__ import annotations

    from typing import NamedTuple

    class FormatRow(NamedTuple):
        label: str
        crate: str | None
        crosslib_stem: str | None
        # Defaults keep every existing three-field row on the legacy crosslib rule. A new test
        # can model the shipped INI row with `fragment` + `outward_format`.
        fragment: str = "unknown"
        outward_format: bool = False
        writer: bool = True

    FORMAT_ROWS = (
        FormatRow("YAML", "pyrs-yaml-core", "yaml"),
        FormatRow("JSON / JSONC / JSON5", "pyrs-json", "json"),
        FormatRow("TOML", "pyrs-toml", "toml"),
        FormatRow("CSV", "pyrs-csv", "csv"),
        FormatRow("XML", "pyrs-xml", "xml"),
        FormatRow("JSON Schema validation", None, None),
    )
    """
)


@pytest.fixture(scope="module")
def gate():
    spec = importlib.util.spec_from_file_location("check_doc_freshness", SCRIPT)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def make_tree(
    tmp_path,
    *,
    readme=MARKER,
    readme_zh=MARKER,
    released=RELEASED,
    planned="| CSV/TSV | Shipped in v0.20.0 |\n",
    scope="v0.20.1",
    prose=SEVEN_PROSE,
):
    """A minimal green tree with the governed pages and a stub FORMAT_ROWS truth source."""
    scripts = tmp_path / "scripts"
    scripts.mkdir(exist_ok=True)
    (scripts / "quality_matrix.py").write_text(FAKE_MATRIX, encoding="utf-8")
    (tmp_path / "README.md").write_text(f"tagline\n{readme}\n{prose}\n", encoding="utf-8")
    (tmp_path / "README.zh-CN.md").write_text(f"标语\n{readme_zh}\n{prose}\n", encoding="utf-8")
    (tmp_path / "CHANGELOG.md").write_text(
        f"# Changelog\n\n## [Unreleased]\n\n## [v0.20.0] — 2026-12-05\n{released}\n\nbody\n",
        encoding="utf-8",
    )
    (tmp_path / "ROADMAP.md").write_text(
        f"# Roadmap\n\n## Planned\n\n{planned}\nNo scope is open for {scope}.\n\n## Review Notes\n\nold\n",
        encoding="utf-8",
    )
    # Storefront prose: every one of these must name every owned family. A drift test can
    # overwrite one with a five-format sentence to see the fourth rule redden.
    for rel in FACE_PATHS:
        path = tmp_path / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(storefront_text(rel, prose), encoding="utf-8")
    # R5's controlled pages: the two READMEs above plus the four-locale home/architecture pages.
    for rel in (
        *(f"docs/{loc}/index.md" for loc in ("en", "zh", "ja", "ko")),
        *(f"docs/{loc}/contributing/architecture.md" for loc in ("en", "zh", "ja", "ko")),
    ):
        path = tmp_path / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(capability_text(rel, prose), encoding="utf-8")
    return tmp_path


def make_ini_tree(tmp_path):
    """A green tree where INI ships without a crosslib module and is declared in every surface."""
    root = make_tree(
        tmp_path,
        readme=INI_MARKER,
        readme_zh=INI_MARKER,
        released=INI_RELEASED,
        prose=INI_PROSE,
    )
    matrix = (root / "scripts" / "quality_matrix.py").read_text(encoding="utf-8")
    matrix = matrix.replace(
        'FormatRow("JSON Schema validation", None, None),',
        'FormatRow("JSON Schema validation", None, None),\n'
        '        FormatRow("INI", "pyrs-yaml-cli", None, fragment="ini", outward_format=True),',
    )
    (root / "scripts" / "quality_matrix.py").write_text(matrix, encoding="utf-8")
    return root


def run(root):
    return subprocess.run(
        [sys.executable, str(SCRIPT), "--root", str(root)],
        capture_output=True,
        check=False,
        text=True,
        encoding="utf-8",
        errors="replace",
    )


# ── the tree as it stands ────────────────────────────────────────────────────────


def test_the_live_tree_is_current():
    result = run(REPO_ROOT)
    assert result.returncode == 0, result.stdout + result.stderr


def test_the_gate_is_wired_into_the_hook_set():
    prek = (REPO_ROOT / "prek.toml").read_text(encoding="utf-8")
    assert "scripts/check_doc_freshness.py" in prek


# ── the drift that must bite ─────────────────────────────────────────────────────


def test_five_format_readme_from_v0_20_0_is_caught(tmp_path):
    """The exact outward drift: CSV/XML shipped but README still said five formats."""
    result = run(make_tree(tmp_path, readme=FIVE, readme_zh=FIVE))
    assert result.returncode == 1, result.stdout + result.stderr
    assert "missing ['csv', 'xml']" in result.stderr, result.stderr


def test_a_readme_format_never_released_is_caught(tmp_path):
    result = run(make_tree(tmp_path, released="<!-- released-formats: YAML, TOML -->"))
    assert result.returncode == 1
    assert "no release shipped" in result.stderr, result.stderr


def test_a_release_claiming_a_format_the_code_lacks_is_caught(tmp_path):
    result = run(
        make_tree(
            tmp_path,
            released="<!-- released-formats: YAML, TOML, JSON, JSONC, JSON5, CSV/TSV, XML, INI -->",
        )
    )
    assert result.returncode == 1
    assert "does not own" in result.stderr, result.stderr


def test_shipped_format_still_marked_in_progress_in_planned_is_caught(tmp_path):
    """The exact roadmap drift: CSV/TSV still 'In progress' under a shipped release."""
    result = run(
        make_tree(
            tmp_path,
            planned="| CSV/TSV reading and writing | In progress |\n",
        )
    )
    assert result.returncode == 1
    assert "marks a shipped format pending" in result.stderr, result.stderr


def test_no_scope_version_older_than_the_latest_release_is_caught(tmp_path):
    result = run(make_tree(tmp_path, scope="v0.20.0"))
    assert result.returncode == 1
    assert "already released" in result.stderr, result.stderr


def test_a_five_format_storefront_description_is_caught(tmp_path):
    """The storefront drift the markers could not see: PyPI still says five formats."""
    root = make_tree(tmp_path)
    (root / "pyproject.toml").write_text(
        storefront_text("pyproject.toml", "YAML, TOML, JSON, JSONC and JSON5 with round-trip support"),
        encoding="utf-8",
    )
    result = run(root)
    assert result.returncode == 1, result.stdout + result.stderr
    assert "pyproject.toml description omits shipped formats: ['csv', 'xml']" in result.stderr, result.stderr


def test_a_new_engine_without_a_storefront_update_is_caught(tmp_path):
    """Adding an engine moves the truth source; a stale storefront must redden too."""
    root = make_tree(tmp_path)
    matrix = (root / "scripts" / "quality_matrix.py").read_text(encoding="utf-8")
    matrix = matrix.replace(
        'FormatRow("JSON Schema validation", None, None),',
        'FormatRow("JSON Schema validation", None, None),\n        FormatRow("INI", "pyrs-ini", "ini"),',
    )
    (root / "scripts" / "quality_matrix.py").write_text(matrix, encoding="utf-8")
    result = run(root)
    assert result.returncode == 1
    assert "description omits shipped formats: ['ini']" in result.stderr, result.stderr


def test_a_missing_storefront_is_a_refusal_not_a_pass(tmp_path):
    root = make_tree(tmp_path)
    (root / "zensical.toml").unlink()
    result = run(root)
    assert result.returncode == 2
    assert "cannot measure" in result.stderr


def test_a_new_engine_without_a_readme_update_is_caught(gate, tmp_path):
    """Adding an engine to FORMAT_ROWS moves the truth source; the stale README must redden."""
    root = make_tree(tmp_path)
    matrix = (root / "scripts" / "quality_matrix.py").read_text(encoding="utf-8")
    matrix = matrix.replace(
        'FormatRow("JSON Schema validation", None, None),',
        'FormatRow("JSON Schema validation", None, None),\n        FormatRow("INI", "pyrs-ini", "ini"),',
    )
    (root / "scripts" / "quality_matrix.py").write_text(matrix, encoding="utf-8")
    assert gate.owned_families(root) >= {"ini"}
    result = run(root)
    assert result.returncode == 1
    assert "missing ['ini']" in result.stderr, result.stderr


@pytest.mark.parametrize("name", ["README.md", "README.zh-CN.md"])
def test_a_declared_ini_reddens_when_a_read_marker_drops_it(gate, tmp_path, name):
    """The blind spot this closes: INI ships, and a README that forgets it must redden the gate."""
    root = make_ini_tree(tmp_path)
    assert gate.owned_families(root) >= {"ini"}
    assert run(root).returncode == 0, "the fully declared tree must start green"

    path = root / name
    original = path.read_text(encoding="utf-8")
    path.write_text(original.replace(", INI", ""), encoding="utf-8")
    result = run(root)
    assert result.returncode == 1, result.stdout + result.stderr
    assert "missing ['ini']" in result.stderr, result.stderr

    path.write_text(original, encoding="utf-8")
    assert run(root).returncode == 0, "restoring the declaration must take the gate back to green"


def test_a_declared_ini_reddens_when_a_storefront_drops_it(tmp_path):
    """The storefront direction: PyPI prose that omits a shipped INI must redden the gate."""
    root = make_ini_tree(tmp_path)
    assert run(root).returncode == 0, "the fully declared tree must start green"

    path = root / "pyproject.toml"
    original = path.read_text(encoding="utf-8")
    path.write_text(original.replace("bidirectional INI and ", ""), encoding="utf-8")
    result = run(root)
    assert result.returncode == 1, result.stdout + result.stderr
    assert "pyproject.toml description omits shipped formats: ['ini']" in result.stderr, result.stderr

    path.write_text(original, encoding="utf-8")
    assert run(root).returncode == 0, "restoring the description must take the gate back to green"


# ── R5: capability qualifiers, derived from FORMAT_ROWS.writer ────────────────────


def test_r5_writer_families_are_derived_from_format_rows(gate, tmp_path):
    root = make_ini_tree(tmp_path)
    assert gate.writer_families(root) == {"yaml", "json", "toml", "csv", "xml", "ini"}
    matrix = (root / "scripts" / "quality_matrix.py").read_text(encoding="utf-8")
    matrix = matrix.replace(
        'FormatRow("INI", "pyrs-yaml-cli", None, fragment="ini", outward_format=True),',
        'FormatRow("INI", "pyrs-yaml-cli", None, fragment="ini", outward_format=True, writer=False),',
    )
    (root / "scripts" / "quality_matrix.py").write_text(matrix, encoding="utf-8")
    assert "ini" not in gate.writer_families(root)


@pytest.mark.parametrize(
    "bad_prose",
    [
        "read-only INI and read-only XML",
        "INI and XML read into the same AST without a writer in this slice",
        "XML has no writer, and no `to_xml` is provided",
        "INI 只读\uff0c本切片无 `to_ini`",
        "読み取り専用 INI、읽기 전용 INI",
    ],
)
def test_r5_a_read_only_claim_on_a_writer_family_is_caught(tmp_path, bad_prose):
    """The exact v0.20.3 drift: family names present, but the capability qualifier contradicts writer=True."""
    root = make_ini_tree(tmp_path)
    assert run(root).returncode == 0, "the fully declared tree must start green"

    path = root / "pyproject.toml"
    original = path.read_text(encoding="utf-8")
    path.write_text(original.replace("bidirectional INI and bidirectional XML", bad_prose), encoding="utf-8")
    result = run(root)
    assert result.returncode == 1, result.stdout + result.stderr
    assert "contradicts writer capabilities" in result.stderr, result.stderr

    path.write_text(original, encoding="utf-8")
    assert run(root).returncode == 0, "restoring the capability claim must take the gate back to green"


@pytest.mark.parametrize(
    "rel",
    ["pyproject.toml", "README.md", "docs/en/index.md", "docs/zh/contributing/architecture.md"],
)
def test_r5_dropping_the_bidirectional_claim_is_caught(tmp_path, rel):
    """Deleting the positive wording without adding a negative qualifier must still redden."""
    root = make_ini_tree(tmp_path)
    assert run(root).returncode == 0, "the fully declared tree must start green"

    path = root / rel
    original = path.read_text(encoding="utf-8")
    path.write_text(original.replace("bidirectional", ""), encoding="utf-8")
    result = run(root)
    assert result.returncode == 1, result.stdout + result.stderr
    assert "omits a positive bidirectional claim" in result.stderr, result.stderr

    path.write_text(original, encoding="utf-8")
    assert run(root).returncode == 0, "restoring the claim must take the gate back to green"


def test_r5_legitimate_read_only_contexts_stay_quiet(tmp_path):
    """`MergedView`, historical changelogs and the external `iniconfig` oracle are not format claims."""
    root = make_ini_tree(tmp_path)
    readme = root / "README.md"
    readme.write_text(
        readme.read_text(encoding="utf-8") + "\n`doc.merged()` returns a read-only `MergedView` over YAML.\n",
        encoding="utf-8",
    )
    changelog = root / "CHANGELOG.md"
    changelog.write_text(
        changelog.read_text(encoding="utf-8")
        + "\nHistorical note: the external `iniconfig` oracle is a read-only INI reader.\n",
        encoding="utf-8",
    )
    result = run(root)
    assert result.returncode == 0, result.stdout + result.stderr


def test_r5_a_writer_false_family_is_not_policed(tmp_path):
    """A `writer=False` family may honestly be described as read-only; only writer=True is gated."""
    root = make_ini_tree(tmp_path)
    matrix = (root / "scripts" / "quality_matrix.py").read_text(encoding="utf-8")
    matrix = matrix.replace(
        'FormatRow("INI", "pyrs-yaml-cli", None, fragment="ini", outward_format=True),',
        'FormatRow("INI", "pyrs-yaml-cli", None, fragment="ini", outward_format=True, writer=False),',
    )
    (root / "scripts" / "quality_matrix.py").write_text(matrix, encoding="utf-8")
    path = root / "pyproject.toml"
    path.write_text(
        path.read_text(encoding="utf-8").replace("bidirectional INI", "read-only INI"),
        encoding="utf-8",
    )
    result = run(root)
    assert result.returncode == 0, result.stdout + result.stderr


@pytest.mark.parametrize("rel", ["docs/en/index.md", "docs/zh/contributing/architecture.md"])
def test_r5_a_missing_capability_page_is_a_refusal_not_a_pass(tmp_path, rel):
    root = make_ini_tree(tmp_path)
    (root / rel).unlink()
    result = run(root)
    assert result.returncode == 2
    assert "cannot measure" in result.stderr


def test_r5_a_missing_capability_declaration_is_a_refusal_not_a_pass(tmp_path):
    root = make_ini_tree(tmp_path)
    (root / "zensical.toml").write_text('[project]\nsite_name = "pyrs-yaml"\n', encoding="utf-8")
    result = run(root)
    assert result.returncode == 2
    assert "cannot measure" in result.stderr


# ── the shapes that must stay quiet ─────────────────────────────────────────────


def test_a_current_tree_passes(gate, tmp_path):
    result = run(make_tree(tmp_path))
    assert result.returncode == 0, result.stdout + result.stderr


def test_a_historical_shipped_row_in_planned_is_allowed(gate, tmp_path):
    """A dated 'Shipped in vX' record is the ledger, not pending work."""
    result = run(
        make_tree(
            tmp_path,
            planned="| CSV/TSV | Shipped in v0.20.0 — a record of scope |\n",
        )
    )
    assert result.returncode == 0, result.stdout + result.stderr


def test_a_missing_marker_is_a_refusal_not_a_pass(gate, tmp_path):
    root = make_tree(tmp_path)
    (root / "README.md").write_text("no marker here\n", encoding="utf-8")
    result = run(root)
    assert result.returncode == 2
    assert "cannot measure" in result.stderr


def test_an_unreadable_source_is_a_refusal_not_a_pass(gate, tmp_path):
    root = make_tree(tmp_path)
    (root / "scripts" / "quality_matrix.py").unlink()
    result = run(root)
    assert result.returncode == 2
    assert "cannot measure" in result.stderr
