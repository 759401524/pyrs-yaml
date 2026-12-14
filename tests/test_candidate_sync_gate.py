"""Negative controls for the local candidate-sync gate.

Every case here builds its own ledger and its own git repository under `tmp_path`; nothing reads or
writes the real `.workbuddy/memory/candidates.md`, so the conclusions are identical locally and in CI.
The central case is the rot this gate exists to stop: the ledger says `C-ALIAS-SPAN` is still open
while main has carried PR #840 ("alias nodes metadata", commit 643793b26) for days. Other cases pin
down the exit-2 "nothing measured" rule, stale landed evidence, format drift, and the two ways a
gate can lie: false positives on closed candidates and a hook silently added to prek/CI.
"""

from __future__ import annotations

import os
import pathlib
import subprocess
import sys

import pytest

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
SCRIPT = REPO_ROOT / "scripts" / "check_candidate_sync.py"
SIBLING_SCRIPT = REPO_ROOT / "scripts" / "check_landed_claims.py"

# The one line a dated memory is allowed to carry: a pointer, never a copy of the list.
POINTER = (
    "候选清单（单一事实源）：`.workbuddy/memory/candidates.md` — 会话开始先跑 `python scripts/check_candidate_sync.py`"  # noqa: RUF001
)
LANDING_SUBJECT = "feat(ast): give alias nodes metadata (span and comments) (#840)"


def git(repo: pathlib.Path, *args: str) -> str:
    """Run a git command that must succeed in the fixture repository."""
    proc = subprocess.run(
        ["git", "-C", str(repo), *args],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=False,
    )
    assert proc.returncode == 0, f"git {' '.join(args)}: {proc.stderr}"
    return proc.stdout.strip()


@pytest.fixture
def repo(tmp_path: pathlib.Path) -> pathlib.Path:
    """An isolated git repository on `main` with one seed commit."""
    root = tmp_path / "repo"
    root.mkdir()
    git(root, "init", "-b", "main")
    git(root, "config", "user.name", "candidate-sync gate")
    git(root, "config", "user.email", "gate@example.test")
    (root / "seed.txt").write_text("seed\n", encoding="utf-8")
    git(root, "add", "seed.txt")
    git(root, "commit", "-m", "chore: seed the fixture repository")
    return root


def commit(repo: pathlib.Path, subject: str) -> str:
    """Commit a fresh file with `subject` and return its 9-character hash."""
    count = len(list(repo.glob("change-*.txt")))
    name = f"change-{count}.txt"
    (repo / name).write_text(name + "\n", encoding="utf-8")
    git(repo, "add", name)
    git(repo, "commit", "-m", subject)
    return git(repo, "rev-parse", "--short=9", "HEAD")


def row(ident: str, status: str, probe: str, evidence: str = "--", note: str = "") -> str:
    """Render one machine-readable candidate line."""
    return f"- {ident} | {status} | {probe} | {evidence} | {note}"


def write_ledger(
    repo: pathlib.Path,
    rows: list[str],
    *,
    begin: bool = True,
    end: bool = True,
) -> pathlib.Path:
    """Write a fixture ledger into the repository's ignored memory directory."""
    ledger = repo / ".workbuddy" / "memory" / "candidates.md"
    ledger.parent.mkdir(parents=True, exist_ok=True)
    parts = ["# fixture ledger", "", POINTER, ""]
    if begin:
        parts.append("<!-- candidate-sync:begin -->")
    parts.append("<!-- fields: id | status | probe | evidence | note -->")
    parts.extend(rows)
    if end:
        parts.append("<!-- candidate-sync:end -->")
    ledger.write_text("\n".join(parts) + "\n", encoding="utf-8")
    return ledger


