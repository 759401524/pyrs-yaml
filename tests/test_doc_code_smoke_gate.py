"""Gate the gate that runs the documentation's Python examples.

The four guide trees hold hundreds of examples that Markdown never executes, so the smoke
checker is only useful if it actually reaches all four locales, refuses an extension that
cannot answer the question, and distinguishes the four legitimate skip classes from drift.
This file measures each of those claims on synthetic pages and then on the shipped tree.

The CI assertion is here rather than in a workflow-only test because a gate nobody runs is a
report. The step belongs to `docs-gates`, after `maturin develop` and before the site build,
and deliberately not to the `prek` hook set: that job does not build the extension, so the
same check there would be red for a reason unrelated to the examples.
"""

from __future__ import annotations

import importlib.util
import os
import pathlib
import sys
from types import SimpleNamespace

import pytest
import yaml

import pyrs_yaml

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
CHECKER = REPO_ROOT / "scripts" / "check_doc_smoke.py"
CI = REPO_ROOT / ".github" / "workflows" / "ci.yml"

CLEAN = '```python\nassert pyrs_yaml.parse("a: 1\\n").to_yaml() == "a: 1\\n"\n```\n'
# The freshness tests inject a stub package to control the binary's date, so they need a block
# that measures the freshness decision without calling the package itself.
NEUTRAL = "```python\nassert 1 + 1 == 2\n```\n"

SKIPS = """```python title="pseudo-code"
def not_python(:
```

```python3
pyrs_yaml.parse_file("sample.yaml")
```

```py
doc = pyrs_yaml.parse("a: 1\\n")
doc.set("$.b.c", 2)  # YamlEditError: missing path
```

```python
print(defined_earlier_in_the_page)
```

```python
assert pyrs_yaml.parse("z: 9\\n").to_yaml() == "z: 9\\n"
```

    ```python title="indented example"
    assert y.parse("k: 1\\n").to_yaml() == "k: 1\\n"
    ```
"""


def _load():
    spec = importlib.util.spec_from_file_location("check_doc_smoke", CHECKER)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


@pytest.fixture(scope="module")
def checker():
    return _load()


def write_page(root: pathlib.Path, name: str, text: str, locale: str = "en") -> pathlib.Path:
    path = root / "docs" / locale / "guides" / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")
    return path


# ── the shipped tree ─────────────────────────────────────────────────────────────


def test_all_four_locales_run_and_the_tree_is_clean(checker):
    findings, stats = checker.check(REPO_ROOT, pyrs_yaml)
    assert findings == [], findings
    assert stats["blocks"] >= 400, stats
    assert sum(stats[f"locale_{name}"] for name in checker.LOCALES) == stats["blocks"], stats
    for locale in checker.LOCALES:
        assert stats[f"locale_{locale}"] > 0, stats


# ── the four skip classes and the namespace ─────────────────────────────────────


def test_each_refusal_class_is_counted_and_nothing_else_is_skipped(checker, tmp_path):
    write_page(tmp_path, "skips.md", SKIPS)
    findings, stats = checker.check(tmp_path, pyrs_yaml)
    assert findings == [], findings
    assert stats["blocks"] == 6, stats
    assert stats["executed"] == 2, stats
    assert stats["skip_pseudo"] == 1, stats
    assert stats["skip_side_effect"] == 1, stats
    assert stats["skip_expected"] == 1, stats
    assert stats["skip_dependency"] == 1, stats


def test_a_dependency_failure_is_not_counted_as_a_finding(checker, tmp_path):
    """`NameError` is the one exception class that says "this block needs earlier prose"."""
    write_page(tmp_path, "partial.md", "```python\nprint(defined_earlier_in_the_page)\n```\n")
    findings, stats = checker.check(tmp_path, pyrs_yaml)
    assert findings == [], findings
    assert stats["skip_dependency"] == 1 and stats["executed"] == 0, stats


# ── exit codes ───────────────────────────────────────────────────────────────────


def test_a_clean_run_reports_zero_findings(checker, tmp_path, capsys):
    write_page(tmp_path, "clean.md", CLEAN)
    assert checker.main(["--root", str(tmp_path)]) == 0
    out = capsys.readouterr().out
    assert "1 blocks across 4 locales" in out, out
    assert "0 finding(s)" in out, out


