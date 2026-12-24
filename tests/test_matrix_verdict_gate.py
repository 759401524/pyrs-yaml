"""Self-test for the matrix fan-in (`scripts/check_matrix_verdict.py`).

The point of the fan-in is that one check name can require every leg of the matrix, so the thing that
must not be soft is the verdict itself. Each case below is a shape a real run produces:

* every leg green - the only pass;
* one leg `failure` - what a red matrix row looks like;
* one leg `skipped` - what the others become when a dependency of theirs died, which is precisely the
  case a naive "no failures reported" check waves through;
* one leg `cancelled` - what `concurrency: cancel-in-progress` leaves when a newer push supersedes the
  run, i.e. the leg never spoke at all;
* an empty object - a fan-in whose `needs:` list was edited away would then green-light anything;
* a leg `skipped` by the change classification - a prose-only pull request is *not* owed a Rust matrix, and
  the verdict says so only when the classifier reported `code=false`, which is the difference between a
  documented exemption and a hole.

Wiring is asserted too: a verdict no job runs is documentation, and a job whose `needs:` stops
matching the matrix is the same hole re-opened quietly.
"""

from __future__ import annotations

import importlib.util
import json
import re
import sys
from datetime import datetime, timedelta
from pathlib import Path

import pytest

REPO_ROOT = Path(__file__).resolve().parent.parent
GATE_PATH = REPO_ROOT / "scripts" / "check_matrix_verdict.py"
WORKFLOW = REPO_ROOT / ".github" / "workflows" / "ci.yml"
FIXTURE_PATH = REPO_ROOT / "tests" / "fixtures" / "matrix_verdict_degraded.json"


def _load():
    spec = importlib.util.spec_from_file_location("check_matrix_verdict", GATE_PATH)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


@pytest.fixture(scope="module")
def gate():
    return _load()


def jobs_block(text: str) -> str:
    """Everything under the top-level `jobs:` key.

    Needed because the job-name pattern also matches the keys of `on:` (`push:`, `schedule:`,
    `workflow_dispatch:`) two spaces deep, and a test that read `push` as a job demanded a check
    named `push` in the fan-in. That is how this file's own baseline went red.
    """
    return text.split("\njobs:\n", 1)[1]


def job_names(text: str) -> set[str]:
    return set(re.findall(r"^  ([a-z][a-z0-9-]*):\n", jobs_block(text), re.M))


def job_body(text: str, name: str) -> str:
    """One job's own mapping, from its heading to the next job's heading."""
    match = re.search(rf"^  {name}:\n((?:.*\n)*?)(?=^  [a-z][a-z0-9-]*:\n|\Z)", jobs_block(text), re.M)
    assert match, f"no job named {name}"
    return match.group(1)


def fan_in_needs(text: str) -> set[str]:
    body = job_body(text, "matrix-verdict")
    match = re.search(r"^\s*needs: \[([^\]]+)\]", body, re.M)
    assert match, "the fan-in declares no needs"
    return {name.strip() for name in match.group(1).split(",")}


def fan_in_body(text: str) -> str:
    """The `matrix-verdict` job's own text, from its heading to the next job's."""
    return job_body(text, "matrix-verdict")


def leg(result):
    return {"result": result, "outputs": {}, "needs": []}


# ── the verdict ───────────────────────────────────────────────────────────────────


def test_all_success_is_the_only_green(gate):
    needs = {"test (ubuntu-latest, 3.8)": leg("success"), "test-freethreaded": leg("success")}
    assert gate.verdict(needs) == []


@pytest.mark.parametrize("result", ["failure", "skipped", "cancelled", "neutral", None])
def test_anything_else_is_red(gate, result):
    needs = {"a": leg("success"), "b": leg(result)}
    problems = gate.verdict(needs)
    assert problems, f"{result!r} read as a pass"
    assert "b" in problems[0], problems


def test_a_skipped_leg_is_red_by_default(gate):
    """The default is the strict answer: an unread classification must demand the full matrix."""
    needs = {"a": leg("success"), "b": leg("skipped")}
    assert gate.verdict(needs) == ["b: skipped"]
    assert gate.verdict(needs, code_changed=True) == ["b: skipped"]


