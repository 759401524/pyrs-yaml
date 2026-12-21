"""The dependency-update policy, checked as a wiring contract rather than read as prose.

`.github/dependabot.yml` opens pull requests, `scripts/dependency_merge_gate.py` decides which of
them may merge themselves, and `scripts/check_changelog_coupling.py --allow-lockfile-bumps` is the
gate they all have to pass first. Each half is easy to write and easy to leave disagreeing, which is
the failure this file is about: a bump that can never go green because the release-note gate will not
exempt it, or one that merges with a supported interpreter floor inside it.

The rules themselves are exercised by the script's own `--selftest` and by rule 3 in
`tests/test_changelog_coupling_gate.py`; what is pinned here is that the three files name the same
check, the same labels and the same allowlist, and that nothing on the path to a merge is a bypass.
"""

from __future__ import annotations

import importlib.util
import re
import subprocess
import sys
from pathlib import Path

import pytest
import yaml

REPO_ROOT = Path(__file__).resolve().parent.parent
DEPENDABOT = REPO_ROOT / ".github" / "dependabot.yml"
WORKFLOW = REPO_ROOT / ".github" / "workflows" / "deps-automerge.yml"
SCRIPT = REPO_ROOT / "scripts" / "dependency_merge_gate.py"
COUPLING = REPO_ROOT / "scripts" / "check_changelog_coupling.py"


def _load(path: Path, name: str):
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


@pytest.fixture(scope="module")
def gate():
    return _load(SCRIPT, "dependency_merge_gate")


@pytest.fixture(scope="module")
def config() -> dict:
    loaded = yaml.safe_load(DEPENDABOT.read_text(encoding="utf-8"))
    # `all()` over an empty list is True and a `for` over one asserts nothing, so the five per-entry
    # rules below all pass on a policy that declares no entry at all. Measured 2026-10-25: 4 entries
    # (cargo `/`, cargo `/fuzz`, uv, github-actions); three is what this file's own ecosystem rule needs.
    assert len(loaded["updates"]) >= 3, (
        f"dependabot.yml declares {len(loaded['updates'])} update entries, so every per-entry "
        "assertion in this file measured nothing and reported green"
    )
    return loaded


def _entries(config: dict, ecosystem: str) -> list[dict]:
    return [e for e in config["updates"] if e["package-ecosystem"] == ecosystem]


def _ignored_names(entry: dict) -> set[str]:
    return {i["dependency-name"] for i in entry.get("ignore", [])}


def _bot_pr(**overrides) -> dict:
    pr = {"user": {"login": "dependabot[bot]"}, "state": "open", "mergeable": True, "labels": []}
    return {**pr, **overrides}


# ── what is tracked, how often, and on which branch ────────────────────────────────


def test_the_three_pinned_ecosystems_are_all_tracked(config):
    """Cargo, uv and the CI actions: the three places this repository pins versions."""
    assert {e["package-ecosystem"] for e in config["updates"]} == {"cargo", "uv", "github-actions"}


def test_the_fuzz_workspace_lock_is_covered_too(config):
    """`fuzz/` carries its own `Cargo.lock`; untracked, it rots into the "why does replay differ"
    class of problem the fuzz corpus has already been caught hiding once."""
    directories = {d for e in _entries(config, "cargo") for d in e.get("directories", [e.get("directory")])}
    assert {"/", "/fuzz"} <= directories, directories


def test_every_entry_targets_main(config):
    """One branch strategy: bumps land on `main`, never on an open feature branch."""
    assert all(e["target-branch"] == "main" for e in config["updates"])


def test_every_entry_is_scheduled_and_bounded(config):
    """Weekly version updates, and a per-entry ceiling on open pull requests - the ceiling is what
    keeps a Friday rebuild from eating the review queue."""
    for entry in config["updates"]:
        assert entry["schedule"]["interval"] == "weekly", entry["package-ecosystem"]
        assert 1 <= entry["open-pull-requests-limit"] <= 10, entry


