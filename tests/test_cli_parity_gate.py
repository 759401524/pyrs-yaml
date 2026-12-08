"""Falsify the CLI parity gate, and pin its refusal shapes.

The drift this locks was measured, not hypothesised: `docs/*/guides/pyq.md` documented
`pyq validate --schema`, which pyq has never had, and its Scope table credited the
Python CLI with `append`/`insert`, which only pyq implements - both while the whole
documentation gate set stayed green, because nothing compared the two verb surfaces.
Every case below is built on a synthetic tree whose two sources of truth are real,
parseable `app.py` and `lib.rs` files read by the same readers the production gate
uses; neither cyclopts nor cargo is needed.
"""

from __future__ import annotations

import contextlib
import importlib.util
import io
import pathlib
import re
import subprocess
import sys

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
SCRIPT = REPO_ROOT / "scripts" / "check_cli_parity.py"


def load_script():
    """Import the gate as a module so the whitelist-drift case can vary its constants."""
    spec = importlib.util.spec_from_file_location("check_cli_parity", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)  # a 3.8-incompatible annotation raises here
    return module


MODULE = load_script()
# A *current* synthetic tree: each side holds the shared verbs plus its own whitelist.
PY_SURFACE = sorted(MODULE.SHARED | MODULE.PYTHON_ONLY)
RUST_SURFACE = sorted(MODULE.SHARED | MODULE.RUST_ONLY)
ALL_VERBS = sorted(MODULE.SHARED | MODULE.PYTHON_ONLY | MODULE.RUST_ONLY)


def camel(verb: str) -> str:
    """`sort-keys` -> `SortKeys`: the variant name clap kebab-cases back into a verb."""
    return "".join(part.capitalize() for part in verb.split("-"))


def app_py_source(verbs) -> str:
    """A parseable app.py: one named `@app.command` per verb, like the real one."""
    blocks = [
        '@app.command(name="{v}")\ndef {fn}(\n    file: str = "-",\n) -> None:\n    """Fake {v}."""\n\n\n'.format(
            v=verb, fn=verb.replace("-", "_")
        )
        for verb in sorted(verbs)
    ]
    return '"""Pseudo CLI app."""\n\nfrom cyclopts import App\n\napp = App(name="pseudo-yaml")\n\n' + "".join(blocks)


def lib_rs_source(verbs) -> str:
    """A parseable lib.rs: one clap variant per verb, like the real one."""
    blocks = [
        f"    /// Fake {verb}.\n    {camel(verb)} {{\n        file: Option<PathBuf>,\n    }},\n"
        for verb in sorted(verbs)
    ]
    return (
        "//! pseudo pyq\n\nuse clap::Subcommand;\n\n"
        "#[derive(Subcommand)]\npub enum Command {\n" + "".join(blocks) + "}\n"
    )


def make_tree(tmp_path, *, py_verbs=None, rust_verbs=None) -> pathlib.Path:
    """Build a tree whose two CLI surfaces pass the gate by default."""
    if py_verbs is None:
        py_verbs = set(PY_SURFACE)
    if rust_verbs is None:
        rust_verbs = set(RUST_SURFACE)
    app_py = tmp_path / "python" / "pyrs_yaml" / "cli" / "app.py"
    app_py.parent.mkdir(parents=True, exist_ok=True)
    app_py.write_text(app_py_source(py_verbs), encoding="utf-8")
    lib_rs = tmp_path / "crates" / "pyrs-yaml-cli" / "src" / "lib.rs"
    lib_rs.parent.mkdir(parents=True, exist_ok=True)
    lib_rs.write_text(lib_rs_source(rust_verbs), encoding="utf-8")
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
    assert "OK: 13 shared verbs aligned" in result.stdout, result.stdout


# ── the drift that must bite ──────────────────────────────────────────────────────


def test_a_python_side_missing_shared_verb_is_caught(tmp_path):
    """Exactly the pyq.md Scope-table failure, seen from the other side."""
    result = run(make_tree(tmp_path, py_verbs=set(ALL_VERBS) - {"set"}))
    assert result.returncode == 1, result.stdout + result.stderr
    assert "shared verb `set` missing from the Python CLI" in result.stderr, result.stderr
    assert "implement it there, or move it out of SHARED" in result.stderr, result.stderr


def test_a_rust_side_missing_shared_verb_is_caught(tmp_path):
    result = run(make_tree(tmp_path, rust_verbs=set(ALL_VERBS) - {"get"}))
    assert result.returncode == 1, result.stdout + result.stderr
    assert "shared verb `get` missing from pyq" in result.stderr, result.stderr


