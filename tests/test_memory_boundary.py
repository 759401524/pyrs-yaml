"""The declared memory-safety boundary is measured in both directions, and its invariants bite.

`scripts/check_memory_boundary.py` + `.ci/memory-boundary.json` turn the tree's unsafe
surface into a measured contract, the same way `scripts/quality_matrix.py` +
`.ci/quality-holes.json` turn the quality defence into one. This module is the executable
half: it proves the checker fails on every drift shape (a new unsafe block, a removed
one, a broken invariant, an identity key used while the GIL is released, an unmeasurable
root), and it proves the three source-level invariants that justify unsafe elsewhere are
really doing the work rather than merely being written down.

The `VALIDATOR_CACHE` check is a runtime negative control, not a grep: a weak reference to
a schema passed to `YamlDocument.validate()` must stay alive after the caller drops it,
because `original: Py<PyAny>` is what stops that address from being recycled underneath a
live `ValidatorKey::Id` entry. `YamlStream`'s `'static` parser lifetime is exercised by
iterating and closing a stream, so the ownership chain in `streaming.rs` is under test.
"""

from __future__ import annotations

import gc
import importlib.util
import io
import json
import pathlib
import subprocess
import sys
import weakref

import pytest

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
CHECKER = REPO_ROOT / "scripts" / "check_memory_boundary.py"
REGISTRY = REPO_ROOT / ".ci" / "memory-boundary.json"


def _load_checker():
    spec = importlib.util.spec_from_file_location("check_memory_boundary", CHECKER)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def _run_checker(root: pathlib.Path) -> tuple[int, str, str]:
    local_registry = root / ".ci" / "memory-boundary.json"
    registry = local_registry if local_registry.is_file() else REGISTRY
    command = [sys.executable, str(CHECKER), "--root", str(root), "--registry", str(registry)]
    proc = subprocess.run(command, capture_output=True, text=True, check=False)
    return proc.returncode, proc.stdout, proc.stderr


@pytest.fixture(scope="module")
def registry():
    return json.loads(REGISTRY.read_text(encoding="utf-8"))


@pytest.fixture(scope="module")
def measured(registry):
    return _load_checker().measure(REPO_ROOT, registry)


def test_measured_boundary_matches_the_registry(measured, registry):
    assert measured["unregistered"] == []
    assert measured["missing"] == []
    assert measured["invariant_failures"] == []
    assert measured["detached_identity"] == []
    assert measured["measured_blocks"] == len(registry["unsafe_blocks"])
    assert measured["measured_invariants"] == len(registry["invariants"])


def test_registry_entries_are_actionable(registry):
    for entry in registry["unsafe_blocks"]:
        assert entry["safety"].strip(), entry["id"]
        assert entry["covered_by"].strip(), entry["id"]
        assert entry["primitive"] in {"sse2-loadu", "pointer-alias", "mmap"}
    for entry in registry["invariants"]:
        assert entry["checks"], entry["id"]
        assert entry["why"].strip(), entry["id"]
        assert entry["exit"].strip(), entry["id"]


def _synthetic_root(tmp_path: pathlib.Path, registry: dict) -> pathlib.Path:
    """Build a minimal tree whose measured boundary equals the real registry.

    Invariant files are copied verbatim; unsafe anchors live in separate synthetic
    files so the two halves of the contract cannot interfere with each other.
    """
    root = tmp_path / "repo"
    (root / ".ci").mkdir(parents=True)
    for invariant in registry["invariants"]:
        for check in invariant["checks"]:
            src = REPO_ROOT / check["file"]
            dst = root / check["file"]
            dst.parent.mkdir(parents=True, exist_ok=True)
            text = src.read_text(encoding="utf-8")
            if dst.suffix == ".rs":
                # Invariant files are copied for their tokens only; their real
                # unsafe blocks are represented by the synthetic anchors below.
                text = text.replace("unsafe {", "{")
            dst.write_text(text, encoding="utf-8")

    synthetic = json.loads(json.dumps(registry))
    file_map: dict[str, str] = {}
    for entry in synthetic["unsafe_blocks"]:
        original = entry["file"]
        if original not in file_map:
            file_map[original] = f"crates/synthetic/src/anchor_{len(file_map)}.rs"
        entry["file"] = file_map[original]
    by_file: dict[str, dict[str, int]] = {}
    for entry in synthetic["unsafe_blocks"]:
        functions = by_file.setdefault(entry["file"], {})
        functions[entry["function"]] = max(functions.get(entry["function"], 0), entry["ordinal"])
    for rel, functions in by_file.items():
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        lines = []
        for fn, ordinal in functions.items():
            lines.append(f"fn {fn}() {{")
            for _ in range(ordinal):
                lines.append("    unsafe { }")
            lines.append("}")
        path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    (root / ".ci" / "memory-boundary.json").write_text(json.dumps(synthetic, indent=2), encoding="utf-8")
    return root


