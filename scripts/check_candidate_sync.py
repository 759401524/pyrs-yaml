#!/usr/bin/env python3
"""Check that the working-memory candidate ledger agrees with the code in HEAD.

Why this exists, named: during the 2026-12-12..14 audit the "remaining candidates" list in working
memory was copied verbatim for six days. Nine entries were carried as open even though #837 (shared
CLI verb gate), #839 (T05 enforcement), #840 (alias span/comments, commit 643793b26), #841 (Python
safe_dump aliases), #842 (site i18n lang frontmatter), #843 (tutorial fidelity), event decision 7a,
#851 (P1 direct_load) and #853 (unified JSON engine) had already landed; rust-i18n had been measured
and closed as wontfix (76.8KB < 5%), and P3 had been falsified. The list was not wrong when written;
it was wrong every day after the code moved and nobody re-read it.

This is the same family of gate as `scripts/check_landed_claims.py`, with the direction reversed.
That gate asks "a document says landed - is the lock real?"; this one asks "the ledger says open -
did the code land behind its back?". It reuses that gate's discipline explicitly: a machine-readable
HTML-comment lock, strict exit 0/1/2 (2 = nothing was measured, never a pass), and a negative-control
test for every failure shape. It deliberately does not extend `check_landed_claims.py`: its scope is
`.workbuddy/memory/candidates.md` (gitignored, local only), not `docs/dev/*.md`.

Two probes are checked in opposite directions, on purpose:
  * open: `git log --fixed-strings --grep=<probe>` over main history is wide and may have false
    positives; a hit is reported as "suspected landed" for a human to confirm, never auto-closed.
  * landed: `evidence` must resolve with `git rev-parse --verify` AND be an ancestor of HEAD via
    `git merge-base --is-ancestor`; a missing or non-ancestor commit is stale evidence.
wontfix/falsified entries do not take part in the history probe, but must carry a written conclusion.

Usage:
    python scripts/check_candidate_sync.py                         # real repo ledger
    python scripts/check_candidate_sync.py --root <path>           # another repository
    python scripts/check_candidate_sync.py --candidates <path>     # another ledger (tests)

Environment overrides: CANDIDATE_SYNC_ROOT, CANDIDATE_SYNC_FILE.

Exit code 0 = ledger read, every open probe quiet, every landed evidence an ancestor, every closed
entry explained; 1 = suspected landing, stale evidence, malformed row, or missing conclusion;
2 = no ledger, no complete candidate block, no candidates, or git unavailable - never a pass.
"""

from __future__ import annotations

import argparse
import os
import pathlib
import re
import subprocess
import sys
from typing import Dict, Tuple

DEFAULT_ROOT = pathlib.Path(__file__).resolve().parent.parent
BEGIN = re.compile(r"^<!--\s*candidate-sync:begin\s*-->$")
END = re.compile(r"^<!--\s*candidate-sync:end\s*-->$")
ROW = re.compile(
    r"^\s*[-*]?\s*(?P<id>[^|\s]+)\s*\|\s*(?P<status>[^|\s]+)\s*\|"
    r"\s*(?P<probe>[^|]*?)\s*\|\s*(?P<evidence>[^|]*?)\s*\|\s*(?P<note>[^|]*?)\s*$"
)
STATUSES = frozenset(("open", "landed", "wontfix", "falsified"))
COMMIT = re.compile(r"^[0-9a-fA-F]{4,40}$")
Candidate = Tuple[int, Dict[str, str]]
Finding = Tuple[int, str]


class ScopeError(Exception):
    """The checker cannot measure anything, which must be reported as exit 2."""