def test_an_unregistered_new_verb_is_caught(tmp_path):
    """A verb on one side with no registration must name the registration, not just fail."""
    result = run(make_tree(tmp_path, rust_verbs=set(RUST_SURFACE) | {"to-yaml"}))
    assert result.returncode == 1, result.stdout + result.stderr
    assert "unregistered verb `to-yaml` (seen on: pyq)" in result.stderr, result.stderr
    assert "register it in PYTHON_ONLY or RUST_ONLY" in result.stderr, result.stderr


def test_a_one_sided_verb_missing_from_the_whitelist_is_caught(tmp_path, monkeypatch):
    """Dropping `completion` from RUST_ONLY must make the same real pyq a finding.

    The whitelist lives in script constants, so this case varies them in-process rather
    than through a synthetic tree: the tree is fully current, the registration is not.
    """
    root = make_tree(tmp_path)
    monkeypatch.setattr(MODULE, "RUST_ONLY", MODULE.RUST_ONLY - {"completion"})
    recorded = io.StringIO()
    with contextlib.redirect_stderr(recorded):
        code = MODULE.main(["--root", str(root)])
    assert code == 1, recorded.getvalue()
    assert "unregistered verb `completion` (seen on: pyq)" in recorded.getvalue(), recorded.getvalue()


def test_a_python_only_verb_implemented_in_rust_is_caught(tmp_path, monkeypatch):
    """The reverse registration error: a declared-python-only verb pyq also has."""
    root = make_tree(tmp_path)
    monkeypatch.setattr(MODULE, "PYTHON_ONLY", MODULE.PYTHON_ONLY | {"append"})
    monkeypatch.setattr(MODULE, "RUST_ONLY", MODULE.RUST_ONLY - {"append"})
    recorded = io.StringIO()
    with contextlib.redirect_stderr(recorded):
        code = MODULE.main(["--root", str(root)])
    assert code == 1, recorded.getvalue()
    assert "`append` is declared python-only but pyq implements it" in recorded.getvalue(), recorded.getvalue()


def test_a_whitelisted_verb_absent_from_its_side_is_caught(tmp_path):
    """Declaring a verb python-only while app.py stops registering it is drift too."""
    result = run(make_tree(tmp_path, py_verbs=set(PY_SURFACE) - {"compliance"}))
    assert result.returncode == 1, result.stdout + result.stderr
    assert (
        "whitelist drift: `compliance` is declared python-only but the Python CLI does not register it" in result.stderr
    ), result.stderr


def test_a_bare_app_command_decorator_is_derived():
    """`@app.command` without a name is named after the function, underscores as hyphens."""
    source = (
        '"""Pseudo CLI app."""\n\nfrom cyclopts import App\n\napp = App(name="pseudo-yaml")\n\n'
        '@app.command\ndef sort_keys(\n    file: str = \'-\',\n) -> None:\n    """Fake."""\n'
    )
    assert MODULE.python_verbs_from_source(source) == frozenset({"sort-keys"})


# ── the static-vs-live cross-check ────────────────────────────────────────────────


class _FakeApp:
    """A stand-in cyclopts App: only the `_commands` table matters to the derivation."""

    def __init__(self, names):
        self._commands = {name: object() for name in names}


class _FakeModule:
    """The `pyrs_yaml.cli` module as the derivation sees it: a package attribute `app`."""

    def __init__(self, app):
        self.app = app


def _install_fake_live_channel(monkeypatch, names):
    """Route the live derivation to a fake App, so the branch is testable without cyclopts.

    The real channel is exercised every time the live gate runs in the dev venv; here the
    fake keeps the falsification runnable on matrix legs that do not install the cli extra
    (the same reason `tests/test_cli_binding_parity.py` skips its fixture).
    """
    fake_app = _FakeApp(names)
    monkeypatch.setattr(MODULE.importlib.util, "find_spec", lambda _name: object())
    monkeypatch.setattr(MODULE.importlib, "import_module", lambda _name: _FakeModule(fake_app))
    return fake_app


def _static_repo_verbs():
    source = (REPO_ROOT / "python" / "pyrs_yaml" / "cli" / "app.py").read_text(encoding="utf-8")
    return MODULE.python_verbs_from_source(source)


