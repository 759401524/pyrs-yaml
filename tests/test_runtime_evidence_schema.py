"""Schema and CLI skeleton of the shadow runtime-evidence gate (T01).

The file is both a baseline and an interface: a missing key is not a default, it is a baseline
nobody can recompute. These tests pin the exact written key set, the single-source pin and the
3.8-safe import, which are the three things T01 exists to establish.
"""

from __future__ import annotations

import importlib.util
import json
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
GATE = REPO / "scripts" / "runtime_evidence_gate.py"
BASELINE = REPO / ".ci" / "runtime-evidence-baseline.json"
IR_BASELINE = REPO / ".ci" / "ir-baseline.json"


def load_gate():
    spec = importlib.util.spec_from_file_location("runtime_evidence_gate_schema", GATE)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def test_the_baseline_is_the_exact_shape_the_script_writes():
    gate = load_gate()
    data = json.loads(BASELINE.read_text(encoding="utf-8"))
    assert set(data) == gate.BASELINE_KEYS, sorted(set(data) ^ gate.BASELINE_KEYS)
    assert data["schema_version"] == 1
    assert data["enforcement"] == "enforce"
    assert isinstance(data["tolerance_hint"], (int, float)) and data["tolerance_hint"] > 0
    assert data["control_scenario"] == gate.CONTROL
    assert data["measurement"] == {
        "rounds": 7,
        "samples_per_round": 5,
        "batch_target_seconds": 0.1,
        "warmup_seconds": 1.5,
    }
    assert data["calibration"]["method_version"] == 1
    assert data["calibration"]["runner_runs"] == 5
    assert data["calibration"]["commit"]
    assert data["calibration"]["collected_at"]


def test_the_pin_is_the_ir_baseline_verbatim():
    gate = load_gate()
    data = json.loads(BASELINE.read_text(encoding="utf-8"))
    ir = json.loads(IR_BASELINE.read_text(encoding="utf-8"))
    assert data["toolchain"] == ir["toolchain"]
    assert gate.IrBaselineReader().pin() == ir["toolchain"]


def test_the_three_disclosure_sets_are_equal():
    data = json.loads(BASELINE.read_text(encoding="utf-8"))
    names = {row["name"] for row in data["scenarios"]}
    assert names == set(data["samples"]) == set(data["ratios"])
    assert names


def test_the_gate_imports_on_the_supported_floor():
    text = GATE.read_text(encoding="utf-8")
    assert "from __future__ import annotations" in text
    assert 'if __name__ == "__main__":' in text


def test_measurement_overrides_require_update():
    """A diagnostic run cannot quietly change the sample budget it reports against."""
    overrides = (
        ["--rounds", "1"],
        ["--samples-per-round", "1"],
        ["--batch-target-seconds", "0.001"],
        ["--warmup-seconds", "0"],
    )
    for flag in overrides:
        result = subprocess.run(
            [sys.executable, str(GATE), "--only", "parse_holdout_json", *flag],
            capture_output=True,
            text=True,
            check=False,
        )
        assert result.returncode == 2, (flag, result.stdout, result.stderr)
        assert "measurement overrides are only valid with --update" in result.stdout


def test_help_lists_every_user_facing_flag():
    result = subprocess.run([sys.executable, str(GATE), "--help"], capture_output=True, text=True, check=False)
    assert result.returncode == 0, result.stderr
    for flag in (
        "--update",
        "--only",
        "--report-only",
        "--recheck",
        "--report",
        "--worker",
        "--round",
        "--accept-drift",
        "--rotate-holdout",
        "--accept-holdout-change",
        "--baseline",
        "--rounds",
        "--samples-per-round",
        "--batch-target-seconds",
        "--warmup-seconds",
    ):
        assert flag in result.stdout, f"{flag} missing from --help"
