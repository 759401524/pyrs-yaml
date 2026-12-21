"""The MSRV job installs the compiler the crates declare as their floor.

`msrv-check` is the only job that can notice a dependency raising the minimum supported Rust
version. `rust-version` in a manifest documents a floor; it does not enforce it, so compiling the
workspace on current `stable` proves only that it builds on current `stable`. The job installed the
newest stable toolchain from f6b590b3 (2026-08-16) onward, which made that the whole of its check:
a dependency needing a newer compiler than 1.96 would have passed the job and failed at a user's
install.

Measured on 2026-10-19 before the pin changed: all twelve crates declare `1.96`, and
`cargo +1.96.0 check --workspace --locked` and `cargo +1.96.0 test --workspace --locked` both pass
on this tree, so the declared floor is real and only the workflow was not asking about it.

Both directions are checked, because both are silent: a workflow pin that moves away from the
manifests, and a manifest that moves away from the pin. The floor leg now names the compiler as a
plain argument to `rustup toolchain install`, and that argument is what this file compares against
the manifests.

A third path is guarded at the source. The old action spelled the floor in an updatable ref, which
a bump bot rewrote to a nonexistent version in PR #620 (the 2026-10-25 weekly actions group). Five
tests reddened that pull request, so the defence held - but a red bot pull request is not a policy.
The floor now lives in a shell command with no ref to bump, and the last test here checks that no
workflow has gone back to a bumpable toolchain action and that the now-dead dependabot exclusion
is gone.
"""

from __future__ import annotations

import re
from pathlib import Path

import yaml

REPO_ROOT = Path(__file__).resolve().parent.parent
WORKFLOW = REPO_ROOT / ".github" / "workflows" / "ci.yml"
DEPENDABOT = REPO_ROOT / ".github" / "dependabot.yml"
ROOT_MANIFEST = REPO_ROOT / "Cargo.toml"
WORKFLOWS = REPO_ROOT / ".github" / "workflows"
# Literal version argument of a rustup install; a quoted variable is not a floor.
_RUSTUP_INSTALL = re.compile(r"\brustup\s+toolchain\s+install\s+([^\s\"']+)")
# Any third-party toolchain *action* ref: still a version-shaped ref a bot can offer to bump.
_BUMPABLE_ACTION = re.compile(r"uses:\s*[\w.-]+/rust-toolchain@")


def workspace_manifests() -> list[Path]:
    """Every workspace member's `Cargo.toml`, read from the root `members` list.

    The list rather than a glob over `crates/`: the MSRV job compiles `--workspace`, so the crates
    it actually builds are the set whose floors must agree. A member added outside `crates/` is
    covered by this reading and would be missed by a glob.
    """
    text = ROOT_MANIFEST.read_text(encoding="utf-8")
    members = re.search(r"^members = \[([^\]]+)\]", text, re.M)
    assert members, "Cargo.toml no longer lists its workspace members in one line"
    paths = [REPO_ROOT / name.strip().strip('"') / "Cargo.toml" for name in members.group(1).split(",")]
    assert paths, "the members list parsed empty"
    return paths


def declared_msrv() -> str:
    """The single `rust-version` the workspace declares, after checking there is one."""
    versions: dict[str, list[str]] = {}
    for manifest in workspace_manifests():
        text = manifest.read_text(encoding="utf-8")
        match = re.search(r'^rust-version = "([^"]+)"', text, re.M)
        assert match, f"{manifest.relative_to(REPO_ROOT)} declares no rust-version"
        versions.setdefault(match.group(1), []).append(str(manifest.relative_to(REPO_ROOT)))
    assert len(versions) == 1, f"the workspace disagrees about its floor: {versions}"
    msrv = next(iter(versions))
    assert re.fullmatch(r"\d+\.\d+(?:\.\d+)?", msrv), f"rust-version is not a plain version: {msrv!r}"
    return msrv


def msrv_job_steps() -> list[dict]:
    document = yaml.safe_load(WORKFLOW.read_text(encoding="utf-8"))
    assert "msrv-check" in document["jobs"], "ci.yml has no msrv-check job"
    return document["jobs"]["msrv-check"].get("steps", [])


def test_every_workspace_crate_declares_one_numeric_floor():
    """A member without the field, or two members disagreeing, leaves the workflow pin unanchored."""
    declared_msrv()


def test_the_msrv_job_installs_the_declared_floor():
    installers = [
        match.group(1) for step in msrv_job_steps() for match in _RUSTUP_INSTALL.finditer(str(step.get("run") or ""))
    ]
    assert len(installers) == 1, installers
    effective = installers[0]
    assert effective == declared_msrv(), (
        f"msrv-check installs {effective!r}, and the crates declare {declared_msrv()!r}: the job "
        "would compile on a compiler the floor does not describe"
    )


def test_the_msrv_job_builds_and_tests_the_workspace():
    """An installer with nothing behind it proves the compiler downloads, not that the tree builds."""
    runs = "\n".join(str(step.get("run", "")) for step in msrv_job_steps())
    assert re.search(r"^cargo check --workspace --locked$", runs, re.M), runs
    assert re.search(r"^cargo test --workspace --locked$", runs, re.M), runs


def test_the_bump_bot_is_told_never_to_offer_the_floor_selector():
    """The floor cannot be bumped: there is no action ref left to offer, and no dead ignore to keep.

    The original defence was a dependabot exclusion for the toolchain action whose ref *was* the
    tested floor. That ref is gone, so the exclusion became dead configuration and was removed.
    The same invariant is checked at its source now: no workflow installs through a bumpable
    toolchain action, and dependabot carries no toolchain exclusion that would hide one creeping
    back in. The name stays so the ledger entry that cites this test still points at the guard.
    """
    offenders = [
        str(path.relative_to(REPO_ROOT))
        for path in sorted(WORKFLOWS.glob("*.yml"))
        if _BUMPABLE_ACTION.search(path.read_text(encoding="utf-8"))
    ]
    assert not offenders, f"a toolchain action ref is back in: {offenders}"

    document = yaml.safe_load(DEPENDABOT.read_text(encoding="utf-8"))
    actions = [entry for entry in document["updates"] if entry.get("package-ecosystem") == "github-actions"]
    assert len(actions) == 1, actions
    ignored = {str(rule.get("dependency-name")) for rule in actions[0].get("ignore", [])}
    assert not any("toolchain" in name for name in ignored), (
        f"the actions group still excludes a toolchain action that no workflow installs: {sorted(ignored)}"
    )
