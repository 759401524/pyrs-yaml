"""The release build compiles with the compiler the instruction-count floors were measured on.

`publish.yml` builds every wheel through `PyO3/maturin-action`, whose `rust-toolchain` input
defaults to current `stable`. The Ir gate does not use `stable`: it installs the compiler recorded
in `.ci/ir-baseline.json`, because a codegen move is not a code change — measured 2026-10-16 on one
tree and one host with only `RUSTUP_TOOLCHAIN` differing, `rustc 1.99.0` costs +6.4% counted
instructions across the `serialize_*` family (worst `serialize_medium` +9.08%) while the floors stay
green on `rustc 1.97.1`. Left as it was, that gap meant the committed floors described a build
nobody installs.

So both workflows pin the recorded version and this file fails the drift. Both directions matter: a
runner image that moves `stable` silently changes the shipped artifact, and a baseline refresh that
moves the pin silently changes what the workflow is supposed to use. The exemption the file encodes
is the `sdist` step, which packages source and compiles nothing.
"""

from __future__ import annotations

import importlib.util
import json
import re
from pathlib import Path

import yaml

REPO_ROOT = Path(__file__).resolve().parent.parent
BASELINE = REPO_ROOT / ".ci" / "ir-baseline.json"
PUBLISH = REPO_ROOT / ".github" / "workflows" / "publish.yml"
CI = REPO_ROOT / ".github" / "workflows" / "ci.yml"

MATURIN = "uses: PyO3/maturin-action@v1"


def maturin_steps(text: str) -> list[dict[str, str]]:
    """Every `maturin-action` step's `with:` map, in file order.

    Read line by line rather than through a YAML parser because the answer needs the *steps*, and a
    parse would fold the matrix definitions and the anchors into one document where a step's keys are
    no longer addressable. Indentation is the workflow's own structure: `with:` sits at 8 spaces and
    its keys at 10, which is how the block ends.
    """
    lines = text.splitlines()
    steps: list[dict[str, str]] = []
    for index, line in enumerate(lines):
        if line.strip() != MATURIN:
            continue
        keys: dict[str, str] = {}
        for follow in lines[index + 1 :]:
            if follow.strip() == "with:":
                continue
            match = re.match(r"^ {10}([a-z-]+):\s*(.*)$", follow)
            if match is None:
                break
            keys[match.group(1)] = match.group(2)
        steps.append(keys)
    return steps


def pin() -> str:
    return json.loads(BASELINE.read_text(encoding="utf-8"))["toolchain"].split()[1]


def test_the_baseline_records_a_compiler_version():
    # Everything else here compares against this, so a malformed field must fail loudly rather than
    # quietly pinning the empty string everywhere.
    assert re.fullmatch(r"\d+\.\d+(\.\d+)?", pin()), pin()


def test_every_release_wheel_build_uses_the_recorded_compiler():
    wheel_steps = [s for s in maturin_steps(PUBLISH.read_text(encoding="utf-8")) if s.get("command") != "sdist"]
    # Three free-threaded builds now sit beside the GIL ones: a cp314t wheel and a cp315-abi3t
    # wheel on each of Linux x86_64, Windows (x64/x86/arm64) and macOS, plus the two on the
    # native Linux arm64 job. The exact number is the tripwire: a new build that forgets the
    # pin, or a deletion that silently drops a platform, both change it.
    assert len(wheel_steps) == 12, f"publish.yml's wheel builds changed shape: {len(wheel_steps)} steps"
    for step in wheel_steps:
        assert step.get("rust-toolchain") == pin(), step


def test_both_free_threaded_wheels_are_built_for_every_platform_that_ships_one():
    """The docs promise free-threaded wheels for 3.14t and 3.15t; the matrix must produce both.

    `abi3t-py315` starts at 3.15, so the two artifacts come from different interpreters and
    neither substitutes for the other: a 3.14t interpreter cannot load the `cp315-abi3t` wheel,
    and the abi3t artifact only exists when a 3.15 interpreter runs the build. Linux arm64 must
    be a native runner because maturin executes the target interpreter for both builds, and
    under qemu that exec fails with `Exec format error (os error 8)` - the reason the platform
    had no free-threaded wheel. Reading the interpreter counts keeps the two host-interpreter
    builds (windows, macos) distinct from the two image-interpreter builds (linux, arm64).
    """
    text = PUBLISH.read_text(encoding="utf-8")
    args = [step.get("args", "") for step in maturin_steps(text)]
    assert sum("/opt/python/cp314-cp314t/bin/python" in a for a in args) == 2, args
    assert sum("/opt/python/cp315-cp315t/bin/python" in a for a in args) == 2, args
    assert sum("-i python3.14t" in a for a in args) == 2, args
    assert sum("-i python3.15t" in a for a in args) == 2, args
    document = yaml.safe_load(text)
    assert document["jobs"]["linux-arm64-free-threaded"]["runs-on"] == "ubuntu-24.04-arm", (
        "the arm64 free-threaded legs must run natively; an x86_64 runner under qemu cannot "
        "execute the target interpreter the build needs"
    )
    assert "linux-arm64-free-threaded" in document["jobs"]["release"]["needs"], (
        "Release must wait for the arm64 free-threaded wheels; otherwise PyPI is published "
        "without them while every job that ran is green"
    )


