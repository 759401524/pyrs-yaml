"""The shadow/enforce switch is one enum plus one physical job location (T04/T05).

The exact fan-in assertion in `test_matrix_verdict_gate.py` is why the shadow job first lived in
its own workflow. This file guards both directions of the switch so no future PR can leave a
half-switched wiring behind: shadow must be outside ci.yml, enforce must be inside the fan-in
with the standalone workflow removed. The committed baseline declares the mode; these tests
assert the tree matches whatever it declares.
"""

from __future__ import annotations

import importlib.util
import json
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
GATE = REPO / "scripts" / "runtime_evidence_gate.py"
CI = REPO / ".github" / "workflows" / "ci.yml"
SHADOW = REPO / ".github" / "workflows" / "runtime-evidence-shadow.yml"
REFRESH = REPO / ".github" / "workflows" / "runtime-evidence-baseline.yml"
BASELINE = REPO / ".ci" / "runtime-evidence-baseline.json"


def load_gate():
    spec = importlib.util.spec_from_file_location("runtime_evidence_gate_switch", GATE)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def committed_mode() -> str:
    return json.loads(BASELINE.read_text(encoding="utf-8"))["enforcement"]


def test_the_declared_mode_matches_the_physical_wiring():
    gate = load_gate()
    data = json.loads(BASELINE.read_text(encoding="utf-8"))
    text = CI.read_text(encoding="utf-8")
    if data["enforcement"] == "shadow":
        assert "runtime-evidence" not in gate.job_names(text)
        assert "runtime-evidence" not in gate.fan_in_needs(text)
        assert SHADOW.is_file()
    else:
        assert "runtime-evidence" in gate.job_names(text)
        assert "runtime-evidence" in gate.fan_in_needs(text)
        assert not SHADOW.exists()


def test_the_moved_job_keeps_the_shadow_body_shape():
    """Enforce mode carries the same job body, renamed without the shadow suffix."""
    text = CI.read_text(encoding="utf-8")
    body = text.split("  runtime-evidence:\n", 1)[1]
    assert "name: Runtime evidence\n" in body
    assert "needs: [changes]" in body
    assert "needs.changes.outputs.code == 'true'" in body
    assert "runs-on: ubuntu-24.04" in body
    assert "runtime_evidence_gate.py" in body
    assert "upload-artifact" in body
    if committed_mode() == "enforce":
        assert "ENFORCE MODE" in GATE.read_text(encoding="utf-8")
    else:
        assert "SHADOW MODE" in GATE.read_text(encoding="utf-8")


def test_the_declared_mode_is_wired_without_half_states():
    gate = load_gate()
    data = json.loads(BASELINE.read_text(encoding="utf-8"))
    assert data["enforcement"] in ("shadow", "enforce")
    assert gate.check_switch_wiring(data) == []


def test_a_half_switch_in_either_direction_is_refused(tmp_path):
    gate = load_gate()
    data = json.loads(BASELINE.read_text(encoding="utf-8"))
    (tmp_path / ".github" / "workflows").mkdir(parents=True)
    fake_ci = tmp_path / ".github" / "workflows" / "ci.yml"
    original = CI.read_text(encoding="utf-8")
    # The committed tree is enforce-mode, so the shadow direction of this guard is simulated
    # against the pre-switch ci.yml: the job removed and the fan-in edge reverted.
    shadow_ci = original.split("  runtime-evidence:\n", 1)[0].replace("ir, runtime-evidence]", "ir]")
    fake_ci.write_text(original, encoding="utf-8")
    shadow_file = tmp_path / ".github" / "workflows" / "runtime-evidence-shadow.yml"
    shadow_file.write_text("shadow", encoding="utf-8")
    data["enforcement"] = "enforce"
    data["tolerance_hint"] = 0.05
    assert gate.check_switch_wiring(data, repo=tmp_path)

    with_target = original.replace("ir]", "ir, runtime-evidence]", 1).replace(
        "  ir:\n", "  runtime-evidence:\n    needs: [changes]\n    runs-on: ubuntu-24.04\n    steps: []\n\n  ir:\n", 1
    )
    fake_ci.write_text(with_target, encoding="utf-8")
    assert gate.check_switch_wiring(data, repo=tmp_path), "enforce with a shadow workflow still present"
    shadow_file.unlink()
    assert gate.check_switch_wiring(data, repo=tmp_path) == [], "a fully switched tree must be accepted"

    data["enforcement"] = "shadow"
    data["tolerance_hint"] = None
    assert gate.check_switch_wiring(data, repo=tmp_path), "shadow with the job still in ci.yml"
    fake_ci.write_text(shadow_ci, encoding="utf-8")
    assert gate.check_switch_wiring(data, repo=tmp_path), "shadow without its own workflow"
    shadow_file.write_text("name: Runtime evidence (shadow — non-blocking)", encoding="utf-8")
    assert gate.check_switch_wiring(data, repo=tmp_path) == []


def test_the_refresh_channel_is_manual_and_never_pushes():
    text = REFRESH.read_text(encoding="utf-8")
    assert "workflow_dispatch" in text
    assert not any(line.startswith("  push:") or line.startswith("  schedule:") for line in text.splitlines())
    assert "upload-artifact" in text
    assert "git --no-pager diff -- .ci/runtime-evidence-baseline.json" in text
    assert not any(line.strip().startswith("git push") for line in text.splitlines())
    for input_name in ("accept_drift", "rotate_holdout", "accept_holdout_change"):
        assert input_name in text