def test_a_prose_only_changeset_excuses_the_heavy_legs(gate):
    """`skipped` is a documented exemption only while the classifier says nothing code-affecting changed."""
    needs = {"changes": leg("success"), "docs-gates": leg("success"), "build": leg("skipped"), "test": leg("skipped")}
    assert gate.verdict(needs, code_changed=False) == []


def test_the_classifier_and_the_docs_gates_are_never_excused(gate):
    """The jobs that justify the tolerance are the ones that must not rely on it.

    If `changes` can be skipped, "nothing changed" becomes self-attested, and if `docs-gates` can be, a
    prose-only pull request merges with the prose unverified - the exact hole the exemption replaces.
    """
    needs = {"changes": leg("skipped"), "docs-gates": leg("success"), "build": leg("skipped")}
    assert gate.verdict(needs, code_changed=False) == ["changes: skipped"]
    needs = {"changes": leg("success"), "docs-gates": leg("failure"), "build": leg("skipped")}
    assert gate.verdict(needs, code_changed=False) == ["docs-gates: failure"]


def test_a_red_leg_stays_red_whatever_the_classification(gate):
    for code_changed in (True, False):
        needs = {"changes": leg("success"), "docs-gates": leg("success"), "clippy": leg("failure")}
        assert gate.verdict(needs, code_changed=code_changed) == ["clippy: failure"]


def test_cli_reads_the_classification_and_defaults_to_strict(gate, monkeypatch):
    payload = json.dumps({"changes": leg("success"), "build": leg("skipped")})
    monkeypatch.setenv("NEEDS", payload)
    monkeypatch.setenv("CODE_CHANGED", "false")
    assert gate.main(["x"]) == 0
    monkeypatch.setenv("CODE_CHANGED", "")
    assert gate.main(["x"]) == 1, "a missing classification must not excuse a skipped leg"
    monkeypatch.setenv("CODE_CHANGED", "false")
    assert gate.main(["x", "--code-changed", "true"]) == 1, "an explicit flag beats the environment"


def test_a_silently_empty_fan_in_is_red(gate):
    assert gate.verdict({}) == ["no jobs were reported: the fan-in lists nothing to wait for"]


def test_cli_exit_codes(gate):
    assert gate.main(["x", "--json", json.dumps({"a": leg("success")})]) == 0
    assert gate.main(["x", "--json", json.dumps({"a": leg("failure")})]) == 1
    assert gate.main(["x", "--json", "not json"]) == 1
    assert gate.main(["x", "--json", "[]"]) == 1, "a list is not the needs object"


def test_missing_environment_is_refused(gate, monkeypatch):
    monkeypatch.delenv("NEEDS", raising=False)
    assert gate.main(["x"]) == 1, "an unread verdict must not default to green"


# ── the wiring ────────────────────────────────────────────────────────────────────


def test_the_fan_in_job_exists_and_waits_on_the_test_surface():
    text = WORKFLOW.read_text(encoding="utf-8")
    assert "name: Test matrix (all legs)" in text, "no single check to make required"
    job = fan_in_body(text)
    needs = re.search(r"^\s*needs: \[([^\]]+)\]", job, re.M)
    assert needs, "the fan-in declares no needs"
    waited = {name.strip() for name in needs.group(1).split(",")}
    assert {"test", "test-freethreaded", "build"} <= waited, waited
    assert "toJSON(needs)" in job, "the verdict is not fed the legs' results"
    assert "check_matrix_verdict.py" in job, "the job does not run the checker"