def test_security_updates_are_not_suppressed(config):
    """The only `ignore` forms here are deliberate pins and a floor, never an advisory class."""
    for entry in config["updates"]:
        assert entry.get("secure") is not False
        for ignored in entry.get("ignore", []):
            assert set(ignored) <= {"dependency-name", "update-types", "versions"}, ignored


def test_the_config_uses_only_what_the_hosted_schema_documents(config):
    """A key or value the hosted schema rejects does not fail loudly - it stops updates for that
    ecosystem, the silent shape this repository refuses elsewhere (`AGENTS.md`: a check that never
    reports is not a pass). So the boundary a `versioning-strategy` would express - resolve, do not
    widen - is enforced in the merge gate instead, where a test can see it."""
    documented = {
        "package-ecosystem",
        "directory",
        "directories",
        "target-branch",
        "schedule",
        "open-pull-requests-limit",
        "labels",
        "commit-message",
        "ignore",
        "allow",
        "groups",
    }
    for entry in config["updates"]:
        assert set(entry) <= documented, sorted(set(entry) - documented)


def test_an_unmergeable_bump_is_refused_rather_than_hand_resolved(gate):
    """Conflict policy: nothing merges a pull request whose head does not apply onto its base. A
    hand-resolved lockfile under a moved manifest is what the Ir floor cannot be read against, so the
    answer is to fix the conflict, not to merge through it."""
    assert not gate.decide(_bot_pr(mergeable=False), ["Cargo.lock"], "success").merge


# ── the API serialisation variants, measured on the same pull request ──────────────


@pytest.mark.parametrize("state", ["open", "OPEN", "Open", "oPeN"])
def test_every_casing_of_open_state_merges_a_resolution_only_bump(gate, state):
    """`gh pr view --json state` actually reports `OPEN`; the REST API reports `open`. Both are the
    same pull request, so neither spelling may stall a green, lockfile-only dependency bump."""
    decision = gate.decide(_bot_pr(state=state), ["Cargo.lock"], "success")
    assert decision.merge and "resolution-only" in decision.reason, (state, decision)


@pytest.mark.parametrize("state", ["closed", "CLOSED", "MERGED", "", "OPEN ", None, "conflicting"])
def test_a_non_open_state_is_refused_even_with_everything_else_green(gate, state):
    """Falsification of the casefold fix: casefolding is not a widening. A trailing space, an empty
    value and every non-open enum still fail the exact comparison, so a merged or closed PR - or a
    value another API invents - cannot borrow this gate's authority."""
    decision = gate.decide(_bot_pr(state=state), ["Cargo.lock"], "success")
    assert not decision.merge and "not open" in decision.reason, (state, decision)


@pytest.mark.parametrize("mergeable", ["MERGEABLE", "Mergeable", True, "true", "1", 1])
def test_every_spelling_of_mergeable_merges_a_resolution_only_bump(gate, mergeable):
    """`gh pr view --json mergeable` now returns the `MERGEABLE` enum; REST and older CLI builds
    return the boolean `true`. An exact, casefolded set recognises both, plus the numeric `1` a shim
    can emit, without trusting a non-empty string to mean "can merge"."""
    decision = gate.decide(_bot_pr(mergeable=mergeable), ["Cargo.lock"], "success")
    assert decision.merge and "resolution-only" in decision.reason, (mergeable, decision)


@pytest.mark.parametrize("mergeable", ["CONFLICTING", "UNKNOWN", "MERGEABLE ", False, None, ""])
def test_a_non_mergeable_value_is_refused_even_with_everything_else_green(gate, mergeable):
    """The failure mode the old truthy test could not see: `CONFLICTING` is a non-empty string and
    so passed `if not mergeable`, waving a conflicted PR through. An exact set refuses it, the other
    enum spellings, and false/empty values alike."""
    decision = gate.decide(_bot_pr(mergeable=mergeable), ["Cargo.lock"], "success")
    assert not decision.merge and "does not merge cleanly" in decision.reason, (mergeable, decision)


