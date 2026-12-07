"""Tuning/holdout isolation (T02): one fixture source, two disjoint sets, explicit rotation."""

from __future__ import annotations

import sys
from pathlib import Path

import pytest

REPO = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO))

from tests.data import runtime_corpora as corpora  # noqa: E402
from tests.data import yaml_samples  # noqa: E402


def test_the_sets_are_disjoint_nonempty_and_resolvable():
    tuning = set(corpora.TUNING_MEMBERS)
    holdout = set(corpora.HOLDOUT_MEMBERS)
    assert tuning and holdout
    assert not tuning & holdout
    for name in tuning | holdout:
        assert name.startswith("BENCHMARK_")
        assert corpora.text(name) == getattr(yaml_samples, name)


def test_the_holdout_covers_the_declared_input_families():
    joined = " ".join(corpora.HOLDOUT_MEMBERS)
    for required in (
        "LARGE",
        "BLOCK_STYLE",
        "YAML_COMMENTS",
        "ANCHOR",
        "NDJSON",
        "CONFIG_JSON",
        "CONFIG_TOML",
        "CONFIG_JSON5",
    ):
        assert required in joined, required


def test_hash_is_order_independent_and_follows_the_bytes(monkeypatch):
    first = corpora.hash_set(corpora.HOLDOUT_MEMBERS)
    assert first == corpora.hash_set(list(reversed(corpora.HOLDOUT_MEMBERS)))
    name = corpora.HOLDOUT_MEMBERS[0]
    original = getattr(yaml_samples, name)
    monkeypatch.setattr(yaml_samples, name, original + "\n# one extra byte\n")
    assert corpora.hash_set(corpora.HOLDOUT_MEMBERS) != first
    monkeypatch.setattr(yaml_samples, name, original)
    assert corpora.hash_set(corpora.HOLDOUT_MEMBERS) == first


def test_verify_refuses_a_changed_manifest(monkeypatch):
    recorded = corpora.manifest()
    assert corpora.verify(recorded) is None
    bad = json_copy(recorded)
    bad["holdout"]["sha256"] = "0" * 64
    assert "hash" in corpora.verify(bad)
    members = json_copy(recorded)
    members["holdout"]["members"] = members["holdout"]["members"][:-1]
    assert "membership" in corpora.verify(members)
    assert corpora.verify(None) is not None
    name = corpora.HOLDOUT_MEMBERS[0]
    original = getattr(yaml_samples, name)
    monkeypatch.setattr(yaml_samples, name, original + "x")
    assert "hash" in corpora.verify(recorded)


def json_copy(value):
    """A plain nested copy with no dependency on the JSON encoder's ordering."""
    return {
        key: dict(item) if isinstance(item, dict) else list(item) if isinstance(item, list) else item
        for key, item in value.items()
    }


def test_rotation_is_explicit_disjoint_and_real():
    new = list(corpora.HOLDOUT_MEMBERS)
    new[0] = corpora.TUNING_MEMBERS[0]
    with pytest.raises(ValueError, match="without --accept-holdout-change"):
        corpora.rotate(new, False)
    with pytest.raises(ValueError, match="overlap"):
        corpora.rotate(new, True)
    with pytest.raises(ValueError, match="no fixture"):
        corpora.rotate([], True)
    with pytest.raises(ValueError, match="did not change"):
        corpora.rotate(list(corpora.HOLDOUT_MEMBERS), True)
    replacement = ["BENCHMARK_CONFIG_JSON_FLOATS", "BENCHMARK_CONFIG_JSON_ESCAPES", *corpora.HOLDOUT_MEMBERS[2:]]
    assert corpora.rotate(replacement, True) == sorted(set(replacement))
