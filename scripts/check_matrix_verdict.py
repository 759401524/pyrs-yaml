#!/usr/bin/env python3
"""Fail unless every job a pull request's merge gate depends on actually succeeded.

Why this exists, measured rather than theorised: branch protection matches check *names*, and a
matrix contributes one name per leg - `test (windows-latest, 3.8)`, `wheel smoke (macos-latest, 3.14)`,
fourteen of the first and ten of the second since `scripts/ci_matrix_plan.py` took over the grid. Two
pull requests in one hour got through that:

* #298 was rebase-merged while `test (windows-latest, 3.8)` had never been consulted; the leg carried
  a real defect - two checkers could not run on the floor `pyproject.toml` promises, one of them
  unimportable since it was written - and it surfaced only on the next pull request.
* #299 went red on `Hygiene` for a formatter's fix that sat unsquashed next to the commit CI was
  checking, which is the same shape: a check that no merge decision consumes is a report, not a gate.

So one job here is the thing to make required: it `needs` the whole matrix and turns those names into 1.
The job feeds it `toJSON(needs)` - GitHub's own record of each leg's result - and the verdict is a
pure function so `tests/test_matrix_verdict_gate.py` can hand it the shapes that must bite
(a skipped leg, a cancelled leg, a success) instead of waiting for a real runner to misbehave.

The second input is the change classification. `ci.yml` now triggers on every pull request, because a
required check that never reports is a deadlock - measured on PR #319, where a docs-only pull request had
every check it produced passing and the merge still refused with `Required status check "Test matrix (all
legs)" is expected`. The heavy legs are therefore *skipped on purpose* for a prose-only changeset, and the
verdict tolerates a skipped leg only while `CODE_CHANGED=false`, which is the one condition that makes the
tolerance safe: the classification job itself, and the docs gates that replace the skipped legs for that shape
of change, must succeed whatever the answer says.

Usage:
    python scripts/check_matrix_verdict.py            # reads $NEEDS and $CODE_CHANGED
    python scripts/check_matrix_verdict.py --json '{}' # explicit input, for tests and poking
    python scripts/check_matrix_verdict.py --jobs-file jobs.ndjson  # offline evidence replay
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
from datetime import datetime
from pathlib import Path
from typing import NamedTuple

# A leg that never ran is not a pass. `skipped` is what a matrix leg reports when a sibling it
# depends on failed, and `cancelled` is what `concurrency: cancel-in-progress` leaves behind when a
# newer push supersedes the run - both have to be refused, or the verdict inherits the hole it is
# meant to close.
ACCEPTED = ("success",)

# Jobs that run for every pull request regardless of what it touches: the classifier, and the gates that
# verify the prose this repository publishes. Their being skipped is never explainable by a changeset.
ALWAYS_RUNNING = ("changes", "docs-gates")

# GitHub's `toJSON(needs)` reports a matrix aggregate whose legs were all abandoned by GitHub's
# queue as `abandoned` (not `cancelled`). Only the four aggregates below may be degraded, and only
# when the run's job-level record supplies positive evidence that the missing macOS legs were
# cancelled before a runner was ever assigned. `verdict()` above stays strictly `success`-only.
DEGRADABLE_AGGREGATES = {
    "build": "build (",
    "release-wheels": "release wheel recipe (",
    "test": "test (",
    "wheel-smoke": "wheel smoke (",
}
DOWNSTREAM_OF_DEGRADED = {
    "compliance-report": "release-wheels",
    "test": "build",
    "wheel-smoke": "build",
}
MIN_QUEUE_SECONDS = 840
MAX_QUEUE_SECONDS = 1560
SUMMARY_MARKER = "matrix verdict: DEGRADED"
BLIND_SPOT_POINTER = "(pj)"
UNEXPLAINED_CONCLUSIONS = ("failure", "timed_out", "action_required", "cancelled")


def verdict(needs: dict[str, object], code_changed: bool = True) -> list[str]:
    """Every reason this run must not be called green, as one-line messages.

    Args:
        needs: the `toJSON(needs)` object the fan-in job receives.
        code_changed: what the `changes` job classified. When false, a skipped heavy leg is the designed
            outcome of a prose-only pull request; when true, a skip means a leg that owed the merge decision
            a result did not deliver one.

    """
    problems: list[str] = []
    if not needs:
        return ["no jobs were reported: the fan-in lists nothing to wait for"]
    for job in sorted(needs):
        entry = needs[job]
        result = entry.get("result") if isinstance(entry, dict) else None
        if not isinstance(result, str):
            problems.append(f"{job}: no result recorded ({result!r})")
        elif result in ACCEPTED:
            continue
        elif result == "skipped" and not code_changed and job not in ALWAYS_RUNNING:
            continue  # prose-only: this leg was owed nothing, and the classifier said so on the record
        else:
            problems.append(f"{job}: {result}")
    return problems


# `NamedTuple` rather than `@dataclass`: the fan-in's checker is also loaded via
# `importlib.util.spec_from_file_location` in tests, and a dataclass with lazy annotations
# resolves `sys.modules.get(cls.__module__).__dict__`, which is None for a module that was
# never registered under its own name. A NamedTuple is immutable, 3.8-compatible, and needs
# no module registry lookup.
class Exemption(NamedTuple):
    """One audited leg (or induced downstream skip) that a DEGRADED verdict tolerates."""

    aggregate: str
    leg: str
    reason: str
    queue_seconds: int
    downstream: str


class Classification(NamedTuple):
    """The gate's decision: GREEN (clean), DEGRADED (audited exemptions), or RED."""

    status: str
    problems: list[str]
    exemptions: list[Exemption]
    degraded_streak_count: int