def run(
    repo: pathlib.Path,
    ledger: pathlib.Path,
    *,
    env_extra: dict | None = None,
    use_env: bool = False,
) -> subprocess.CompletedProcess:
    """Call the script via subprocess so exit codes are those a session actually sees."""
    env = os.environ.copy()
    env.pop("CANDIDATE_SYNC_ROOT", None)
    env.pop("CANDIDATE_SYNC_FILE", None)
    if env_extra:
        env.update(env_extra)
    if use_env:
        env["CANDIDATE_SYNC_ROOT"] = str(repo)
        env["CANDIDATE_SYNC_FILE"] = str(ledger)
        argv = [sys.executable, str(SCRIPT)]
    else:
        argv = [sys.executable, str(SCRIPT), "--root", str(repo), "--candidates", str(ledger)]
    return subprocess.run(
        argv,
        cwd=str(repo),
        env=env,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=False,
    )


# ── the failure that rotted the memory for six days ──────────────────────────────


def test_open_candidate_with_landed_probe_bites(repo: pathlib.Path) -> None:
    """AC2: the exact decay - ledger says open, #840 is already in main history."""
    hit = commit(repo, LANDING_SUBJECT)
    ident = "C-ALIAS-SPAN"
    ledger = write_ledger(repo, [row(ident, "open", "#840", "--", "alias span 未启动")])
    line = next(
        number for number, text in enumerate(ledger.read_text(encoding="utf-8").splitlines(), start=1) if ident in text
    )

    result = run(repo, ledger)

    assert result.returncode == 1, result.stdout + result.stderr
    assert ident in result.stderr
    assert "#840" in result.stderr
    assert hit in result.stderr and hit[:9] in result.stderr
    assert f"{ledger.name}:{line}:" in result.stderr
    assert "疑似已落地" in result.stderr
    assert "OK:" not in result.stdout


def test_open_probe_with_no_history_hit_is_quiet(repo: pathlib.Path) -> None:
    """AC1: an open candidate with no commit in history passes and reports its counts."""
    head = git(repo, "rev-parse", "--short=9", "HEAD")
    ledger = write_ledger(
        repo,
        [
            row("C-OPEN", "open", "C-NEVER-LANDED-9f3a1c", "--", "still in design"),
            row("C-LANDED", "landed", "#840", head, "some older landing"),
            row("C-P3", "falsified", "p3-tree", "--", "已证伪, 值读取已有三条不建树路径"),
        ],
    )

    result = run(repo, ledger)

    assert result.returncode == 0, result.stdout + result.stderr
    assert "1 candidate block(s) read" in result.stdout
    assert "3 item(s), 1 open, 1 landed" in result.stdout


# ── stale evidence and the wide/strict double probe ──────────────────────────────


def test_landed_with_nonexistent_commit_is_stale(repo: pathlib.Path) -> None:
    """AC3: evidence that resolves to nothing must not be accepted as proof."""
    ledger = write_ledger(
        repo,
        [
            row("C-STALE", "landed", "#840", "0deadbeef0deadbeef0", "claimed landing"),
        ],
    )

    result = run(repo, ledger)

    assert result.returncode == 1, result.stdout + result.stderr
    assert "C-STALE" in result.stderr
    assert "stale evidence" in result.stderr


def test_landed_evidence_on_an_unmerged_branch_is_stale(repo: pathlib.Path) -> None:
    """A real commit outside main's history is still stale - rev-parse alone is not enough."""
    tree = git(repo, "rev-parse", "HEAD^{tree}")
    orphan = git(repo, "commit-tree", tree, "-m", "wip: never merged into main")[:9]
    git(repo, "update-ref", "refs/heads/topic", orphan)
    ledger = write_ledger(repo, [row("C-ORPHAN", "landed", "topic", orphan, "not merged")])

    result = run(repo, ledger)

    assert result.returncode == 1, result.stdout + result.stderr
    assert "C-ORPHAN" in result.stderr
    assert "not an ancestor" in result.stderr


