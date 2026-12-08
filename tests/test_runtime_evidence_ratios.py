"""Ratio definition, aggregate direction and recomputability (T03).

Each assertion is tied to the exact wording in the baseline: cost ratio = scenario / pace,
median over rounds, and speedup = baseline / current. A checker that re-derived the reciprocal
would still produce plausible numbers, so the direction is tested with asymmetric inputs.
"""

from __future__ import annotations

import importlib.util
import json
import subprocess
import sys
from pathlib import Path

import pytest

REPO = Path(__file__).resolve().parent.parent
GATE = REPO / "scripts" / "runtime_evidence_gate.py"
BASELINE = REPO / ".ci" / "runtime-evidence-baseline.json"


def load_gate():
    spec = importlib.util.spec_from_file_location("runtime_evidence_gate_ratios", GATE)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def test_the_declaration_names_numerator_and_denominator():
    gate = load_gate()
    definition = gate.RATIO_DEFINITION
    assert "process_median(scenario) / process_median(pace_sha256)" in definition
    assert "median over rounds" in definition
    assert "speedup = baseline_ratio / current_ratio" in definition
    assert "lower cost_ratio is better" in definition
    data = json.loads(BASELINE.read_text(encoding="utf-8"))
    assert all(row["ratio_definition"] == definition for row in data["scenarios"])
    assert data["control_scenario"] == "pace_sha256"


def test_median_of_within_round_ratios_not_ratio_of_medians():
    gate = load_gate()
    calc = gate.RatioCalculator()
    rounds = [
        {"scenario_ns": [100.0, 200.0], "control_ns": [100.0, 100.0]},
        {"scenario_ns": [400.0, 800.0], "control_ns": [200.0, 200.0]},
    ]
    ratios = gate.RecomputeChecker().recompute(rounds)
    assert ratios == [1.5, 3.0]
    assert calc.median_of_rounds(ratios) == 2.25
    pooled = calc.process_median([100.0, 200.0, 400.0, 800.0]) / calc.process_median([100.0, 100.0, 200.0, 200.0])
    assert pooled != 2.25


def test_speedup_direction_is_declared_and_asymmetric():
    gate = load_gate()
    calc = gate.RatioCalculator()
    assert calc.speedup(2.0, 1.0) == 2.0  # faster: baseline / current
    assert calc.speedup(1.0, 2.0) == 0.5  # slower, not its reciprocal


def test_drift_report_only_names_upward_moves():
    gate = load_gate()
    moved = gate.drift_report({"a": 1.0, "b": 1.0}, {"a": 1.02, "b": 0.5}, 0.01)
    assert [item["scenario"] for item in moved] == ["a"]


def test_full_disclosure_refuses_a_missing_failure_row():
    gate = load_gate()
    checker = gate.RecomputeChecker()
    scenarios = [{"name": "a"}, {"name": "b", "status": "over_target"}]
    assert checker.full_disclosure(scenarios, {"a": 1, "b": 2}, {"a": 1, "b": 2}) == []
    assert checker.full_disclosure(scenarios, {"a": 1}, {"a": 1, "b": 2}) == ["b"]


def write_baseline(tmp_path, mutate=None):
    """Copy the committed evidence; destructive checks never touch it."""
    data = json.loads(BASELINE.read_text(encoding="utf-8"))
    if mutate:
        mutate(data)
    target = tmp_path / "runtime-evidence-baseline.json"
    target.write_text(json.dumps(data), encoding="utf-8")
    return target


def run_recheck(path):
    return subprocess.run(
        [sys.executable, str(GATE), "--recheck", "--baseline", str(path)],
        capture_output=True,
        text=True,
        check=False,
    )


def test_recheck_of_committed_samples_agrees(tmp_path):
    result = run_recheck(write_baseline(tmp_path))
    assert result.returncode == 0, result.stdout + result.stderr
    assert "recomputed" in result.stdout


def test_tampered_sample_is_a_mismatch_not_a_pass(tmp_path):
    def mutate(data):
        row = data["samples"]["parse_holdout_large"][0]
        row["scenario_ns"][0] = row["scenario_ns"][0] * 1.5

    result = run_recheck(write_baseline(tmp_path, mutate))
    assert result.returncode == 1, result.stdout + result.stderr
    assert "MISMATCH" in result.stdout


def test_deleted_sample_row_is_refused(tmp_path):
    def mutate(data):
        data["samples"]["parse_holdout_anchors"].pop()

    result = run_recheck(write_baseline(tmp_path, mutate))
    assert result.returncode == 2, result.stdout + result.stderr
    assert "REFUSED" in result.stdout


def test_aggregates_refuse_empty_input_with_a_clear_error():
    gate = load_gate()
    calc = gate.RatioCalculator()
    with pytest.raises(ValueError, match="empty sample set"):
        calc.process_median([])
    with pytest.raises(ValueError, match="no rounds"):
        calc.median_of_rounds([])


def test_bootstrap_subset_update_is_refused_before_measuring(tmp_path):
    """A bootstrap shell measured with --only would leave seven empty ratio lists.

    The known-issue crash was `ValueError: median of no rounds` from `median_of_rounds` over
    the unselected scenarios' empty committed ratios. The refusal must happen before the
    sample budget is spent and must name the scenarios that would stay empty.
    """
    target = tmp_path / "runtime-evidence-baseline.json"
    result = subprocess.run(
        [
            sys.executable,
            str(GATE),
            "--bootstrap",
            "--update",
            "--only",
            "parse_holdout_large",
            "--baseline",
            str(target),
            "--rounds",
            "1",
            "--samples-per-round",
            "1",
            "--batch-target-seconds",
            "0.001",
            "--warmup-seconds",
            "0",
        ],
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 2, result.stdout + result.stderr
    assert "REFUSED" in result.stdout
    assert "incomplete baseline" in result.stdout
    assert "parse_holdout_anchors" in result.stdout  # an unselected, still-empty scenario
    assert "Traceback" not in result.stderr
    assert not target.exists(), "a refused update must not write a partial baseline"


def test_malformed_sample_row_is_refused_not_crashed(tmp_path):
    """A sample without its timing arrays must be a refusal, not a KeyError in recompute."""

    def mutate(data):
        data["samples"]["parse_holdout_large"][0] = {"round": 1}

    result = run_recheck(write_baseline(tmp_path, mutate))
    assert result.returncode == 2, result.stdout + result.stderr
    assert "REFUSED" in result.stdout
    assert "Traceback" not in result.stderr


def test_non_dict_sample_row_is_refused_not_crashed(tmp_path):
    """A sample that is not an object must be a refusal, not a TypeError in recompute."""

    def mutate(data):
        data["samples"]["parse_holdout_anchors"][0] = 42

    result = run_recheck(write_baseline(tmp_path, mutate))
    assert result.returncode == 2, result.stdout + result.stderr
    assert "REFUSED" in result.stdout
    assert "Traceback" not in result.stderr


def test_non_numeric_ratio_entry_is_refused_not_crashed(tmp_path):
    """A recorded ratio that is not a number must be a refusal, not a TypeError in compare."""

    def mutate(data):
        data["ratios"]["parse_holdout_comments"][0] = None

    result = run_recheck(write_baseline(tmp_path, mutate))
    assert result.returncode == 2, result.stdout + result.stderr
    assert "REFUSED" in result.stdout
    assert "Traceback" not in result.stderr
