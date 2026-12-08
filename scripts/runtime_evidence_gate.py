#!/usr/bin/env python3
"""Runtime-evidence gate: wall-clock cost on held-out real inputs, with full raw samples.

The Ir gate answers "did this change do more work"; this one answers "did real inputs get slower".
They are complementary, share the pin and the exit-code convention, and never overwrite each
other's baseline. During the shadow phase the job lives in its own workflow and this script never
blocks a merge: a regression is reported, a broken evidence pipeline still exits 2.

Usage:
    python3 scripts/runtime_evidence_gate.py                  # measure, recheck, report, verdict
    python3 scripts/runtime_evidence_gate.py --report-only    # measure, never return 1
    python3 scripts/runtime_evidence_gate.py --only parse_holdout_large
    python3 scripts/runtime_evidence_gate.py --update [--accept-drift SCENARIO]
    python3 scripts/runtime_evidence_gate.py --recheck        # no timing; recompute committed samples
    python3 scripts/runtime_evidence_gate.py --report path.md # render the committed baseline
    python3 scripts/runtime_evidence_gate.py --worker NAME --round N   # internal subprocess mode

Exit codes, shared with `scripts/ir_gate.py`: 0 pass (a shadow regression is a suggestion), 1 a
real regression in enforce mode or a recomputation mismatch, 2 REFUSED — no verdict was measured.
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import os
import pathlib
import platform
import re
import statistics
import subprocess
import sys
import time

REPO = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO))

from tests.data import runtime_corpora  # noqa: E402

BASELINE_PATH = REPO / ".ci" / "runtime-evidence-baseline.json"
IR_BASELINE_PATH = REPO / ".ci" / "ir-baseline.json"
IR_GATE_PATH = REPO / "scripts" / "ir_gate.py"
CI_PATH = REPO / ".github" / "workflows" / "ci.yml"
SHADOW_PATH = REPO / ".github" / "workflows" / "runtime-evidence-shadow.yml"

PASS = 0
FAIL = 1
REFUSED = 2

CONTROL = "pace_sha256"
RATIO_DEFINITION = (
    "cost_ratio = process_median(scenario) / process_median(pace_sha256); "
    "value = median over rounds; speedup = baseline_ratio / current_ratio; "
    "lower cost_ratio is better"
)
PROVENANCE_NOTE = (
    "Written by `scripts/runtime_evidence_gate.py --update`; no value in this file is transcribed. "
    "The ratio definition, the sample budget and the calibration method are in "
    "docs/dev/perf-runtime-evidence.md."
)
SHADOW_BANNER = "> SHADOW MODE — evidence only, NOT a required check; does not block merge."
ENFORCE_BANNER = "> ENFORCE MODE — this check is a required merge gate."
NO_TOLERANCE = "no tolerance calibrated yet; collecting noise"

BASELINE_KEYS = {
    "schema_version",
    "enforcement",
    "commit",
    "toolchain",
    "binaries",
    "generated_by",
    "measurement_env",
    "host",
    "corpora",
    "control_scenario",
    "tolerance_hint",
    "calibration",
    "measurement",
    "scenarios",
    "samples",
    "ratios",
}
# One entry per held-out fixture. Only the first four YAML inputs use `parse`; the structured
# formats use the binding's format-specific readers, so a parser change cannot hide behind a
# different input path.
OPERATIONS = {
    "parse_holdout_large": ("BENCHMARK_LARGE", "parse"),
    "parse_holdout_block_style": ("BENCHMARK_BLOCK_STYLE", "parse"),
    "parse_holdout_comments": ("BENCHMARK_YAML_COMMENTS", "parse"),
    "parse_holdout_anchors": ("BENCHMARK_ANCHOR", "parse"),
    "parse_holdout_ndjson": ("BENCHMARK_NDJSON", "load_json_lines"),
    "parse_holdout_json": ("BENCHMARK_CONFIG_JSON", "load_json"),
    "parse_holdout_toml": ("BENCHMARK_CONFIG_TOML", "load_toml"),
    "parse_holdout_json5": ("BENCHMARK_CONFIG_JSON5", "load_json5"),
}
SCENARIO_NAMES = tuple(sorted(OPERATIONS))
CALIBRATION_METHOD = (
    "max over scenarios of k * p95(relative spread of final ratio across N pinned-runner runs at one commit)"
)


def load_json(path: pathlib.Path) -> dict:
    """Read a baseline, naming the path when the JSON itself is unreadable."""
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise ValueError(f"cannot read baseline {path}: {exc}") from exc


def load_ir_gate_module():
    """Read the environment pin from the Ir gate rather than copying its literals."""
    spec = importlib.util.spec_from_file_location("ir_gate_single_source", IR_GATE_PATH)
    if spec is None or spec.loader is None:
        raise ValueError(f"cannot load {IR_GATE_PATH} for its MEASUREMENT_ENV")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class IrBaselineReader:
    """Read-only access to the pin and the measurement environment of the Ir gate."""

    def __init__(self, path: pathlib.Path = IR_BASELINE_PATH) -> None:
        self.path = path

    def pin(self) -> str:
        """The full rustc banner, exactly as recorded by the Ir baseline."""
        data = load_json(self.path)
        value = data.get("toolchain")
        if not isinstance(value, str) or not value:
            raise ValueError(f"{self.path} records no toolchain")
        return value

    def measurement_env(self) -> dict:
        """The Ir gate's own environment dictionary, not a second transcription."""
        return dict(load_ir_gate_module().MEASUREMENT_ENV)