def test_an_unregistered_unsafe_block_is_a_hole(tmp_path, registry):
    root = _synthetic_root(tmp_path, registry)
    code, _out, err = _run_checker(root)
    assert code == 0, err
    path = root / "crates" / "synthetic" / "src" / "anchor_0.rs"
    path.write_text(path.read_text(encoding="utf-8") + "\nfn intruder() { unsafe { } }\n", encoding="utf-8")
    code, _out, err = _run_checker(root)
    assert code == 1
    assert "unregistered unsafe block" in err
    assert "intruder#1" in err


def test_a_removed_registered_block_is_a_hole_in_both_directions(tmp_path, registry):
    root = _synthetic_root(tmp_path, registry)
    rel = "crates/synthetic/src/anchor_0.rs"
    path = root / rel
    text = path.read_text(encoding="utf-8")
    path.write_text(text.replace("unsafe { }", "{ }", 1), encoding="utf-8")
    code, _out, err = _run_checker(root)
    assert code == 1
    assert "declared block no longer present" in err
    assert rel in err


def test_a_broken_invariant_is_a_hole(tmp_path, registry):
    root = _synthetic_root(tmp_path, registry)
    invariant = next(i for i in registry["invariants"] if i["id"] == "invariant:mmap-opt-in")
    check = invariant["checks"][0]
    path = root / check["file"]
    path.write_text(path.read_text(encoding="utf-8").replace(check["token"], "removed"), encoding="utf-8")
    code, _out, err = _run_checker(root)
    assert code == 1
    assert "broken invariant" in err
    assert invariant["id"] in err


def test_an_identity_key_inside_detach_is_a_hole(tmp_path, registry):
    root = _synthetic_root(tmp_path, registry)
    path = root / "crates" / "pyrs-yaml" / "src" / "py" / "direct_dump.rs"
    path.write_text(
        path.read_text(encoding="utf-8")
        + "\nfn leak(py: Python) { py.detach(|| { let _ = obj.as_ptr() as usize; }); }\n",
        encoding="utf-8",
    )
    code, _out, err = _run_checker(root)
    assert code == 1
    assert "identity key inside py.detach" in err


def test_a_root_that_cannot_be_measured_is_never_a_pass(tmp_path):
    code, _out, err = _run_checker(tmp_path / "missing")
    assert code == 2
    assert "no crates directory" in err


def test_validator_cache_pins_identity_keys_against_aba():
    """The strong reference behind `original: Py<PyAny>` must outlive the caller's schema."""
    import pyrs_yaml

    class WeakRefDict(dict):
        """A dict subclass so weakref can observe whether the cache still pins it."""

    schema = WeakRefDict({"type": "object", "properties": {"name": {"type": "string"}}})
    doc = pyrs_yaml.parse("name: ok")
    doc.validate(schema)  # miss: warms VALIDATOR_CACHE under ValidatorKey::Id(id(schema))
    ref = weakref.ref(schema)
    assert ref() is schema
    del schema
    gc.collect()
    assert ref() is not None, "VALIDATOR_CACHE dropped the strong ref; its Id key can now suffer ABA"


def test_stream_ownership_chain_survives_iteration_and_close():
    """Exercise YamlStream's manual 'static parser proof through normal use and early close."""
    import pyrs_yaml

    stream = pyrs_yaml.YAML().load_stream(io.StringIO("a: 1\n---\nb: 2\n---\nc: 3\n"))
    first = next(stream)
    assert isinstance(first, dict) and first["type"] == "stream_start"
    stream.close()
    with pytest.raises(StopIteration):
        next(stream)

    partial = pyrs_yaml.YAML().load_stream(io.StringIO("a: 1\n---\nb: 2\n"))
    assert next(partial)["type"] == "stream_start"
    del partial  # Drop mid-iteration: BufferedInput must be dropped with the parser.
    gc.collect()


# ── the CI leg cannot quietly stop asking ──────────────────────────────────────────

MIRI_TESTS = {
    "crates/pyrs-json/src/parser.rs": "a_long_body_ending_or_refusing_at_every_vector_slot_decodes_as_before",
    "crates/pyrs-json/src/writer.rs": "the_escape_scan_stops_where_the_byte_loop_stops_at_every_offset",
    "crates/pyrs-toml/src/parser.rs": "every_string_scanner_answers_where_the_byte_scan_would",
    "crates/pyrs-toml/src/writer.rs": "the_bulk_path_and_the_loop_escape_identically_over_every_byte",
}


def test_every_miri_test_name_still_exists_in_its_source():
    """A renamed test must not turn the Miri leg into a green run of zero tests."""
    for rel, name in MIRI_TESTS.items():
        text = (REPO_ROOT / rel).read_text(encoding="utf-8")
        assert f"fn {name}()" in text, f"{rel} no longer defines {name}()"


def test_the_memory_boundary_job_is_part_of_the_merge_verdict():
    workflow = (REPO_ROOT / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
    assert workflow.count("memory-boundary:") == 1
    verdict = workflow.split("matrix-verdict:", 1)[1]
    needs = verdict.split("needs: [", 1)[1].split("]", 1)[0]
    assert "memory-boundary" in needs, "the gate is a report, not a gate: the fan-in does not wait on it"
    assert "python3 scripts/check_memory_boundary.py" in workflow
    for name in MIRI_TESTS.values():
        assert "miri test" in workflow and name in workflow, f"Miri leg no longer runs {name}"