def test_the_registered_app_disagreeing_with_app_py_is_caught(monkeypatch):
    """QA's construction: a `@app.command` line in app.py that cyclopts never registered.

    The cross-check runs only on the default root - a synthetic `--root` tree is not the
    tree the installed package was built from - so this drives `main()` over the real
    repository with the live channel faked to a registry holding one ghost verb plus the
    pseudo-commands the real App carries and the derivation must filter out.
    """
    static = _static_repo_verbs()
    assert static, "this test's premise changed: the real app.py no longer parses"
    _install_fake_live_channel(monkeypatch, sorted(static | {"ghost", "--help"}))
    recorded = io.StringIO()
    with contextlib.redirect_stderr(recorded):
        code = MODULE.main([])
    assert code == 1, recorded.getvalue()
    message = recorded.getvalue()
    assert "app.py decorators and the registered cyclopts App disagree" in message, message
    assert "ghost" in message, message
    assert "--help" not in message.split("live=")[1], "pseudo-commands must be filtered out"


def test_the_registered_app_agreeing_with_app_py_passes(monkeypatch):
    """The positive half of the branch: static and live agreeing reads as a pass."""
    static = _static_repo_verbs()
    _install_fake_live_channel(monkeypatch, sorted(static))
    recorded = io.StringIO()
    with contextlib.redirect_stdout(recorded):
        code = MODULE.main([])
    assert code == 0, recorded.getvalue()
    assert "OK: 13 shared verbs aligned" in recorded.getvalue(), recorded.getvalue()


# ── the shapes that are refusals, never passes ────────────────────────────────────


def test_an_unparsable_rust_source_is_a_refusal(tmp_path):
    root = make_tree(tmp_path)
    (root / "crates" / "pyrs-yaml-cli" / "src" / "lib.rs").write_text("this is not rust", encoding="utf-8")
    result = run(root)
    assert result.returncode == 2, result.stdout + result.stderr
    assert "cannot measure" in result.stderr, result.stderr


def test_a_missing_rust_source_is_a_refusal(tmp_path):
    root = make_tree(tmp_path)
    (root / "crates" / "pyrs-yaml-cli" / "src" / "lib.rs").unlink()
    result = run(root)
    assert result.returncode == 2, result.stdout + result.stderr
    assert "cannot measure" in result.stderr, result.stderr
    assert "lib.rs" in result.stderr, result.stderr


def test_an_unclosed_command_enum_is_a_refusal(tmp_path):
    """An enum whose braces never balance must stop the gate, not yield a prefix of the verbs."""
    root = make_tree(tmp_path)
    lib_rs = root / "crates" / "pyrs-yaml-cli" / "src" / "lib.rs"
    lib_rs.write_text(lib_rs_source(ALL_VERBS).replace("}\n", "", 1), encoding="utf-8")
    result = run(root)
    assert result.returncode == 2, result.stdout + result.stderr
    assert "never closes" in result.stderr, result.stderr


def test_an_unmeasurable_python_source_is_a_refusal(tmp_path):
    """An app.py with no registrations cannot be measured on this bare interpreter."""
    root = make_tree(tmp_path)
    app_py = root / "python" / "pyrs_yaml" / "cli" / "app.py"
    app_py.write_text('"""No commands."""\n', encoding="utf-8")
    result = run(root)
    assert result.returncode == 2, result.stdout + result.stderr
    assert "cannot measure" in result.stderr, result.stderr


# ── the hook that makes the gate mandatory ────────────────────────────────────────


def test_the_hook_is_wired():
    prek = (REPO_ROOT / "prek.toml").read_text(encoding="utf-8")
    hooks = re.findall(r"\[\[repos\.hooks\]\](.*?)(?=\[\[|\Z)", prek, re.S)
    assert hooks, "no [[repos.hooks]] blocks found: the config shape changed"
    hook = next((body for body in hooks if 'id = "cli-parity"' in body), None)
    assert hook, "the cli-parity hook is gone"
    assert "python scripts/check_cli_parity.py" in hook, hook
    assert "pass_filenames = false" in hook, hook
    files = re.search(r'files\s*=\s*"([^"]+)"', hook)
    assert files, "the hook declares no `files` pattern"
    pattern = re.compile(files.group(1).encode("utf-8").decode("unicode_escape"))
    governed = [
        "python/pyrs_yaml/cli/app.py",
        "crates/pyrs-yaml-cli/src/lib.rs",
        "pyproject.toml",
        "scripts/check_cli_parity.py",
        "prek.toml",
    ]
    for rel in governed:
        assert pattern.match(rel), f"the hook does not fire on {rel}"
    others = [
        "README.md",
        "crates/pyrs-yaml-core/src/lib.rs",
        "python/pyrs_yaml/__init__.py",
        "tests/test_cli_parity_gate.py",
        "scripts/check_doc_smoke.py",
    ]
    for rel in others:
        assert not pattern.match(rel), f"the hook fires on {rel}"