def test_the_gh_cli_enum_spellings_merge_together(gate):
    """The exact pair measured on PR #878 by `gh pr view`: `OPEN` and `MERGEABLE`. Refusing either
    stalled two fully green Dependabot PRs; this is the regression the casefold fix closes."""
    decision = gate.decide(_bot_pr(state="OPEN", mergeable="MERGEABLE"), ["Cargo.lock"], "success")
    assert decision.merge and "resolution-only" in decision.reason, decision


# ── the versions that are pinned on purpose, and the interpreter floor ─────────────


def test_the_stub_generator_is_not_bumped_by_a_bot(config):
    """`AGENTS.md` locks maturin because the committed stub and `check_stub_drift.py` describe it."""
    assert "maturin" in _ignored_names(_entries(config, "uv")[0])


def test_the_docs_toolchain_is_not_bumped_by_a_bot(config):
    uv = _entries(config, "uv")[0]
    assert {"zensical", "mkdocstrings-python"} <= _ignored_names(uv)


def test_a_parser_major_is_a_migration_not_a_bump(config):
    """Both cargo entries hold granit major *and* minor; the root also holds the floor crate.

    granit 1.3 -> 2.0 was a measured migration of spans and comment placement, and 2.0 -> 2.2
    was measured to drop YAML compliance to 99.26% (< 99.5%; `DK95#2` / `QB6E#1` invalid YAML
    was accepted). A major or a minor arriving as a routine bump is therefore a regression:
    both are held for a human, while patch updates still arrive. `pyo3-build-config` 0.30
    raises the Python 3.8 floor against `abi3-py38`, so the root entry holds every version of
    that build-dependency too. The fuzz workspace does not declare it and needs no rule.
    """
    cargo_entries = _entries(config, "cargo")
    assert len(cargo_entries) == 2, f"expected one cargo entry per workspace, got {len(cargo_entries)}"
    for entry in cargo_entries:
        directory = entry["directory"]
        ignores = entry.get("ignore", [])
        granit = [i for i in ignores if i.get("dependency-name") == "granit-parser"]
        assert len(granit) == 1, (directory, granit)
        update_types = set(granit[0].get("update-types", []))
        assert {"version-update:semver-major", "version-update:semver-minor"} <= update_types, (
            f"cargo {directory}: granit-parser ignore is {sorted(update_types)}. Dropping the "
            "minor ignore lets another 2.0 -> 2.2 bump auto-merge (99.26% < 99.5% compliance, "
            "DK95#2 / QB6E#1 invalid YAML accepted); dropping the major reopens the 1.3 -> 2.0 "
            "migration."
        )
        assert "version-update:semver-patch" not in update_types, (directory, update_types)

    root = next(e for e in cargo_entries if e["directory"] == "/")
    floor_deps = [i for i in root.get("ignore", []) if i.get("dependency-name") == "pyo3-build-config"]
    assert len(floor_deps) == 1, (
        "the root cargo entry must ignore pyo3-build-config; without it a 0.30 bump can raise "
        "the Python 3.8 floor against abi3-py38 without a human decision"
    )
    floor_types = set(floor_deps[0].get("update-types", []))
    assert not floor_types or floor_types == {
        "version-update:semver-patch",
        "version-update:semver-minor",
        "version-update:semver-major",
    }, (
        f"pyo3-build-config must be held at every version, not only {sorted(floor_types)}; "
        "0.29 -> 0.30 trips target_abi.version() >= MINIMUM_SUPPORTED_VERSION"
    )