def parse_iso(value: object) -> datetime | None:
    """Parse a GitHub Actions ISO timestamp, tolerating the trailing `Z` on Python 3.8."""
    if not isinstance(value, str) or not value.strip():
        return None
    try:
        return datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError:
        return None


def queue_wait_seconds(job: dict) -> float | None:
    """Seconds between creation/start and completion when the leg never left the queue."""
    created = parse_iso(job.get("created_at"))
    started = parse_iso(job.get("started_at"))
    completed = parse_iso(job.get("completed_at"))
    if created is None or started is None or completed is None or started != created:
        return None
    return (completed - created).total_seconds()


def unassigned_queue_timeout(job: dict) -> bool:
    """Positive evidence that a macOS leg was cancelled while waiting for a runner.

    Everything here must hold at once: a completed cancelled job, no runner name or id, no steps,
    start == creation (it never began), a queue wait inside the observed GitHub-capacity window,
    and a macOS name or label. A job cancelled mid-flight by `cancel-in-progress` has a runner and
    steps; a short cancellation has not waited out the queue window; a non-macOS cancellation is
    never excused.
    """
    if job.get("conclusion") != "cancelled" or job.get("status") != "completed":
        return False
    if job.get("runner_name") != "":
        return False
    runner_id = job.get("runner_id")
    if isinstance(runner_id, bool) or not isinstance(runner_id, int) or runner_id != 0:
        return False
    steps = job.get("steps")
    if not isinstance(steps, list) or steps != []:
        return False
    wait = queue_wait_seconds(job)
    if wait is None or not (MIN_QUEUE_SECONDS <= wait <= MAX_QUEUE_SECONDS):
        return False
    name = job.get("name")
    is_macos = isinstance(name, str) and "macos" in name.lower()
    if not is_macos:
        labels = job.get("labels")
        if isinstance(labels, list):
            is_macos = any(isinstance(label, str) and "macos" in label.lower() for label in labels)
    return is_macos


def exemption_reason(job: dict, wait: float) -> str:
    """The audit line printed for one exempted leg."""
    return (
        "macOS leg cancelled before a runner was assigned: "
        'conclusion="cancelled", status="completed", runner_name="", runner_id=0, steps=[], '
        f"created_at==started_at, waited {round(wait)}s "
        f"({MIN_QUEUE_SECONDS}-{MAX_QUEUE_SECONDS}s window)"
    )


def _record_text(record: object) -> str:
    """Extract the printable summary text from a string or a GitHub check-run object."""
    if isinstance(record, str):
        return record
    if isinstance(record, dict):
        parts: list[str] = []
        output = record.get("output")
        if isinstance(output, dict):
            for key in ("title", "summary"):
                value = output.get(key)
                if isinstance(value, str):
                    parts.append(value)
        for key in ("summary", "title", "name"):
            value = record.get(key)
            if isinstance(value, str):
                parts.append(value)
        return "\n".join(parts)
    return ""