def test_the_fan_in_waits_on_every_job_in_the_workflow():
    """The list cannot quietly fall behind the file.

    A fan-in over three of eleven names lets a red `clippy`, `no_std`, MSRV or property-tier merge just
    as easily as the matrix leg that motivated it - so the rule is exact, not a sample: every job in
    `ci.yml` must be in `needs`, except the verdict itself and `main-gate`, which deliberately runs only
    on `push` to keep the default-branch history and badge current and would otherwise never have a
    result to report on a pull request.
    """
    text = WORKFLOW.read_text(encoding="utf-8")
    waited = fan_in_needs(text)
    expected = job_names(text) - {"matrix-verdict", "main-gate"}
    assert expected, "no jobs found: the heading pattern stopped matching ci.yml"
    assert waited == expected, (
        f"not covered by the fan-in: {sorted(expected - waited)}; unknown jobs listed: {sorted(waited - expected)}"
    )
    # `skipped` is a refusal except where the change classification *says* it is the designed outcome, so
    # the exemption has to be attributable to that job and cannot be used to excuse anything else.
    for name in sorted(waited - {"changes", "docs-gates"}):
        condition = re.search(r"if: \$\{\{ (.+?) \}\}", job_body(text, name))
        if condition is None:
            continue
        clause = condition.group(1)
        assert "push" in clause or "pull_request" in clause or "needs.changes.outputs.code" in clause, (
            f"{name}: conditional on something outside the event and the classification, so its absence "
            f"reads as `skipped` for a reason the verdict cannot attribute: {clause}"
        )
    # The classifier itself must be unconditional: an exemption that reports its own verdict can be
    # self-attested, and the heavy legs must name it in `needs` or GitHub resolves the reference to an
    # empty string and silently skips them.
    classifier = job_body(text, "changes")
    assert "if:" not in classifier, "the classifier must run on every pull request"
    for name in sorted(waited - {"changes", "docs-gates", "matrix-verdict"}):
        body = job_body(text, name)
        if "needs.changes.outputs.code" in body:
            assert re.search(r"^\s*needs: [^\n]*changes", body, re.M), (
                f"{name}: reads the classification without declaring `changes` in needs"
            )


def test_the_verdict_only_runs_where_a_merge_decision_exists():
    """`workflow_dispatch` has no merge to gate; running red there would train people to ignore it."""
    job = fan_in_body(WORKFLOW.read_text(encoding="utf-8"))
    assert re.search(r"if: \$\{\{ always\(\) && github.event_name == 'pull_request' \}\}", job), (
        "the verdict must run on pull requests only, and must survive a red leg (`always()`)"
    )


def test_every_matrix_leg_is_reachable_from_the_fan_in():
    """A job that produces check names (a `strategy:` matrix) must be waited on.

    Bounded to each job's own body: the first version of this search let `(?:.*\n)*?` run past a job
    boundary, so every job in the file looked like a matrix producer and the assertion could only pass
    because of an `or` escape clause that hid it.
    """
    text = WORKFLOW.read_text(encoding="utf-8")
    producing = {name for name in job_names(text) if "    strategy:" in job_body(text, name)}
    assert producing, "no matrix jobs found: the probe for them stopped matching"
    waited = fan_in_needs(text)
    assert producing <= waited, f"matrix producers outside the fan-in: {sorted(producing - waited)}"


def test_the_instruction_count_gate_is_a_leg_and_exists_once():
    """A gate in another workflow is invisible to `toJSON(needs)`; #522's red leg proved the shape.

    The count gate runs in `ci.yml` so the verdict reads it, and it exists in one place: a copy left
    in `codspeed.yml` would keep reporting a result no merge decision consumes.
    """
    text = WORKFLOW.read_text(encoding="utf-8")
    assert "scripts/ir_gate.py" in job_body(text, "ir"), "the ci.yml `ir` job does not run the gate"
    codspeed = (REPO_ROOT / ".github" / "workflows" / "codspeed.yml").read_text(encoding="utf-8")
    assert "ir" not in job_names(codspeed), "the count gate is duplicated outside the fan-in"