def test_the_sdist_step_is_deliberately_not_pinned():
    sdist = [s for s in maturin_steps(PUBLISH.read_text(encoding="utf-8")) if s.get("command") == "sdist"]
    assert len(sdist) == 1, sdist
    assert "rust-toolchain" not in sdist[0], "an sdist compiles nothing; a pin here would be noise"


def test_the_cli_asset_build_pins_its_compiler_and_matrix_target():
    text = PUBLISH.read_text(encoding="utf-8")
    assert not re.search(r"rustup\s+(?:toolchain\s+install|default)\s+stable\b", text), (
        "`stable` resolves to whatever the image ships: the release binary would be built by a "
        "compiler no measurement describes"
    )
    assert re.search(rf"rustup\s+toolchain\s+install\s+{re.escape(pin())}\b", text)
    assert re.search(rf"rustup\s+default\s+{re.escape(pin())}\b", text)
    # A single brace is not an expression: GitHub passes `${ matrix.platform.std }` through
    # literally and rustup would receive the three words `${`, `matrix.platform.std`, `}` as target
    # names. PR CI never runs `publish.yml`, so this is the only place that can fail before a tag
    # push does. The value is assigned to a shell variable and split before `rustup target add`.
    assert 'targets="${{ matrix.platform.std }}"' in text
    assert re.search(rf"rustup\s+target\s+add\s+\"\$target\"\s+--toolchain\s+{re.escape(pin())}\b", text)


def test_ci_builds_the_same_recipe_with_the_same_compiler():
    # The canary: `publish.yml` runs only on a tag push, so this leg is where the input name and the
    # version are proven on three operating systems before a release depends on them.
    steps = [s for s in maturin_steps(CI.read_text(encoding="utf-8")) if "--find-interpreter" in s.get("args", "")]
    assert len(steps) == 1, steps
    assert steps[0].get("rust-toolchain") == pin(), steps[0]


def test_every_containerised_suite_step_installs_the_tools_the_suite_calls():
    """The wheel tests run the whole suite, which shells out to git and imports a docs dependency.

    Both gaps were latent for the same reason: host runners already carry git, and `ci.yml`'s
    `uv run` installs the dev group (tomli-w included), while the release steps install only
    `.ci/requirements-test.txt` inside bare Alpine/Ubuntu containers. The first tag pushed after
    the repository gates and the script-import test landed failed every wheel job with
    `No module named 'tomli_w'` and nine `FileNotFoundError: git`. `publish.yml` cannot report
    this before a tag exists, so the container steps' inputs are checked here instead.

    The suite body is checked in as `.ci/pytest-wheel.sh` rather than embedded in the workflow:
    the first repair kept it inside `docker run ... sh -c '...'`, and the apostrophe in the comment
    `container's` closed the host shell's quote - Alpine ran `apk add` and nothing else, while the
    runner's toolcache python3 ran `-m virtualenv` and failed. A body that cannot hold a comment is
    not a body to keep, so each container leg is required to call the script.
    """
    document = yaml.safe_load(PUBLISH.read_text(encoding="utf-8"))
    steps = [step for job in document["jobs"].values() for step in job.get("steps", [])]
    # `run-on-arch` keeps its commands under `with.run`, so a step-level read would see no suite.
    bodies = [(step, str(step.get("run", "")) + "\n" + str((step.get("with") or {}).get("run", ""))) for step in steps]
    suite_steps = [(step, body) for step, body in bodies if ".ci/pytest-wheel.sh" in body or "pytest tests/" in body]
    container_steps = [
        (step, body)
        for step, body in suite_steps
        if str(step.get("uses", "")).startswith("uraimo/run-on-arch-action") or "docker run" in body
    ]
    # aarch64 is native now: `linux` runs its suite through uv on the arm
    # runner, and `musllinux` shares one docker step between x86_64 and
    # aarch64. s390x (run-on-arch) and that docker step are what remain.
    assert len(container_steps) == 2, [step.get("name") for step, _ in container_steps]

    for step, body in container_steps:
        action_inputs = step.get("with") or {}
        install = str(action_inputs.get("install", ""))
        # `run-on-arch` declares its packages under `install:`; the plain `docker run` step's apk
        # line is inside `run`. Only the install command counts - a comment that names git is not
        # an installation.
        install_lines = install or "\n".join(
            line for line in body.splitlines() if re.match(r"\s*(apk|apt-get)\b", line)
        )
        assert re.search(r"\bgit\b", install_lines), f"{step.get('name')}: install lacks git: {install_lines!r}"
        assert "virtualenv" in install_lines, (
            f"{step.get('name')}: the script creates its venv with `python3 -m virtualenv`: {install_lines!r}"
        )
        assert ".ci/pytest-wheel.sh" in body, (
            f"{step.get('name')}: the suite body must be the checked-in script; an embedded "
            "`sh -c '...'` body ends at the first apostrophe in a comment"
        )

    script = (REPO_ROOT / ".ci" / "pytest-wheel.sh").read_text(encoding="utf-8")
    assert re.search(r"^git config --global --add safe\.directory", script, re.M), (
        "the mounted checkout is not marked safe for the container's user"
    )
    assert re.search(r"^\.venv/bin/pytest tests/ -v$", script, re.M), (
        "the script must run the whole suite against the installed wheel"
    )
    assert "source .venv" not in script, "Alpine's /bin/sh has no `source`; call the venv's binaries by path"

    requirements = (REPO_ROOT / ".ci" / "requirements-test.txt").read_text(encoding="utf-8")
    assert re.search(r"^tomli-w\b", requirements, re.M), (
        "build-docs.py imports tomli-w and the suite imports every script; the release test "
        "environment installs this file, not the docs group"
    )


