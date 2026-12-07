"""Falsify the architecture freshness gate, and pin its refusal shapes.

The exact drift this locks was measured on `d1dae6e43`: ten workspace members, while all four
`contributing/architecture.md` pages still described two crates. A gate that only compared the
four locales with each other would have passed that state, so every case below is built on a
synthetic tree whose truth source is a real, parseable root `Cargo.toml` read by the same reader
the production gate uses.
"""

from __future__ import annotations

import pathlib
import re
import subprocess
import sys

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
SCRIPT = REPO_ROOT / "scripts" / "check_architecture_freshness.py"
LOCALES = ("en", "zh", "ja", "ko")
ALL_10 = (
    "pyrs-ast",
    "pyrs-event",
    "pyrs-schema",
    "pyrs-csv",
    "pyrs-xml",
    "pyrs-json",
    "pyrs-toml",
    "pyrs-yaml-core",
    "pyrs-yaml",
    "pyrs-yaml-cli",
)
MARKER_LINE = "<!-- workspace-crates: {crates} -->"
FRONTMATTER = "\n".join(
    [
        "---",
        "title: Architecture",
        "description: A synthetic page for the architecture freshness gate.",
        "tags:",
        "  - docs",
        "status: new",
        "---",
    ]
)


def write_lf(path: pathlib.Path, text: str) -> None:
    """`Path.write_text(..., newline=)` is 3.10+; `Path.open` has taken it since 3.5."""
    with path.open("w", encoding="utf-8", newline="\n") as handle:
        handle.write(text)


def crate_tree(members) -> str:
    """A body that names every member twice: once as a tree, once as a table row."""
    return "\n".join(
        [
            "crates/",
            *[f"├── {name}/" for name in members],
            "",
            "| Crate | Role |",
            "|:--|:--|",
            *[f"| `{name}` | one layer of the engine |" for name in members],
        ]
    )


def make_tree(tmp_path, *, members=ALL_10, markers=None, bodies=None):
    """Build a tree with a parseable manifest and four pages that pass both rules by default.

    `markers` and `bodies` are sparse per-locale overrides. A `None` marker omits the line
    altogether; a marker value of `""` writes an empty declaration. Keeping the declared set
    pinned to `ALL_10` while `members` controls the truth source is what lets a test move the
    manifest alone and observe the drift.
    """
    manifest = '[workspace]\nmembers = [{}]\nresolver = "2"\n'.format(", ".join(f'"{name}"' for name in members))
    write_lf(tmp_path / "Cargo.toml", manifest)
    for locale in LOCALES:
        declared = ", ".join(ALL_10)
        if markers is not None and locale in markers:
            declared = markers[locale]
        body = crate_tree(ALL_10)
        if bodies is not None and locale in bodies:
            body = bodies[locale]
        chunks = [FRONTMATTER, ""]
        if declared is not None:
            chunks.extend([MARKER_LINE.format(crates=declared), ""])
        chunks.extend(["## Architecture", "", body, ""])
        page = tmp_path / "docs" / locale / "contributing" / "architecture.md"
        page.parent.mkdir(parents=True, exist_ok=True)
        write_lf(page, "\n".join(chunks))
    return tmp_path


def run(root):
    return subprocess.run(
        [sys.executable, str(SCRIPT), "--root", str(root)],
        capture_output=True,
        check=False,
        text=True,
        encoding="utf-8",
        errors="replace",
    )


# ── the current tree, and the fully current synthetic control ─────────────────────


def test_the_live_tree_is_current():
    result = run(REPO_ROOT)
    assert result.returncode == 0, result.stdout + result.stderr


def test_a_synthetic_current_tree_passes(tmp_path):
    result = run(make_tree(tmp_path))
    assert result.returncode == 0, result.stdout + result.stderr


# ── the drift that must bite ──────────────────────────────────────────────────────


