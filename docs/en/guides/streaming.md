---
title: Streaming Parse
description: Parse and write YAML streams lazily with constant memory, suitable for large files and multi-document streams.
tags:
  - docs
status: new
---

## Streaming Parse

!!! note "Streaming vs full parse"
    Streaming parse uses lazy event iteration with O(anchors + 64KB chunk)
    memory, independent of input size. Use it for large files where loading
    the entire document into memory is impractical.

`YAML.load_stream(file_obj)` and `YAML.load_stream_file(path)` iterate YAML
events lazily — memory usage is O(anchors + 64KB chunk), independent of input
size. Suitable for 100MB+ files.

```python title="Load a stream"
from pyrs_yaml import YAML

for event in YAML().load_stream_file("huge.yaml"):
    print(event["type"], event["value"])
```

### How It Works

```mermaid title="Streaming parse architecture"
graph LR
    A["YAML file / string"] --> B["Lazy event iterator<br/>O(anchors + 64KB chunk)"]
    B --> C["Event dicts<br/>type, value, style, anchor, tag, line, column, offset, end, flow"]
    C --> D["Consumer<br/>streaming processing"]
```

### Differences from parse_stream

| Behavior | load_stream | parse_stream |
| --- | --- | --- |
| Memory | O(anchors + chunk) | O(input) |
| Comments | :material-close: Not emitted | :material-check: Emitted |
| Anchor names | `anchor_{id}` | Original names |
| Errors | No source snippet | Source snippet |
| Empty input | `[stream_start, stream_end]` | `[]` |
| Tag handlers | Not applied | Applied (YAML.parse) |
| Formats | YAML only | `yaml`, `json`, `jsonc`, `json5`, `toml` |

### Other formats

`parse_stream` takes a keyword-only `format` and hands the same event dicts out for a JSON, JSONC,
JSON5 or TOML document — the producers are the tree-free ones, so the accept-or-refuse verdict is the
verdict `load_json` and `load_toml` give:

```python title="One vocabulary, per format"
from pyrs_yaml import parse_stream

for event in parse_stream('{"a": [1, 2]}', format="json"):
    print(event["type"], event["value"], event["style"])
```

Fields a format has nothing to say about stay `None`: `anchor` and `alias` are YAML's own, and a TOML
literal `'…'` reads the same as a basic `"…"` because which quote was typed is not kept. A JSON or
TOML stream carries exactly one document.

### Resource management

Call `close()` when you stop early — it is the only guaranteed release point
(PyPy's delayed GC does not guarantee `Drop` timing). `close()` is idempotent
and does **not** close the file object you passed in.

### Streaming Write

`YAML().dump_stream(file_obj, iterable, ...)` and `YAML().dump_file(path, iterable, ...)`
serialize documents one at a time using constant memory (O(single-doc + 64KB chunk)),
independent of the total number of documents.

```python title="Dump a stream"
from pyrs_yaml import YAML

buf = io.StringIO()
YAML().dump_stream(buf, [{"a": 1}, {"b": 2}])
# buf.getvalue() == "a: 1\n---\nb: 2\n"
```

#### Separator rules

- No `---` before the first document; every subsequent document gets a leading `---`.
- `explicit_start=True` adds `---` before the first document.
- `explicit_end=True` adds `...` after the last document.
- An empty iterable writes zero bytes.

#### Error semantics

A mid-stream failure (iterator exception, serialization error, write failure) leaves
already-written output in the target — there is no rollback for partial output.

#### Differences from `safe_dump`

| Aspect | dump_stream / dump_file | safe_dump |
|--------|------------------------|-----------|
| Output | Multi-document stream | Single document |
| Memory | O(single-doc + 64KB) | O(input) |
| Item type | `YamlDocument` (preserves comments/anchors) or plain Python objects | Single Python object |

#### Sort keys

Pass `sort_keys=True` to emit mapping keys in sorted order, matching
`safe_dump`'s `sort_keys` behavior.

### StreamIterator

The `StreamIterator` class is yielded by `parse_stream()` and `YAML().load_stream()` / `YAML().load_stream_file()`. It implements the iterator protocol and yields event dicts one at a time.

```python title="Iterate events"
from pyrs_yaml import parse_stream

iterator = parse_stream("key: value\n---\na: 1")
for event in iterator:
    print(event["type"], event["value"])
```

#### Iterator Protocol

`StreamIterator` implements `__iter__` (returns `self`) and `__next__`:

```python title="Iterator protocol"
def __iter__() -> StreamIterator: ...
def __next__() -> dict | None: ...
```

When the stream is exhausted, `__next__()` returns `None` (it does **not** raise `StopIteration`).

#### Event Dict Keys

Each event dict contains the following keys:

| Key | Type | Description |
| --- | --- | --- |
| `type` | `str` | Event type (see below) |
| `value` | `str` or `None` | Scalar value, alias name, or comment text |
| `style` | `str` or `None` | Scalar quote style: `"plain"`, `"single_quoted"`, `"double_quoted"`, `"literal"`, `"folded"`; for comments: `"standalone"` or `"inline"` |
| `anchor` | `str` or `None` | Anchor name (`&name`) |
| `tag` | `str` or `None` | Tag string (`!!str`, `!custom`) |
| `line` | `int` | Line number (0-indexed) |
| `column` | `int` | Column number (0-indexed) |
| `offset` | `int` | Byte offset of the event's own token, counted from the start of the source |
| `end` | `int` | One past the last byte of that token |
| `flow` | `bool` | Whether a container opened with flow notation (`{...}` / `[...]`); false on every other event |

`offset`/`end` name the token, not the subtree: a quoted scalar's range covers the quotes the
source typed, a comment's range covers its delimiters, and a flow container's range is its
delimiter byte. Where the producer records only a position — every TOML event, YAML's block
containers and stream markers — `end` equals `offset`; a document marker covers `---` or `...`
when the source wrote one, and is empty otherwise. Both are character boundaries,
never reversed, and within the source's byte length, so `source.encode()[event["offset"]:event["end"]]`
always decodes.

#### Event Types

| `type` | When Emitted |
| --- | --- |
| `stream_start` | Start of a YAML stream |
| `stream_end` | End of the stream |
| `document_start` | Start of a document |
| `document_end` | End of a document |
| `mapping_start` | Start of a mapping |
| `mapping_end` | End of a mapping |
| `sequence_start` | Start of a sequence |
| `sequence_end` | End of a sequence |
| `scalar` | A scalar value |
| `alias` | An alias reference (`*name`) |
| `comment` | A YAML comment |

#### Differences from `load_stream`

`parse_stream()` returns a `StreamIterator` that emits comments and preserves original anchor names. `YAML().load_stream()` / `YAML().load_stream_file()` return a `YamlStream` with different defaults (see the comparison table above).

---

### See Also

- [Parsing YAML](parsing.md) — Standard document parsing
- [Streaming API Reference](../api/yaml-instance.md) — YAML instance stream methods
