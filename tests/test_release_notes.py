"""GitHub Release notes come from the canonical changelog, not from PR titles.

`publish.yml` used `gh release create --generate-notes`, so v0.20.3 shipped 36 PR titles with
none of the C0/C1/C2 layered round-trip contract, the E-INI/E-XML error codes, or the v0.20.1
BREAKING migration. `scripts/release_notes.py` extracts the released block from CHANGELOG.md
so the GitHub Release, the deployed docs and the wheel metadata describe the same release.
"""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

import yaml

REPO_ROOT = Path(__file__).resolve().parent.parent
SCRIPT = REPO_ROOT / "scripts" / "release_notes.py"
CHANGELOG = REPO_ROOT / "CHANGELOG.md"
PUBLISH = REPO_ROOT / ".github" / "workflows" / "publish.yml"


def _run(tag: str, text: str | None = None, tmp_path: Path | None = None) -> tuple[int, str, str]:
    changelog = CHANGELOG
    if text is not None:
        assert tmp_path is not None
        changelog = tmp_path / "CHANGELOG.md"
        changelog.write_text(text, encoding="utf-8")
    proc = subprocess.run(
        [sys.executable, str(SCRIPT), "--tag", tag, "--changelog", str(changelog)],
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
    )
    return proc.returncode, proc.stdout, proc.stderr


def test_v0203_notes_carry_the_contract_and_not_the_fold_markup():
    rc, out, err = _run("v0.20.3")
    assert rc == 0, err
    assert out.startswith("### Summary\n\nINI and XML write-back")
    for token in ("C0", "C1", "C2", "E-INI-001", "E-XML-015", "DTD", "[DEFAULT]", "to_ini", "to_xml"):
        assert token in out, token
    for markup in ("<details", "</details>", "<summary>", "<!-- released-formats"):
        assert markup not in out, markup
    assert "## [v0.20.2]" not in out
    assert "### Added" in out and "### Fixed" in out


def test_version_without_v_prefix_resolves_the_same_block():
    rc, out, err = _run("0.20.3")
    assert rc == 0, err
    assert "### Summary" in out
    assert "### Added" in out


def test_earlier_released_block_still_extracts():
    rc, out, err = _run("v0.20.2")
    assert rc == 0, err
    assert "Wheel-leg publish fixes" in out
    assert "### Fixed" in out


def test_unknown_tag_exits_2_rather_than_publishing_empty_notes():
    rc, out, err = _run("v9.9.9")
    assert rc == 2
    assert not out
    assert "no released block" in err


def test_unfolded_block_exits_2(tmp_path: Path):
    text = CHANGELOG.read_text(encoding="utf-8").replace('<details markdown="1">', "<details>", 1)
    rc, out, err = _run("v0.20.3", text, tmp_path)
    assert rc == 2
    assert not out
    assert "not folded" in err


def test_empty_folded_block_exits_2(tmp_path: Path):
    text = (
        "## [Unreleased]\n\n"
        "## [v0.20.3] — 2026-12-25\n\n"
        '<details markdown="1">\n'
        "<summary>Empty release</summary>\n"
        "</details>\n"
    )
    rc, out, err = _run("v0.20.3", text, tmp_path)
    assert rc == 2
    assert not out
    assert "no section headings or entries" in err


def test_publish_wires_the_changelog_notes_generator():
    document = yaml.safe_load(PUBLISH.read_text(encoding="utf-8"))
    release = document["jobs"]["release"]
    step = next(s for s in release["steps"] if s.get("name") == "Create GitHub Release")
    run = str(step["run"])
    assert "--generate-notes" not in PUBLISH.read_text(encoding="utf-8")
    assert 'scripts/release_notes.py --tag "$TAG"' in run
    assert "--notes-file release-notes.md" in run
    assert "--verify-tag" in run
    assert str(step.get("if", "")) == "${{ startsWith(github.ref, 'refs/tags/') }}"