def test_probe_hit_on_a_non_main_branch_does_not_bite(repo: pathlib.Path) -> None:
    """The wide probe searches main history, so an abandoned branch must not be mistaken for landing."""
    tree = git(repo, "rev-parse", "HEAD^{tree}")
    abandoned = git(repo, "commit-tree", tree, "-m", LANDING_SUBJECT)
    git(repo, "update-ref", "refs/heads/topic", abandoned)
    ledger = write_ledger(repo, [row("C-ABANDONED", "open", "#840", "--", "still planned")])

    result = run(repo, ledger)

    assert result.returncode == 0, result.stdout + result.stderr


# ── nothing measured is never a pass ─────────────────────────────────────────────


def test_missing_candidates_file_is_not_a_pass(repo: pathlib.Path) -> None:
    """AC4: a missing single source of truth is a scope error, not a clean ledger."""
    result = run(repo, repo / ".workbuddy" / "memory" / "candidates.md")

    assert result.returncode == 2, result.stdout + result.stderr
    assert "cannot measure" in result.stderr


def test_file_without_candidate_block_is_not_a_pass(repo: pathlib.Path) -> None:
    """AC4: prose without the machine-readable lock cannot be verified."""
    ledger = write_ledger(repo, [], begin=False, end=False)

    result = run(repo, ledger)

    assert result.returncode == 2, result.stdout + result.stderr
    assert "no candidate-sync block" in result.stderr


def test_empty_candidate_block_is_not_a_pass(repo: pathlib.Path) -> None:
    """An empty scope must be refused, exactly like the sibling gate's empty docs/dev glob."""
    ledger = write_ledger(repo, [])

    result = run(repo, ledger)

    assert result.returncode == 2, result.stdout + result.stderr
    assert "no candidates" in result.stderr


def test_unclosed_candidate_block_is_not_a_pass(repo: pathlib.Path) -> None:
    """A truncated block says nothing about where the ledger ends."""
    ledger = write_ledger(repo, [row("C-OPEN", "open", "no-such-probe")], end=False)

    result = run(repo, ledger)

    assert result.returncode == 2, result.stdout + result.stderr
    assert "unclosed" in result.stderr


def test_end_anchor_without_begin_is_not_a_pass(repo: pathlib.Path) -> None:
    """Format drift that removes the opening lock is a scope error."""
    ledger = write_ledger(repo, [row("C-OPEN", "open", "no-such-probe")], begin=False)

    result = run(repo, ledger)

    assert result.returncode == 2, result.stdout + result.stderr


def test_git_unavailable_is_not_a_pass(tmp_path: pathlib.Path) -> None:
    """No repository means no history can be checked, so the gate must refuse to answer."""
    plain = tmp_path / "plain"
    plain.mkdir()
    ledger = write_ledger(plain, [row("C-OPEN", "open", "no-such-probe")])

    result = run(plain, ledger, env_extra={"GIT_CEILING_DIRECTORIES": str(tmp_path)})

    assert result.returncode == 2, result.stdout + result.stderr
    assert "git work tree" in result.stderr


# ── format drift and missing conclusions ─────────────────────────────────────────


def test_incomplete_row_is_malformed(repo: pathlib.Path) -> None:
    """AC5: four fields instead of five is a finding, never a silently skipped candidate."""
    ledger = write_ledger(repo, ["- C-BROKEN | open | #840 | --"])

    result = run(repo, ledger)

    assert result.returncode == 1, result.stdout + result.stderr
    assert "malformed candidate row" in result.stderr


def test_illegal_status_is_malformed(repo: pathlib.Path) -> None:
    """AC5: an unknown fourth state cannot be read as open or as closed."""
    ledger = write_ledger(repo, [row("C-WEIRD", "maybe", "#840", "--", "?")])

    result = run(repo, ledger)

    assert result.returncode == 1, result.stdout + result.stderr
    assert "malformed status" in result.stderr
    assert "C-WEIRD" in result.stderr