def degraded_streak(records, newest_first: bool = False) -> int:
    """Count consecutive `matrix verdict: DEGRADED` check-run summaries.

    Args:
        records: check-run summaries as strings or check-run objects.
        newest_first: pass True when the caller's list starts with the most recent check run;
            otherwise records are expected oldest -> newest and the trailing run is counted.

    """
    ordered = list(records)
    if newest_first:
        ordered.reverse()
    count = 0
    for record in reversed(ordered):
        if SUMMARY_MARKER in _record_text(record):
            count += 1
        else:
            break
    return count


def exemption_budget(streak: int) -> int | None:
    """Allowed positive-evidence macOS legs before budget is exhausted.

    streak < 3: None (unbounded)
    streak == 3: 4
    streak == 4: 3
    streak >= 5: 2  (floor: never deadlock on 1-2 flaky macOS cells)
    """
    if streak < 3:
        return None
    return max(2, 7 - streak)


def fetch_run_jobs(run_id: str, repo: str) -> list[dict]:
    """All jobs of a run, paginated one JSON object per line (single-page `gh api` truncates at 30)."""
    proc = subprocess.run(
        ["gh", "api", "--paginate", f"repos/{repo}/actions/runs/{run_id}/jobs", "--jq", ".jobs[]"],
        capture_output=True,
        text=True,
        check=True,
    )
    return [json.loads(line) for line in proc.stdout.splitlines() if line.strip()]


def load_jobs_file(path: str) -> list[dict]:
    """Read job records from an NDJSON or JSON-array file, for offline replays and tests."""
    with Path(path).open(encoding="utf-8") as handle:
        text = handle.read().strip()
    if not text:
        raise ValueError("jobs file is empty")
    try:
        parsed = json.loads(text)
        if isinstance(parsed, list):
            return [row for row in parsed if isinstance(row, dict)]
        if isinstance(parsed, dict):
            for key in ("jobs", "run_jobs"):
                nested = parsed.get(key)
                if isinstance(nested, list):
                    return [row for row in nested if isinstance(row, dict)]
    except json.JSONDecodeError:
        pass
    return [json.loads(line) for line in text.splitlines() if line.strip()]


def classify(
    needs: dict[str, object],
    code_changed: bool = True,
    run_jobs: list[dict] | None = None,
    degraded_streak_count: int = 0,
) -> Classification:
    """Apply the strict verdict, then tolerate only evidence-backed macOS queue-timeout cancellations.

    The strict `verdict()` is always the first gate. A clean answer stays GREEN without consulting
    job-level evidence; anything else requires positive evidence from every job in the run and a
    whitelisted aggregate. A long DEGRADED streak shrinks the budget of positive-evidence macOS legs
    rather than cutting all exemptions off. No evidence means RED.
    """
    problems = verdict(needs, code_changed=code_changed)
    if not problems:
        return Classification("GREEN", [], [], 0)
    streak = max(0, int(degraded_streak_count))
    if not run_jobs or not code_changed:
        reason = "no code changes" if not code_changed else "no run jobs evidence"
        return Classification(
            "RED",
            [*problems, f"cannot exempt {len(problems)} problem(s): {reason} (fail closed)"],
            [],
            streak,
        )

    remaining = list(problems)
    exempted_lines: set[str] = set()
    exemptions: list[Exemption] = []
    degraded_parents: set[str] = set()

    # Global invariant: no failure, timeout, action-required or cancellation anywhere in the run
    # may pass without its own positive evidence of an unassigned macOS queue timeout.
    for job in run_jobs:
        conclusion = job.get("conclusion")
        if conclusion in UNEXPLAINED_CONCLUSIONS and not unassigned_queue_timeout(job):
            name = job.get("name")
            label = name if isinstance(name, str) else "<unnamed job>"
            remaining.append(f"{label}: {conclusion} (unexplained)")

    # Two passes: `verdict()` sorts job names, so an induced downstream skip such as
    # `compliance-report` (after `release-wheels`) or `test` (after `build`) can appear before
    # its degraded parent in `problems`.
    for line in problems:
        job, sep, result = line.partition(": ")
        if not sep or result.strip() != "abandoned" or job not in DEGRADABLE_AGGREGATES:
            continue
        prefix = DEGRADABLE_AGGREGATES[job]
        legs = [item for item in run_jobs if isinstance(item.get("name"), str) and item["name"].startswith(prefix)]
        timed_out = [item for item in legs if unassigned_queue_timeout(item)]
        all_explainable = (
            bool(legs)
            and bool(timed_out)
            and all(item.get("conclusion") == "success" or unassigned_queue_timeout(item) for item in legs)
        )
        if not all_explainable:
            continue
        degraded_parents.add(job)
        exempted_lines.add(line)
        for item in timed_out:
            wait = queue_wait_seconds(item) or 0.0
            exemptions.append(
                Exemption(
                    job,
                    item["name"],
                    exemption_reason(item, wait),
                    round(wait),
                    "",
                )
            )

    changes_entry = needs.get("changes")
    changes_ok = isinstance(changes_entry, dict) and changes_entry.get("result") == "success"
    for line in problems:
        job, sep, result = line.partition(": ")
        if not sep or result.strip() != "skipped" or job not in DOWNSTREAM_OF_DEGRADED:
            continue
        parent = DOWNSTREAM_OF_DEGRADED[job]
        if parent in degraded_parents and changes_ok:
            exempted_lines.add(line)
            exemptions.append(
                Exemption(
                    parent,
                    job,
                    f'downstream induced skip of degraded parent `{parent}`; `changes` reported "success"',
                    0,
                    line,
                )
            )

    remaining = [line for line in remaining if line not in exempted_lines]
    if remaining:
        return Classification("RED", remaining, [], streak)
    budget = exemption_budget(streak)
    if exemptions and budget is not None:
        positive = sum(1 for item in exemptions if item.queue_seconds > 0)
        if positive > budget:
            return Classification(
                "RED",
                [
                    f"exemption budget exhausted: {positive} positive-evidence macOS legs "
                    f"exceed budget {budget} at streak {streak}"
                ],
                [],
                streak,
            )
    status = "DEGRADED" if exemptions else "GREEN"
    return Classification(status, remaining, exemptions, streak)