def test_the_hook_set_is_a_leg_and_exists_once():
    """Measured on PR #632: the hook-set check reported failure while the verdict reported success.

    `prek hook set on the full tree` lived in `hygiene.yml`, and `toJSON(needs)` only carries the jobs of
    the workflow the fan-in lives in, so a changeset the repository's own hook set rejects could be merged
    on a green verdict - the same shape as #522's red `ir` leg and #299's unsquashed formatter, and the
    reason this file asserts the instruction gate is a leg too. The job now runs here, once: a copy kept
    outside the fan-in would be a report again, and an `if:` on it would make its absence a `skipped` the
    verdict has no way to attribute. Both directions were proven by mutation: dropping `hooks` from the
    fan-in's `needs` reddened this test and the exact-set test, and a second workflow carrying
    `prek run --all-files` reddened this one alone.
    """
    text = WORKFLOW.read_text(encoding="utf-8")
    assert "hooks" in job_names(text), "ci.yml declares no hook-set job for the verdict to wait on"
    body = job_body(text, "hooks")
    assert "prek run --all-files" in body, "the job does not run the hook set over the tree"
    assert "name: prek hook set on the full tree" in body, "the check name is not the one the record names"
    assert not re.search(r"^ {4}if:", body, re.M), (
        "a conditional job reads as `skipped` for a reason the verdict cannot attribute"
    )
    assert "hooks" in fan_in_needs(text), "the hook set is a job the merge verdict does not wait on"
    outside = [
        path.name
        for path in sorted((REPO_ROOT / ".github" / "workflows").glob("*.yml"))
        if path.name != "ci.yml" and "prek run --all-files" in path.read_text(encoding="utf-8")
    ]
    assert not outside, f"the whole-tree hook set runs outside the fan-in again: {outside}"


def test_the_checker_stays_loadable_on_the_supported_floor(gate):
    """The fan-in runs on 3.8; annotations that 3.8 evaluates at import time would break the gate."""
    text = GATE_PATH.read_text(encoding="utf-8")
    assert "from __future__ import annotations" in text
    assert "removeprefix" not in text and "removesuffix" not in text


# ── bounded macOS queue-timeout tolerance ────────────────────────────────────────────


def fixture():
    return json.loads(FIXTURE_PATH.read_text(encoding="utf-8"))


def queued_leg(name: str, wait: int = 900, os_name: str = "macos-latest") -> dict:
    """A completed cancelled leg that never got a runner and sat in the queue `wait` seconds."""
    created = datetime(2026, 12, 23, 1, 8, 26)
    completed = created + timedelta(seconds=wait)

    def stamp(value: datetime) -> str:
        return value.strftime("%Y-%m-%dT%H:%M:%SZ")

    return {
        "name": name,
        "status": "completed",
        "conclusion": "cancelled",
        "runner_name": "",
        "runner_id": 0,
        "steps": [],
        "created_at": stamp(created),
        "started_at": stamp(created),
        "completed_at": stamp(completed),
        "labels": [os_name],
    }


def executed_leg(
    name: str,
    conclusion: str = "failure",
    os_name: str = "macos-latest",
    runner_name: str = "GitHub Actions 1000091937",
    runner_id: int = 1000091937,
    steps: list | None = None,
) -> dict:
    """A leg that actually reached a runner, so its cancellation/failure has to count."""
    created = datetime(2026, 12, 23, 1, 8, 26)
    return {
        "name": name,
        "status": "completed",
        "conclusion": conclusion,
        "runner_name": runner_name,
        "runner_id": runner_id,
        "steps": [{"name": "Set up job", "conclusion": "success"}] if steps is None else steps,
        "created_at": created.strftime("%Y-%m-%dT%H:%M:%SZ"),
        "started_at": (created + timedelta(seconds=5)).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "completed_at": (created + timedelta(seconds=120)).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "labels": [os_name],
    }


DEGRADED_NEEDS = {
    "changes": leg("success"),
    "build": leg("success"),
    "release-wheels": leg("abandoned"),
    "test": leg("abandoned"),
    "wheel-smoke": leg("abandoned"),
    "compliance-report": leg("skipped"),
}


def positive_evidence_needs(count: int) -> tuple[dict, list[dict]]:
    """One `test` aggregate with `count` unassigned macOS legs and no other problems."""
    needs = {"changes": leg("success"), "test": leg("abandoned")}
    run_jobs = [queued_leg(f"test (macos-latest, 3.{8 + index})", wait=900 + index) for index in range(count)]
    return needs, run_jobs