def test_the_original_two_crate_declaration_is_caught(tmp_path):
    """The exact state on the head this gate was written against: two crates named, eight absent."""
    stale = {"locale": "pyrs-yaml-core, pyrs-yaml"}
    result = run(make_tree(tmp_path, markers={loc: stale["locale"] for loc in LOCALES}))
    assert result.returncode == 1, result.stdout + result.stderr
    missing = sorted(set(ALL_10) - {"pyrs-yaml-core", "pyrs-yaml"})
    assert len(missing) == 8
    assert f"missing {missing}" in result.stderr, result.stderr


def test_a_new_workspace_crate_without_a_page_update_is_caught(tmp_path):
    root = make_tree(tmp_path, members=(*ALL_10, "pyrs-ini"))
    result = run(root)
    assert result.returncode == 1, result.stdout + result.stderr
    assert "missing ['pyrs-ini']" in result.stderr, result.stderr
    for locale in LOCALES:
        assert f"docs/{locale}/contributing/architecture.md" in result.stderr


def test_a_removed_workspace_crate_leaves_a_stale_marker(tmp_path):
    root = make_tree(tmp_path, members=ALL_10[:-1])
    result = run(root)
    assert result.returncode == 1, result.stdout + result.stderr
    assert "extra ['pyrs-yaml-cli']" in result.stderr, result.stderr


def test_a_single_locale_drift_names_only_that_locale(tmp_path):
    """A ja-only edit is a finding about ja; an all-locale complaint would be a false accusation."""
    root = make_tree(tmp_path, markers={"ja": "pyrs-ast"})
    result = run(root)
    assert result.returncode == 1, result.stdout + result.stderr
    assert "docs/ja/contributing/architecture.md" in result.stderr, result.stderr
    for locale in ("en", "zh", "ko"):
        assert f"docs/{locale}/contributing/architecture.md" not in result.stderr, result.stderr


def test_a_marker_updated_without_a_body_update_is_caught(tmp_path):
    """R2: the declaration is already current, but the reader still sees a two-crate tree."""
    two_crate_body = "crates/\n├── pyrs-yaml-core/\n└── pyrs-yaml/\n"
    root = make_tree(tmp_path, bodies={loc: two_crate_body for loc in LOCALES})
    result = run(root)
    assert result.returncode == 1, result.stdout + result.stderr
    assert "body does not name" in result.stderr, result.stderr
    for locale in LOCALES:
        assert f"R2 docs/{locale}/contributing/architecture.md" in result.stderr


def test_a_prefix_overlapping_crate_cannot_be_borrowed(tmp_path):
    """R2 must not let `pyrs-yaml-core` and `pyrs-yaml-cli` stand in for `pyrs-yaml`."""
    without_binding = [name for name in ALL_10 if name != "pyrs-yaml"]
    assert "pyrs-yaml-core" in without_binding and "pyrs-yaml-cli" in without_binding
    root = make_tree(tmp_path, bodies={loc: crate_tree(without_binding) for loc in LOCALES})
    result = run(root)
    assert result.returncode == 1, result.stdout + result.stderr
    assert "body does not name ['pyrs-yaml']" in result.stderr, result.stderr
    for locale in LOCALES:
        assert f"R2 docs/{locale}/contributing/architecture.md" in result.stderr


def test_two_markers_on_one_line_are_a_refusal(tmp_path):
    """Two declarations on one physical line are still two declarations."""
    root = make_tree(tmp_path)
    page = root / "docs" / "en" / "contributing" / "architecture.md"
    text = page.read_text(encoding="utf-8")
    marker = MARKER_LINE.format(crates=", ".join(ALL_10))
    write_lf(page, text.replace(marker, marker + marker))
    result = run(root)
    assert result.returncode == 2, result.stdout + result.stderr
    assert "cannot measure" in result.stderr, result.stderr
    assert "found 2" in result.stderr, result.stderr


# ── the shapes that are refusals, never passes ────────────────────────────────────


def test_a_missing_marker_is_a_refusal(tmp_path):
    root = make_tree(tmp_path, markers={"en": None})
    result = run(root)
    assert result.returncode == 2, result.stdout + result.stderr
    assert "cannot measure" in result.stderr, result.stderr
    assert "found 0" in result.stderr, result.stderr