def git(root: pathlib.Path, *args: str) -> subprocess.CompletedProcess:
    """Run one git command in `root` without a shell; the caller inspects returncode."""
    try:
        return subprocess.run(
            ["git", "-C", str(root), *args],
            capture_output=True,
            check=False,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
    except OSError as exc:
        raise ScopeError(f"git cannot be executed: {exc}") from exc


def require_git(root: pathlib.Path) -> None:
    """Refuse to measure a ledger when the repository itself cannot be queried."""
    if not root.is_dir():
        raise ScopeError(f"repository root {root} is not a directory")
    proc = git(root, "rev-parse", "--is-inside-work-tree")
    if proc.returncode != 0 or proc.stdout.strip() != "true":
        raise ScopeError(f"{root} is not a git work tree")


def history_ref(root: pathlib.Path) -> str:
    """`main` where it exists (the real repo); `HEAD` for fixture repositories without it."""
    proc = git(root, "show-ref", "--verify", "--quiet", "refs/heads/main")
    return "main" if proc.returncode == 0 else "HEAD"


def probe_hit(root: pathlib.Path, probe: str) -> str | None:
    """Newest commit in main history mentioning `probe` as a fixed string, if any."""
    proc = git(
        root,
        "log",
        history_ref(root),
        "--fixed-strings",
        "--grep=" + probe,
        "-1",
        "--format=%H",
    )
    if proc.returncode != 0:
        raise ScopeError(f"git log --grep={probe} failed: {proc.stderr.strip()}")
    sha = proc.stdout.strip().splitlines()
    return sha[0] if sha else None


def stale_reason(root: pathlib.Path, evidence: str) -> str | None:
    """Why a `landed` evidence commit is unusable, or None when it resolves in HEAD's history."""
    if not COMMIT.match(evidence):
        return f"malformed evidence {evidence!r}, expected a commit hash"
    resolved = git(root, "rev-parse", "--verify", evidence + "^{commit}")
    if resolved.returncode != 0:
        return f"stale evidence {evidence}: not a commit in this repository"
    sha = resolved.stdout.strip().splitlines()[0]
    ancestor = git(root, "merge-base", "--is-ancestor", sha, "HEAD")
    if ancestor.returncode == 1:
        return f"stale evidence {evidence}: commit is not an ancestor of HEAD (main)"
    if ancestor.returncode != 0:
        raise ScopeError(f"git merge-base --is-ancestor failed: {ancestor.stderr.strip()}")
    return None


def parse_blocks(text: str) -> tuple[int, list[Candidate], list[Finding]]:
    """Read every `candidate-sync` block: `(blocks, candidates, malformed findings)`."""
    blocks = 0
    inside = False
    opened_at = 0
    candidates: list[Candidate] = []
    findings: list[Finding] = []
    for lineno, raw in enumerate(text.splitlines(), start=1):
        line = raw.strip()
        if BEGIN.match(line):
            if inside:
                findings.append((lineno, "malformed: nested candidate-sync:begin"))
            inside = True
            opened_at = lineno
            blocks += 1
            continue
        if END.match(line):
            if not inside:
                findings.append((lineno, "malformed: candidate-sync:end without begin"))
            else:
                inside = False
            continue
        if not inside or not line or line.startswith("<!--"):
            continue
        match = ROW.match(line)
        if match is None:
            findings.append((lineno, "malformed candidate row, expected `id | status | probe | evidence | note`"))
            continue
        ident = match.group("id")
        status = match.group("status")
        probe = match.group("probe").strip()
        evidence = match.group("evidence").strip()
        note = match.group("note").strip()
        if status not in STATUSES:
            findings.append(
                (
                    lineno,
                    f"malformed status {status!r} for {ident}; expected {', '.join(sorted(STATUSES))}",
                )
            )
            continue
        if not ident or not probe:
            findings.append((lineno, f"malformed candidate {ident}: id and probe are required"))
            continue
        candidates.append(
            (
                lineno,
                {
                    "id": ident,
                    "status": status,
                    "probe": probe,
                    "evidence": evidence,
                    "note": note,
                },
            )
        )
    if inside:
        raise ScopeError(f"unclosed candidate-sync block opened at line {opened_at}")
    return blocks, candidates, findings


def check(root: pathlib.Path, ledger: pathlib.Path) -> tuple[int, int, int, int, list[Finding]]:
    """Run both probes; returns `(blocks, items, open_count, landed_count, findings)`."""
    try:
        text = ledger.read_text(encoding="utf-8")
    except OSError as exc:
        raise ScopeError(f"unreadable candidate ledger {ledger}: {exc}") from exc
    blocks, candidates, findings = parse_blocks(text)
    if not blocks:
        raise ScopeError(f"no candidate-sync block in {ledger}")
    if findings:
        return blocks, len(candidates), 0, 0, findings
    if not candidates:
        raise ScopeError(f"candidate-sync block in {ledger} has no candidates")

    open_count = 0
    landed_count = 0
    for lineno, item in candidates:
        status = item["status"]
        ident = item["id"]
        if status == "open":
            open_count += 1
            hit = probe_hit(root, item["probe"])
            if hit is not None:
                findings.append(
                    (
                        lineno,
                        f"{ident}: probe {item['probe']!r} 疑似已落地, 命中 commit {hit[:9]} ({hit}), "
                        f"但仍标 open; 请人工确认后改状态或证明命中是噪声",
                    )
                )
        elif status == "landed":
            landed_count += 1
            reason = stale_reason(root, item["evidence"])
            if reason is not None:
                findings.append((lineno, f"{ident}: {reason}"))
        elif not item["note"] or item["note"] == "--":
            findings.append(
                (
                    lineno,
                    f"{ident}: status={status} without a written conclusion in note (do not revive it as open)",
                )
            )
    return blocks, len(candidates), open_count, landed_count, findings


def main(argv: list[str]) -> int:
    # A Windows console defaults to a legacy code page, which escapes the Chinese
    # diagnostics below as literal \uXXXX even when the caller decodes UTF-8.
    # Reconfigure both streams so the bytes a reader sees do not depend on the host.
    for stream in (sys.stdout, sys.stderr):
        reconfigure = getattr(stream, "reconfigure", None)
        if reconfigure is not None:
            reconfigure(encoding="utf-8")

    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--root", default=os.environ.get("CANDIDATE_SYNC_ROOT"))
    parser.add_argument("--candidates", default=os.environ.get("CANDIDATE_SYNC_FILE"))
    args = parser.parse_args(argv)

    root = pathlib.Path(args.root).resolve() if args.root else DEFAULT_ROOT
    if args.candidates:
        given = pathlib.Path(args.candidates)
        ledger = (given if given.is_absolute() else root / given).resolve()
    else:
        ledger = root / ".workbuddy" / "memory" / "candidates.md"

    try:
        require_git(root)
        if not ledger.is_file():
            raise ScopeError(f"candidate ledger {ledger} does not exist")
        blocks, items, open_count, landed_count, findings = check(root, ledger)
    except ScopeError as exc:
        print(f"cannot measure: {exc}", file=sys.stderr)
        return 2

    if findings:
        print(f"{len(findings)} candidate-sync problem(s) in {ledger}:", file=sys.stderr)
        for lineno, reason in findings:
            print(f"  {ledger}:{lineno}: {reason}", file=sys.stderr)
        print(
            "Remedy: settle each candidate - open+probe hit needs a human decision, landed needs a "
            "real merge commit on main, wontfix/falsified needs a conclusion in note.",
            file=sys.stderr,
        )
        return 1

    print(
        f"OK: {blocks} candidate block(s) read from {ledger}, {items} item(s), {open_count} open, {landed_count} landed; "
        "no open probe hit main and every landed evidence is an ancestor",
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