def test_a_macos_failure_is_never_excused_even_beside_valid_queue_timeouts(gate):
    """Two legitimate queue timeouts do not launder a sibling leg that really failed."""
    run_jobs = [
        queued_leg("test (macos-latest, 3.8)"),
        queued_leg("test (macos-latest, 3.9)", wait=901),
        executed_leg("test (macos-latest, 3.15)", conclusion="failure"),
    ]
    needs = {"changes": leg("success"), "test": leg("abandoned")}
    result = gate.classify(needs, run_jobs=run_jobs)
    assert result.status == "RED", result
    assert result.exemptions == []
    assert any("test (macos-latest, 3.15)" in problem for problem in result.problems)


@pytest.mark.parametrize("os_name", ["ubuntu-latest", "windows-latest"])
def test_linux_and_windows_cancellations_are_never_excused(gate, os_name):
    """The positive evidence requires macOS: same signature on another OS stays RED."""
    run_jobs = [
        queued_leg(f"test ({os_name}, 3.8)", os_name=os_name),
        queued_leg(f"test ({os_name}, 3.9)", wait=901, os_name=os_name),
        queued_leg("test (macos-latest, 3.8)"),
    ]
    needs = {"changes": leg("success"), "test": leg("abandoned")}
    result = gate.classify(needs, run_jobs=run_jobs)
    assert result.status == "RED", result
    assert result.exemptions == []
    assert any("(unexplained)" in problem for problem in result.problems)


def test_prose_only_skip_rules_are_unchanged_under_classify(gate):
    prose_needs = {
        "changes": leg("success"),
        "docs-gates": leg("success"),
        "build": leg("skipped"),
        "test": leg("skipped"),
    }
    assert gate.classify(prose_needs, code_changed=False, run_jobs=None).status == "GREEN"
    changed = dict(prose_needs, changes=leg("skipped"))
    assert gate.classify(changed, code_changed=False, run_jobs=None).status == "RED"
    assert gate.classify(prose_needs, code_changed=True, run_jobs=None).status == "RED"
    assert gate.classify(DEGRADED_NEEDS, code_changed=False, run_jobs=fixture()["run_jobs"]).status == "RED"


def test_build_degraded_excuses_induced_test_and_wheel_smoke_skips(gate, capsys, monkeypatch, tmp_path):
    """A degraded `build` aggregate induces `test` / `wheel-smoke` skips; both stay audited."""
    needs = {
        "changes": leg("success"),
        "build": leg("abandoned"),
        "test": leg("skipped"),
        "wheel-smoke": leg("skipped"),
    }
    run_jobs = [queued_leg("build (macos-latest)", wait=910)]
    result = gate.classify(needs, run_jobs=run_jobs)
    assert result.status == "DEGRADED", result
    assert result.problems == []
    assert len(result.exemptions) == 3
    assert {item.leg for item in result.exemptions} == {"build (macos-latest)", "test", "wheel-smoke"}

    jobs_file = tmp_path / "build_degraded_jobs.json"
    jobs_file.write_text(json.dumps(run_jobs), encoding="utf-8")
    summary_path = tmp_path / "summary.md"
    monkeypatch.setenv("GITHUB_STEP_SUMMARY", str(summary_path))
    code = gate.main(["x", "--json", json.dumps(needs), "--jobs-file", str(jobs_file), "--run-id", "51292708786"])
    assert code == 0
    stdout = capsys.readouterr().out
    assert "matrix verdict: DEGRADED (3 leg(s) exempted, 0 problem(s))" in stdout
    assert "GREEN" not in stdout
    summary = summary_path.read_text(encoding="utf-8")
    assert "test: skipped" in summary
    assert "wheel-smoke: skipped" in summary
    assert "(pj)" in summary