def test_a_marker_inside_a_fence_is_not_a_declaration(tmp_path):
    """A quoted marker in a code sample is documentation, not the machine-readable claim."""
    root = make_tree(tmp_path)
    page = root / "docs" / "en" / "contributing" / "architecture.md"
    text = page.read_text(encoding="utf-8")
    marker = MARKER_LINE.format(crates=", ".join(ALL_10))
    write_lf(page, text.replace(marker, f"```text\n{marker}\n```"))
    result = run(root)
    assert result.returncode == 2, result.stdout + result.stderr
    assert "cannot measure" in result.stderr, result.stderr
    assert "outside code fences" in result.stderr, result.stderr


def test_an_unreadable_manifest_is_a_refusal(tmp_path):
    root = make_tree(tmp_path)
    (root / "Cargo.toml").unlink()
    result = run(root)
    assert result.returncode == 2, result.stdout + result.stderr
    assert "cannot measure" in result.stderr, result.stderr


def test_an_unparsable_manifest_is_a_refusal(tmp_path):
    root = make_tree(tmp_path)
    write_lf(root / "Cargo.toml", "[workspace\nmembers = [")
    result = run(root)
    assert result.returncode == 2, result.stdout + result.stderr
    assert "cannot measure" in result.stderr, result.stderr


def test_a_missing_locale_page_is_a_refusal(tmp_path):
    root = make_tree(tmp_path)
    (root / "docs" / "ja" / "contributing" / "architecture.md").unlink()
    result = run(root)
    assert result.returncode == 2, result.stdout + result.stderr
    assert "cannot measure" in result.stderr, result.stderr
    assert "docs/ja/contributing/architecture.md" in result.stderr, result.stderr


def test_empty_members_is_a_refusal(tmp_path):
    """An empty gate must not answer green over a workspace whose members it never read."""
    root = make_tree(tmp_path)
    write_lf(root / "Cargo.toml", "[workspace]\nmembers = []\n")
    result = run(root)
    assert result.returncode == 2, result.stdout + result.stderr
    assert "cannot measure" in result.stderr, result.stderr
    assert "no workspace members" in result.stderr, result.stderr


# ── the hook that makes the gate mandatory ────────────────────────────────────────


def test_the_hook_is_wired():
    prek = (REPO_ROOT / "prek.toml").read_text(encoding="utf-8")
    hooks = re.findall(r"\[\[repos\.hooks\]\](.*?)(?=\[\[|\Z)", prek, re.S)
    assert hooks, "no [[repos.hooks]] blocks found: the config shape changed"
    hook = next((body for body in hooks if 'id = "architecture-crate-freshness"' in body), None)
    assert hook, "the architecture-crate-freshness hook is gone"
    assert "python scripts/check_architecture_freshness.py" in hook, hook
    assert "pass_filenames = false" in hook, hook
    files = re.search(r'files\s*=\s*"([^"]+)"', hook)
    assert files, "the hook declares no `files` pattern"
    # The captured text is a TOML basic string: `\\.` means `\.` in the regex. Passing it
    # through undecoded would match a literal backslash instead of a filename.
    pattern = re.compile(files.group(1).encode("utf-8").decode("unicode_escape"))
    governed = [
        "Cargo.toml",
        *[f"docs/{locale}/contributing/architecture.md" for locale in LOCALES],
        "scripts/check_architecture_freshness.py",
    ]
    for rel in governed:
        assert pattern.match(rel), f"the hook does not fire on {rel}"
    others = [
        "README.md",
        "docs/en/index.md",
        "docs/en/changelog.md",
        "docs/dev/boundaries.md",
        "crates/pyrs-ast/Cargo.toml",
        "tests/test_architecture_freshness_gate.py",
        "prek.toml",
    ]
    for rel in others:
        assert not pattern.match(rel), f"the hook fires on {rel}"