MEASUREMENT_ENV = IrBaselineReader().measurement_env()


class RuntimeEvidenceBaseline:
    """The committed evidence file, with validation and a deterministic writer."""

    def __init__(self, data: dict) -> None:
        self.data = data

    @property
    def measurement(self) -> dict:
        return self.data.get("measurement") or {}

    def scenario_names(self) -> list:
        return [row.get("name") for row in self.data.get("scenarios") or []]

    def validate(self, *, check_switch: bool = True, repo: pathlib.Path = REPO) -> list:
        """Every reason this file cannot be used as evidence, empty when it can."""
        problems = []
        data = self.data
        if set(data) != BASELINE_KEYS:
            problems.append(
                "baseline keys differ from the written schema: "
                f"missing {sorted(BASELINE_KEYS - set(data))}, unknown {sorted(set(data) - BASELINE_KEYS)}"
            )
        if data.get("schema_version") != 1:
            problems.append("schema_version is not 1")
        if data.get("enforcement") not in ("shadow", "enforce"):
            problems.append("enforcement is neither shadow nor enforce")
        if not isinstance(data.get("commit"), str) or not data["commit"]:
            problems.append("commit is not recorded")
        try:
            pin = IrBaselineReader().pin()
            if data.get("toolchain") != pin:
                problems.append("toolchain differs from .ci/ir-baseline.json (single source violated)")
        except ValueError as exc:
            problems.append(str(exc))
        if data.get("control_scenario") != CONTROL:
            problems.append(f"control_scenario is not {CONTROL!r}")
        if not isinstance(data.get("binaries"), dict) or not data["binaries"]:
            problems.append("binaries are not recorded")
        generated = data.get("generated_by")
        if not isinstance(generated, dict) or not generated.get("environment") or not generated.get("tool"):
            problems.append("generated_by needs environment and tool")
        if data.get("measurement_env") != MEASUREMENT_ENV:
            problems.append("measurement_env is not the Ir gate's pin")
        if not isinstance(data.get("host"), dict) or not data["host"]:
            problems.append("host is not recorded")
        corpora_problem = runtime_corpora.verify(data.get("corpora"))
        if corpora_problem:
            problems.append(corpora_problem)

        rounds = self.measurement.get("rounds")
        per_round = self.measurement.get("samples_per_round")
        if not isinstance(rounds, int) or rounds <= 0 or not isinstance(per_round, int) or per_round <= 0:
            problems.append("measurement needs positive rounds and samples_per_round")
            return problems
        if not isinstance(data.get("measurement"), dict) or not all(
            key in data["measurement"] for key in ("batch_target_seconds", "warmup_seconds")
        ):
            problems.append("measurement is missing batch_target_seconds or warmup_seconds")

        scenarios = data.get("scenarios")
        samples = data.get("samples")
        ratios = data.get("ratios")
        if not isinstance(scenarios, list) or not isinstance(samples, dict) or not isinstance(ratios, dict):
            problems.append("scenarios/samples/ratios must be a list and two objects")
            return problems
        names = [row.get("name") for row in scenarios if isinstance(row, dict)]
        if len(names) != len(scenarios):
            problems.append("a scenario row is not an object")
        name_set = set(names)
        if name_set != set(OPERATIONS):
            problems.append(f"scenarios are not the held-out set: {sorted(name_set ^ set(OPERATIONS))}")
        if name_set != set(samples) or name_set != set(ratios):
            problems.append(
                "scenarios/samples/ratios are not the same set: "
                f"{sorted(name_set - set(samples))}, {sorted(name_set - set(ratios))}"
            )
        checker = RecomputeChecker()
        for name in sorted(name_set & set(samples) & set(ratios)):
            row_samples = samples[name]
            row_ratios = ratios[name]
            if not isinstance(row_samples, list) or len(row_samples) != rounds:
                problems.append(
                    f"{name}: samples has {len(row_samples) if isinstance(row_samples, list) else '?'} rounds, expected {rounds}"
                )
                continue
            if not isinstance(row_ratios, list) or len(row_ratios) != rounds:
                problems.append(
                    f"{name}: ratios has {len(row_ratios) if isinstance(row_ratios, list) else '?'} rounds, expected {rounds}"
                )
                continue
            if any(not isinstance(value, (int, float)) for value in row_ratios):
                # RecomputeChecker.compare coerces every recorded ratio with float(), which
                # would raise TypeError on None or a structured value; the entry-level check
                # keeps the refusal here, at the boundary.
                problems.append(f"{name}: ratios contain a non-numeric entry")
                continue
            row_problems = len(problems)
            for number, sample in enumerate(row_samples, start=1):
                if not isinstance(sample, dict) or sample.get("round") != number:
                    problems.append(f"{name}: round {number} is missing or out of order")
                    continue
                for field in ("scenario_ns", "control_ns"):
                    values = sample.get(field)
                    if not isinstance(values, list) or len(values) != per_round:
                        problems.append(
                            f"{name}: round {number} {field} has {len(values) if isinstance(values, list) else '?'} samples, expected {per_round}"
                        )
                    elif any(not isinstance(v, (int, float)) or v <= 0 for v in values):
                        problems.append(f"{name}: round {number} {field} has a non-positive sample")
            if len(problems) != row_problems:
                # The raw rows are structurally broken, so recomputation would index or
                # aggregate the very defects just reported (a missing scenario_ns key, an
                # empty sample list); the structural findings above are the verdict, and
                # recompute stays a pure function over verified input.
                continue
            recomputed = checker.recompute(row_samples)
            if len(recomputed) != rounds:
                continue
            issues = checker.compare(row_ratios, recomputed)
            if issues:
                problems.extend(f"{name}: {issue}" for issue in issues)
            spec = next((row for row in scenarios if row.get("name") == name), None)
            if isinstance(spec, dict):
                if spec.get("fixture") != OPERATIONS[name][0]:
                    problems.append(f"{name}: fixture is not a holdout member")
                if spec.get("ratio_definition") != RATIO_DEFINITION:
                    problems.append(f"{name}: ratio definition is not the declared one")
                if spec.get("corpus") != "holdout" or spec.get("lower_is_better") is not True:
                    problems.append(f"{name}: corpus or direction is wrong")
                recorded_ratio = spec.get("baseline_ratio")
                expected = RatioCalculator.median_of_rounds(recomputed)
                if not isinstance(recorded_ratio, (int, float)) or abs(recorded_ratio - expected) > 1e-9 * max(
                    1.0, expected
                ):
                    problems.append(f"{name}: baseline_ratio is not the median of recomputed ratios")
        calibration = data.get("calibration")
        if not isinstance(calibration, dict) or calibration.get("method") != CALIBRATION_METHOD:
            problems.append("calibration method is not recorded")
        if data.get("enforcement") == "enforce":
            tolerance = data.get("tolerance_hint")
            if not isinstance(tolerance, (int, float)) or tolerance <= 0:
                problems.append("enforce mode needs a positive tolerance_hint")
        if check_switch:
            problems.extend(check_switch_wiring(data, repo=repo))
        return problems

    def write(self, path: pathlib.Path) -> None:
        """Deterministic JSON, LF only, with a trailing newline."""
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes((json.dumps(self.data, indent=2, sort_keys=True) + "\n").encode("utf-8"))