def test_closed_candidate_without_conclusion_is_caught(repo: pathlib.Path) -> None:
    """A bare 'wontfix' with no reason would be revived as open in the next copy."""
    ledger = write_ledger(repo, [row("C-NO-REASON", "falsified", "p3-tree", "--", "")])

    result = run(repo, ledger)

    assert result.returncode == 1, result.stdout + result.stderr
    assert "C-NO-REASON" in result.stderr
    assert "without a written conclusion" in result.stderr


# ── the cases that must stay quiet ───────────────────────────────────────────────


def test_closed_and_landed_candidates_do_not_bite(repo: pathlib.Path) -> None:
    """AC8: conclusions are not reopened, and a probe hit on a closed entry is not an alarm."""
    head = git(repo, "rev-parse", "--short=9", "HEAD")
    commit(repo, LANDING_SUBJECT)  # a hit that must be ignored for non-open statuses
    ledger = write_ledger(
        repo,
        [
            row("C-P3", "falsified", "#840", "--", "已证伪, 事件流 39.2us > AST 30.9us"),
            row("C-RUST-I18N", "wontfix", "#840", "--", "76.8KB (1.95%) < 5%, 不做"),
            row("C-LANDED", "landed", "#840", head, "merge commit on main"),
        ],
    )

    result = run(repo, ledger)

    assert result.returncode == 0, result.stdout + result.stderr
    assert "疑似已落地" not in result.stderr
    assert "3 item(s), 0 open, 1 landed" in result.stdout


def test_two_blocks_are_both_read(repo: pathlib.Path) -> None:
    """The block count in the success line must describe all locks, not just the first."""
    head = git(repo, "rev-parse", "--short=9", "HEAD")
    ledger = write_ledger(repo, [row("C-A", "landed", "#840", head, "one")])
    extra = (
        "\n<!-- candidate-sync:begin -->\n"
        + row("C-B", "wontfix", "rust-i18n", "--", "76.8KB < 5%")
        + "\n<!-- candidate-sync:end -->\n"
    )
    ledger.write_text(ledger.read_text(encoding="utf-8") + extra, encoding="utf-8")

    result = run(repo, ledger)

    assert result.returncode == 0, result.stdout + result.stderr
    assert "2 candidate block(s) read" in result.stdout


def test_environment_override_is_honoured(repo: pathlib.Path) -> None:
    """Sessions (and fixtures) may point at another root/file without touching the real ledger."""
    ledger = write_ledger(repo, [row("C-ENV", "open", "no-such-probe-7d2", "--", "planned")])

    result = run(repo, ledger, use_env=True)

    assert result.returncode == 0, result.stdout + result.stderr
    assert str(ledger) in result.stdout


# ── conventions and orthogonality ────────────────────────────────────────────────


def test_memory_template_is_a_pointer_not_a_copied_list() -> None:
    """AC6: dated memories carry one pointer; the candidate rows live in one place only."""
    assert "python scripts/check_candidate_sync.py" in POINTER
    assert "|" not in POINTER
    assert "landed" not in POINTER


def test_script_is_not_a_prek_hook_or_ci_step() -> None:
    """OQ3: the ledger is gitignored, so wiring this into prek/CI would be a permanent exit 2."""
    prek = (REPO_ROOT / "prek.toml").read_text(encoding="utf-8")
    assert "scripts/check_candidate_sync.py" not in prek
    assert "scripts/check_landed_claims.py" in prek  # the sibling gate stays wired
    workflows = (REPO_ROOT / ".github" / "workflows").glob("*.y*ml")
    for workflow in workflows:
        text = workflow.read_text(encoding="utf-8")
        assert "check_candidate_sync.py" not in text, workflow.name


def test_sibling_gate_still_passes() -> None:
    """AC7: adding the new gate changed neither the old script's rule nor its verdict."""
    result = subprocess.run(
        [sys.executable, str(SIBLING_SCRIPT)],
        cwd=str(REPO_ROOT),
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=False,
    )
    assert result.returncode == 0, result.stdout + result.stderr
