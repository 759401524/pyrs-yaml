---
title: Serialization
description: Convert Python objects and YamlDocument instances to YAML strings, including options and round-trip preservation.
tags:
  - docs
status: new
---

## Serialization

Convert Python objects and `YamlDocument` instances to YAML strings.

### Basic Serialization

#### YamlDocument.to_yaml()

```python title="to_yaml()"
doc = pyrs_yaml.parse("key: value")
yaml_str = doc.to_yaml()  # (1)!
print(yaml_str)  # key: value\n
```

1. `to_yaml()` serializes back with all comments, anchors, and formatting preserved.

#### YamlDocument.to_yaml_with_options()

```python title="to_yaml_with_options()"
doc = pyrs_yaml.parse("key: value")

# Custom indentation and document markers
yaml_str = doc.to_yaml_with_options(
    indent_size=4,  # 4 spaces per indent level
    explicit_start=True,  # Add "---" at start
    explicit_end=True,  # Add "..." at end
    sort_keys=True,  # Sort keys alphabetically
)
```

When a note cannot ride its own line and an `&a` / `!tag` header line sits directly above it,
`note_placement` decides the position:

```python title="note_placement"
yaml_str = doc.to_yaml_with_options(note_placement="note_first")  # default: above the header
yaml_str = doc.to_yaml_with_options(note_placement="header_first")  # inside the header's gap
```

`note_first` is the default because it is the position a re-read already gives, so the first emission
is the fixed point. `header_first` is the placement the writer picked before the flag existed and it is
not a fixed point for that shape - reading it back lifts the note. Any other value is refused with
`YamlSerializeError`, never quietly treated as the default.

#### PyYAML-Compatible Serialization

```python title="PyYAML-compatible serialization"
# Dict to YAML string
yaml_str = pyrs_yaml.safe_dump({"database": {"host": "localhost", "port": 5432}})

# Also available as safe_dumps (alias)
yaml_str = pyrs_yaml.safe_dumps({"key": "value"})
```

#### Shared Containers: `share_aliases`

```python title="Preserving shared-object identity"
shared = {"host": "localhost", "port": 5432}
config = {"primary": shared, "fallback": shared}

# Default: the shared subtree is spelled twice (the historical bytes).
text = pyrs_yaml.safe_dump(config)

# Opt-in: the first sighting carries &id001, later sightings are *id001 —
# the shape PyYAML and ruamel emit for the same graph.
text = pyrs_yaml.safe_dump(config, share_aliases=True)
# primary: &id001
#   host: localhost
#   port: 5432
# fallback: *id001
```

`share_aliases` defaults to `False`, which keeps the output byte-for-byte what `safe_dump`
has always produced at no extra cost: a document with no shared containers never runs the
identity scan at all. Scalars never carry anchors in either mode — Python interns small
ints and short strings, so their identity is not the user's sharing.

Both modes refuse a cycle (a container reachable from itself) with `YamlMaxDepthError`, at
different points: the default mode walks to the depth guard; the opt-in mode refuses at the
exact re-entry point, because an emitted recursive alias would read back as a `None`
placeholder. The load side is unchanged in both modes — every expansion is a fresh object,
equal but not identical — so dump-side fidelity creates no load-side obligation. Turn the
flag on when the object graph genuinely shares containers and you want the reader of the
emitted document to see that shape; leave it off when byte stability with earlier releases
matters more.

### Convert Python Objects to YAML

#### from_dict()

```python title="from_dict()"
yaml_str = pyrs_yaml.from_dict({"name": "Alice", "age": 30, "tags": ["admin", "user"]})
```

#### from_json()

```python title="from_json()"
yaml_str = pyrs_yaml.from_json('{"key": "value"}')
```

#### dump_file()

```python title="dump_file()"
# Write Python object directly to YAML file
pyrs_yaml.dump_file({"config": {"debug": True, "log_level": "info"}}, "output.yaml")
```

### Output Formats

pyrs-yaml can serialize to different destinations:

=== "string"

    ```python title="YAML string"
    yaml_str = pyrs_yaml.safe_dump({"key": "value"})
    ```

=== "file"

    ```python title="YAML file"
    pyrs_yaml.dump_file({"key": "value"}, "output.yaml")
    ```

=== "document"

    ```python title="YamlDocument"
    doc = pyrs_yaml.parse("key: value")
    yaml_str = doc.to_yaml()
    ```

### Supported Input Types

| Python Type | YAML Output |
|-------------|-------------|
| :material-language-python: `dict` | YAML mapping |
| :material-format-list-numbered: `list` | YAML sequence |
| :material-format-text: `str` | Plain or quoted scalar |
| :material-numeric: `int` | Plain integer |
| :material-decimal: `float` | Plain float |
| :material-toggle-switch: `bool` | `true` / `false` |
| :material-null: `None` | `null` |

### Round-Trip Preservation

```python title="Round-trip preservation"
# The key advantage: formatting is preserved
original = """
# Server config
server:
  host: 0.0.0.0
  port: 8080  # main port

database: &db
  host: localhost

api:
  <<: *db
"""

# parse() resolves merges by default; keep the merge key verbatim here
doc = pyrs_yaml.parse(original, resolve_merges=False)
output = doc.to_yaml()

# Comments, anchors, and merge keys preserved
assert "# Server config" in output
assert "&db" in output
assert "<<: *db" in output
```

---

### See Also

- [Parsing YAML](parsing.md) — Parse strings, files, and multiple documents
- [Round-Trip Preservation](round-trip.md) — How comments and anchors survive serialization
- [PyYAML Compatibility](pyyaml-compat.md) — Drop-in replacement API
