---
title: Architecture
description: The twelve-crate workspace, four dependency layers and six format engines around one YAML hub, with the gates that keep the description true.
tags:
  - docs
status: new
---

<!-- workspace-crates: pyrs-ast, pyrs-event, pyrs-schema, pyrs-csv, pyrs-ini, pyrs-xml, pyrs-json, pyrs-toml, pyrs-yaml-core, pyrs-yaml, pyrs-yaml-cli, pyrs-direct-gate -->

## Architecture

pyrs-yaml is a pure-Rust engine matrix with PyO3 bindings and a `pyq` CLI. YAML is the only
editable hub; every other format is an exchange spoke whose text is projected into the hub and
back. The workspace holds twelve crates in four layers, and every dependency points downward.

### The four layers

- **L0 — vocabulary.** `pyrs-ast` owns the node model and the shared errors; `pyrs-schema` owns
  scalar rules with no dependency on any engine.
- **L1 — events.** `pyrs-event` names the event vocabulary that producers emit and builders read.
- **L2 — engines.** `pyrs-yaml-core` is the YAML hub; `pyrs-json`, `pyrs-toml`, `pyrs-csv`,
  `pyrs-ini` and `pyrs-xml` are the exchange spokes.
- **L3 — edge.** `pyrs-yaml` is the Python binding and `pyrs-yaml-cli` is the `pyq` command.

Only the direction matters here: a layer may use the one below it, never the reverse, so the graph
is acyclic. The individual edges are derived from the manifests by
`scripts/check_rust_python_decoupling.py`; this picture is the reader's projection, not the gate's
input.

```mermaid title="Four layers, one direction"
graph TB
    L3["L3 · edge — pyrs-yaml, pyrs-yaml-cli"]
    L2["L2 · engines — pyrs-yaml-core, pyrs-json, pyrs-toml, pyrs-csv, pyrs-ini, pyrs-xml"]
    L1["L1 · events — pyrs-event"]
    L0["L0 · vocabulary — pyrs-ast, pyrs-schema, pyrs-direct-gate"]
    L3 --> L2
    L2 --> L1
    L1 --> L0
```

## Workspace structure

The twelve members declared by the root `Cargo.toml`, grouped by layer:

| Crate | Layer | Responsibility |
|:--|:--|:--|
| `pyrs-ast` | L0 | `CustomNode`, `NodeMap` and shared errors; the AST is defined here |
| `pyrs-schema` | L0 | scalar resolution rules with no dependency on an engine |
| `pyrs-direct-gate` | L0 | YAML direct-load eligibility filters, isolated from the engine |
| `pyrs-event` | L1 | event vocabulary, reusing AST scalar styles and tags |
| `pyrs-yaml-core` | L2 | YAML hub: parser, round-trip serializer, comment-preserving editing, splice |
| `pyrs-json` | L2 | JSON, JSONC and JSON5, with tree-free event producers |
| `pyrs-toml` | L2 | TOML, with a tree-free event producer |
| `pyrs-csv` | L2 | native CSV and TSV |
| `pyrs-ini` | L2 | INI reader and writer |
| `pyrs-xml` | L2 | bidirectional XML |
| `pyrs-yaml` | L3 | PyO3 binding, built as both `cdylib` and `lib` |
| `pyrs-yaml-cli` | L3 | the `pyq` command, linked against the engines |

The `workspace-crates:` marker above is the machine-checked declaration. The architecture freshness
gate compares that set with the manifest and requires every name to appear in this page's body. The
table and the diagrams are a reader's projection of the same set: editing one without the other is
exactly the drift the gate refuses.

## Shared vocabulary

The AST is defined in `pyrs-ast`, nowhere else. `CustomNode`, `NodeMap` and the shared error types
live in that crate; the YAML core does not own a second AST. At `crates/pyrs-yaml-core/src/lib.rs:37`
it only re-exports them with `pub use pyrs_ast::{ast, error};`. A change to the node model therefore
starts in `pyrs-ast`.

`pyrs-schema` holds scalar resolution rules without pulling in a parser or an engine, so a resolver
can be reused on its own. `pyrs-event` names the event vocabulary and reuses the AST's `ScalarStyle`
and `Tag`, which is what lets an event producer and a node builder agree on what a scalar means.

## Six engines, one hub

| Engine | Crate | Format | Role |
|:--|:--|:--|:--|
| YAML | `pyrs-yaml-core` | YAML | the editable hub; full round-trip and editing |
| JSON | `pyrs-json` | JSON, JSONC, JSON5 | exchange spoke with tree-free event producers |
| TOML | `pyrs-toml` | TOML | exchange spoke with a tree-free event producer |
| CSV | `pyrs-csv` | CSV, TSV | native exchange spoke |
| INI | `pyrs-ini` | INI | bidirectional exchange spoke |
| XML | `pyrs-xml` | XML | bidirectional exchange spoke |

The hub owns the parser, a round-trip serializer, comment-preserving editing primitives and
splice-based text assembly. A memory-mapped read path is available as an opt-in feature, not a
default. Internationalised messages and the runtime schema path are `std`-only. CSV and TSV are
native to their engine, INI and XML are bidirectional exchange spokes over the shared AST, and the
JSON and TOML engines also expose producers that emit events without building a tree.

