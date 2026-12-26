# pyrs-yaml

[![PyPI version](https://img.shields.io/pypi/v/pyrs-yaml)](https://pypi.org/project/pyrs-yaml/) [![Python versions](https://img.shields.io/pypi/pyversions/pyrs-yaml)](https://pypi.org/project/pyrs-yaml/) [![Downloads](https://img.shields.io/pypi/dm/pyrs-yaml)](https://pypi.org/project/pyrs-yaml/)
[![License](https://img.shields.io/github/license/Malone-Dev-X/pyrs-yaml)](LICENSE-MIT) [![CI](https://img.shields.io/github/actions/workflow/status/Malone-Dev-X/pyrs-yaml/ci.yml?branch=main)](https://github.com/Malone-Dev-X/pyrs-yaml/actions) [![GitHub release](https://img.shields.io/github/v/release/Malone-Dev-X/pyrs-yaml)](https://github.com/Malone-Dev-X/pyrs-yaml/releases)
[![Docs](https://img.shields.io/website?url=https%3A%2F%2FMalone-Dev-X.github.io%2Fpyrs-yaml%2F&label=docs&color=blue)](https://Malone-Dev-X.github.io/pyrs-yaml) [![GitHub stars](https://img.shields.io/github/stars/Malone-Dev-X/pyrs-yaml)](https://github.com/Malone-Dev-X/pyrs-yaml) [![CodSpeed](https://img.shields.io/endpoint?url=https://codspeed.io/badge.json)](https://app.codspeed.io/Malone-Dev-X/pyrs-yaml?utm_source=badge)
[![zread](https://img.shields.io/badge/Ask_Zread-_.svg?style=flat-square&color=00b0aa&labelColor=000000&logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB3aWR0aD0iMTYiIGhlaWdodD0iMTYiIHZpZXdCb3g9IjAgMCAxNiAxNiIgZmlsbD0ibm9uZSIgeG1sbnM9Imh0dHA6Ly93d3cudzMub3JnLzIwMDAvc3ZnIj4KPHBhdGggZD0iTTQuOTYxNTYgMS42MDAxSDIuMjQxNTZDMS44ODgxIDEuNjAwMSAxLjYwMTU2IDEuODg2NjQgMS42MDE1NiAyLjI0MDFWNC45NjAxQzEuNjAxNTYgNS4zMTM1NiAxLjg4ODEgNS42MDAxIDIuMjQxNTYgNS42MDAxSDQuOTYxNTZDNS4zMTUwMiA1LjYwMDEgNS42MDE1NiA1LjMxMzU2IDUuNjAxNTYgNC45NjAxVjIuMjQwMUM1LjYwMTU2IDEuODg2NjQgNS4zMTUwMiAxLjYwMDEgNC45NjE1NiAxLjYwMDFaIiBmaWxsPSIjZmZmIi8%2BCjxwYXRoIGQ9Ik00Ljk2MTU2IDEwLjM5OTlIMi4yNDE1NkMxLjg4ODEgMTAuMzk5OSAxLjYwMTU2IDEwLjY4NjQgMS42MDE1NiAxMS4wMzk5VjEzLjc1OTlDMS42MDE1NiAxNC4xMTM0IDEuODg4MSAxNC4zOTk5IDIuMjQxNTYgMTQuMzk5OUg0Ljk2MTU2QzUuMzE1MDIgMTQuMzk5OSA1LjYwMTU2IDE0LjExMzQgNS42MDE1NiAxMy43NTk5VjExLjAzOTlDNS42MDE1NiAxMC42ODY0IDUuMzE1MDIgMTAuMzk5OSA0Ljk2MTU2IDEwLjM5OTlaIiBmaWxsPSIjZmZmIi8%2BCjxwYXRoIGQ9Ik0xMy43NTg0IDEuNjAwMUgxMS4wMzg0QzEwLjY4NSAxLjYwMDEgMTAuMzk4NCAxLjg4NjY0IDEwLjM5ODQgMi4yNDAxVjQuOTYwMUMxMC4zOTg0IDUuMzEzNTYgMTAuNjg1IDUuNjAwMSAxMS4wMzg0IDUuNjAwMUgxMy43NTg0QzE0LjExMTkgNS42MDAxIDE0LjM5ODQgNS4zMTM1NiAxNC4zOTg0IDQuOTYwMVYyLjI0MDFDMTQuMzk4NCAxLjg4NjY0IDE0LjExMTkgMS42MDAxIDEzLjc1ODQgMS42MDAxWiIgZmlsbD0iI2ZmZiIvPgo8cGF0aCBkPSJNNCAxMkwxMiA0TDQgMTJaIiBmaWxsPSIjZmZmIi8%2BCjxwYXRoIGQ9Ik00IDEyTDEyIDQiIHN0cm9rZT0iI2ZmZiIgc3Ryb2tlLXdpZHRoPSIxLjUiIHN0cm9rZS1saW5lY2FwPSJyb3VuZCIvPgo8L3N2Zz4K&logoColor=ffffff)](https://zread.ai/Malone-Dev-X/pyrs-yaml)

**English** | [简体中文](README.zh-CN.md)

## Metrics

[![GitHub forks](https://img.shields.io/github/forks/Malone-Dev-X/pyrs-yaml)](https://github.com/Malone-Dev-X/pyrs-yaml) [![GitHub watchers](https://img.shields.io/github/watchers/Malone-Dev-X/pyrs-yaml)](https://github.com/Malone-Dev-X/pyrs-yaml) [![GitHub issues](https://img.shields.io/github/issues/Malone-Dev-X/pyrs-yaml)](https://github.com/Malone-Dev-X/pyrs-yaml)

A high-performance Python library for YAML, TOML, JSON, JSONC, JSON5, CSV/TSV, bidirectional INI and bidirectional XML with perfect round-trip support, built with Rust and PyO3.
<!-- formats: YAML, TOML, JSON, JSONC, JSON5, CSV/TSV, INI, XML -->

## Features

- **YAML 1.2 compliant** - Uses granit-parser for full YAML 1.2 support with native comment preservation
- **Eight formats, one document tree** - Native TOML, JSON, JSONC and JSON5 readers (`load_*`, `from_*`) and writers (`to_toml`, `doc.to_json` / `to_jsonc` / `to_json5`) share the YAML document tree, keeping comments and source spellings wherever the target dialect can carry them. CSV/TSV join as an exchange spoke (`from_csv` / `to_csv` / `load_csv`, source spellings preserved so a CSV → YAML → CSV cycle reproduces the bytes); INI (`load_ini` / `to_ini` / `pyq from-ini` / `pyq to-ini`) and XML (`from_xml` / `load_xml` / `to_xml` / `pyq from-xml` / `pyq to-xml`) are bidirectional exchange spokes over the same AST. YAML remains the only editable representation
- **Line-delimited JSON** - `load_json_lines(text)` returns a `JsonLines` iterator that resolves one document per line, so a `.jsonl` / NDJSON shard is read with only one record live at a time
- **Perfect Round-Trip** - Preserves comments, anchors, tags, chomping, scalar styles, and flow/block formatting
- **In-Place Editing** - Edit parsed documents via JSONPath-style paths (`doc.set("$.a.b", v)`) or the `Node` tree API, without losing formatting
- **High Performance** - Rust backend, 7× faster `safe_dump`/`from_dict` vs v0.10 (direct writer, no intermediate AST); fast-path `safe_load`/`safe_loads` skips anchor tracking when none present
- **Depth-limited parsing** - `max_depth` (default 1000) on `parse`, `parse_file`, `parse_all_docs`, `parse_stream`, `safe_load`, `safe_loads`, `read_markdown`, `read_markdown_str` to prevent deep nesting attacks
- **NumPy ndarray support** - `safe_dump()` / `safe_dumps()` / `from_dict()` / `dump_file()` serialize `numpy.ndarray` of any dimension (0-D through N-D) with zero-copy Rust dispatch
- **JSON Schema validation** - `YamlDocument.validate(schema)` validates parsed documents against JSON Schema; `YamlValidateError` for failures; the `jsonschema` evaluator is a separate install (see [Installation](#installation))
- **Async I/O** - `safe_dumps_async` / `safe_dump_async` / `safe_loads_async` / `safe_load_async` via `asyncio.run_in_executor`
- **Incremental re-parse** - `doc.source()` + `doc.reparse()` for re-parsing stored YAML in-place with different options (e.g. `schema="yaml1.1"`)
- **JSON serialization** - `doc.to_json()` exports documents to standard JSON
- **Duplicate keys** - `allow_duplicate_keys=True` opts into last-value-wins; `YamlDuplicateKeyError` otherwise; `duplicate_keys="as_is"|"error"|"last_wins"|"first_wins"` names the choice
- **Custom tag handlers** - `register_tag` with priority-based chaining, `YamlTagSkip`, `remove_tag`/`clear_tag_handlers`
- **Pydantic models** - `parse_as(Model, yaml)` validates parsed YAML against Pydantic v2 models
- **Custom AST** - Extensible AST for advanced YAML manipulation
- **PyYAML Compatible** - Drop-in replacement with `safe_load`/`safe_dump` API

## Installation

```bash
pip install pyrs-yaml
```

Or with uv:

```bash
uv pip install pyrs-yaml
```

JSON Schema validation is not covered by either install: `Document.validate()` delegates
to [`jsonschema`](https://pypi.org/project/jsonschema/), and neither the base package
(which depends on `typing-extensions` alone) nor its `cli`, `pydantic` and `settings`
extras bring it in. Without an evaluator the call raises
`ModuleNotFoundError: No module named 'jsonschema'`.

```bash
pip install jsonschema
```

### CLI

An optional command-line tool is available via the `cli` extra (Python 3.10+):

```bash
pip install "pyrs-yaml[cli]"
```

```bash
$ echo "a:    1 # keep me" | pyrs-yaml fmt -
a: 1  # keep me

$ pyrs-yaml get deploy.yaml '$..host' --format text
$ pyrs-yaml set config.yaml "$.port" 8080 --inplace
$ pyrs-yaml validate app.yaml --schema-file schema.yaml
$ pyrs-yaml to-json config.yaml
```

Commands: `fmt` / `get` / `set` / `delete` / `rename` / `sort-keys` / `move` / `frontmatter` / `validate` / `to-json` / `from-json` / `to-toml` / `from-toml` / `to-jsonc` / `from-jsonc` / `to-json5` / `from-json5` / `compliance`, with `-A/--all-docs` multi-document support on all edit/query commands — see the [CLI guide](https://Malone-Dev-X.github.io/pyrs-yaml/en/guides/cli/) for details.

### Native CLI (`pyq`)

The engines are also usable without Python, as the `pyq` binary — a jq/yq-style tool over the same crate matrix (`pyrs-yaml-core`, `pyrs-json`, `pyrs-toml`, `pyrs-csv`, `pyrs-ini`, `pyrs-xml`):

```bash
cargo install --path crates/pyrs-yaml-cli
```

```bash
$ pyq get '.server.host' deploy.yaml
db.internal

$ pyq diff base.yaml head.yaml          # semantic compare; exit 1 if different
$ pyq merge base.yaml head.yaml         # right-biased deep merge
```

Commands: `fmt` / `get` / `set` / `delete` / `rename` / `move` / `append` / `insert` / `sort-keys` / `frontmatter` / `validate` / `diff` / `merge` / `to-json` / `to-toml` / `to-csv` / `to-ini` / `to-xml` / `from-json` / `from-toml` / `from-ini` / `from-csv` / `from-xml` / `completion`. Format is detected from the file extension, and `--input jsonc|json5` reads the JSONC/JSON5 dialects. See the [pyq guide](https://Malone-Dev-X.github.io/pyrs-yaml/en/guides/pyq/) for details.

## Requirements

- **Supported Python versions** (installing wheels): Python 3.8+ (CPython). GIL builds use one `cp38-abi3` wheel covering 3.8–3.15; free-threaded `cp314t` wheels and the 3.15t-and-later `cp315-abi3.abi3t` wheel are published for Windows (x64/x86/arm64), macOS (x86_64/arm64) and Linux glibc (x86_64/arm64). musllinux and the remaining Linux architectures build from source.
- **Rust toolchain** (building from source only): Rust 1.96 or later (MSRV, edition 2024). This is above PyO3's own baseline (rustc 1.83+ for PyO3 0.29) and is chosen deliberately for std API headroom — it keeps current stable APIs (e.g. `assert_matches!`, stabilized in 1.96) available without waiting for a future MSRV bump. End users installing wheels never need Rust.

## Documentation

Full documentation (English, 简体中文, 日本語, 한국어) is available at [https://Malone-Dev-X.github.io/pyrs-yaml](https://Malone-Dev-X.github.io/pyrs-yaml). See [CONTRIBUTING.md](CONTRIBUTING.md) for development guidelines.

## Quick Start

```python
import pyrs_yaml

# Parse YAML
doc = pyrs_yaml.parse("key: value")
print(doc.to_yaml())  # key: value

# PyYAML compatible API
data = pyrs_yaml.safe_load("key: value")
print(data)  # {'key': 'value'}

# Round-trip preserves comments
original = "# Comment\nkey: value  # inline\n"
doc = pyrs_yaml.parse(original)
assert doc.to_yaml() == original  # True

# Edit in place without losing formatting
doc.set("$.key", "edited")  # key: edited  # inline
doc.set("$.new", 1)  # add a new key
print(doc.to_yaml())
```

### JSON Schema validation

```python
doc = pyrs_yaml.parse("name: Alice\nage: 30")
doc.validate({"type": "object", "properties": {"name": {"type": "string"}}})
# None — validation passed

# Invalid — raises YamlValidateError
doc.validate({"type": "object", "required": ["email"]})
# pyrs_yaml.YamlValidateError: "Email" is a required property
```

### Async serialization

```python
import asyncio
import pyrs_yaml


async def main():
    yaml = await pyrs_yaml.safe_dumps_async({"a": 1})
    data = await pyrs_yaml.safe_loads_async(yaml)
    print(data)  # {'a': 1}


asyncio.run(main())
```

### Incremental re-parse

```python
doc = pyrs_yaml.parse("x: on")
print(doc.get("x"))  # "on" (core schema: string)

doc.reparse(schema="yaml1.1")
print(doc.get("x"))  # True (yaml1.1 schema: bool)
```

### JSON export

```python
doc = pyrs_yaml.parse("a: 1\nb: hello")
json_str = doc.to_json()  # '{"a": 1, "b": "hello"}'
```

### NumPy ndarray support

```python
import numpy as np
import pyrs_yaml

# 1-D array
arr = np.array([1, 2, 3], dtype="int32")
yaml_str = pyrs_yaml.safe_dump(arr)
print(yaml_str)
# - 1
# - 2
# - 3

# 2-D matrix
matrix = np.array([[1, 2], [3, 4]], dtype="float64")
yaml_str = pyrs_yaml.safe_dump(matrix)
print(yaml_str)
# -
#   - 1.0
#   - 2.0
# -
#   - 3.0
#   - 4.0

# Round-trip
loaded = pyrs_yaml.safe_load(yaml_str)
assert loaded == [[1.0, 2.0], [3.0, 4.0]]
```

### Duplicate keys

Duplicate mapping keys raise `YamlDuplicateKeyError` by default:

```python
pyrs_yaml.parse("key: first\nkey: second")
# pyrs_yaml.YamlDuplicateKeyError: duplicate key: key
```

Pass `allow_duplicate_keys=True` to keep the **last value** instead:

```python
doc = pyrs_yaml.parse("key: first\nkey: second", allow_duplicate_keys=True)
doc.get("key")  # "second"
```

The flag is available on `parse`, `safe_load`, `safe_loads`, `parse_file`, `parse_all_docs`, and `YAML(allow_duplicate_keys=True)`. In round-trip mode, serializing a document with allowed duplicate keys emits the last occurrence. `duplicate_keys` is the named spelling of the same decision - `as_is` (the default, which answers per identity class), `error`, `last_wins` (what `allow_duplicate_keys=True` means) and `first_wins` - and passing both spellings at once is refused ("pass one"), as is a value that names none of the four. Every CLI command that reads YAML takes the same choice as `--duplicate-keys`.

Two keys that differ only by a tag or an anchor the reader keeps are distinct in the AST, so deleting one can leave the other answering the deleted name. `doc.delete(path, on_duplicate=...)` decides that: `one` (the default) deletes the pair the path resolves to, `all` deletes every pair the key could answer with, and `error` refuses while more than one remains. The CLI `delete` takes the same three values as `--on-duplicate`.

### Serialization options

`to_yaml_with_options()` controls indentation and line wrapping:

```python
yaml_str = doc.to_yaml_with_options(
    indent_size=2,  # legacy base indent (used when the per-type options are omitted)
    width=80,  # line-wrap width; 0 disables wrapping
    indent_mapping=4,  # indent per block-mapping level
    indent_sequence=2,  # indent per block-sequence level
    indent_offset=0,  # base offset applied to the whole document
    note_placement="note_first",  # or "header_first"
)
```

`indent_mapping` / `indent_sequence` / `indent_offset` default to `indent_size` / 0 when omitted, so `indent_size=4` still indents everything by 4.

`note_placement` decides where a note line goes when it cannot ride its own line and an `&a` / `!tag`
header line sits directly above it: `note_first` (the default) writes it above that header, which is where
reading the text back files it, so the first emission already settles; `header_first` keeps the header line
on top and is not a fixed point for that shape. Any other value raises `YamlSerializeError`.

### Tag handlers

Register a handler for a custom YAML tag to transform scalar values:

```python
import pyrs_yaml


# Decorator form
@pyrs_yaml.register_tag("!custom")
def custom_handler(node):
    return f"custom:{node}"


# Imperative form
pyrs_yaml.register_tag("!custom", lambda node: node.upper())

doc = pyrs_yaml.parse("name: !custom value")
doc.get("name")  # "custom:value"
```

- Multiple handlers per tag run in ascending `priority` order; raising `YamlTagSkip` passes control to the next handler.
- A handler must return a string — anything else raises `YamlTagError`.
- `remove_tag("!custom")` and `clear_tag_handlers()` unregister handlers.

### Pydantic models

Parse YAML directly into a Pydantic v2 model:

```python
from pydantic import BaseModel
import pyrs_yaml


class Config(BaseModel):
    name: str
    age: int


cfg = pyrs_yaml.parse_as(Config, "name: Alice\nage: 30")
cfg.name  # "Alice"
```

`parse_as` raises `TypeError` for non-`BaseModel` targets and propagates Pydantic's `ValidationError` when the YAML does not match the model.

## Features Supported

| Feature | Support |
|---------|---------|
| YAML 1.2 | Full |
| Comments (standalone + inline) | Preserved |
| Anchors (`&`) and aliases (`*`) | Preserved |
| Tags (`!!str`, `!!int`, etc.) | Preserved |
| Chomping (`\|-`, `\|+`, `>-`, `>+`) | Preserved |
| Complex keys (sequence/mapping as key) | Supported |
| Escape sequences (`\n`, `\t`, `\uXXXX`) | Supported |
| Flow collections (`{}`, `[]`) | Preserved |
| Block scalars (`\|`, `>`) | Preserved |
| Merge keys (`<<: *alias`) | Resolved (opt-out via `resolve_merges=False`) |
| **TOML / JSON / JSONC / JSON5** | **Full (load, write, round-trip; comments kept wherever the dialect carries them)** |
| **CSV / TSV** | **Read and write via the same AST (`from_csv` / `to_csv` / `load_csv`); source spellings travel, so a cycle reproduces the bytes; ragged rows and duplicate columns are refused** |
| **INI** | **Bidirectional (`load_ini` / `to_ini`, `pyq from-ini` / `pyq to-ini`); tree-level round trip, not byte-exact; unwritable shapes refused with `E-INI-001`..`E-INI-004`; `[DEFAULT]` and A3 continuation lines normalised** |
| **XML** | **Bidirectional (`from_xml` / `load_xml` / `to_xml`, `pyq from-xml` / `to-xml`); DTD and entity declarations refused; tree-level round trip, not byte-exact** |
| **Event streams** | **All five formats (YAML / TOML / JSON / JSONC / JSON5) via `parse_stream(format=...)`** |
| **NumPy ndarray** | **Full (0-D through N-D)** |
| **JSON Schema validation** | **Full** |
| **Async I/O** | **Full** |
| **Incremental re-parse** | **Full** |
| **JSON export** | **Full** |
| **Duplicate keys** | **Four named policies via `duplicate_keys`: `as_is` / `error` / `last_wins` / `first_wins` (`as_is`, the default, answers per identity class and raises `YamlDuplicateKeyError` on a plain collision)** |
| **Delete a duplicated key** | **`doc.delete(path, on_duplicate="one" \| "all" \| "error")`** |
| **Custom tag handlers** | **Priority-chained `register_tag`** |
| **Pydantic models** | **`parse_as()` validation** |

## API Reference

### Core Functions

```python
# Parse YAML string (accepts str or bytes)
doc = pyrs_yaml.parse(yaml_str)
doc = pyrs_yaml.parse(yaml_bytes)

# Parse with options (max_depth, schema, allow_duplicate_keys, duplicate_keys)
doc = pyrs_yaml.parse(yaml_str, resolve_merges=False, max_depth=500, schema="yaml1.1")
doc = pyrs_yaml.parse("key: first\nkey: second", duplicate_keys="first_wins")

# Parse YAML file
doc = pyrs_yaml.parse_file("config.yaml")

# Parse multiple YAML documents
docs = pyrs_yaml.parse_all_docs(yaml_str)


# Stream parsing (on_event callback)
def handler(event):
    print(event)
    return True  # return False to stop


iter = pyrs_yaml.parse_stream(yaml_str, on_event=handler, max_depth=1000)

# The same event vocabulary covers the other four formats
iter = pyrs_yaml.parse_stream(toml_text, on_event=handler, format="toml")

# Convert to YAML string (with options)
yaml_str = doc.to_yaml()
yaml_str = doc.to_yaml_with_options(indent_size=4, explicit_start=True, sort_keys=True)

# Get value by key (with default)
value = doc.get("key")
value = doc.get("missing_key", "default")

# Get root type
doc.root_type()  # "mapping", "sequence", "scalar", "null"

# Check containment and length
"key" in doc
len(doc)

# Iterate
for key in doc:
    print(key, doc[key])

# Dump to YAML from dict
yaml_str = pyrs_yaml.from_dict(data)

# i18n language management
pyrs_yaml.set_language("zh-CN")
pyrs_yaml.get_language()  # "zh-CN"
pyrs_yaml.list_languages()  # ["en", "zh-CN"]
pyrs_yaml.detect_language()  # auto-detect from environment
pyrs_yaml.negotiate_language(["zh-CN", "en"], "en")  # "zh-CN"
```

### PyYAML Compatible API

```python
# Load YAML to dict (supports schema and max_depth)
data = pyrs_yaml.safe_load(yaml_str)
data = pyrs_yaml.safe_load(yaml_str, schema="yaml1.1", max_depth=500)

# Load multiple documents
docs = pyrs_yaml.safe_loads(yaml_str)
docs = pyrs_yaml.safe_loads(yaml_str, allow_duplicate_keys=True)

# Dump dict to YAML
yaml_str = pyrs_yaml.safe_dump(data)

# Convert dict to YAML
yaml_str = pyrs_yaml.from_dict(data)

# Convert JSON to YAML
yaml_str = pyrs_yaml.from_json(json_str)

# Convert the other dialects to YAML
yaml_str = pyrs_yaml.from_toml(toml_str)
yaml_str = pyrs_yaml.from_jsonc(jsonc_str)
yaml_str = pyrs_yaml.from_json5(json5_str)

# Parse another dialect into Python values
data = pyrs_yaml.load_toml(toml_str)
records = pyrs_yaml.load_json_lines(jsonl_str)  # JsonLines iterator, one document per line

# Export a document to another dialect
json_str = doc.to_json()
jsonc_str = doc.to_jsonc()
json5_str = doc.to_json5()
toml_str = pyrs_yaml.to_toml(doc.to_yaml())

# Dump to file
pyrs_yaml.dump_file(data, "output.yaml")

# Extract YAML frontmatter from markdown
frontmatter, content = pyrs_yaml.read_markdown("post.md")
frontmatter, content = pyrs_yaml.read_markdown_str(markdown_text)
frontmatter, content = pyrs_yaml.read_markdown_str(markdown_text, max_depth=200)
```

## Performance

divan benchmarks in `crates/pyrs-yaml-core/benches/yaml_bench.rs` (Rust) + `pytest-codspeed` in `tests/test_benchmark_crosslib.py` (Python). See [benchmarks docs](docs/en/performance/benchmarks.md) for the cross-library comparison: YAML against PyYAML and ruamel.yaml, and JSON, TOML and JSON5 against `json`/`orjson`, `tomllib` and `pyjson5`.

**v0.18 highlights:**

- **TOML reader: one allocation per scalar, not two** — `from_toml_medium` 148 → 97 allocations and 16,362 → 15,612 bytes; the IR carries `Arc<str>` from the scanner onward
- **JSON reader: unescaped strings borrow the source** — `from_json_medium` 74 → 48 allocations and 9,675 → 9,444 bytes; a quoted body is decoded only when an escape forces it
- **Allocation ceilings on the hot paths** — `crates/pyrs-yaml-core/tests/alloc_gate.rs` pins six scenarios so a temporary per key cannot grow the working set unnoticed
- **Instruction floors** — measured on the pinned `rustc 1.97.1` against the committed baseline: `from_toml_medium` −9.80%, `from_json_medium` −13.37%, `from_jsonc_medium` −11.28%, `from_json5_medium` −9.61%

## Development

```bash
# Install dependencies
uv sync

# Build Python extension
uv run maturin develop --release

# Run tests (Rust: cargo nextest; Python: uv run pytest)
cargo nextest run --all
uv run pytest tests/ -v --ignore=tests/benchmark_compare.py

# Lint and format (Rust + Python)
cargo clippy -- -D warnings
cargo fmt
uv run ruff check .
uv run ruff format .

# Run benchmarks (Rust)
cargo bench

# Run benchmarks (Python)
uv run pytest tests/test_benchmark_crosslib.py tests/test_benchmark_api.py --codspeed

# Performance sanity checks
uv run pytest tests/test_performance.py -v

# Git hooks
prek install --prepare-hooks
prek run --all-files
```

## License

Licensed under either of:

- [MIT License](LICENSE-MIT)
- [Apache License, Version 2.0](LICENSE-APACHE)

at your option.
