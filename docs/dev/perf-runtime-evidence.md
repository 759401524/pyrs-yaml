# Runtime evidence gate (shadow phase)

Wall-clock evidence on held-out real inputs. This is an engineering record under `docs/dev/`,
not site content: `zensical.toml` builds the locale directories, and `check_i18n.py` mirrors only
pages under `docs/en`, so this page needs no translated twins.

The gate is deliberately in **shadow** mode. It writes a report and raw samples, but it is not
one of the checks branch protection consumes. The job is named
`Runtime evidence (shadow — non-blocking)`, it lives in its own workflow, and the report's first
line says `SHADOW MODE — evidence only, NOT a required check; does not block merge.`. During this
phase `tolerance_hint` is `null`: a regression is printed as
`SHADOW REGRESSION (would fail in enforce mode)`, and the exit code stays 0. A REFUSED evidence
pipeline still exits 2; that red belongs to its standalone workflow and cannot merge-block.

## What the committed seed is

`.ci/runtime-evidence-baseline.json` starts as a **seed** produced locally with
`python scripts/runtime_evidence_gate.py --update --bootstrap`. Its `generated_by.environment`
and `host` honestly describe the Windows host and Python interpreter that generated it; its
`toolchain` field is copied from `.ci/ir-baseline.json` as a pin record, not verified against a
locally installed compiler. Do not read those first numbers as runner evidence.

The first `Runtime evidence baseline refresh` dispatch on `ubuntu-24.04` generates the formal
baseline rows on the enforcing image and overwrites the seed. Until then every report prints a
note naming the host difference, and the shadow job does not REFUSED on it. REFUSED is reserved
for broken evidence: corpus hash mismatch, incomplete schema, missing samples, an empty `--only`
match, an unapproved holdout change or a half-switched gate.

## Ratio, numerator and denominator

One sample is one fresh `python` process running `--worker <scenario> --round N`. The worker
pays one warm-up call, finds a batch of at least `batch_target_seconds`, and reports the best
per-call nanoseconds of three equal batches. Process startup and binding import are part of the
measurement, because the question is about real calls from real inputs.

- `process_median(s, r)` = median of `samples_per_round` per-call values for scenario `s` in
  round `r`.
- `control_median(r)` = median of the same number of `pace_sha256` values in the same round.
  The control hashes fixed bytes with `hashlib.sha256` only; it is an internal host-speed probe,
  not a competitor library. There is no cross-library column (Q6).
- `cost_ratio(s, r)` = `process_median(s, r) / control_median(r)` — **numerator = measured
  scenario, denominator = pace probe**. Lower is better.
- `baseline_ratio(s)` = median over rounds of `cost_ratio(s, r)`.
- `speedup(s)` = `baseline_ratio(s) / current_ratio(s)` — **numerator = baseline, denominator =
  current**. Above 1 is faster, below 1 is slower. No reciprocal is written without this
  declaration.

The full raw arrays (`scenario_ns`, `control_ns`) for every round are committed in `samples`,
and the per-round ratios are committed in `ratios`. `set(scenarios)`, `set(samples)` and
`set(ratios)` must be equal; `over_target` and `known_slow_baseline` rows stay visible.
`--recheck` recomputes every ratio from those arrays without timing, so a third party can
verify the report with the corpus and this formula alone.

Sample budget in the seed: 7 rounds, 5 process samples per round, 0.1 s per adaptive batch and
1.5 s of host warm-up per measurement run. The budget is recorded in the baseline and may be
adjusted only through `--update` flags, never by hand-editing the JSON. Warm-up runs once per
measurement run in the parent rather than once in every worker; 315 workers each burning a
fixed 1.5 s would make a pull-request check impractical. This is the one deliberate difference
from the worker sketch in the design document.

## Corpus isolation

