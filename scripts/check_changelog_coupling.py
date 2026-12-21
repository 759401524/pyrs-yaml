#!/usr/bin/env python3
"""Assert that a changeset which moves the product also moves the release notes, in all five mirrors.

Two rules, one reason:

1. **Coupling.** If a changeset touches anything the release notes are about - engine sources, the
   Python package, the fuzz harness, the CI gate set, the checkers, the manifests - then it must
   touch `CHANGELOG.md`. Otherwise the change ships unannounced.
2. **Completeness.** If a changeset touches *any* of the five changelogs it must touch *all* five.
   `AGENTS.md`: "update root first, then translate into each locale. Never commit partial updates."
3. **One exemption, and only for the bot.** `--allow-lockfile-bumps` clears rule 1 when every
   trigger path is a lockfile - `Cargo.lock` or `uv.lock`, at any depth. A resolved-version move is
   not a change the release notes describe, which is the same judgement that keeps
   `.github/workflows/**` and `prek.toml` out of the trigger list below; the bump is decided by
   `.github/dependabot.yml` and merged or refused by `scripts/dependency_merge_gate.py`. The flag is
   off by default, and CI passes it only when the pull request's author is a known Dependabot login
   (the CLI, REST and GraphQL serialisations named in `dependency_merge_gate.py`), so a human who
   wants a bump to ship without a note still has to write the note.

Neither rule was enforceable before this file. Measured consequence, one PR old: #296 landed
`fuzz/fuzz_targets/*.rs`, two `roundtrip_corpus.rs` gates, a `fuzz.yml` matrix row and
`.ci/quality-holes.json` - a change to the defence tier, the same class as #293's
"hygiene hooks run in CI" entry, which *did* get an entry - with no changelog edit in any of the
five files, and `ROADMAP.md` recorded the decision as deliberate ("a fuzz target and two corpus
tests ship no behaviour"). The reversal of that judgement is the point of rule 1: the tier is part
of what the release notes describe, and either way the gate, not a reader's memory, decides.

`check_changelog_mirrors.py` could not catch it because it compares *version headers*, which are
unchanged until a release, and it only runs when a changelog is already in the diff - a changeset
that omits the changelog never triggers it. Both halves of that blind spot are why this checker
takes the path list as its input instead of the files' contents.

Usage:
    python scripts/check_changelog_coupling.py --base <ref>        # CI: the pull request's diff
    python scripts/check_changelog_coupling.py path1 path2 ...      # the staged set
    python scripts/check_changelog_coupling.py --paths a b c       # explicit, for a `jj` change

CI evaluates at **pull-request** scope, not commit scope, because the convention lives on the pull
request: a PR may be split into commits and one of those commits legitimately carries no changelog
(measured: `0713267a` adds the stub-drift gate; its release note arrived in a sibling commit).

Exit codes: 0 = coupled and complete; 1 = a finding; 2 = the path list came out empty, so the rule
was never asked a question. 2 is not a pass, and the distinction is the point: an empty list means
either a changeset with no files or a reader that looked in the wrong place, and the gate cannot
tell them apart from here. `--base` asks Git what is committed above the base (`git diff --name-only
<base>...HEAD`), and in a colocated `jj` workspace Git's `HEAD` is not the change under edit, so
that route answers with the empty set while a real changeset sits in the working copy - measured on
PR #622, where the local run printed `OK: ... listed no files, nothing to couple` over a changeset
that carried `tests/test_msrv_gate.py`, while the hook-set job in CI reddened on the same content.
Judging a `jj` change means feeding it the paths it actually has.
"""

from __future__ import annotations

import subprocess
import sys

MIRRORS = (
    "CHANGELOG.md",
    "docs/en/changelog.md",
    "docs/ja/changelog.md",
    "docs/ko/changelog.md",
    "docs/zh/changelog.md",
)

# Prefixes whose change is what a release note describes: the engines, the package, the fuzz
# harness, the checkers and the Python test tier. `docs/` and the root `*.md` are excluded because
# translating a page is not a product change.
TRIGGER_PREFIXES = (
    "crates/",
    "python/pyrs_yaml/",
    "fuzz/",
    "scripts/",
    "tests/",
)

# Manifests that carry a shipped version. Deliberately **not** `.github/workflows/**` or
# `prek.toml`: replaying this rule over the last 40 commits of `main` reddened two
# dependency-version bumps among them - dependabot's `docker/setup-qemu-action` in `publish.yml`,
# and the ruff/rumdl hook bump - neither release-note-worthy, and a gate that blocks dependabot
# gets bypassed. Dropping them costs no real coverage: a pull request that adds a CI job also adds
# a checker or a test under `scripts/` / `tests/`, which are triggers. Measured, at commit scope,
# 8 of those 40 commits redden, and every one is a change of the class this repository's own notes
# had already described (#293's "note survival is a gate now", "weekly fuzz schedule in CI",
# "type stub drift gate").
TRIGGER_EXACT = (
    "Cargo.toml",
    "Cargo.lock",
    "pyproject.toml",
    "uv.lock",
)

