"""Pin, environment and exit-code consistency with the Ir gate (T04).

Both gates trust the same rustc banner and the same MEASUREMENT_ENV; neither hardcodes a second
copy. The workflows must resolve the pin through the same expression, or a refresh could measure
with a compiler the enforcing leg will never use.
"""

from __future__ import annotations

import importlib.util
import json
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
GATE = REPO / "scripts" / "runtime_evidence_gate.py"
HOOK = REPO / "scripts" / "check_runtime_evidence.py"
IR_GATE = REPO / "scripts" / "ir_gate.py"
IR_BASELINE = REPO / ".ci" / "ir-baseline.json"
BASELINE = REPO / ".ci" / "runtime-evidence-baseline.json"
REFRESH = REPO / ".github" / "workflows" / "runtime-evidence-baseline.yml"
CI = REPO / ".github" / "workflows" / "ci.yml"


def load(path, name):
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def test_the_pin_field_is_identical_to_the_ir_baseline():
    ir = json.loads(IR_BASELINE.read_text(encoding="utf-8"))
    runtime = json.loads(BASELINE.read_text(encoding="utf-8"))
    assert runtime["toolchain"] == ir["toolchain"]


def test_the_measurement_environment_has_one_source():
    gate = load(GATE, "runtime_evidence_gate_pinning")
    ir_gate = load(IR_GATE, "ir_gate_pinning")
    assert gate.MEASUREMENT_ENV == ir_gate.MEASUREMENT_ENV
    assert set(gate.MEASUREMENT_ENV) <= set(ir_gate.MEASUREMENT_ENV)
    data = json.loads(BASELINE.read_text(encoding="utf-8"))
    assert data["measurement_env"] == ir_gate.MEASUREMENT_ENV


def test_exit_code_semantics_are_documented_in_both_scripts():
    gate = load(GATE, "runtime_evidence_gate_exit")
    ir_gate = load(IR_GATE, "ir_gate_exit")
    assert (gate.PASS, gate.FAIL, gate.REFUSED) == (0, 1, 2)
    assert callable(ir_gate.main)
    for script in (GATE, IR_GATE):
        text = script.read_text(encoding="utf-8")
        assert "REFUSED" in text
    assert "REFUSED" in gate.main.__doc__ or "REFUSED" in GATE.read_text(encoding="utf-8")


def test_the_integrity_hook_uses_the_same_exit_codes_as_recheck(tmp_path, capsys):
    """A recomputation mismatch is exit 1; only an unmeasurable baseline is exit 2.

    The hook classifies the gate's findings by their content, because every recomputation finding
    carries a scenario-name prefix. A previous version matched only findings starting with
    `round ` and called the prefixed form structural, so the two checkers disagreed on exit codes.
    """
    hook = load(HOOK, "check_runtime_evidence_hook")
    (tmp_path / ".ci").mkdir()
    workflows = tmp_path / ".github" / "workflows"
    workflows.mkdir(parents=True)
    (workflows / "ci.yml").write_bytes(CI.read_bytes())
    target = tmp_path / ".ci" / "runtime-evidence-baseline.json"
    original = json.loads(BASELINE.read_text(encoding="utf-8"))

    def invoke(data):
        target.write_text(json.dumps(data), encoding="utf-8")
        hook.REPO = tmp_path
        hook.BASELINE = target
        code = hook.main([])
        return code, capsys.readouterr().out

    code, output = invoke(json.loads(json.dumps(original)))
    assert code == 0 and "OK:" in output, output
    tampered = json.loads(json.dumps(original))
    tampered["samples"]["parse_holdout_large"][0]["scenario_ns"][0] *= 1.5
    code, output = invoke(tampered)
    assert code == 1 and "MISMATCH" in output, output
    deleted = json.loads(json.dumps(original))
    deleted["samples"]["parse_holdout_anchors"].pop()
    code, output = invoke(deleted)
    assert code == 2 and "REFUSED" in output, output


def test_both_workflows_resolve_the_pin_from_the_same_expression():
    """The enforcing ci.yml job and the refresh dispatch, never a hardcoded version."""
    expression = "json.load(open('.ci/ir-baseline.json'))['toolchain'].split()[1]"
    for path in (CI, REFRESH):
        assert expression in path.read_text(encoding="utf-8"), path.name
    # ci.yml's unpinned jobs (lint, msrv, ...) legitimately install stable via rustup; the
    # pin-resolution jobs must not.
    assert not re.search(r"rustup\s+(?:toolchain\s+install|default)\s+stable\b", REFRESH.read_text(encoding="utf-8"))