class ScenarioSpec:
    """One held-out input/operation pair and its committed cost ratio."""

    def __init__(self, name: str, ratio: float, status: str = "within_target") -> None:
        self.name = name
        self.corpus = "holdout"
        self.fixture, self.operation = OPERATIONS[name]
        self.lower_is_better = True
        self.status = status
        self.baseline_ratio = ratio
        self.ratio_definition = RATIO_DEFINITION

    def to_dict(self) -> dict:
        return {
            "name": self.name,
            "corpus": self.corpus,
            "fixture": self.fixture,
            "operation": self.operation,
            "lower_is_better": self.lower_is_better,
            "status": self.status,
            "baseline_ratio": self.baseline_ratio,
            "ratio_definition": self.ratio_definition,
        }


class Provenance:
    """Everything needed to attribute a number, collected rather than transcribed."""

    def __init__(self, reader: IrBaselineReader = None) -> None:
        self.reader = reader or IrBaselineReader()

    def collect(self) -> dict:
        """Commit, bytes, compiler pin, host and environment of this measurement."""
        res = subprocess.run(["git", "rev-parse", "HEAD"], capture_output=True, text=True, cwd=str(REPO), check=False)
        commit = res.stdout.strip() if res.returncode == 0 else "uncommitted"
        return {
            "commit": commit,
            "toolchain": self.reader.pin(),
            "binaries": {"pyrs_yaml.extension": extension_digest()},
            "environment": environment(),
            "measurement_env": dict(MEASUREMENT_ENV),
            "host": host_info(),
            "generated_by": {
                "environment": environment(),
                "tool": "scripts/runtime_evidence_gate.py",
                "note": PROVENANCE_NOTE,
            },
        }


def environment() -> str:
    """Runner image when there is one, otherwise the honest local host string."""
    image = os.environ.get("ImageOS")  # noqa: SIM112 - the runner sets this name, not us
    version = os.environ.get("ImageVersion")  # noqa: SIM112 - ditto; uppercasing reads a blank
    if image and version:
        return f"github-runner {image}, image {version}"
    return f"{platform.system()} {platform.release()} ({platform.machine()})"