def test_build_degraded_still_refuses_a_real_test_failure(gate):
    """An induced downstream skip cannot mask a test leg that actually executed and failed."""
    needs = {
        "changes": leg("success"),
        "build": leg("abandoned"),
        "test": leg("skipped"),
        "wheel-smoke": leg("skipped"),
    }
    run_jobs = [
        queued_leg("build (macos-latest)", wait=910),
        executed_leg("test (ubuntu-latest, 3.8)", conclusion="failure", os_name="ubuntu-latest"),
    ]
    result = gate.classify(needs, run_jobs=run_jobs)
    assert result.status == "RED", result
    assert result.exemptions == []
    assert any("test (ubuntu-latest, 3.8): failure (unexplained)" in problem for problem in result.problems)


def test_real_fixture_is_degraded_with_full_audit_and_no_green_claim(gate, capsys, monkeypatch, tmp_path):
    """Run 51203500906 attempt 3: three unassigned macOS legs plus an induced downstream skip."""
    data = fixture()
    needs, run_jobs = data["needs"], data["run_jobs"]
    result = gate.classify(needs, run_jobs=run_jobs)
    assert result.status == "DEGRADED", result
    assert result.problems == []
    assert len(result.exemptions) == 4
    assert {item.leg for item in result.exemptions} == {
        "release wheel recipe (macos-latest)",
        "wheel smoke (macos-latest)",
        "test (macos-latest, 3.8)",
        "compliance-report",
    }
    expected_legs = ("release wheel recipe (macos-latest)", "wheel smoke (macos-latest)", "test (macos-latest, 3.8)")
    for item in result.exemptions:
        if item.leg in expected_legs:
            assert 'runner_name=""' in item.reason
            assert "runner_id=0" in item.reason
            assert "steps=[]" in item.reason
            assert "created_at==started_at" in item.reason
            assert "macOS" in item.reason
            assert item.queue_seconds in (900, 901)

    summary_path = tmp_path / "summary.md"
    monkeypatch.setenv("GITHUB_STEP_SUMMARY", str(summary_path))
    code = gate.main(["x", "--json", json.dumps(needs), "--jobs-file", str(FIXTURE_PATH), "--run-id", "51203500906"])
    assert code == 0
    stdout = capsys.readouterr().out
    assert "matrix verdict: DEGRADED (4 leg(s) exempted, 0 problem(s))" in stdout
    assert "::warning title=CI DEGRADED::" in stdout
    assert "GREEN" not in stdout
    for leg_name in (*expected_legs, "compliance-report"):
        assert leg_name in stdout
    for evidence in ('runner_name=""', "runner_id=0", "steps=[]", "created_at==started_at"):
        assert evidence in stdout

    summary = summary_path.read_text(encoding="utf-8")
    assert "## Test matrix (all legs): DEGRADED" in summary
    assert "51203500906" in summary
    assert "(pj)" in summary
    assert "consecutive DEGRADED verdicts: 1" in summary
    assert "GREEN" not in summary
    for leg_name in expected_legs:
        assert leg_name in summary
    assert "compliance-report: skipped" in summary


@pytest.mark.parametrize(
    "field,value",
    [
        ("runner_name", "GitHub Actions 1000091914"),
        ("runner_id", 1000091914),
        ("steps", [{"name": "Set up job", "conclusion": "cancelled"}]),
    ],
)
def test_a_macos_cancel_with_runner_evidence_is_red(gate, field, value):
    """A leg that reached a runner cannot be called an unassigned queue timeout."""
    job = queued_leg("release wheel recipe (macos-latest)")
    job[field] = value
    needs = {"changes": leg("success"), "release-wheels": leg("abandoned")}
    result = gate.classify(needs, run_jobs=[job, queued_leg("wheel smoke (macos-latest)")])
    assert result.status == "RED", result
    assert result.exemptions == []


def test_a_short_unassigned_cancellation_is_red(gate):
    """A 120s wait is an ordinary cancellation, not the 840-1560s queue-capacity window."""
    needs = {"changes": leg("success"), "wheel-smoke": leg("abandoned")}
    result = gate.classify(needs, run_jobs=[queued_leg("wheel smoke (macos-latest)", wait=120)])
    assert result.status == "RED", result
    assert result.exemptions == []