def test_pyo3_is_tracked_by_exactly_one_entry_that_carries_a_refused_label(config, gate):
    """pyo3 0.30+ raises the interpreter floor to 3.9 while the shipped wheels are `abi3-py38`.

    The name is kept for the ledger that cites it, but the mechanism is now path-based: pyo3 is
    declared in a workspace member's `Cargo.toml`, and the merge gate refuses every manifest bump by
    path, so a floor-raising pyo3 change still waits for a human. The two cargo entries must also
    own disjoint `(directory, target-branch)` pairs: a duplicate pair makes Dependabot reject the
    whole config, which stops every ecosystem instead of just the duplicated one.
    """
    manifest = REPO_ROOT / "crates" / "pyrs-yaml" / "Cargo.toml"
    manifest_text = manifest.read_text(encoding="utf-8")
    assert re.search(r"(?m)^\s*pyo3\s*=\s*", manifest_text), (
        "pyo3 is no longer declared in crates/pyrs-yaml/Cargo.toml; the path rule this test pins "
        "would no longer describe the interpreter floor"
    )
    assert manifest.name in gate.REFUSED_NAMES, (
        "a manifest bump is no longer refused by path, so a pyo3 floor change could auto-merge"
    )
    relative_manifest = manifest.relative_to(REPO_ROOT).as_posix()
    decision = gate.decide(_bot_pr(), [relative_manifest], "success")
    assert not decision.merge and "declared range" in decision.reason, decision

    # The floor invariant still holds under manual labelling, and a resolution-only pyo3 move
    # (no manifest edit, no floor change) remains auto-mergeable.
    assert "python-floor" in gate.REFUSED_LABELS
    labelled = gate.decide(_bot_pr(labels=[{"name": "python-floor"}]), ["Cargo.lock"], "success")
    assert not labelled.merge and "python-floor" in labelled.reason, labelled
    assert gate.decide(_bot_pr(), ["Cargo.lock"], "success").merge

    def _identities(entry: dict) -> list[tuple[str, str]]:
        directories = entry.get("directories")
        if directories is None:
            directories = [entry["directory"]]
        return [(directory, entry["target-branch"]) for directory in directories]

    cargo_entries = _entries(config, "cargo")
    assert len(cargo_entries) == 2, f"expected one cargo entry per workspace, got {len(cargo_entries)}"
    cargo_keys = [key for entry in cargo_entries for key in _identities(entry)]
    assert len(cargo_keys) == len(set(cargo_keys)), f"overlapping cargo entries: {cargo_keys}"
    assert set(cargo_keys) == {("/", "main"), ("/fuzz", "main")}, cargo_keys

    # Dependabot's own uniqueness check covers all ecosystems, not just cargo.
    all_keys = [
        (entry["package-ecosystem"], directory, branch)
        for entry in config["updates"]
        for directory, branch in _identities(entry)
    ]
    assert len(all_keys) == len(set(all_keys)), f"Dependabot would reject the whole config: {all_keys}"


# ── the auto-merge wiring ──────────────────────────────────────────────────────────