def host_info() -> dict:
    """The machine around the measured bytes."""
    cpu = platform.processor() or platform.machine()
    model = pathlib.Path("/proc/cpuinfo")
    if model.is_file():
        for line in model.read_text(encoding="utf-8", errors="replace").splitlines():
            if line.startswith("model name"):
                cpu = line.split(":", 1)[1].strip()
                break
    return {
        "nproc": os.cpu_count() or 1,
        "cpu_model": cpu,
        "platform": platform.platform(),
        "python": platform.python_version(),
    }


def extension_digest() -> str:
    """SHA-256 prefix of the extension that a worker imports, when one is built."""
    for path in sorted((REPO / "python" / "pyrs_yaml").glob("*.so")):
        return hashlib.sha256(path.read_bytes()).hexdigest()[:16]
    for suffix in ("*.pyd", "*.dylib", "*.dll"):
        found = sorted((REPO / "python" / "pyrs_yaml").glob(suffix))
        if found:
            return hashlib.sha256(found[0].read_bytes()).hexdigest()[:16]
    return "extension-not-built"


def job_names(text: str) -> set:
    """Top-level job names in a workflow, not keys of `on:` or nested steps."""
    if "\njobs:\n" not in text:
        return set()
    block = text.split("\njobs:\n", 1)[1]
    return set(re.findall(r"^  ([a-z][a-z0-9-]*):\n", block, re.M))


def fan_in_needs(text: str) -> set:
    """Names waited on by `matrix-verdict` in ci.yml."""
    match = re.search(r"^  matrix-verdict:\n((?:.*\n)*?)(?=^  [a-z][a-z0-9-]*:\n|\Z)", text, re.M)
    if not match:
        return set()
    needs = re.search(r"^\s*needs: \[([^\]]+)\]", match.group(1), re.M)
    if not needs:
        return set()
    return {name.strip() for name in needs.group(1).split(",")}