def format_summary(result: Classification, needs: dict[str, object], run_id: str) -> str:
    """The `$GITHUB_STEP_SUMMARY` audit table for every DEGRADED verdict."""
    if result.status == "DEGRADED":
        lines = [
            "## Test matrix (all legs): DEGRADED",
            "",
            'This merge gate is degraded, not clean: `ACCEPTED = ("success",)` and the strict '
            "`verdict()` baseline are unchanged. Only macOS legs with positive evidence of never "
            "having been assigned a runner are exempted; every other failure or cancellation stays RED.",
            "",
            "| Aggregate job | Leg | Positive evidence | Queue wait (s) | Run ID | "
            "Downstream induced skip | Blind spot |",
            "| --- | --- | --- | --- | --- | --- | --- |",
        ]
        for item in result.exemptions:
            evidence = (
                item.reason
                if not item.downstream
                else f"downstream induced skip of degraded parent `{item.aggregate}`; `changes=success`"
            )
            wait = str(item.queue_seconds) if item.queue_seconds else "n/a"
            downstream = item.downstream if item.downstream else "—"
            lines.append(
                f"| `{item.aggregate}` | `{item.leg}` | {evidence} | {wait} | "
                f"`{run_id}` | {downstream} | `{BLIND_SPOT_POINTER}` |"
            )
        budget = exemption_budget(result.degraded_streak_count)
        budget_text = "unbounded" if budget is None else str(budget)
        lines += [
            "",
            f"Exempted entries: {len(result.exemptions)}; unexplained problems: {len(result.problems)}; "
            f"consecutive DEGRADED verdicts: {result.degraded_streak_count + 1} "
            f"(warning at 3; exemption budget {budget_text} positive-evidence macOS leg(s)).",
            "",
            f"Known blind spot and exit conditions: `{BLIND_SPOT_POINTER}` in `docs/dev/quality-ledger.md`.",
            "",
        ]
        return "\n".join(lines)
    if result.status == "RED":
        return "\n".join(
            [
                "## Test matrix (all legs): RED",
                "",
                f"{len(result.problems)} problem(s) refused the merge gate; run `{run_id}`.",
                "",
            ]
        )
    return "\n".join(
        [
            "## Test matrix (all legs): clean",
            "",
            f"All {len(needs)} job(s) accounted for; run `{run_id}`.",
            "",
        ]
    )


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--json", dest="payload", default=None, help="the needs object, for tests")
    parser.add_argument(
        "--code-changed",
        dest="code_changed",
        default=None,
        help="'true' or 'false'; defaults to the $CODE_CHANGED the fan-in job exports",
    )
    parser.add_argument("--jobs-file", default=None, help="NDJSON or JSON array of run jobs (offline replay)")
    parser.add_argument(
        "--history",
        type=int,
        default=None,
        help="consecutive prior DEGRADED verdicts (default: $DEGRADED_STREAK or 0)",
    )
    parser.add_argument("--run-id", default=None, help="GitHub Actions run ID (default: $GITHUB_RUN_ID)")
    args = parser.parse_args(argv[1:])

    raw = args.payload if args.payload is not None else os.environ.get("NEEDS", "")
    if not raw.strip():
        print("NEEDS is empty: the job must pass `toJSON(needs)` in its environment")
        return 1
    # Anything but an explicit `false` is treated as "code changed", so a missing or garbled classification
    # demands the full matrix instead of quietly excusing it. The failure this protects against is the
    # tolerance itself becoming the hole: a skipped leg has to be *justified*, not merely present.
    declared = args.code_changed if args.code_changed is not None else os.environ.get("CODE_CHANGED", "")
    code_changed = declared.strip().lower() != "false"
    try:
        needs = json.loads(raw)
    except json.JSONDecodeError as error:  # a malformed payload must not read as a pass
        print(f"could not parse the needs object: {error}")
        return 1
    if not isinstance(needs, dict):
        print(f"expected an object of jobs, got {type(needs).__name__}")
        return 1

    problems = verdict(needs, code_changed=code_changed)
    run_jobs: list[dict] | None = None
    # Job-level evidence is fetched only when GitHub reports an `abandoned` aggregate; reading it
    # unconditionally would require `actions: read` and a live API on every prose-only pull request.
    if any(": abandoned" in line for line in problems):
        try:
            if args.jobs_file:
                run_jobs = load_jobs_file(args.jobs_file)
            else:
                run_id = args.run_id or os.environ.get("GITHUB_RUN_ID", "")
                repo = os.environ.get("GITHUB_REPOSITORY", "")
                if not run_id or not repo:
                    raise RuntimeError("GITHUB_RUN_ID and GITHUB_REPOSITORY are needed to read run jobs")
                run_jobs = fetch_run_jobs(run_id, repo)
        except (OSError, ValueError, json.JSONDecodeError, subprocess.CalledProcessError, RuntimeError) as error:
            print(f"matrix verdict: RED (could not read run jobs: {error})")
            for line in problems:
                print(f"  - {line}")
            print("  - run jobs evidence unavailable (fail closed)")
            return 1

    declared_history = args.history if args.history is not None else os.environ.get("DEGRADED_STREAK", "0")
    try:
        streak = int(declared_history)
    except (TypeError, ValueError):
        print(f"matrix verdict: RED (could not read DEGRADED streak: {declared_history!r}; fail closed)")
        return 1

    result = classify(needs, code_changed=code_changed, run_jobs=run_jobs, degraded_streak_count=streak)
    run_id = args.run_id or os.environ.get("GITHUB_RUN_ID", "") or "offline"
    if result.status == "DEGRADED":
        budget = exemption_budget(streak)
        budget_text = "unbounded" if budget is None else str(budget)
        print(f"matrix verdict: DEGRADED ({len(result.exemptions)} leg(s) exempted, 0 problem(s))")
        for item in result.exemptions:
            print(f"  - {item.leg}: {item.reason}")
        print(
            f"::warning title=CI DEGRADED::{len(result.exemptions)} macOS leg(s) exempted "
            f"before runner assignment (consecutive DEGRADED {streak + 1}; exemption budget "
            f"{budget_text} macOS leg(s)); see {BLIND_SPOT_POINTER} in docs/dev/quality-ledger.md"
        )
        summary_path = os.environ.get("GITHUB_STEP_SUMMARY")
        if summary_path:
            with Path(summary_path).open("a", encoding="utf-8") as handle:
                handle.write(format_summary(result, needs, run_id))
        return 0
    if result.status == "GREEN":
        print(f"matrix verdict: GREEN ({len(needs)} job(s) accounted for, code_changed={str(code_changed).lower()})")
        return 0
    print(f"matrix verdict: RED ({len(result.problems)} leg(s) not successful)")
    for line in result.problems:
        print(f"  - {line}")
    print(
        "\n`Test matrix (all legs)` is the single check to make required in branch protection;\n"
        "if it is not required, a leg can still fail and the pull request still merge."
    )
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
