# Roadmap

> See [CHANGELOG.md](CHANGELOG.md) for detailed per-version change logs (Keep a Changelog format).
> Roadmap tracks planned capabilities; CHANGELOG tracks shipped changes.

All versions follow [Semantic Versioning](https://semver.org/) (major.minor.patch). Pre-1.0: MINOR
adds features, PATCH fixes bugs.

**API stability**: v0.x releases do not guarantee backward compatibility. Stable semver guarantee
starts at v1.0.

---

## Architecture: Rust Core, Python Expression

```text
Python layer (flexible, ecosystem-friendly)          Rust layer (fast, safe, deterministic)
┌────────────────────────────────┐                   ┌──────────────────────────────────┐
│  YAML() instance API           │                   │  YAMLConfig (Rust struct)        │
│  YAML(typ, schema, depth)      │── PyO3 boundary ─▶│  parse / serialize engines       │
│  Node high-level API           │                   │  CustomNode AST structures       │
│  Node.find / .filter / .walk   │                   │  max_depth guard                 │
│  .set_value / .to_yaml()       │                   │  MergedView (read-only)          │
│  Tag registry (@decorator)     │                   │  Tag handler registry            │
│  Pydantic integration          │                   │  YAML_SCHEMA constants           │
│  from_csv / to_csv / load_csv  │                   │  Serializer hot-path             │
│  from_xml / load_xml           │                   │  exchange spokes → shared AST    │
│  Error formatting (Python)     │                   │  YAMLTestSuite compliance        │
│  Benchmark orchestration       │                   │                                  │
└────────────────────────────────┘                   └──────────────────────────────────┘
```

| Layer | Responsibility | Strength |
|:------|:---------------|:---------|
| **Rust core** | Parse, serialize, AST data, safety guards | Zero-copy, memory-safe, deterministic GC |
| **Python layer** | API design, ecosystem integration, user interaction | Dynamic typing, decorators, introspection, Python toolchain |

The format engines are peers over one AST: `pyrs-yaml-core` (YAML), `pyrs-json` (JSON/JSONC/JSON5),
`pyrs-toml` (TOML), `pyrs-csv` (CSV/TSV), `pyrs-ini` (bidirectional INI) and `pyrs-xml`
(bidirectional XML). YAML is the editable representation; the other five are exchange spokes over
the same hub. `pyq` exposes the same matrix without Python.

**Data ownership**: `Node` is a borrowed reference into `YamlDocument`'s AST. `Node` is invalid when
`YamlDocument` is garbage-collected. `Node` must not outlive its parent document.

---

## Released

**Upgrading:** from v0.20.0/v0.20.1, check the v0.20.1 BREAKING `pyq --input json` migration and
the v0.20.3 layered C0/C1/C2 INI/XML round-trip contract in `CHANGELOG.md`.

| Version | Date | Changelog |
|---------|------|-----------|
| v0.20.3 | 2026-12-25 | [CHANGELOG.md §[0.20.3]](CHANGELOG.md#v0203--2026-12-25) |
| v0.20.2 | 2026-12-15 | [CHANGELOG.md §[0.20.2]](CHANGELOG.md#v0202--2026-12-15) |
| v0.20.1 | 2026-12-15 | [CHANGELOG.md §[0.20.1]](CHANGELOG.md#v0201--2026-12-15) |
| v0.20.0 | 2026-12-05 | [CHANGELOG.md §[0.20.0]](CHANGELOG.md#v0200--2026-12-05) |
| v0.19.1 | 2026-11-23 | [CHANGELOG.md §[0.19.1]](CHANGELOG.md#v0191--2026-11-23) |
| v0.18.3 | 2026-10-22 | [CHANGELOG.md §[0.18.3]](CHANGELOG.md#v0183--2026-10-22) |
| v0.18.1 | 2026-10-17 | [CHANGELOG.md §[0.18.1]](CHANGELOG.md#v0181--2026-10-17) |
| v0.18.0 | 2026-10-17 | [CHANGELOG.md §[0.18.0]](CHANGELOG.md#v0180--2026-10-17) |
| v0.17.0 | 2026-10-01 | [CHANGELOG.md §[0.17.0]](CHANGELOG.md#v0170--2026-10-01) |
| v0.16.0 | 2026-10-01 | [CHANGELOG.md §[0.16.0]](CHANGELOG.md#v0160--2026-10-01) |
| v0.15.0 | 2026-08-19 | [CHANGELOG.md §[0.15.0]](CHANGELOG.md#v0150--2026-08-19) |
| v0.14.1 | 2026-08-15 | [CHANGELOG.md §[0.14.1]](CHANGELOG.md#v0141--2026-08-15) |
| v0.14.0 | 2026-08-14 | [CHANGELOG.md §[0.14.0]](CHANGELOG.md#v0140--2026-08-14) |
| v0.13.0 | 2026-08-10 | [CHANGELOG.md §[0.13.0]](CHANGELOG.md#v0130--2026-08-10) |
| v0.12.1 | 2026-08-06 | [CHANGELOG.md §[0.12.1]](CHANGELOG.md#v0121--2026-08-06) |
| v0.11.7 | 2026-08-04 | [CHANGELOG.md §[0.11.7]](CHANGELOG.md#0117---2026-08-04) |
| v0.11.6 | 2026-08-04 | [CHANGELOG.md §[0.11.6]](CHANGELOG.md#0116---2026-08-04) |
| v0.11.5 | 2026-08-04 | [CHANGELOG.md §\[0.11.5\]](CHANGELOG.md#0115---2026-08-04) |
| v0.11.4 | 2026-08-04 | [CHANGELOG.md §\[0.11.4\]](CHANGELOG.md#0114---2026-08-04) |
| v0.11.3 | 2026-08-03 | [CHANGELOG.md §\[0.11.3\]](CHANGELOG.md#0113---2026-08-03) |
| v0.11.2 | 2026-08-03 | [CHANGELOG.md §\[0.11.2\]](CHANGELOG.md#0112---2026-08-03) |
| v0.11.0 | 2026-08-02 | [CHANGELOG.md §\[0.11.0\]](CHANGELOG.md#0110---2026-08-02) |
| v0.10.0 | 2026-08-01 | [CHANGELOG.md §\[0.10.0\]](CHANGELOG.md#0100---2026-08-01) |
| v0.9.0 | 2026-08-01 | [CHANGELOG.md §\[0.9.0\]](CHANGELOG.md#090---2026-08-01) |
| v0.8.0 | 2026-07-30 | [CHANGELOG.md §\[0.8.0\]](CHANGELOG.md#080---2026-07-30) |
| v0.7.1 | 2026-07-30 | [CHANGELOG.md §\[0.7.1\]](CHANGELOG.md#071---2026-07-30) |
| v0.7.0 | 2026-07-29 | [CHANGELOG.md §\[0.7.0\]](CHANGELOG.md#070---2026-07-29) |
| v0.6.0 | 2026-07-27 | [CHANGELOG.md §\[0.6.0\]](CHANGELOG.md#060---2026-07-27) |
| v0.5.0 | 2026-07-27 | [CHANGELOG.md §\[0.5.0\]](CHANGELOG.md#050---2026-07-27) |
| v0.4.0 | 2026-07-27 | [CHANGELOG.md §\[0.4.0\]](CHANGELOG.md#040---2026-07-27) |
| v0.3.0 | 2026-07-27 | [CHANGELOG.md §\[0.3.0\]](CHANGELOG.md#030---2026-07-27) |
| v0.2.0 | 2026-07-26 | — |
| v0.1.0 | 2026-07-25 | [CHANGELOG.md §\[0.1.0\]](CHANGELOG.md#010---2026-07-25) |

The sections below record tag attempts whose Publish runs failed before a release was created.
The PyPI state each describes is the state at the time of that attempt — the Released table
above is the current list of installable versions.

### The v0.18.2 tag is not a release

`v0.18.2` has a tag on this repository and no row above, and that is the accurate shape. The tag
(`20ff0e7b`) fired Publish, the run failed at wheel-leg collection before a wheel was built, and the
Release job skipped, so PyPI has `0.18.0` and `0.18.1` and never had `0.18.2`. What that release was
going to carry shipped as `v0.18.3`, together with the collection fix that the failure caused. The
tag stays as the record of the failed run rather than being deleted; the number describes no
installable package, which is why it is absent from the table a reader uses to find one.

### The v0.19.0 tag is not a release

`v0.19.0` has no row above, and that is the accurate shape. Its tag (`f4f14478`, since removed)
fired Publish, the run failed at the wheel legs' test layer before a wheel was uploaded — the
freshly released PyYAML 6.0.4 changed its chained merge resolution under the parity tests, four legs
reddened and the rest cancelled — so the Release job never ran, and PyPI had `0.18.3` at the time
and never had `0.19.0`. What that release was going to carry went into `v0.19.1`, together with the
pin that holds the wheel legs' parity reference to the PyYAML the suite was measured against. The
Actions run and the commit behind it remain the record of the failure; the number describes no
installable package, which is why it is absent from the table a reader uses to find one.

### The first v0.20.0 tag attempt

An earlier `v0.20.0` tag (`4d5f7c2d`, since removed) fired Publish, and run 45146831755 left
only one leg red — the PyYAML 6.0.4 parity failures of v0.19.0's run were already held off by
the pin, and the two that remained were `tests/test_ir_baseline_workflow.py`'s bash-asserting
tests, which the musllinux aarch64 container cannot answer because its busybox `sh` ships no
bash. The Release job never ran, so that attempt installed nothing; what it was going to carry
went into `v0.19.1`, together with the skip that hands those two tests to the CI ubuntu leg
that owns them. The Actions run and the commit behind it remain the record of the failure. The
number was reused: `v0.20.0` is a real release (row above, commit `10056c42`, 2026-12-05), so this
section records a failed earlier attempt, not a version that was never published.

### The v0.21.0 tag is not a release

`v0.21.0` has no row above, and that is the accurate shape. Its tag (`f5a15714`, since removed)
fired Publish, and the run 45155434323 left only one leg dead — the PyYAML pin and
the bash skip of the previous failures held, the other twenty-one legs were green — but GitHub
retired the `macos-14` runner image on November 2, 2026, and the `pyq (macos-aarch64)` job still
asked for it: four rerun attempts were each cancelled before their first step with the annotation
"The configuration 'macos-14-arm64-us-default' is not supported", so no runner was ever
allocated and the Release job never ran. PyPI had `0.18.3` at the time and never had `0.21.0`.
What that release was going to carry went into `v0.19.1`, together with the runner label moved to
`macos-15`, the closest supported Apple Silicon replacement. The Actions run and the commit
behind it remain the record of the failure; the number describes no installable package, which
is why it is absent from the table a reader uses to find one.

---

## Planned

No scope is open for v0.20.4. A milestone scope is written at a milestone review; when it ships,
its entries move to `CHANGELOG.md` and its table to the ledger. Only an undecided choice with a
live trigger belongs here.

### Shipped in v0.20.0: the CSV/TSV and XML spokes

These two items were the open scope through v0.20.0 and are now released; they stay here as the
record of what that scope meant, not as work still pending. YAML remains the only editable
representation, exactly as TOML and JSON are.

| Item | State | Notes |
|:-----|:------|:------|
| CSV/TSV reading and writing | Shipped in v0.20.0 | A `pyrs-csv` engine crate beside `pyrs-json` and `pyrs-toml`: the header row becomes the keys of a sequence of mappings, cells are typed against the YAML core schema, and the cell's source text is what travels, so a CSV → YAML → CSV cycle reproduces the original bytes. A ragged row and a duplicate column name are refused with a position. `pyq from-csv` / `to-csv` and `pyrs_yaml.from_csv` / `to_csv` / `load_csv` are the call sites. |
| XML reading (read-only at v0.20.0) | Shipped in v0.20.0 | Round-trip-first with a custom convention — and not the `@attr` / `#text` family, which this repository cannot use: `@` is a YAML reserved indicator (a parse error) and `#text` is read as a comment (silent data loss). The locked prefix is `+`: `+@attr` / `+content` / `+c_<n>` / `+p_<n>`. Read-only in the v0.20.0 scope; `pyq from-xml` and `pyrs_yaml.from_xml` / `load_xml` were the call sites, and a DTD is refused at the markup boundary. A DTD is refused by design, which closes the XXE and entity-expansion surface structurally. **v0.20.3 added XML write-back** (`to_xml` / `pyq to-xml`) on this same `+` convention with a tree-level round trip; see §[0.20.3] in `CHANGELOG.md`. |

The two decisions, the refusals and the defence-tier gap are written down in
[`docs/dev/quality-ledger.md`](docs/dev/quality-ledger.md) as entry `(na)`; the design and its
end-to-end verification steps are in
[`docs/dev/csv-tsv-support-design.md`](docs/dev/csv-tsv-support-design.md) and
[`docs/dev/xml-read-only-design.md`](docs/dev/xml-read-only-design.md).

### No open decision

The `rust-i18n` row was closed on 2026-12-07. Its revisit trigger — a wheel-size or import-time
budget — was written down on 2026-10-16 as a promise and never became a measurement, so the cost was
accepted rather than carried forward as an unreachable deadline. The graph price is 46 additional
runtime crates; the benefit side has no byte or instruction number. The ruling, and the measured
premise that would reopen it, are in
[`docs/dev/quality-ledger.md`](docs/dev/quality-ledger.md) `(nd)`.

### Closed, recorded in the ledger

The rulings that used to sit here shipped: the writer keeps its silence on keys its reader
collapses `(di)`; the stub reconciliation and the alias-key marker are `(bo)`, `(cy)` and `(br)`;
the schema-container words, the non-finite-float refusal and line-slot ownership are `(bm)`,
`(bk)` and `(db)`. Details live in [`docs/dev/quality-ledger.md`](docs/dev/quality-ledger.md);
re-deriving them here would make this file a second ledger.

### How the next scope is written

The revisit rule in the Research & Exploration section below governs: every milestone review
re-evaluates each open item and promotes it to a `### vX.Y.Z` scope here, defers it with a reason,
or closes it. An item may not stay in this section once it ships.

The five known residuals are not scope items, but they are on the same clock. Each now has an owner
in `.ci/known-residuals.json`, mirrored in `QUALITY_MATRIX.md`, and was reviewed against v0.20.0;
none met its exit, so each was deferred with a reason in
[`docs/dev/quality-ledger.md`](docs/dev/quality-ledger.md) `(nc)`. The next review is due at
v0.23.0, three MINOR releases later, and the gate reddens at that release until the review is
redone.

---

## Review Notes 2026-10-16 (the weight of the message catalog)

| Item | Decision | Rationale |
|:-----|:---------|:----------|
| `rust-i18n` as the error-message backend | **Deferred then, accepted and closed 2026-12-07 — see (nd)** | Measured on this tree over `cargo metadata`'s resolved graph, following normal edges only and treating a proc-macro crate's subtree as build-time: the wheel reaches **113** crates, and cutting the single `rust-i18n` edge leaves **67** - so **46** crates are compiled and linked for the catalog alone (a second `granit-parser` 1.3.0, `toml`, `serde`/`serde_json`/`serde-saphyr`, `globwalk`/`globset`/`ignore`, `encoding_rs`, `crossbeam-*`), and **58** more sit on the build side. `rust-i18n` 4.2.4 offers two optional features (`load-path`, `log-miss-tr`) and neither removes any of that, because the cone is non-optional. No byte share is claimed for the 3,845,632-byte `.pyd`: symbol attribution needs `cargo-bloat`, which is not a project tool, so this row prices the graph and stops there. |
| Replacing it | **Not scoped** | The surface is one `t!` call site (`crates/pyrs-yaml-core/src/i18n.rs:106`, the `rust_i18n::t!(key)` inside `format_message`) reached through one external caller (`crates/pyrs-yaml/src/py/convert.rs:16`), over four catalog files (`en`, `ja-JP`, `ko-KR`, `zh-CN`) holding 32 keys each as of 2026-12-07 (37 keys after v0.20.3). The minimum substitute is a compile-time key table with the same `%{key}` placeholders plus the env/`locale` detection already written here - and the one locale-parity gate (`scripts/check_i18n.py`) would be rewritten against the new shape, since today it reads the YAML catalog. That is a contained change, bought against a benefit that still has no number in bytes or instructions. Closed 2026-12-07 rather than kept on an unreachable trigger: the budget was never written and the substitute was never built. |
| The earlier ruling on the second `granit-parser` | **Standing, and not overturned here** | That finding was about the *build* graph; this one walks the *link* graph and finds `granit-parser 1.3.0` reached by a normal edge through `rust-i18n-support`. The two agree only if the crate is dead-stripped before the binary is written, which is exactly the claim a graph walk cannot make. Closing this row needs a symbol-level measurement, not another dependency tree. |
| The open question "replace `granit-parser` with a 100% YAML 1.2 compliant parser" | **Closed, not deferred** | The revisit rule was overdue on it: the item's own note says "Revisit v0.14.0" and four releases have shipped since, and no item may stay unchecked past two reviews. Its premise is gone rather than unproven — the recorded suite rate is 99.75% (405/406) with the single miss `ZYU8` a deliberate strictness rejection, and `docs/dev/quality-ledger.md` already states the rate is saturated, so more work on this axis buys no compliance. The gap that kept the option alive, eager-parse at 0.42x of `yaml-rs`, is measured in the same record to be the structural cost of strict compliance plus comment and span events — the fidelity this project sells, not slack an in-house scanner gets to drop. Reopening needs a measured premise: a prototype that keeps span and comment events and beats granit on the committed Ir scenarios. Until that probe is paid for, a 3-6 month rewrite is a bet, not a roadmap row. |

---

## Review Notes 2026-08-15 (v0.14.1 milestone)

| Item | Decision | Rationale |
|:-----|:---------|:----------|
| Numpy free-threaded re-enable | **Promote → [Unreleased]** | Upstream blocker resolved: rust-numpy v0.24.0+ supports free-threaded Python; v0.29.0 (already pinned) inherits support. Remove `--no-default-features` from cp314t builds; runtime probe auto-detects. |
| Custom YAML 1.2 parser | **Defer** | granit-parser stable at 99.75% compliance (405/406); 7 workarounds in place but no urgent regression. Revisit next milestone. |

---

## Review Notes 2026-08-11 (v0.13.0 milestone)

Milestone review of all Research & Exploration items per the revisit rule.

| Item | Decision | Rationale |
|:-----|:---------|:----------|
| Custom YAML 1.2 parser | **Defer** | saphyr→granit-parser migration shipped in v0.13.0; let it stabilize before evaluating replacement. Revisit v0.14.0. |
| Numpy free-threaded re-enable | **Defer** | Blocked on upstream `rust-numpy` (PyO3/rust-numpy#476). Revisit when upstream lands. |
| YAML Schema language | **Promote → v0.14.0** | Independent design deliverable; scope as a design spec for v0.14.0. |
| `yaml-edit` competitor analysis | **Close** | Passive tracking provides no value; if yaml-edit ships a significant feature, the community will surface it. |
| Community plugins | **Promote → v0.14.0** | Related to YAML Schema language; third-party registry extension. Scope as design + prototype for v0.14.0. |

---

## Where the engineering record lives

This file is a plan. What was found, measured, refuted and gated lives in three development
documents, none of which is published site content (they sit outside `docs/en`, so `check_i18n.py`
asks no translations of them):

| document | holds |
|:---------|:------|
| [`docs/dev/quality-ledger.md`](docs/dev/quality-ledger.md) | the entry-by-entry record from `(h)` onward, the note-survival invariant, and the milestone scopes after they shipped |
| [`docs/dev/boundaries.md`](docs/dev/boundaries.md) | deliberate engine boundaries, and the fuzz findings by family |
| [`docs/dev/perf.md`](docs/dev/perf.md) | the cross-library ranking snapshot and the Ir gate history |

`CHANGELOG.md` records what a user can observe; the derivation behind each entry lives in these
documents, and released versions are folded so the page reads as a list of releases rather than a
wall of prose. They are repository files, not site pages: the build reads `docs/<locale>`, so
`docs/dev/` is reachable on GitHub but has no route on the deployed site.

## Research & Exploration

Open questions for future roadmaps; none is committed to a version.

> **Revisit rule** (from Review Notes 2026-08-02): every milestone review must re-evaluate all
> open items below — promote, defer with reason, or close. No item stays open for more than two
> consecutive milestone reviews.

No item is open. The closed ones, each with its record:

- **Custom YAML 1.2 parser** — closed 2026-10-16: suite compliance is 99.75% (405/406, the miss a
  deliberate strictness rejection) and the eager-parse gap is the measured cost of strictness plus
  comment and span events. The `9C9N` and flow-indent guards remain the standing answer for any
  parser swap; probes are `tests/test_yaml_suite.py`.
- **Free-threaded CPython, numpy and `--no-default-features`** — shipped: the `gil_used = false`
  matrix, cp314t wheels, and the flag removed once rust-numpy 0.24+ carried free-threaded support.
- **YAML Schema language** — shipped in v0.14.0; `type: map` / `type: seq` arrived in v0.18.0.
- **`yaml-edit` competitor analysis** — closed 2026-08-11: passive tracking has no value.
- **Community plugins** — shipped in v0.14.0.

### Named but not open

One capability appears in the docs but has no scope and no version commitment. It is named here
so a reader can tell the difference between "not done yet" and "not on the roadmap":

- **INI writing** stays with the user's tools. INI has no official grammar; this project reads it
  through `configparser.RawConfigParser` in strict mode, and writing it would mean inventing one.
  See [`docs/en/guides/formats.md`](docs/en/guides/formats.md) §INI.

It is not a deferred item on the two-review clock: it is outside the roadmap until a measured need
and a scope are written. The reasoning is recorded in
[`docs/dev/quality-ledger.md`](docs/dev/quality-ledger.md) `(ne)`.

**XML write-back is no longer named-only.** `to_xml` / `pyq to-xml` now ship on this branch with a
layered round-trip contract (byte-exact is explicitly refused; tree-level C1 and text-level C2 are
asserted), the `+`-prefix convention unchanged, and the version choice left for a later decision
once implementation has landed. The derivation replaces the slice-3 note above and lives in
[`docs/dev/quality-ledger.md`](docs/dev/quality-ledger.md) and
`docs/dev/xml-writer-design.md` (the slice-3 specification carried in this delivery).

**INI writing is no longer named-only.** The note above is kept verbatim as the historical
reason it was once outside the roadmap; this paragraph supersedes it. The entry's own gate —
a measured need and a scope, written in that order — is met: the need is the last remaining
`fuzz parse=no` / `round-trip=n/a` format row plus an explicit user direction, and the scope is
`.workbuddy/ini-writer-charter.md` (evidence, OQ-1…OQ-9) and `.workbuddy/ini-writer-design.md`.
The direction was decided by the user, not inferred from matrix state, and the older
`.workbuddy/ini-declaration-prd.md` "not a new pyrs-ini" line was a declaration-round unit-count
context, not a permanent architecture ban — OQ-8 supersedes it with a new `pyrs-ini` crate.
INI now ships `to_ini` / `pyq to-ini` on this branch under a layered contract: byte-level
round-trip stays explicitly unpromised, C1/C2 are asserted, A3 continuation lines are outside
the closed domain, and cross-library parity stays `n/a`. As with XML, the version number is
**decided after implementation** — this branch does not bump the crate.

**Committed and shipped**: v0.11.0 through v0.18.0. Each scope's table ends
[`docs/dev/quality-ledger.md`](docs/dev/quality-ledger.md), and the release entries are in
`CHANGELOG.md`.