```mermaid title="One editable hub, five exchange spokes"
graph LR
    JSON["pyrs-json<br/>JSON / JSONC / JSON5"] --> HUB["pyrs-yaml-core<br/>YAML hub"]
    TOML["pyrs-toml<br/>TOML"] --> HUB
    CSV["pyrs-csv<br/>CSV / TSV"] --> HUB
    INI["pyrs-ini<br/>INI, bidirectional"] --> HUB
    XML["pyrs-xml<br/>XML, bidirectional"] --> HUB
    HUB --> BIND["pyrs-yaml<br/>Python API"]
    HUB --> CLI["pyrs-yaml-cli<br/>pyq"]
```

Values always round-trip across the hub. Only certain TOML-only stylistic forms are not
reproducible; the details and the pinned test names are in `docs/dev/boundaries.md`, not here.

## Dependency direction

The invariant is L3 → L2 → L1 → L0, with no cycle back. Rust/Python decoupling is measured rather
than asserted: `scripts/check_rust_python_decoupling.py` derives the Python-runtime crates from the
manifests, and the hook set plus CI enforce the result. The `no_std` membership is derived the same
way — a crate joins by declaring `#![no_std]` in its own crate root — and is checked by
`tests/test_no_std_gate.py` together with `AGENTS.md`. This page deliberately does not hand-copy the
`no_std` crate list: a second list is a second thing that can go stale.

## From text to objects and back

The round-trip route keeps the document graph. Parsing writes `pyrs-ast::CustomNode` values, events
are named by `pyrs-event`, and scalar types are decided by `pyrs-schema`:

```mermaid title="Parse flow"
graph TD
    A["YAML text"] --> B["scan comments and anchors from raw text"]
    B --> C["granit-parser → events"]
    C --> D["pyrs-event event vocabulary"]
    D --> E["build pyrs-ast::CustomNode"]
    E --> F["pyrs-schema resolves scalar types"]
    F --> G["optional merge resolution"]
    G --> H["round-trip document"]
```

Serialization walks the same node model:

```mermaid title="Serialize flow"
graph TD
    A["pyrs-ast::CustomNode"] --> B["write anchor and tag"]
    B --> C["write key and value"]
    C --> D["write inline comment"]
    D --> E["recurse over children"]
    E --> F["YAML text"]
```

The Python-object routes are different. `safe_load` expands each alias into an ordinary Python
object and `safe_dump` walks a Python object graph instead of a `CustomNode`, so neither carries
anchors, aliases or comment slots. The round-trip route (`parse(...).to_yaml()`) keeps them. Both
behaviours are characterised in `docs/dev/boundaries.md`, which is the place to read before
changing either.

## Python binding and CLI

`pyrs-yaml` is the binding crate: a `cdylib` for the wheel and a `lib` target for other Rust
consumers, PyO3 types with `INPUT_TYPE`/`OUTPUT_TYPE` and double-quoted signature types. Expensive
pure-Rust work — parse, edit, AST serialize — runs inside `py.detach`; work dominated by walking
Python objects stays inline. The `numpy` Cargo feature gates the ndarray *route*, not a dependency.
The crate holds no Rust test tier and declares `[lib] test = false`.

`pyrs-yaml-cli` is `pyq`. It depends on the engines directly and not on the binding, so a CLI edit
never forces a Python extension rebuild.

## Performance and boundaries

The complexity claims are properties of the algorithms, not measurements:

| Operation | Complexity | Note |
|:--|:--|:--|
| Parse | O(n) | one pass over YAML events |
| Serialize | O(n) | one pass over the node tree |
| Round-trip | O(n) | parse plus serialize |
| Merge resolution | O(n × m) | n documents, m merges per document |
| Comment extraction | O(n) | one pass over raw text |

Every number is a measurement with a command behind it, so none is repeated here. The dependency
closure counts and the incremental compile probe are in `docs/dev/boundaries.md` under "What the
split actually buys, counted"; the test-tier comparison is in the same file under "The Rust test
tier against the Python runtime". Re-measure with that section's `cargo tree` and warm `cargo check`
commands rather than quoting an old reading. Instruction-count floors live in `docs/dev/perf.md`
and `.ci/ir-baseline.json`, enforced by `python scripts/ir_gate.py` on the pinned toolchain.

| Claim | Truth source | Command |
|:--|:--|:--|
| dependency closure per crate | `docs/dev/boundaries.md`, "What the split actually buys, counted" | `cargo tree -p <crate> -e normal --prefix none` |
| incremental re-check cost | the same section | warm `cargo check --workspace`, add one comment line, count `Checking` units |
| Rust tests against the Python runtime | `docs/dev/boundaries.md`, "The Rust test tier against the Python runtime" | `cargo test --workspace --no-run`, then read PE import tables |
| instruction floors | `docs/dev/perf.md` and `.ci/ir-baseline.json` | `python scripts/ir_gate.py` on the pinned toolchain |

## Where these claims are anchored

| Claim | Truth source | Gate |
|:--|:--|:--|
| the twelve workspace crates | root `Cargo.toml` | `scripts/check_architecture_freshness.py` |
| `no_std` membership | crate roots declaring `#![no_std]` | `tests/test_no_std_gate.py` and `AGENTS.md` |
| format families | `FORMAT_ROWS` in `scripts/quality_matrix.py` | `scripts/check_doc_freshness.py` |
| Rust/Python decoupling | each crate's `Cargo.toml` | `scripts/check_rust_python_decoupling.py` |
| engine boundaries | characterization tests | `docs/dev/boundaries.md` and pytest |
| Ir instruction floor | `.ci/ir-baseline.json` | `scripts/ir_gate.py` |
