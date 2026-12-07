#!/usr/bin/env python3
"""No-timing integrity hook for the committed runtime-evidence baseline.

The prek hook does not measure wall time: the gate's own raw samples are the evidence, and a
local run would mix hosts with the runner that produced them. This checker asks the three questions
that can be answered without a stopwatch — do the corpora hashes match the source, do the recorded
ratios recompute from every raw sample, and is the shadow/enforce switch wired consistently in the
workflows. Exit 2 means it could not judge; that is never a pass.
"""

from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
GATE = REPO / "scripts" / "runtime_evidence_gate.py"
BASELINE = REPO / ".ci" / "runtime-evidence-baseline.json"


def gate_module():
    """Load the gate's pure functions without executing its CLI."""
    spec = importlib.util.spec_from_file_location("runtime_evidence_gate", GATE)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load {GATE}")
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def main(argv: list | None = None) -> int:
    """0 = recomputable and wired, 1 = mismatch, 2 = refused or unmeasurable."""
    gate = gate_module()
    try:
        data = gate.load_json(BASELINE)
    except ValueError as exc:
        print(f"REFUSED: {exc}")
        return 2
    baseline = gate.RuntimeEvidenceBaseline(data)
    problems = baseline.validate(check_switch=True, repo=REPO)
    if not problems:
        print(f"OK: {len(baseline.scenario_names())} scenarios recomputed, no timing, switch wired")
        return 0
    # The gate prefixes every recomputation finding with its scenario name ("<name>: round 1:
    # recorded ..., recomputed ..."), so classification must read the finding's content, not
    # where it starts. Keep the same rule as `runtime_evidence_gate.py --recheck`.
    structural = [problem for problem in problems if "recorded" not in problem and "recomputed" not in problem]
    if structural:
        print(f"REFUSED: {len(structural)} structural problem(s):")
        for item in structural:
            print(f"  - {item}")
        return 2
    print(f"MISMATCH: {len(problems)} recomputation problem(s):")
    for item in problems:
        print(f"  - {item}")
    return 1


if __name__ == "__main__":
    sys.exit(main())