# A changeset that only *removes* notes-bearing files still announces it, so there is no deletion
# exemption. The ledger files (`QUALITY_MATRIX.md`, `ROADMAP.md`, `.ci/quality-holes.json`) are
# deliberately absent from the trigger list: they are this gate's own bookkeeping, and a gate that
# demands a release note every time the ledger of the ledger changes gets bypassed.

# Lockfiles the dependency bot moves on its own. Their names are also the auto-merge allowlist in
# `scripts/dependency_merge_gate.py`, and `tests/test_dependency_merge_gate.py` fails if the two
# lists ever disagree: the same judgement - a resolved-version move is not a change the release
# notes describe - must decide both, or a bump either merges silently or is told to write a note
# nobody can write for it.
LOCKFILE_NAMES = ("Cargo.lock", "uv.lock")


def is_lockfile_bump(path: str) -> bool:
    """Whether this trigger path is only a resolved-version move, at any depth in the workspace."""
    name = normalise(path).replace("\\", "/").rsplit("/", 1)[-1]
    return name in LOCKFILE_NAMES


def dependency_only(triggers: list[str]) -> bool:
    """A trigger set made of nothing but lockfiles, which is the exemption's whole scope."""
    return bool(triggers) and all(is_lockfile_bump(p) for p in triggers)


def normalise(path: str) -> str:
    path = path.replace("\\", "/")
    # `str.removeprefix` is 3.9 and this package supports 3.8; measured, because the matrix's
    # windows/3.8 leg failed the gate's own test file with `AttributeError: 'str' object has no
    # attribute 'removeprefix'`.
    return path[2:] if path.startswith("./") else path


def is_trigger(path: str) -> bool:
    path = normalise(path)
    return path.startswith(TRIGGER_PREFIXES) or path in TRIGGER_EXACT


def findings(paths: list[str], allow_lockfile_bumps: bool = False) -> list[str]:
    """Every way this path set violates the two rules, as one-line messages.

    `allow_lockfile_bumps` is the dependency bot's exemption and nothing else: it is passed by CI
    only when the pull request's author is the bot, so a human who wants a bump to ship without a
    note has to write the note. Off by default, including for the commit hook, because the hook
    cannot tell who is committing and the stricter reading is the one a local run should give.
    """
    seen = {normalise(p) for p in paths}
    triggers = sorted(p for p in seen if is_trigger(p))
    present = [m for m in MIRRORS if m in seen]

    if triggers and not present:
        if allow_lockfile_bumps and dependency_only(triggers):
            return []
        return [
            "changeset moves the product but no release note: "
            f"{len(triggers)} trigger path(s) (first: {triggers[0]}), "
            f"and none of {len(MIRRORS)} changelogs"
        ]
    if present and len(present) < len(MIRRORS):
        missing = [m for m in MIRRORS if m not in seen]
        return [f"partial changelog update: missing {', '.join(missing)}"]
    return []


def staged_or_base(argv: list[str]) -> tuple[list[str], str]:
    if "--base" in argv:
        base = argv[argv.index("--base") + 1]
        proc = subprocess.run(
            ["git", "diff", "--name-only", f"{base}...HEAD"],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            check=True,
        )
        return [ln.strip() for ln in proc.stdout.splitlines() if ln.strip()], f"--base {base}"
    if "--paths" in argv:
        head = argv.index("--paths")
        return argv[head + 1 :], "--paths"
    return [a for a in argv if not a.startswith("--")], "staged files"


def main(argv: list[str]) -> int:
    paths, how = staged_or_base(argv)
    allow = "--allow-lockfile-bumps" in argv
    if not paths:
        # Nothing was handed to the rule, so "no finding" would be a claim about a changeset this
        # run never read. Refuse instead: exit 2 keeps the refusal out of the pass column.
        print(
            f"refused: {how} produced no paths, so the rule measured nothing (exit 2, not a pass). "
            "For a change in a colocated `jj` workspace, `--base` reads Git's HEAD and answers with "
            "the empty set; pass the change's own paths with `--paths`."
        )
        return 2
    found = findings(paths, allow_lockfile_bumps=allow)
    if found:
        print(f"changelog coupling violated ({how}, {len(paths)} path(s)):")
        for line in found:
            print(f"  - {line}")
        print(
            "\nAdd the entry to CHANGELOG.md and to docs/{en,ja,ko,zh}/changelog.md in the same\n"
            "changeset. scripts/check_changelog_mirrors.py compares version headers, and only runs\n"
            "when a changelog is already in the diff, so it cannot see this."
        )
        return 1
    exempt = allow and dependency_only(sorted(p for p in paths if is_trigger(normalise(p))))
    note = " (lockfile-only bump, exempt for the dependency bot)" if exempt else ""
    print(f"OK: changelog coupling holds ({how}, {len(paths)} path(s)){note}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