def test_a_failing_example_is_a_finding_named_by_file_and_line(checker, tmp_path, capsys):
    write_page(tmp_path, "broken.md", "```python\nassert 1 == 2\n```\n")
    assert checker.main(["--root", str(tmp_path)]) == 1
    err = capsys.readouterr().err
    assert "docs/en/guides/broken.md:2" in err, err
    assert "AssertionError" in err, err


def test_an_empty_scan_is_unmeasurable(checker, tmp_path, capsys):
    assert checker.main(["--root", str(tmp_path)]) == 2
    assert "no Python blocks found" in capsys.readouterr().err


def test_a_missing_extension_is_unmeasurable(checker, tmp_path, monkeypatch, capsys):
    write_page(tmp_path, "clean.md", CLEAN)

    def missing():
        raise ImportError("no native module")

    monkeypatch.setattr(checker, "load_package", missing)
    assert checker.main(["--root", str(tmp_path)]) == 2
    assert "extension is missing" in capsys.readouterr().err


def _workspace_with_extension(tmp_path: pathlib.Path) -> pathlib.Path:
    """A tree whose binary and compiled sources have controllable stamps."""
    binary = tmp_path / "python" / "pyrs_yaml" / "pyrs_yaml.pyd"
    binary.parent.mkdir(parents=True)
    binary.write_bytes(b"binary")
    src = tmp_path / "crates" / "pyrs-yaml" / "src" / "lib.rs"
    src.parent.mkdir(parents=True)
    src.write_text("pub fn bind() {}\n", encoding="utf-8")
    (tmp_path / "crates" / "pyrs-yaml" / "Cargo.toml").write_text('[package]\nname = "pyrs-yaml"\n', encoding="utf-8")
    for name in ("Cargo.toml", "Cargo.lock"):
        (tmp_path / name).write_text("", encoding="utf-8")
    return binary


def fake_package(binary: pathlib.Path) -> SimpleNamespace:
    return SimpleNamespace(pyrs_yaml=SimpleNamespace(__file__=str(binary)))


def stamp(root: pathlib.Path, relative: str, when: int) -> None:
    os.utime(root / relative, (when, when))


def test_a_stale_extension_refuses_instead_of_reporting_findings(checker, tmp_path, monkeypatch, capsys):
    write_page(tmp_path, "clean.md", NEUTRAL)
    binary = _workspace_with_extension(tmp_path)
    stamp(tmp_path, "crates/pyrs-yaml/src/lib.rs", 2_000)
    for relative in ("crates/pyrs-yaml/Cargo.toml", "Cargo.toml", "Cargo.lock"):
        stamp(tmp_path, relative, 1_000)
    os.utime(binary, (1_500, 1_500))
    monkeypatch.setattr(checker, "load_package", lambda: fake_package(binary))
    assert checker.main(["--root", str(tmp_path)]) == 2
    assert "predates 1 source file(s)" in capsys.readouterr().err


def test_a_fresh_extension_measures_the_same_workspace(checker, tmp_path, monkeypatch):
    write_page(tmp_path, "clean.md", NEUTRAL)
    binary = _workspace_with_extension(tmp_path)
    for relative in (
        "crates/pyrs-yaml/src/lib.rs",
        "crates/pyrs-yaml/Cargo.toml",
        "Cargo.toml",
        "Cargo.lock",
    ):
        stamp(tmp_path, relative, 2_000)
    os.utime(binary, (3_000, 3_000))
    monkeypatch.setattr(checker, "load_package", lambda: fake_package(binary))
    assert checker.main(["--root", str(tmp_path)]) == 0


# ── CI wiring ────────────────────────────────────────────────────────────────────


def test_the_gate_is_wired_after_the_extension_build():
    text = CI.read_text(encoding="utf-8")
    steps = yaml.safe_load(text)["jobs"]["docs-gates"]["steps"]
    build = next(
        index
        for index, step in enumerate(steps)
        if step.get("name") == "Build and install" and step.get("with", {}).get("command") == "develop"
    )
    gate = next(index for index, step in enumerate(steps) if "check_doc_smoke.py" in step.get("run", ""))
    site = next(index for index, step in enumerate(steps) if step.get("name") == "Build all four locales")
    assert build < gate < site, (build, gate, site)
    assert "uv run python scripts/check_doc_smoke.py" in steps[gate]["run"], steps[gate]
    # The hooks job has no compiled extension. A prek hook would be red there for an unrelated
    # reason, so the only place this check runs is the job that just built it.
    assert "check_doc_smoke.py" not in (REPO_ROOT / "prek.toml").read_text(encoding="utf-8")