@pytest.mark.parametrize("non_whitelisted", ["hooks", "test-freethreaded"])
def test_non_whitelisted_abandoned_aggregates_are_red(gate, non_whitelisted):
    """Positive evidence from some macOS legs cannot generalise to another aggregate."""
    needs = {"changes": leg("success"), non_whitelisted: leg("abandoned")}
    run_jobs = [queued_leg("test (macos-latest, 3.8)"), queued_leg("wheel smoke (macos-latest)")]
    result = gate.classify(needs, run_jobs=run_jobs)
    assert result.status == "RED", result
    assert result.exemptions == []


def test_missing_jobs_evidence_fails_closed(gate, capsys):
    """A missing or unreadable jobs file is RED, never a silent pass."""
    data = fixture()
    missing = REPO_ROOT / "tests" / "fixtures" / "matrix_verdict_does_not_exist.json"
    assert gate.classify(data["needs"], run_jobs=None).status == "RED"
    code = gate.main(["x", "--json", json.dumps(data["needs"]), "--jobs-file", str(missing)])
    assert code == 1
    stdout = capsys.readouterr().out
    assert "matrix verdict: RED" in stdout
    assert "fail closed" in stdout


@pytest.mark.parametrize(
    "streak,budget",
    [(0, None), (2, None), (3, 4), (4, 3), (5, 2), (7, 2)],
)
def test_exemption_budget_decreases_to_a_floor(gate, streak, budget):
    """The budget shrinks with the streak but never below two positive-evidence legs."""
    assert gate.exemption_budget(streak) == budget


def test_streak_five_allows_two_positive_legs_and_a_downstream_skip(gate, capsys, monkeypatch, tmp_path):
    """The floor of two keeps a PR with 1-2 flaky macOS cells from deadlocking."""
    needs = {
        "changes": leg("success"),
        "build": leg("abandoned"),
        "release-wheels": leg("abandoned"),
        "compliance-report": leg("skipped"),
    }
    run_jobs = [
        queued_leg("build (macos-latest)", wait=910),
        queued_leg("release wheel recipe (macos-latest)", wait=920),
    ]
    result = gate.classify(needs, run_jobs=run_jobs, degraded_streak_count=5)
    assert result.status == "DEGRADED", result
    assert result.problems == []
    assert len(result.exemptions) == 3
    assert sum(1 for item in result.exemptions if item.queue_seconds > 0) == 2

    jobs_file = tmp_path / "two_positive_legs.json"
    jobs_file.write_text(json.dumps(run_jobs), encoding="utf-8")
    summary_path = tmp_path / "summary.md"
    monkeypatch.setenv("GITHUB_STEP_SUMMARY", str(summary_path))
    code = gate.main(
        ["x", "--json", json.dumps(needs), "--jobs-file", str(jobs_file), "--history", "5", "--run-id", "51315265395"]
    )
    assert code == 0
    stdout = capsys.readouterr().out
    assert "matrix verdict: DEGRADED (3 leg(s) exempted, 0 problem(s))" in stdout
    assert "consecutive DEGRADED 6; exemption budget 2 macOS leg(s)" in stdout
    assert "::warning title=CI DEGRADED::" in stdout
    assert "(pj)" in stdout
    assert "GREEN" not in stdout
    summary = summary_path.read_text(encoding="utf-8")
    assert "consecutive DEGRADED verdicts: 6" in summary
    assert "exemption budget 2 positive-evidence macOS leg(s)" in summary
    assert "(pj)" in summary
    assert "GREEN" not in summary


