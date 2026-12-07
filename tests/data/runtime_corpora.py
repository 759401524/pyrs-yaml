"""Deterministic tuning/holdout split of the benchmark documents the suite already owns.

One fixture, two harnesses: this module writes no YAML text of its own. It only names constants
from `tests.data.yaml_samples`, the Python-side source of truth, and hashes the bytes behind those
names. The tuning set is where free experimentation happens; the holdout set is the only input the
runtime-evidence gate may report. A partition that overlaps, or a holdout changed without an
explicit rotation, must be refused rather than silently accepted.
"""

from __future__ import annotations

import hashlib

from tests.data import yaml_samples

#: Algorithm recorded in the baseline. The digest covers names, byte lengths and bytes, so a
#: change to either the membership or the content of a set moves its hash.
ALGORITHM = "sha256 of sorted members: name\\0len(bytes)\\0bytes\\n"

#: Development-only inputs. Never used by the reporting or enforcing path.
TUNING_MEMBERS = (
    "BENCHMARK_SMALL",
    "BENCHMARK_MEDIUM",
    "BENCHMARK_MULTI_DOC",
    "BENCHMARK_BLOCK_SCALARS",
    "BENCHMARK_TOML_HOT",
    "BENCHMARK_CONFIG_JSON_LARGE",
    "BENCHMARK_CONFIG_JSON_BLOCK_COMMENTS",
    "BENCHMARK_JSON5_NUMBERS",
)

#: Reported inputs: a real large document, block style, comments, anchors, NDJSON and the
#: JSON / TOML / JSON5 configurations. Disjoint from TUNING_MEMBERS by construction.
HOLDOUT_MEMBERS = (
    "BENCHMARK_LARGE",
    "BENCHMARK_BLOCK_STYLE",
    "BENCHMARK_YAML_COMMENTS",
    "BENCHMARK_ANCHOR",
    "BENCHMARK_NDJSON",
    "BENCHMARK_CONFIG_JSON",
    "BENCHMARK_CONFIG_TOML",
    "BENCHMARK_CONFIG_JSON5",
)


def text(name: str) -> str:
    """The fixture bytes behind one member name, from the single source of truth."""
    value = getattr(yaml_samples, name, None)
    if value is None:
        raise KeyError(f"no BENCHMARK_* fixture named {name!r} in tests.data.yaml_samples")
    if not isinstance(value, str):
        raise TypeError(f"{name!r} is not a text fixture")
    return value


def hash_set(members: list[str]) -> str:
    """Digest one corpus, with a stable order independent of the list's order."""
    chunks = []
    for name in sorted(set(members)):
        data = text(name).encode("utf-8")
        chunks.append(name.encode("utf-8") + b"\0" + str(len(data)).encode("ascii") + b"\0" + data + b"\n")
    return hashlib.sha256(b"".join(chunks)).hexdigest()


def manifest() -> dict[str, object]:
    """The record written into the baseline by `--update`."""
    return {
        "algorithm": ALGORITHM,
        "tuning": {"members": list(TUNING_MEMBERS), "sha256": hash_set(TUNING_MEMBERS)},
        "holdout": {"members": list(HOLDOUT_MEMBERS), "sha256": hash_set(HOLDOUT_MEMBERS)},
    }


def verify(recorded: dict[str, object] | None) -> str | None:
    """Why a recorded manifest cannot be trusted, or None when both sets match the source."""
    if not isinstance(recorded, dict):
        return "corpora: no manifest recorded in the baseline"
    if recorded.get("algorithm") != ALGORITHM:
        return f"corpora: algorithm is {recorded.get('algorithm')!r}, expected {ALGORITHM!r}"
    for key, members in (("tuning", TUNING_MEMBERS), ("holdout", HOLDOUT_MEMBERS)):
        row = recorded.get(key)
        if not isinstance(row, dict):
            return f"corpora: no {key} set recorded"
        if list(row.get("members") or []) != list(members):
            return f"corpora: {key} membership changed; rotate holdout explicitly if this is holdout"
        if row.get("sha256") != hash_set(members):
            return f"corpora: {key} hash does not match tests.data.yaml_samples"
    overlap = sorted(set(TUNING_MEMBERS) & set(HOLDOUT_MEMBERS))
    if overlap:
        return f"corpora: tuning and holdout overlap: {', '.join(overlap)}"
    return None


def rotate(new_members: list[str], accept: bool) -> list[str]:
    """Validate an explicit holdout rotation; refuse every implicit one.

    This only computes the new membership. Writing the baseline is the gate's job, and it happens
    only after the same `accept` flag reached this function.
    """
    names = list(new_members)
    if not accept:
        raise ValueError("holdout changed without --accept-holdout-change; the report corpus cannot move silently")
    if not names:
        raise ValueError("--rotate-holdout names no fixture")
    if sorted(names) == sorted(HOLDOUT_MEMBERS):
        raise ValueError("--rotate-holdout did not change the holdout membership")
    for name in names:
        text(name)
    overlap = sorted(set(names) & set(TUNING_MEMBERS))
    if overlap:
        raise ValueError(f"holdout would overlap tuning: {', '.join(overlap)}")
    return sorted(set(names))