def test_the_verdict_name_is_one_name_across_the_files_that_use_it(gate):
    """The required check's name is the contract. A rename in one place silently un-gates the rest,
    which is the same failure `tests/test_matrix_verdict_gate.py` watches for inside CI."""
    text = WORKFLOW.read_text(encoding="utf-8") + SCRIPT.read_text(encoding="utf-8")
    assert gate.REQUIRED_CHECK in text
    assert gate.REQUIRED_CHECK in (REPO_ROOT / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
    assert gate.REQUIRED_CHECK in (REPO_ROOT / "scripts" / "check_matrix_verdict.py").read_text(encoding="utf-8")


def test_the_workflow_triggers_on_the_ci_verdict_not_on_its_own_checks():
    text = WORKFLOW.read_text(encoding="utf-8")
    assert "workflow_run" in text, "a PR-scoped workflow cannot merge the PR its own checks gated"
    assert "- CI" in text or "workflows: [CI]" in text, "it must trigger on the CI workflow"
    assert "conclusion == 'success'" in text, "only a CI run that finished successfully may merge"
    assert "event == 'pull_request'" in text, "a push or schedule run has no pull request to merge"


def test_nothing_on_the_merge_path_is_a_bypass(gate):
    """The prose is allowed to say `--admin` to explain why it never does; the calls are not.

    Checked on the `gh` argument lists and on the workflow's non-comment lines, because a
    substring test over whole files only ever finds the sentence warning about the bypass.
    """
    calls = re.findall(r"\[[^\]]*\"gh\"[^\]]*\]", SCRIPT.read_text(encoding="utf-8"))
    assert calls, "the script shells out to gh; if it stops doing that this check is stale"
    assert all("--admin" not in call and "--no-verify" not in call for call in calls), calls
    steps = [line for line in WORKFLOW.read_text(encoding="utf-8").splitlines() if not line.lstrip().startswith("#")]
    joined = "\n".join(steps)
    for bypass in ("--admin", "--no-verify", "skip-checks"):
        assert bypass not in joined, f"{bypass} is how an unverified dependency reaches main"
    assert '"--rebase"' in " ".join(calls), "this repository merges by rebase"
    assert frozenset({"dependabot[bot]", "app/dependabot", "dependabot"}) == gate.DEPENDABOT_LOGINS, (
        "the author check must name exactly the three known GitHub serialisations of this bot"
    )
    assert "app/dependabot" in gate.DEPENDABOT_LOGINS, (
        "gh pr view reports app/dependabot; refusing it stalls every Dependabot pull request"
    )


def test_permissions_are_the_minimum_for_a_merge():
    """The exact scope the merge path needs, no more.

    `gh pr merge` takes `pull-requests: write`; the behind-recovery `gh pr update-branch --rebase`
    writes the head ref and GitHub requires a GitHub App token to hold `contents: write` for that
    endpoint. The "minimum" therefore moved when update-branch joined the path. The equality
    assertion still refuses every wider scope (`actions: write`, workflows, secrets).
    """
    loaded = yaml.safe_load(WORKFLOW.read_text(encoding="utf-8"))
    assert loaded["permissions"] == {"contents": "write", "pull-requests": "write"}
    assert loaded["concurrency"]["cancel-in-progress"] is False, (
        "cancelling between the verdict and the merge leaves a bump approved and unmerged"
    )


def test_the_workflow_defers_every_decision_to_the_script():
    text = WORKFLOW.read_text(encoding="utf-8")
    assert "scripts/dependency_merge_gate.py --pr" in text
    for rule in ("Cargo.lock", "python-floor"):
        assert rule not in text.split("jobs:")[1], f"{rule} belongs to the script, where it can be table-tested"


# ── the path rule, exercised ───────────────────────────────────────────────────────


@pytest.mark.parametrize(
    "path",
    ["Cargo.lock", "uv.lock", "fuzz/Cargo.lock", ".github/workflows/versions.yml"],
)
def test_a_resolution_only_bump_may_merge_itself(gate, path):
    assert gate.decide(_bot_pr(), [path], "success").merge, path


@pytest.mark.parametrize(
    "path",
    [
        "Cargo.toml",
        "crates/pyrs-yaml/Cargo.toml",
        "pyproject.toml",
        "python/pyrs_yaml/pyrs_yaml.pyi",
        "rust-toolchain.toml",
        "crates/pyrs-yaml-core/src/parser/mod.rs",
    ],
)
def test_a_range_a_floor_or_the_shipped_stub_waits_for_a_human(gate, path):
    assert not gate.decide(_bot_pr(), [path], "success").merge, path


def test_a_source_file_smuggled_into_a_lockfile_bump_is_refused(gate):
    assert not gate.decide(_bot_pr(), ["Cargo.lock", "src/lib.rs"], "success").merge


@pytest.mark.parametrize("verdict", ["failure", "skipped", "cancelled", "action_required", ""])
def test_every_non_success_verdict_is_a_refusal(gate, verdict):
    """`skipped` and `cancelled` are refusals, not passes - the reading
    `scripts/check_matrix_verdict.py` already enforces for the verdict job itself."""
    assert not gate.decide(_bot_pr(), ["Cargo.lock"], verdict).merge, verdict


def test_a_human_pull_request_is_not_this_gates_business(gate):
    decision = gate.decide(_bot_pr(user={"login": "someone"}), ["Cargo.lock"], "success")
    assert not decision.merge and "not the dependency bot" in decision.reason


@pytest.mark.parametrize("login", ["dependabot[bot]", "app/dependabot", "dependabot"])
def test_every_known_dependabot_login_merges_a_resolution_only_bump(gate, login):
    """The CLI spelling `app/dependabot` is the one this gate actually sees, and the one a
    single-string comparison refused; REST and GraphQL are accepted too, so switching the call
    path cannot silently stall the whole bot again."""
    decision = gate.decide(_bot_pr(user={"login": login}), ["fuzz/Cargo.lock"], "success")
    assert decision.merge, (login, decision)


@pytest.mark.parametrize("login", ["other-bot", "app/other-bot", "github-actions[bot]"])
def test_a_lookalike_bot_is_still_refused(gate, login):
    """Falsification of the obvious wrong fix: recognising a bot is not recognising *this* bot.
    An exact set, not a suffix or substring match, is what keeps this gate's authority narrow."""
    decision = gate.decide(_bot_pr(user={"login": login}), ["fuzz/Cargo.lock"], "success")
    assert not decision.merge and "not the dependency bot" in decision.reason, (login, decision)


def test_a_label_stops_the_merge_even_with_everything_else_green(gate):
    for label in gate.REFUSED_LABELS:
        pr = _bot_pr(labels=[{"name": label}])
        assert not gate.decide(pr, ["Cargo.lock"], "success").merge, label


def test_the_selftest_covers_the_rules_the_docstring_claims(gate, capsys):
    assert gate.selftest() == 0
    printed = capsys.readouterr().out
    for name in (
        "not the dependency bot",
        "skipped",
        "floor label",
        "declared range",
        "app/dependabot is the dependency bot",
        "a lookalike bot is refused",
        "the CLI OPEN state merges",
        "a MERGED pr waits",
        "the CLI MERGEABLE enum merges",
        "the CLI CONFLICTING enum waits",
        "the CLI enum spellings merge together",
    ):
        assert name in printed, f"{name} is promised in prose and absent from the fixtures"


def test_the_lockfile_allowlist_and_the_release_note_exemption_agree(gate):
    """One judgement, two gates. If the auto-merge allowlist and the coupling exemption ever name
    different files, a bump is either stuck unable to go green or lands unannounced."""
    coupling = _load(COUPLING, "check_changelog_coupling")
    names = {path.rsplit("/", 1)[-1] for path in gate.AUTOMERGE_ALLOWLIST}
    assert set(coupling.LOCKFILE_NAMES) <= names, coupling.LOCKFILE_NAMES
    assert all(coupling.is_lockfile_bump(p) for p in gate.AUTOMERGE_ALLOWLIST if "lock" in p)


# ── the merge execution, which only runs after every gate above has said yes ────────


def _gh_result(returncode: int, stderr: str = "") -> subprocess.CompletedProcess:
    """A stand-in for the completed `gh` process, with the fields `main()` actually reads."""
    return subprocess.CompletedProcess(args=[], returncode=returncode, stdout="", stderr=stderr)


def _drive_merge(monkeypatch, gate, results: list, argv: list[str] | None = None):
    """Run `main()` on a green, lockfile-only bot PR with scripted `gh` results.

    Returns ``(exit_code, calls)``, where `calls` holds the argv of every `gh` invocation. Asserting
    the whole list - not just the exit code - is what catches an extra `update-branch` or a second
    retry that a happy-path outcome would otherwise hide.
    """
    calls: list[list[str]] = []
    remaining = list(results)

    def fake_run(command, **kwargs):
        calls.append(list(command))
        assert kwargs.get("capture_output") is True, kwargs
        assert remaining, f"unexpected extra gh call: {command}"
        return remaining.pop(0)

    pr = _bot_pr(state="OPEN", mergeable="MERGEABLE")
    monkeypatch.setattr(gate, "read_pr", lambda number: (pr, ["Cargo.lock"], "success"))
    monkeypatch.setattr(gate.subprocess, "run", fake_run)
    code = gate.main(argv if argv is not None else ["--pr", "883"])
    assert not remaining, f"scripted gh results left unconsumed: {remaining}"
    return code, calls


def test_a_first_merge_attempt_that_succeeds_never_updates_the_branch(monkeypatch, gate):
    code, calls = _drive_merge(monkeypatch, gate, [_gh_result(0)])
    assert code == 0
    assert calls == [["gh", "pr", "merge", "883", "--rebase"]]


def test_a_behind_branch_is_updated_and_the_merge_retried_once(monkeypatch, gate, capsys):
    code, calls = _drive_merge(
        monkeypatch,
        gate,
        [
            _gh_result(
                2, "Pull request #883 is not mergeable: the head branch is not up to date with the base branch."
            ),
            _gh_result(0),
            _gh_result(0),
        ],
    )
    assert code == 0
    assert calls == [
        ["gh", "pr", "merge", "883", "--rebase"],
        ["gh", "pr", "update-branch", "883", "--rebase"],
        ["gh", "pr", "merge", "883", "--rebase"],
    ]
    assert "branch is behind base; updating it and retrying once" in capsys.readouterr().err


def test_a_behind_error_is_matched_regardless_of_case(monkeypatch, gate):
    code, calls = _drive_merge(
        monkeypatch,
        gate,
        [_gh_result(2, "NOT UP TO DATE with base"), _gh_result(0), _gh_result(0)],
    )
    assert code == 0
    assert len(calls) == 3 and calls[1][2] == "update-branch"


def test_an_unrelated_merge_failure_does_not_update_the_branch(monkeypatch, gate):
    code, calls = _drive_merge(
        monkeypatch,
        gate,
        [_gh_result(2, "required check Test matrix (all legs) is failing")],
    )
    assert code == 2
    assert calls == [["gh", "pr", "merge", "883", "--rebase"]]


def test_mentioning_up_to_date_without_not_is_not_a_behind_error(monkeypatch, gate):
    """Falsification: matching `up to date` alone would retry on any other refusal."""
    code, calls = _drive_merge(
        monkeypatch,
        gate,
        [_gh_result(2, "base branch is up to date, but the required check is pending")],
    )
    assert code == 2
    assert calls == [["gh", "pr", "merge", "883", "--rebase"]]


def test_a_failed_branch_update_returns_two_without_a_second_merge(monkeypatch, gate):
    code, calls = _drive_merge(
        monkeypatch,
        gate,
        [
            _gh_result(2, "head branch is not up to date with the base branch"),
            _gh_result(1, "pull request updates are disabled for this repository"),
        ],
    )
    assert code == 2
    assert calls == [
        ["gh", "pr", "merge", "883", "--rebase"],
        ["gh", "pr", "update-branch", "883", "--rebase"],
    ]


def test_the_retry_happens_only_once(monkeypatch, gate):
    """Even a second behind refusal stops here; the next CI completed event gets another run."""
    code, calls = _drive_merge(
        monkeypatch,
        gate,
        [
            _gh_result(2, "not up to date"),
            _gh_result(0),
            _gh_result(2, "still not up to date"),
        ],
    )
    assert code == 2
    assert calls == [
        ["gh", "pr", "merge", "883", "--rebase"],
        ["gh", "pr", "update-branch", "883", "--rebase"],
        ["gh", "pr", "merge", "883", "--rebase"],
    ]
    assert sum(call[2] == "update-branch" for call in calls) == 1


def test_explain_never_merges_or_updates_a_branch(monkeypatch, gate):
    code, calls = _drive_merge(monkeypatch, gate, [], argv=["--pr", "883", "--explain"])
    assert code == 0
    assert calls == []