def test_streak_five_refuses_three_positive_legs(gate, capsys):
    """Three positive-evidence legs exceed the streak-5 floor of two."""
    data = fixture()
    needs, run_jobs = data["needs"], data["run_jobs"]
    result = gate.classify(needs, run_jobs=run_jobs, degraded_streak_count=5)
    assert result.status == "RED", result
    assert result.exemptions == []
    assert result.problems == ["exemption budget exhausted: 3 positive-evidence macOS legs exceed budget 2 at streak 5"]
    code = gate.main(
        [
            "x",
            "--json",
            json.dumps(needs),
            "--jobs-file",
            str(FIXTURE_PATH),
            "--history",
            "5",
            "--run-id",
            "51203500906",
        ]
    )
    assert code == 1
    stdout = capsys.readouterr().out
    assert "matrix verdict: RED" in stdout
    assert "exemption budget exhausted: 3 positive-evidence macOS legs exceed budget 2 at streak 5" in stdout
    assert "GREEN" not in stdout


@pytest.mark.parametrize("streak,count", [(4, 3), (3, 4), (0, 5), (2, 5)])
def test_progressive_budget_accepts_exact_bounds(gate, streak, count):
    """A streak's full budget is still DEGRADED; an unbounded streak never charges it."""
    needs, run_jobs = positive_evidence_needs(count)
    result = gate.classify(needs, run_jobs=run_jobs, degraded_streak_count=streak)
    assert result.status == "DEGRADED", result
    assert result.problems == []
    assert len(result.exemptions) == count


@pytest.mark.parametrize("streak,count,budget", [(5, 3, 2), (7, 3, 2), (4, 4, 3), (3, 5, 4)])
def test_progressive_budget_refuses_over_budget(gate, streak, count, budget):
    """One positive-evidence leg past the budget is RED and clears the exemptions."""
    needs, run_jobs = positive_evidence_needs(count)
    result = gate.classify(needs, run_jobs=run_jobs, degraded_streak_count=streak)
    assert result.status == "RED", result
    assert result.exemptions == []
    assert result.problems == [
        f"exemption budget exhausted: {count} positive-evidence macOS legs exceed budget {budget} at streak {streak}"
    ]


def test_garbled_history_fails_closed(gate, capsys, monkeypatch):
    """An unreadable `$DEGRADED_STREAK` is a RED refusal, never an unbounded budget."""
    needs, _ = positive_evidence_needs(5)
    monkeypatch.setenv("DEGRADED_STREAK", "not-a-number")
    code = gate.main(["x", "--json", json.dumps(needs)])
    assert code == 1
    assert "matrix verdict: RED" in capsys.readouterr().out


def test_degraded_streak_counts_consecutive_summaries_only(gate):
    """A clean verdict or a RED verdict resets the consecutive DEGRADED count."""
    degraded = {"name": "Test matrix (all legs)", "output": {"title": gate.SUMMARY_MARKER, "summary": "exempted"}}
    clean = {"name": "Test matrix (all legs)", "output": {"title": "matrix verdict: GREEN (18 job(s))"}}
    assert gate.degraded_streak([degraded, degraded, degraded]) == 3
    assert gate.degraded_streak([degraded, clean, degraded]) == 1
    assert gate.degraded_streak([clean, degraded]) == 1
    assert gate.degraded_streak([clean, degraded], newest_first=True) == 0


def test_wiring_and_immutable_strict_contract(gate):
    """The degraded path is wired into the existing check without weakening its strict baseline."""
    text = WORKFLOW.read_text(encoding="utf-8")
    body = fan_in_body(text)
    assert "actions: read" in body, "the verdict job cannot paginate run jobs without actions: read"
    assert "GH_TOKEN: ${{ github.token }}" in body, "gh needs GH_TOKEN"
    assert "Measure consecutive DEGRADED verdicts" in body, "the streak measurement is not wired"
    assert "DEGRADED_STREAK=" in body and "$GITHUB_ENV" in body, "the streak is not exported to the verdict"
    assert '--history "$DEGRADED_STREAK"' in body, "the verdict ignores the measured streak"
    assert "toJSON(needs)" in body
    assert "check_matrix_verdict.py" in body
    assert "name: Test matrix (all legs)" in text
    script = GATE_PATH.read_text(encoding="utf-8")
    assert 'ACCEPTED = ("success",)' in script
    assert "from __future__ import annotations" in script
    assert gate.verdict({"wheel smoke (macos-latest)": {"result": "cancelled"}}, code_changed=True)