def test_musllinux_apk_line_covers_the_suites_runtime_deps():
    """A floating image may move, but the recipe it runs must stay complete.

    The v0.20.0 tag was the first one after `alpine:latest` shipped a virtualenv that imports
    `packaging` without declaring it: every musllinux leg failed collection while `publish.yml`
    had not changed. The weekly sentinel probes the image; this test locks the other half, that
    the apk line still names every package the container suite calls and that the sentinel reads
    its recipe from the same checker instead of keeping a second copy.
    """
    text = PUBLISH.read_text(encoding="utf-8")
    suite = (REPO_ROOT / ".ci" / "pytest-wheel.sh").read_text(encoding="utf-8")
    path = REPO_ROOT / "scripts" / "check_musllinux_apk_deps.py"
    spec = importlib.util.spec_from_file_location("check_musllinux_apk_deps", path)
    assert spec is not None and spec.loader is not None
    checker = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(checker)

    assert checker.findings(text, suite) == [], checker.findings(text, suite)
    assert set(checker.REQUIRED) == {"py3-pip", "py3-virtualenv", "py3-packaging", "git"}
    assert "py3-packaging" in checker.apk_packages(text)

    sentinel = (REPO_ROOT / ".github" / "workflows" / "image-drift-sentinel.yml").read_text(encoding="utf-8")
    assert "check_musllinux_apk_deps.py --apk" in sentinel
    assert "check_musllinux_apk_deps.py --image" in sentinel


def test_a_job_that_runs_uv_installs_it_without_a_target_gate():
    # The aarch64 migration moved a `uv venv` suite step onto a host whose `setup-uv` was still
    # gated on x86_64, so the arm leg would have failed with `uv: command not found` on the first
    # dispatch. Same blind spot as the container inputs above: `publish.yml` does not run on pull
    # requests, so a tag push is where this would surface. An installer any target in the job may
    # need cannot itself be target-gated.
    document = yaml.safe_load(PUBLISH.read_text(encoding="utf-8"))
    for name, job in document["jobs"].items():
        steps = job.get("steps", [])
        if not any(re.search(r"\buv (?:venv|pip)\b", str(step.get("run", ""))) for step in steps):
            continue
        installs = [step for step in steps if str(step.get("uses", "")).startswith("astral-sh/setup-uv@")]
        assert installs, f"{name}: runs uv but never installs it"
        assert any("if" not in step for step in installs), (
            f"{name}: every setup-uv step carries an `if`, so a uv step on another target fails"
        )


TAG_GATE = "${{ startsWith(github.ref, 'refs/tags/') }}"


def test_a_dispatch_run_is_a_labelled_canary_that_cannot_release():
    """A green `workflow_dispatch` must not be readable as a successful publish.

    The 2026-12-06 dispatch on `main` finished with every wheel leg green and a green `Release`
    job whose three side-effect steps were skipped; nothing reached PyPI. The canary is still the
    only way to validate wheels before a tag, so it stays runnable. What changes is the signal:
    the run title says `SKIP_PUBLISH`, and the Release job is not scheduled on a non-tag ref at
    all. Both halves are asserted together because either one alone is easy to drop - a title
    without the gate still invites the old misreading, and a gate without the title leaves a green
    run with no visible explanation.
    """
    text = PUBLISH.read_text(encoding="utf-8")
    document = yaml.safe_load(text)
    triggers = document.get("on", document.get(True, {}))
    assert "workflow_dispatch" in triggers, "the pre-tag wheel canary must stay runnable"

    run_name = str(document.get("run-name", ""))
    assert "workflow_dispatch" in run_name, "the run title must branch on the dispatch event"
    assert "startsWith(github.ref, 'refs/tags/')" in run_name, "a tag push must still read as Publish"
    assert "SKIP_PUBLISH" in run_name, "a canary run must say in its title that it publishes nothing"

    release = document["jobs"]["release"]
    assert str(release.get("if", "")) == TAG_GATE, (
        "the Release job itself must be tag-only; on a dispatch it must not appear as a green check"
    )
    publishing = [
        step
        for step in release["steps"]
        if step.get("name") in {"Install uv", "Publish to PyPI", "Create GitHub Release"}
    ]
    assert len(publishing) == 3, [step.get("name") for step in publishing]
    for step in publishing:
        assert str(step.get("if", "")) == TAG_GATE, step