`tests/data/runtime_corpora.py` partitions the existing `BENCHMARK_*` constants into
`tuning` and `holdout`, with no overlap and no new fixture text. The holdout contains a real
large document, block-style YAML, comments, anchors, NDJSON and JSON/TOML/JSON5 configurations.
Each set's SHA-256 covers sorted `name\0length\0bytes\n` records; the gate recomputes both
before any measurement and exits 2 on a mismatch. A holdout change needs both
`--rotate-holdout <name>...` and `--accept-holdout-change`, exposed as separate refresh inputs.
Ordinary `--update` never rotates it.

## Division of labour with the Ir gate

| Gate | Question | Metric | Where it runs |
|---|---|---|---|
| Ir (`scripts/ir_gate.py`) | did this change do more work | callgrind Ir, 0.5% tolerance | `ci.yml`, inside the required fan-in |
| Runtime evidence (this gate) | do real inputs get slower | host-normalised wall-clock, tolerance to be calibrated | shadow workflow now; fan-in only after T05 |

Both read the rustc banner from `.ci/ir-baseline.json` and both use that script's
`MEASUREMENT_ENV`. Neither replaces the other: green Ir does not imply green wall-clock, and
neither gate writes the other's baseline, `perf-snapshot.json`, the four locale performance
pages or any Cargo manifest.

## Reproduce and verify

```bash
# From a clean checkout, with the pinned toolchain and a built extension:
export RUSTUP_TOOLCHAIN=$(python -c "import json;print(json.load(open('.ci/ir-baseline.json'))['toolchain'].split()[1])")
uv sync --group test --no-install-project
uv run maturin develop --release

uv run python scripts/runtime_evidence_gate.py --recheck
uv run python scripts/check_runtime_evidence.py
uv run python scripts/runtime_evidence_gate.py --report-only --only parse_holdout_large
uv run pytest tests/test_runtime_evidence_schema.py tests/test_runtime_corpora.py \
  tests/test_runtime_evidence_ratios.py tests/test_runtime_evidence_switch.py \
  tests/test_runtime_evidence_pinning.py -v
```

`--report-only` still REFUSEs (exit 2) when the evidence is broken; it only suppresses the
exit-1 verdict. `--report <path>` renders the committed baseline to a path with no timing at all.
The shadow workflow uploads `runtime-evidence-report.md` and `runtime-evidence-samples.json` as
artifacts; the report is not committed (Q4), only the baseline is.

## Calibrating the tolerance

`tolerance_hint` stays null until the shadow phase has produced multiple pinned-runner runs of
the same commit. The recorded method is: for each scenario, take the relative spread of the
final ratio across N runner runs, keep its 95th percentile, multiply by k, and use the largest
value over scenarios. `calibration.method_version` records the formula version;
`runner_runs`, `commit` and `collected_at` record where the numbers came from. No number is
quoted here before that measurement exists. When the line is set, refresh it through
`--update` rather than typing it into the JSON.

## Refresh discipline

Dispatch `Runtime evidence baseline refresh` manually on the branch whose numbers should move.
It uses the same compiler resolution as `ci.yml`, prints `git diff`, uploads the rewritten
baseline and never pushes. Upward moves past the recorded tolerance need one
`--accept-drift <scenario>` per scenario; holdout rotation needs both explicit inputs. An
artifact is committed as its own change after human review. An incomplete baseline is never
written, and `--update --only` merges instead of deleting unmeasured scenarios.

## Switching to enforcement (T05, not done here)

One small PR performs all four steps: set `enforcement: "enforce"` and a positive calibrated
`tolerance_hint`; move the job body unchanged into `ci.yml`; append `runtime-evidence` to
`matrix-verdict.needs`; delete the standalone shadow workflow. `test_runtime_evidence_switch.py`
refuses every half-switched state, and `test_matrix_verdict_gate.py` keeps the fan-in set exact.

If shared `ubuntu-24.04` noise cannot be calibrated to an acceptable line, move both jobs to a
self-hosted pinned runner by changing only `runs-on` and recording the new image in
`generated_by.environment`. Key any future per-environment rows the way the Ir baseline keys
`image_floors`; do not change the ratio algorithm or the corpus to absorb a host change.