def check_switch_wiring(data: dict, *, repo: pathlib.Path = REPO) -> list:
    """Refuse a half-switched gate in either direction (T05 must be one explicit PR)."""
    mode = data.get("enforcement")
    ci_text = (repo / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
    shadow = repo / ".github" / "workflows" / "runtime-evidence-shadow.yml"
    present = "runtime-evidence" in job_names(ci_text)
    waited = "runtime-evidence" in fan_in_needs(ci_text)
    if mode == "shadow":
        problems = []
        if present or waited:
            problems.append("enforcement is shadow but ci.yml declares or waits on runtime-evidence")
        if not shadow.is_file():
            problems.append("enforcement is shadow but the independent shadow workflow is missing")
        elif "shadow — non-blocking" not in shadow.read_text(encoding="utf-8"):
            problems.append("shadow workflow's check name does not say shadow — non-blocking")
        return problems
    if not present or not waited:
        return ["enforcement is enforce but ci.yml lacks the runtime-evidence job or fan-in edge"]
    if shadow.is_file():
        return ["enforcement is enforce but the non-blocking shadow workflow still exists"]
    return []


class RatioCalculator:
    """The single declared ratio, with its numerator and denominator fixed."""

    @staticmethod
    def process_median(samples: list) -> float:
        if not samples:
            raise ValueError("process_median of an empty sample set")
        return float(statistics.median(float(value) for value in samples))

    @staticmethod
    def cost_ratio(scenario_median: float, control_median: float) -> float:
        if control_median <= 0:
            raise ValueError("control median must be positive")
        return scenario_median / control_median

    @staticmethod
    def median_of_rounds(ratios: list) -> float:
        if not ratios:
            raise ValueError("median of no rounds")
        return float(statistics.median(float(value) for value in ratios))

    @staticmethod
    def speedup(baseline: float, current: float) -> float:
        if current <= 0:
            raise ValueError("current ratio must be positive")
        return baseline / current


class RecomputeChecker:
    """Recompute ratios from raw samples; the report is evidence only if this agrees."""

    @staticmethod
    def recompute(samples: list) -> list:
        calculator = RatioCalculator()
        ratios = []
        for sample in samples:
            scenario_median = calculator.process_median(sample["scenario_ns"])
            control_median = calculator.process_median(sample["control_ns"])
            ratios.append(calculator.cost_ratio(scenario_median, control_median))
        return ratios

    @staticmethod
    def compare(recorded: list, recomputed: list) -> list:
        if len(recorded) != len(recomputed):
            return [f"recorded {len(recorded)} ratios, recomputed {len(recomputed)}"]
        problems = []
        for index, (was, now) in enumerate(zip(recorded, recomputed), start=1):
            if abs(float(was) - now) > 1e-9 * max(1.0, now):
                problems.append(f"round {index}: recorded {was}, recomputed {now}")
        return problems

    @staticmethod
    def full_disclosure(scenarios: list, samples: dict, ratios: dict) -> list:
        """Refuse to report a subset: over-target and known-slow rows stay visible."""
        names = {row.get("name") for row in scenarios if isinstance(row, dict)}
        return sorted(names ^ set(samples) | names ^ set(ratios))


class MeasurementWorker:
    """One fresh process, one per-call timing line on stdout."""

    def __init__(self, scenario: str, round_number: int, baseline: dict) -> None:
        self.scenario = scenario
        self.round = round_number
        self.baseline = baseline
        measurement = baseline["measurement"]
        self.batch_target_seconds = float(measurement["batch_target_seconds"])

    def work(self):
        """The callable being priced, with setup already done."""
        import pyrs_yaml

        if self.scenario == CONTROL:
            payload = b"pyrs-yaml runtime evidence pace probe\0" * 64
            return lambda: hashlib.sha256(payload).digest()
        fixture, operation = OPERATIONS[self.scenario]
        text = runtime_corpora.text(fixture)
        if operation == "parse":
            return lambda: pyrs_yaml.parse(text)
        reader = getattr(pyrs_yaml, operation)
        return lambda: reader(text)

    def warm_up(self) -> None:
        """Pay the import and first-call cost before the timed batch."""
        self.work()()

    def adaptive_batch(self, fn) -> int:
        """Find a batch whose whole-loop time clears the target, as bench_snapshot does."""
        calls = 1
        while True:
            elapsed = time_calls(fn, calls)
            if elapsed >= self.batch_target_seconds * 1e9 or calls >= 500_000:
                return calls
            if elapsed > 0:
                calls = min(max(calls * 2, int(calls * self.batch_target_seconds * 1e9 / elapsed)), 500_000)
            else:
                calls *= 2

    def per_call_ns(self) -> float:
        """The best per-call time of a few equal batches from this fresh process."""
        fn = self.work()
        self.warm_up()
        calls = self.adaptive_batch(fn)
        batches = [time_calls(fn, calls) / calls for _ in range(3)]
        return min(batches)

    def emit_json_line(self) -> None:
        print(json.dumps({"scenario": self.scenario, "round": self.round, "per_call_ns": self.per_call_ns()}))


def time_calls(fn, calls: int) -> float:
    """Nanoseconds for `calls` invocations, clock resolution amortised."""
    start = time.perf_counter_ns()
    for _ in range(calls):
        fn()
    return time.perf_counter_ns() - start


def warm_up(seconds: float) -> None:
    """Stabilise the host once per measurement run, before the first worker is spawned."""
    end = time.perf_counter() + max(0.0, seconds)
    value = 0
    while time.perf_counter() < end:
        value = (value * 1103515245 + 12345) & 0x7FFFFFFF
    return value


def spawn_worker(scenario: str, round_number: int, baseline: dict) -> float:
    """One process sample; a worker that says nothing is a refusal, not a zero."""
    res = subprocess.run(
        [
            sys.executable,
            str(REPO / "scripts" / "runtime_evidence_gate.py"),
            "--worker",
            scenario,
            "--round",
            str(round_number),
        ],
        capture_output=True,
        text=True,
        cwd=str(REPO),
        env={**os.environ, **MEASUREMENT_ENV},
        check=False,
    )
    if res.returncode != 0:
        raise ValueError(f"worker {scenario} round {round_number} exited {res.returncode}: {res.stderr[-600:]}")
    lines = [line for line in res.stdout.splitlines() if line.strip().startswith("{")]
    if len(lines) != 1:
        raise ValueError(f"worker {scenario} round {round_number} printed {len(lines)} JSON lines, expected 1")
    payload = json.loads(lines[-1])
    if payload.get("scenario") != scenario or payload.get("round") != round_number:
        raise ValueError(f"worker answered the wrong question: {payload}")
    value = payload.get("per_call_ns")
    if not isinstance(value, (int, float)) or value <= 0:
        raise ValueError(f"worker {scenario} round {round_number} reported no positive timing")
    return float(value)


def measure(baseline: dict, selected: list) -> dict:
    """Raw per-round, per-process samples for scenarios and the shared pace control."""
    rounds = int(baseline["measurement"]["rounds"])
    per_round = int(baseline["measurement"]["samples_per_round"])
    warm_up(float(baseline["measurement"].get("warmup_seconds", 0.0)))
    samples = {}
    for round_number in range(1, rounds + 1):
        control = [spawn_worker(CONTROL, round_number, baseline) for _ in range(per_round)]
        for name in selected:
            values = [spawn_worker(name, round_number, baseline) for _ in range(per_round)]
            row = samples.setdefault(name, [])
            row.append({"round": round_number, "scenario_ns": values, "control_ns": list(control)})
    return samples


class ReportBuilder:
    """Pure text rendering: no timing, no network, repeatable byte for byte."""

    @staticmethod
    def banner(mode: str) -> str:
        return SHADOW_BANNER if mode == "shadow" else ENFORCE_BANNER

    @staticmethod
    def calibration_feed(baseline: dict) -> dict:
        """What a future calibration run needs in order to turn the hint into a number."""
        return {
            "method": baseline.get("calibration", {}).get("method"),
            "method_version": baseline.get("calibration", {}).get("method_version"),
            "runner_runs": baseline.get("calibration", {}).get("runner_runs"),
            "ratios": baseline.get("ratios") or {},
            "samples": baseline.get("samples") or {},
        }

    @staticmethod
    def render(baseline: dict, verdict: list, current: dict | None = None) -> str:
        mode = baseline.get("enforcement")
        lines = [ReportBuilder.banner(mode), "", "# Runtime evidence", ""]
        tolerance = baseline.get("tolerance_hint")
        lines.append(f"mode: {mode}; tolerance: {tolerance if tolerance is not None else NO_TOLERANCE}")
        lines.append(f"ratio: {RATIO_DEFINITION}")
        lines.append(f"commit: {baseline.get('commit')}; toolchain: {baseline.get('toolchain')}")
        lines.append(f"environment: {baseline.get('generated_by', {}).get('environment')}")
        lines.append("")
        checker = RecomputeChecker()
        for row in baseline.get("scenarios") or []:
            name = row.get("name")
            base = row.get("baseline_ratio")
            now = (current or {}).get(name)
            lines.append(f"## {name} ({row.get('status')})")
            lines.append("")
            lines.append(f"fixture {row.get('fixture')}, operation {row.get('operation')}, lower_is_better true")
            lines.append(f"baseline_ratio {base}; ratio_definition: {RATIO_DEFINITION}")
            if now is not None:
                speedup = RatioCalculator.speedup(float(base), now)
                delta = (now - float(base)) / float(base)
                lines.append(f"current_ratio {now}; delta {delta:+.4%}; speedup {speedup} (baseline/current)")
            else:
                lines.append("current_ratio not measured in this run")
            for sample in baseline.get("samples", {}).get(name) or []:
                lines.append(
                    f"  round {sample['round']}: scenario_ns={sample['scenario_ns']} "
                    f"control_ns={sample['control_ns']} cost_ratio={checker.recompute([sample])[0]:.6f}"
                )
            lines.append("")
        if verdict:
            lines.extend(["## Verdict", ""])
            lines.extend(f"- {item}" for item in verdict)
        else:
            lines.extend(["## Verdict", "", "- no findings"])
        return "\n".join(lines) + "\n"


def drift_report(before: dict, final: dict, line: float) -> list:
    """Upward ratio moves that --update may not commit without being named."""
    report = []
    for name, now in sorted(final.items()):
        was = before.get(name)
        if not was or was <= 0:
            continue
        delta = (now - was) / was
        if delta > line:
            report.append({"scenario": name, "before": was, "after": now, "delta": delta})
    return report


def bootstrap_data() -> dict:
    """The empty shell a first `--update` fills; no number here is a measurement."""
    return {
        "schema_version": 1,
        "enforcement": "shadow",
        "commit": "",
        "toolchain": IrBaselineReader().pin(),
        "binaries": {},
        "generated_by": {
            "environment": environment(),
            "tool": "scripts/runtime_evidence_gate.py",
            "note": PROVENANCE_NOTE,
        },
        "measurement_env": dict(MEASUREMENT_ENV),
        "host": {},
        "corpora": runtime_corpora.manifest(),
        "control_scenario": CONTROL,
        "tolerance_hint": None,
        "calibration": {
            "method": CALIBRATION_METHOD,
            "method_version": 1,
            "runner_runs": 0,
            "commit": None,
            "collected_at": None,
        },
        "measurement": {
            "rounds": 7,
            "samples_per_round": 5,
            "batch_target_seconds": 0.1,
            "warmup_seconds": 1.5,
        },
        "scenarios": [ScenarioSpec(name, 1.0).to_dict() for name in SCENARIO_NAMES],
        "samples": {name: [] for name in SCENARIO_NAMES},
        "ratios": {name: [] for name in SCENARIO_NAMES},
    }


def recheck(path: pathlib.Path) -> int:
    """The no-timing checker: hash, structure, ratios and raw samples."""
    try:
        baseline = RuntimeEvidenceBaseline(load_json(path))
    except ValueError as exc:
        print(f"REFUSED: {exc}")
        return REFUSED
    problems = baseline.validate(check_switch=False)
    if problems:
        structural = [p for p in problems if "recorded" not in p and "recomputed" not in p]
        if structural:
            print(f"REFUSED: {len(structural)} structural problem(s):")
            for item in structural:
                print(f"  - {item}")
            return REFUSED
        print(f"MISMATCH: {len(problems)} recomputation problem(s):")
        for item in problems:
            print(f"  - {item}")
        return FAIL
    print(f"OK: recomputed {len(baseline.scenario_names())} scenarios from committed samples, no timing run")
    return 0


def parse_args(argv: list):
    """All flags, including the internal worker mode and the deliberate overrides."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--baseline", type=pathlib.Path, default=BASELINE_PATH, help="baseline to read or write")
    parser.add_argument("--update", action="store_true", help="measure and rewrite the baseline")
    parser.add_argument("--only", action="append", default=[], help="scenario filter, append semantics")
    parser.add_argument("--report-only", action="store_true", help="print a verdict, never return 1")
    parser.add_argument("--recheck", action="store_true", help="recompute committed samples without timing")
    parser.add_argument("--report", type=pathlib.Path, default=None, help="write a markdown report to this path")
    parser.add_argument(
        "--artifact-dir", type=pathlib.Path, default=None, help="write report and samples artifact here"
    )
    parser.add_argument("--worker", default=None, help="internal subprocess mode: one scenario's JSON timing line")
    parser.add_argument("--round", type=int, default=0, help="round number for --worker")
    parser.add_argument("--bootstrap", action="store_true", help="create the first baseline shell, only with --update")
    parser.add_argument("--accept-drift", action="append", default=[], metavar="SCENARIO")
    parser.add_argument("--rotate-holdout", action="append", default=[], metavar="FIXTURE")
    parser.add_argument("--accept-holdout-change", action="store_true")
    parser.add_argument("--rounds", type=int, default=None, help="override the recorded round count")
    parser.add_argument("--samples-per-round", type=int, default=None, help="override the process sample count")
    parser.add_argument("--batch-target-seconds", type=float, default=None, help="override the batch target")
    parser.add_argument("--warmup-seconds", type=float, default=None, help="override the host warm-up")
    return parser.parse_args(argv)


def main(argv: list | None = None) -> int:
    """The one entry point: verify first, measure only when the evidence is trustworthy."""
    args = parse_args(sys.argv[1:] if argv is None else argv)
    if args.bootstrap and not args.update:
        print("REFUSED: --bootstrap only makes sense together with --update")
        return REFUSED
    if args.worker:
        try:
            reference = bootstrap_data() if not args.baseline.exists() else load_json(args.baseline)
            worker = MeasurementWorker(args.worker, args.round, reference)
            worker.emit_json_line()
        except (ValueError, KeyError, OSError) as exc:
            print(f"REFUSED: worker failed: {exc}", file=sys.stderr)
            return REFUSED
        return PASS
    if args.recheck:
        return recheck(args.baseline)

    try:
        data = bootstrap_data() if args.bootstrap else load_json(args.baseline)
        baseline = RuntimeEvidenceBaseline(data)
    except ValueError as exc:
        print(f"REFUSED: {exc}")
        return REFUSED
    problems = [] if args.bootstrap else baseline.validate()
    if problems:
        print(f"REFUSED: {len(problems)} problem(s); no verdict was measured:")
        for item in problems:
            print(f"  - {item}")
        return REFUSED

    if args.report and not args.update:
        # Rendering the committed evidence is a pure function: no worker, no clock, no verdict.
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_bytes(ReportBuilder.render(data, [], None).encode("utf-8"))
        print(f"wrote {args.report} from the committed baseline (no timing)")
        return PASS

    if args.rotate_holdout:
        if not args.update:
            print("REFUSED: --rotate-holdout is a baseline refresh operation and requires --update")
            return REFUSED
        try:
            members = runtime_corpora.rotate(args.rotate_holdout, args.accept_holdout_change)
        except ValueError as exc:
            print(f"REFUSED: {exc}")
            return REFUSED
        data["corpora"]["holdout"]["members"] = members
        data["corpora"]["holdout"]["sha256"] = runtime_corpora.hash_set(members)
        baseline = RuntimeEvidenceBaseline(data)

    selected = SCENARIO_NAMES
    if args.only:
        selected = tuple(name for name in SCENARIO_NAMES if name in args.only)
        if not selected:
            print(f"REFUSED: --only matches no scenario: {', '.join(args.only)}")
            return REFUSED
    if args.update:
        # Fail-fast before the sample budget is spent: an --update rewrites the baseline for
        # every scenario, so a bootstrap shell (or any baseline with empty ratio lists)
        # combined with --only would commit ratios for the selected subset and leave the
        # rest empty — and the median over rounds would then crash on an empty list instead
        # of refusing. Refusing here costs nothing; refusing after the measurement would
        # waste the whole run.
        unmeasured = [
            name for name in SCENARIO_NAMES if name not in selected and not (data.get("ratios") or {}).get(name)
        ]
        if unmeasured:
            print(
                "REFUSED: --update would commit an incomplete baseline; these scenarios have "
                "no committed ratios and are not selected by --only:"
            )
            for name in unmeasured:
                print(f"  - {name}")
            return REFUSED
    overrides = {
        "rounds": args.rounds,
        "samples_per_round": args.samples_per_round,
        "batch_target_seconds": args.batch_target_seconds,
        "warmup_seconds": args.warmup_seconds,
    }
    if any(value is not None for value in overrides.values()) and not args.update:
        # A diagnostic run that silently changed the sample budget would mix "current" ratios
        # from a shorter run with the committed rounds in the same report.
        print("REFUSED: measurement overrides are only valid with --update")
        return REFUSED
    for key, value in overrides.items():
        if value is not None:
            data["measurement"][key] = value
    baseline = RuntimeEvidenceBaseline(data)

    origin = data["generated_by"]["environment"]
    here = environment()
    print(f"baseline generated by: {origin}")
    if origin != here:
        # The shadow phase deliberately does not REFUSED on a different host: the seed is generated
        # locally and the first refresh dispatch moves it to ubuntu-24.04.
        print(f"  note: this run is on {here!r}; the shadow phase reports but does not judge host drift")
    if data["control_scenario"] != CONTROL:
        print(f"REFUSED: unknown control scenario {data['control_scenario']}")
        return REFUSED

    try:
        raw = measure(data, list(selected))
    except (ValueError, OSError, json.JSONDecodeError) as exc:
        print(f"REFUSED: measurement could not be completed: {exc}")
        return REFUSED
    calculator = RatioCalculator()
    checker = RecomputeChecker()
    current_ratios = {}
    verdict = []
    for name in selected:
        # Invariant: measure() produced at least one round for every selected scenario, and
        # validate() (or the bootstrap constructor) guaranteed a numeric, positive
        # baseline_ratio, so neither the aggregation nor the delta arithmetic below can fail.
        ratios = checker.recompute(raw[name])
        current_ratios[name] = calculator.median_of_rounds(ratios)
        before = next(row["baseline_ratio"] for row in data["scenarios"] if row["name"] == name)
        assert isinstance(before, (int, float)) and before > 0
        delta = (current_ratios[name] - before) / before
        message = (
            f"{name}: current {current_ratios[name]:.6f} vs baseline {before:.6f} ({delta:+.2%}); "
            f"speedup {calculator.speedup(before, current_ratios[name]):.4f} (baseline/current)"
        )
        tolerance = data.get("tolerance_hint")
        if tolerance is not None and delta > tolerance:
            verdict.append(
                ("SHADOW REGRESSION (would fail in enforce mode): " if data["enforcement"] == "shadow" else "FAIL: ")
                + message
            )
        else:
            verdict.append("OK: " + message)

    if args.update:
        merged_samples = dict(data["samples"])
        merged_ratios = dict(data["ratios"])
        merged_samples.update(raw)
        for name, rounds in raw.items():
            merged_ratios[name] = checker.recompute(rounds)
        # Invariant: the pre-flight completeness check refused any scenario whose committed
        # ratios are empty and that --only did not select, and every selected scenario was
        # just measured into `raw`, so no merged ratio list can be empty here and
        # median_of_rounds can never see zero rounds.
        assert all(values for values in merged_ratios.values())
        final_ratios = {name: calculator.median_of_rounds(values) for name, values in merged_ratios.items()}
        before = {row["name"]: row["baseline_ratio"] for row in data["scenarios"]}
        tolerance = data.get("tolerance_hint") or 0.0
        # A bootstrap has no prior ratios: there is no line to move and nothing to accept.
        moved = [] if args.bootstrap else drift_report(before, final_ratios, tolerance)
        unnamed = [item["scenario"] for item in moved if item["scenario"] not in args.accept_drift]
        if unnamed:
            print("REFUSED: --update would move these ratios past the line without --accept-drift:")
            for item in moved:
                if item["scenario"] in unnamed:
                    print(f"  - {item['scenario']}: {item['before']:.6f} -> {item['after']:.6f} ({item['delta']:+.2%})")
            return REFUSED
        for item in moved:
            print(f"accepted drift: {item['scenario']} ({item['delta']:+.2%})")
        provenance = Provenance().collect()
        data.update(
            {
                "commit": provenance["commit"],
                "toolchain": provenance["toolchain"],
                "binaries": provenance["binaries"],
                "generated_by": provenance["generated_by"],
                "measurement_env": provenance["measurement_env"],
                "host": provenance["host"],
                "samples": merged_samples,
                "ratios": merged_ratios,
                "scenarios": [
                    ScenarioSpec(name, final_ratios[name], row.get("status", "within_target")).to_dict()
                    for name, row in sorted(((row["name"], row) for row in data["scenarios"]), key=lambda pair: pair[0])
                ],
            }
        )
        RuntimeEvidenceBaseline(data).write(args.baseline)
        print(f"wrote {args.baseline} ({len(final_ratios)} scenarios)")

    report = ReportBuilder.render(data, verdict, current_ratios)
    if args.report:
        args.report.write_bytes(report.encode("utf-8"))
    if args.artifact_dir:
        args.artifact_dir.mkdir(parents=True, exist_ok=True)
        (args.artifact_dir / "runtime-evidence-report.md").write_bytes(report.encode("utf-8"))
        (args.artifact_dir / "runtime-evidence-samples.json").write_bytes(
            (
                json.dumps(
                    {"samples": raw, "ratios": current_ratios, "calibration": ReportBuilder.calibration_feed(data)},
                    indent=2,
                    sort_keys=True,
                )
                + "\n"
            ).encode("utf-8")
        )
    print(report)
    verdict_lines = [line for line in verdict if line.startswith("FAIL:")]
    if verdict_lines:
        print("\n".join(verdict_lines))
        if args.report_only:
            return PASS
        return FAIL if data["enforcement"] == "enforce" else PASS
    print("OK: no ratio beyond the recorded tolerance")
    return PASS


if __name__ == "__main__":
    sys.exit(main())
