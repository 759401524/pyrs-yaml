"""
A Python module implemented in Rust.

pyrs-yaml: high-performance YAML, TOML, JSON, JSONC and JSON5 parsing with
perfect round-trip support.
"""

from _typeshed import Incomplete
from typing import Any, Callable, Iterator, final
from .merged_view import MergedView
from .node import Node

@final
class JsonLines:
    """
    Iterator over the values of a line-delimited JSON stream, one document per line.
    """
    def __iter__(self, /) -> JsonLines:
        """
        Return self (iterator protocol).
        """
    def __next__(self, /) -> Any:
        """
        Yield the next line's value; `None` once the stream is exhausted.

        A line the stream refuses raises with its position in the whole input, and the cursor does
        not move: asking again reports the same record rather than the one after it, because a
        record this format defines is not one to lose silently.
        """

@final
class StreamIterator:
    """
    YAML event stream iterator, yielding parsed events one by one.
    """
    def __iter__(self, /) -> StreamIterator:
        """
        Return self (iterator protocol).
        """
    def __next__(self, /) -> dict[Any, Any] |None:
        """
        Yield the next event dict; return `None` when the stream ends.
        """

@final
class YAML:
    """
    Configured YAML parser instance (rt / safe / full).
    """
    def __new__(cls, /, typ: "str" = "rt", schema: "str | None" = None, max_depth: "int" = 1000, allow_duplicate_keys: "bool | None" = None, honor_version_directive: "bool" = False, duplicate_keys: "str | None" = None) -> YAML:
        """
        Create a YAML instance; `typ` can be `rt`/`safe`/`full`.
        """
    def dump_file(self, /, path: "str", iterable: "Any", explicit_start: "bool" = False, explicit_end: "bool" = False, sort_keys: "bool" = False) -> "None":
        """
        Streaming writer: serialize documents to `path` (Rust File, no GIL blocking).
        """
    def dump_stream(self, /, file_obj: "Any", iterable: "Any", explicit_start: "bool" = False, explicit_end: "bool" = False, sort_keys: "bool" = False) -> "None":
        """
        Streaming writer: serialize documents to `file_obj` (write(str)), constant memory.
        """
    def load_stream(self, /, file_obj: "Any") -> "YamlStream":
        """
        Lazy event iterator: incrementally read from `file_obj` (read() returns str or bytes).
        """
    def load_stream_file(self, /, path: "str") -> "YamlStream":
        """
        Lazy event iterator: incrementally read from file path (Rust File, no GIL blocking).
        """
    def parse(self, /, yaml: "str | bytes") -> "YamlDocument":
        """
        Parse a YAML string and return a `YamlDocument`.
        A stream is refused with the reason key `multi-document-input`; `parse_all_docs` reads one.
        """
    def parse_all_docs(self, /, yaml: "str") -> "list[YamlDocument]":
        """
        Parse multi-document YAML and return a list of `YamlDocument`.
        """
    def parse_file(self, /, path: "str") -> "YamlDocument":
        """
        Parse a YAML file and return a `YamlDocument`.
        A file carrying a stream is refused with the reason key `multi-document-input`.
        """
    def safe_load(self, /, yaml: "str") -> "dict[Any, Any] | list[Any]":
        """
        Parse YAML into a dict/list (resolves anchors and merges).
        A stream is refused with the reason key `multi-document-input`; `safe_loads` reads one.
        """
    def safe_loads(self, /, yaml: "str") -> "list[dict[str, Any] | list[Any]]":
        """
        Parse multi-document YAML into a list of dicts/lists.
        """

@final
class YamlDocument:
    """
    Round-trip editable YAML document with transaction support, path editing, and source preservation.
    """
    def __contains__(self, key: str, /) -> bool:
        """
        Check if a key exists in the mapping.
        """
    def __delitem__(self, key: str, /) -> None:
        """
        Delete a mapping key, `del doc['key']`.
        """
    def __enter__(self, /) -> YamlDocument:
        """
        Enter a transaction scope: snapshot AST + splice state. `with doc:` exits cleanly
        preserving edits; exceptions roll back the snapshot.
        """
    def __exit__(self, /, exc_type: "Any | None" = None, exc_value: "Any | None" = None, tb: "Any | None" = None) -> "bool": ...
    def __getitem__(self, key: Any, /) -> Any:
        """
        Access a child node by key (mapping) or index (sequence).
        """
    def __iter__(self, /) -> Any:
        """
        Return an iterator over keys (mapping) or values (sequence).
        """
    def __len__(self, /) -> int:
        """
        Return the number of mapping entries or sequence length.
        """
    def __repr__(self, /) -> str:
        """
        Return a `YamlDocument(...)` representation.
        """
    def __setitem__(self, key: str, value: Any, /) -> None:
        """
        Set the value for a mapping key, `doc['key'] = value`.
        """
    def __str__(self, /) -> str:
        """
        Return the YAML string representation.
        """
    def _append_path(self, /, segments: "list", value: "Any") -> "None":
        """
        Append a value by path (internal, appends to a sequence).
        """
    def _copy_path(self, /, segments: "list") -> "Any":
        """
        Copy the subtree at `segments` as a standalone Python object (internal).
        """
    def _delete_path(self, /, segments: "list", on_duplicate: "str" = "one") -> "None":
        """
        Delete a node by path (internal, called by `__delitem__` and by `delete`).

        `on_duplicate` is the caller's answer for a document that holds more than one pair spelling
        the addressed key, told apart only by the tag or anchor the reader keeps: removing one can
        leave a sibling the next read hands back under the deleted name (libFuzzer `edit_yaml`
        crash-46d35d71). `one` is what a delete has always done and stays the default.
        """
    def _get_anchor(self, /, segments: "list") -> "str | None":
        """
        Get the anchor name on the node at `segments` (internal).
        """
    def _get_chomping(self, /, segments: "list") -> "str | None":
        """
        Get the chomping indicator on the node at `segments` (internal).
        """
    def _get_comment(self, /, segments: "list") -> "str | None":
        """
        Get the comment text on the node at `segments` (internal).
        """
    def _get_flow_style(self, /, segments: "list") -> "bool | None":
        """
        Get the flow style on the node at `segments` (internal).
        """
    def _get_leading_comment(self, /, segments: "list") -> "str | None":
        """
        Get the leading (standalone) comment text on the node at
        `segments`. PR #117 exposes the AST slot introduced by #114 and
        normalised to fall back to a `standalone = true` note still
        living in the older `comment` field.
        """
    def _get_leading_comments(self, /, segments: "list") -> "list[str]":
        """
        Get every leading (standalone) comment on the node at `segments`, in
        source order. A document may stack any number of comment lines above one
        key, and all of them are kept — `_get_leading_comment` returns only the
        first.
        """
    def _get_scalar_style(self, /, segments: "list") -> "str | None":
        """
        Get the scalar style on the node at `segments` (internal).
        """
    def _get_tag(self, /, segments: "list") -> "str | None":
        """
        Get the YAML tag on the node at `segments` (internal).
        """
    def _insert_path(self, /, segments: "list", index: "int", value: "Any") -> "None":
        """
        Insert a value by path (internal, inserts at a sequence position).
        """
    def _move_path(self, /, src_segments: "list", dst_segments: "list") -> "None":
        """
        Move a subtree from `src_segments` to `dst_segments` (internal).
        """
    def _remove_anchor_path(self, /, segments: "list") -> "None":
        """
        Remove the anchor on the node at `segments` (internal).
        """
    def _remove_comment_path(self, /, segments: "list") -> "None":
        """
        Remove the comment on the node at `segments` (internal).
        """
    def _remove_leading_comment_path(self, /, segments: "list") -> "None":
        """
        Remove the leading (standalone) comment on the node at `segments`.
        """
    def _remove_tag_path(self, /, segments: "list") -> "None":
        """
        Remove the YAML tag on the node at `segments` (internal).
        """
    def _rename_path(self, /, segments: "list", new_key: "str") -> "None":
        """
        Rename a mapping key by path (internal).
        """
    def _revision(self, /) -> int:
        """
        Return the current revision number (incremented on each edit).
        """
    def _scalar_paths(self, /) -> list[Any]:
        """
        Walk only scalar/null nodes, returning their path tuples.
        """
    def _set_anchor_path(self, /, segments: "list", name: "str") -> "None":
        """
        Set an anchor on the node at `segments` (internal).
        """
    def _set_chomping_path(self, /, segments: "list", chomping: "str") -> "None":
        """
        Set the chomping indicator on the node at `segments` (internal).
        """
    def _set_comment_path(self, /, segments: "list", text: "str", standalone: "bool" = True) -> "None":
        """
        Set a comment on the node at `segments` (internal).
        """
    def _set_flow_style_path(self, /, segments: "list", flow: "bool") -> "None":
        """
        Set the flow style on the node at `segments` (internal).
        """
    def _set_leading_comment_path(self, /, segments: "list", text: "str") -> "None":
        """
        Set the leading (standalone) comment on the node at
        `segments`. See [`pyrs_yaml_core::editing::set_leading_comment_path`].
        """
    def _set_many_path(self, /, pairs: "list") -> "None":
        """
        Set multiple values at once (internal). Each pair is (segments, value).
        """
    def _set_path(self, /, segments: "list", value: "Any", create_missing: "bool" = False) -> "None":
        """
        Set a value by path (internal, called by `__setitem__`).
        """
    def _set_scalar_style_path(self, /, segments: "list", style: "str") -> "None":
        """
        Set the scalar style on the node at `segments` (internal).
        """
    def _set_tag_path(self, /, segments: "list", tag: "str") -> "None":
        """
        Set a YAML tag on the node at `segments` (internal).
        """
    def _sort_keys_path(self, /, segments: "list") -> "None":
        """
        Sort the keys of the mapping at `segments` in place (internal).
        """
    def _walk_paths(self, /) -> list[Any]:
        """
        Walk the AST depth-first, returning a list of path tuples.
        Each path tuple contains strings (mapping keys) and ints (sequence indices).
        The first element is always the root node (empty path).
        """
    def flush_source(self, /) -> None:
        """
        Lazily re-serialize the AST into `source` if edits have occurred.
        """
    def get(self, /, key: "str", default: "Any" = None) -> "Any":
        """
        Access a value by top-level mapping key, returning `default` if not found.
        Path-based access is available via `find()` / `node()`.
        """
    def reparse(self, /, resolve_merges: "bool" = True, schema: "str | None" = None, honor_version_directive: "bool | None" = None) -> "None":
        """
        Reparse the current source, optionally changing merge behavior and schema.

        `honor_version_directive=None` keeps the document's current negotiation
        setting; passing `False` stops honouring a declared `%YAML` version.
        """
    def root_type(self, /) -> str:
        """
        Return the root node type: `scalar`/`mapping`/`sequence`/`null`/`alias`.
        """
    def source(self, /) -> str:
        """
        Return the current YAML source string.
        """
    def to_dict(self, /) -> Any:
        """
        Convert the document to a Python dict/list, resolving anchor references.
        """
    def to_json(self, /, indent: "int" = 2) -> "str":
        """
        Serialize to a JSON string via the native engine (single AST pass).

        Previously this round-tripped the AST through `to_dict()` + Python
        `json.dumps` — a double conversion that measured ~10x slower than the
        native serializer, for byte-identical output on ASCII documents. Non-
        ASCII is now emitted as raw UTF-8 (like `to_jsonc` / `to_json5`) rather
        than `json.dumps`' `\\uXXXX` escapes.

        Raises `YamlSerializeError` whose message is the stable reason key
        `json-cannot-represent-non-finite` when the document holds infinity or NaN:
        RFC 8259 has no literal for either, and every substitute would silently
        change the value (`".inf"` reads back as text, `null` is a different number).
        Use `to_json5`, which owns the token, or convert the value first.
        """
    def to_json5(self, /, indent: "int" = 2) -> "str":
        """
        Serialize to JSON5 text, restoring single-quoted strings, the
        `0x…` / `.5` / `+7` / `Infinity` / `NaN` numeric forms and `//`
        comments as the native parser preserved them on the AST.
        """
    def to_jsonc(self, /, indent: "int" = 2) -> "str":
        """
        Serialize to JSONC text, preserving the comments the AST carries
        (both `//` line and `/* */` block, emitted as `//`). Like
        [`to_json`](Self::to_json) this routes through the native engine rather
        than `json.dumps`, so a document parsed from JSONC round-trips its notes;
        comments are the only thing JSONC adds over strict JSON here, and a
        non-finite float is refused for the same reason it is there.
        """
    def to_toml(self, /) -> "str":
        """
        Serialize the document to TOML text via the native engine. Mirrors
        [`to_json`](Self::to_json): the AST is written directly, so a parsed
        document reaches TOML without the `to_yaml()`-then-re-parse round-trip
        that the module-level `to_toml(yaml_str)` helper implies. Errors when
        the root is not a table (TOML has no top-level scalar/array form).
        """
    def to_yaml(self, /) -> str:
        """
        Serialize the document to a YAML string (default 2-space indent).
        """
    def to_yaml_with_options(self, /, indent_size: "int" = 2, explicit_start: "bool" = False, explicit_end: "bool" = False, sort_keys: "bool" = False, max_depth: "int" = 1000, width: "int" = 80, indent_mapping: "int | None" = None, indent_sequence: "int | None" = None, indent_offset: "int | None" = None, note_placement: "str" = "note_first") -> "str":
        """
        Serialize with customizable indent, sorting, and explicit start/end markers.

        `note_placement` decides where a note line goes when it cannot ride its own line and an
        `&a` / `!tag` header line sits directly above it: `note_first` (the default) writes it above
        that header, which is where reading the text back files it, so the first emission already
        settles; `header_first` keeps the header line on top and is not a fixed point for such a
        shape. Any other value is a named refusal.
        """
    def validate(self, /, schema: "str | dict[str, Any]") -> "None":
        """
        Validate the document against a JSON Schema.

        The schema is either a mapping or the JSON text of one: a `str` argument is
        parsed with `json.loads`, and a text that is not JSON - the YAML spelling,
        say - is refused with `YamlValidateError` instead of evaluated. Pass such a
        schema as a dict.

        Evaluation is delegated to the third-party `jsonschema` package, which this
        distribution does not install: run `pip install jsonschema` before
        validating. If the package is absent the call raises `YamlValidateError`
        naming that install route, not a bare `ModuleNotFoundError`.
        """
    def version(self, /) -> str:
        """
        Return the YAML version: the one the document's `%YAML` directive declared, or this
        reader's own version when the source declares none.
        """

    def append(self, path: "str", value: "Any") -> "None": ...

    def delete(self, path: "str", on_duplicate: "str" = "one") -> "None": ...

    def find(self, path: "str") -> "Node | list[Node]": ...

    def insert(self, path: "str", index: "int", value: "Any") -> "None": ...

    def merged(self) -> "MergedView": ...

    def node(self) -> "Node": ...

    def rename(self, path: "str", new_key: "str") -> "None": ...

    def scalars(self) -> "Iterator[Node]": ...

    def set(self, path: "str", value: "Any", create_missing: "bool" = False) -> "None": ...

    def set_many(self, pairs: "dict[str, Any]") -> "None":
        """
        Set multiple values at once (single splice burst).

            Paths may include wildcards (``$.items[*].active``); every matching node
            is set. Accepts ``{"path": value, ...}``.
        """

    def sort_keys(self, path: "str" = "$") -> "None":
        """
        Sort the mapping keys at ``path`` (default root) in place.

            A path that resolves to a scalar is a no-op, not an error: a scalar has no
            keys to sort. A path that does not resolve raises ``YamlEditError``.
        """

    def walk(self) -> "Iterator[Node]": ...

@final
class YamlStream:
    """
    Lazy, constant-memory stream of YAML documents from a [`ChunkCharIter`].

    `__next__` parses exactly one event per call (driving the granit parser
    incrementally), so a large file is never fully buffered. Errors surface
    exactly once as a `YamlParseError`; after an error or `close()` the
    iterator returns `None` (StopIteration).
    """
    def __del__(self, /) -> None: ...
    def __iter__(self, /) -> YamlStream: ...
    def __next__(self, /) -> dict[Any, Any] |None: ...
    def __repr__(self, /) -> str: ...
    def close(self, /) -> None:
        """
        提前终止：停止读取后续 chunk。幂等。
        """

def clear_tag_handlers() -> None:
    """
    Clear all tag handlers.
    """

def clear_type_handlers() -> None:
    """
    Clear all custom type handlers.
    """

def detect_language() -> "str":
    """
    Detect the system default language.
    """

def dump_file(data: "Any", path: "str", share_aliases: "bool" = False) -> "None":
    """
    Serialize a Python object to YAML and write to a file.

    `share_aliases` keeps the identity of genuinely shared containers; see
    [`safe_dump`].
    """

def from_csv(csv_str: "str", delimiter: "str" = ",", header: "bool" = True, infer: "bool" = True) -> "str":
    """
    Convert a CSV/TSV string to a YAML string (hub-and-spoke exchange).

    The header row names the columns, so every record becomes a mapping. The
    cells are typed against the YAML core schema while their source text is
    what travels: `007` stays `007` and still resolves to an integer. With
    `infer=False` every cell stays a string; with `header=False` every record
    becomes a sequence of cells instead.
    """

def from_dict(data: "dict[str, Any] | list[Any]", share_aliases: "bool" = False) -> "str":
    """
    Convert a Python dict/list to a YAML string (auto-selects block/flow style).

    A tuple is read as a sequence; see [`safe_dump`] for `share_aliases`.
    """

def from_json(json_str: "str") -> "str":
    """
    Convert a JSON string to a YAML string.
    """

def from_json5(json_str: "str") -> "str":
    """
    Convert a JSON5 string to a YAML string. JSON5 supersedes JSONC with
    trailing commas, single-quoted strings, unquoted identifier keys and
    the `0x…` / `.5` / `Infinity` / `NaN` numeric forms; like `from_jsonc`,
    comments survive the projection as YAML notes rather than being dropped.
    """

def from_jsonc(json_str: "str") -> "str":
    """
    Convert a JSONC string (JSON with `//` and `/* ... */` comments) to
    a YAML string. Comments are NOT discarded on this projection: since
    #112/#115 they ride the AST's `comment` / `leading_comment` slots (so
    `to_jsonc` can reproduce them), and the YAML writer renders those slots
    as `#` notes, which keeps the conversion lossless. Strictly a
    `//`-to-`#` change of syntax, not a change of language: everything else
    matches `from_json` semantics exactly.
    """

def from_toml(toml_str: "str") -> "str":
    """
    Convert a TOML string to a YAML string (hub-and-spoke exchange).
    TOML strings keep quoting so values never re-resolve; datetimes gain
    the `!timestamp` tag consumed by the built-in plugin.
    """

def from_xml(xml_str: "str", comments: "bool" = True, pi: "bool" = True) -> "str":
    """
    Convert XML text to a YAML string. The writer counterpart is `to_xml`.

    Element, attribute, comment, PI and character-data structure is kept under
    the `+` key convention. DTDs and entity declarations are refused with the
    localized `xml-parse-error` carrying the engine's stable code.
    """

def get_language() -> "str":
    """
    Return the current error message language.
    """

def get_plugin(tag: "str") -> "tuple[str, str] | None":
    """
    Get metadata for a registered plugin by tag.

    Returns ``(tag, python_type)`` or ``None`` if the tag is not registered.
    """

def list_languages() -> "list[str]":
    """
    List supported language codes.
    """

def list_plugins() -> "list[tuple[str, str]]":
    """
    List all registered custom type plugins with their metadata.

    Returns a list of ``(tag, python_type)`` tuples for every registered
    `CustomType` handler.
    """

def list_schemas() -> "list[str]":
    """
    List all registered schema names (built-in + custom).

    Returns the four built-in schemas (`failsafe`, `json`, `core`, `yaml1.1`)
    plus any schemas registered via `register_schema()` / `load_schema()`.
    """

def load_csv(csv_str: "str", delimiter: "str" = ",", header: "bool" = True) -> "list":
    """
    Parse a CSV/TSV string directly into Python values.

    A table, not a document: the result is a list of dicts (one per record)
    with the header row's names as keys, or a list of lists when the file has
    no header row.
    """

def load_json(json_str: "str", duplicate_keys: "str | None" = None) -> "dict[str, Any] | list[Any]":
    """
    Parse a strict JSON document directly into Python values (dict / list /
    scalar), mirroring the `load_jsonc` / `load_json5` / `load_toml` family.
    Unlike `load_jsonc` this REJECTS the JSONC/JSON5 extensions — `//` and
    `/* … */` comments, trailing commas, single-quoted strings, bare
    `Infinity`/`NaN` and `0x…` forms all raise a parse error, exactly like
    `json.loads` / `orjson.loads`. Canonical strict JSON takes the same
    AST-free fast path `load_jsonc` uses (bytes → PyList/PyDict/scalars);
    any non-canonical shape (floats with exotic spellings, `\\u` escapes,
    out-of-range ints) falls back to the strict AST parser that produces the
    identical value or the proper `json-parse-error`.

    `duplicate_keys` chooses what to do when one object repeats a member name,
    compared after escape decoding and inside every nested object. `None` and
    `"as_is"` are the dialect default: the last value wins at the first
    position and nothing is refused. `"last_wins"` states that same behavior
    explicitly; `"first_wins"` keeps the first value at that first position
    and re-homes the dropped pair's comments; `"error"` raises
    `YamlDuplicateKeyError`. `error` and `first_wins` skip the byte fast path
    and finish in one AST parse rather than scanning the document twice.
    """

def load_json5(json_str: "str", duplicate_keys: "str | None" = None) -> "dict[str, Any] | list[Any]":
    """
    Parse a JSON5 document directly into Python values (dict / list /
    scalar). Accepts the full JSON5 grammar without a pre-processing
    step, mirroring `load_jsonc` on the wider dialect. Canonical strict
    JSON takes the same AST-free fast path `load_json` and `load_jsonc`
    use; every JSON5-only form falls through to the AST parser that owns
    the dialect's number and string semantics.

    `duplicate_keys` chooses what to do when one object repeats a member name
    after full JSON5 escape decoding (Unicode and hex escapes, line
    continuations), including unquoted identifier keys and single-quoted keys.
    `None` and `"as_is"` are the JSON5 dialect default: the last value wins at the first
    position and nothing is refused. `"last_wins"` says the same explicitly;
    `"first_wins"` keeps the first value at its first position; `"error"`
    raises `YamlDuplicateKeyError`. Both `error` and `first_wins` skip every
    byte fast path and finish in one AST parse, with JSON5's grammar unchanged.
    """

def load_json_lines(json_str: "str") -> "JsonLines":
    """
    Iterate the values of a line-delimited JSON stream (`NDJSON`, `JSON Lines`, `.jsonl`): one
    complete document per line, resolved as the iterator is asked for rather than all up front.

    Each value is what `load_json` returns for that line, and the stream keeps the engine's
    contract: a blank line, a line holding only a note, or a value that needs the next line to
    finish raises with its position in the whole input, and the refusal is reported again until the
    iteration stops.
    """

def load_jsonc(json_str: "str", duplicate_keys: "str | None" = None) -> "dict[str, Any] | list[Any]":
    """
    Parse a JSONC document directly into Python values (dict / list /
    scalar). Handy for TypeScript `tsconfig.json`, VS Code
    `settings.json`, and similar dialects without a pre-processing step.

    `duplicate_keys` chooses what to do when one object repeats a member name
    after escape decoding, at any nesting depth. `None` and `"as_is"` are the
    JSONC dialect default: the last value wins at the first position and
    nothing is refused. `"last_wins"` says that same behavior explicitly;
    `"first_wins"` keeps the first value at its first position and re-homes
    the dropped pair's comments; `"error"` raises `YamlDuplicateKeyError`.
    `error` and `first_wins` skip the byte fast paths and finish in one AST
    parse. Comments and trailing commas keep their existing grammar behavior
    under every policy.
    """

def load_schema(name: "str", path: "str") -> "None":
    """
    Register a YAML Schema Language schema from a file.

    Reads the schema definition from `path` (a YAML file with `name`/`extends`/`rules`
    structure) and registers it under `name`. Equivalent to calling
    `register_schema(name, open(path).read())` but handles file I/O in Rust.
    """

def load_toml(toml_str: "str") -> "dict[str, Any]":
    """
    Parse TOML directly into a Python dict (values, not a document).
    Anchors cannot occur in TOML, so no alias resolution pass is needed.
    """

def load_xml(xml_str: "str", comments: "bool" = True, pi: "bool" = True) -> "object":
    """
    Parse XML text directly into Python values.

    Mirrors `load_csv`: the mapping is built under the core schema and the
    returned value graph holds strings for XML character data, so `007` and
    `true` read back as strings rather than being silently retyped.
    """

def negotiate_language(user_locales: "list[str]", default: "str" = "en") -> "str":
    """
    Negotiate a language from user locale list and default.
    """

def parse(yaml: "str | bytes", resolve_merges: "bool" = True, schema: "str | None" = None, max_depth: "int" = 1000, allow_duplicate_keys: "bool | None" = None, honor_version_directive: "bool" = False, duplicate_keys: "str | None" = None) -> "YamlDocument":
    """
    Parse a YAML string (str or bytes) and return an editable `YamlDocument`.

    One document, or `YamlParseError` with the reason key `multi-document-input` and the position
    of the second document: reading a stream here would answer one document of it and discard the
    rest, so `parse_all_docs` and `safe_loads` are the routes that take a stream.

    With `honor_version_directive=True` a document that declares `%YAML 1.1` is
    resolved under the YAML 1.1 profile and re-emits the directive. An explicit
    `schema` always wins over the declaration.
    """

def parse_all_docs(yaml: "str", resolve_merges: "bool" = True, schema: "str | None" = None, max_depth: "int" = 1000, allow_duplicate_keys: "bool | None" = None, honor_version_directive: "bool" = False, duplicate_keys: "str | None" = None) -> "list[YamlDocument]":
    """
    Parse a multi-document YAML stream and return all `YamlDocument` objects.
    """

def parse_file(path: "str", schema: "str | None" = None, max_depth: "int" = 1000, allow_duplicate_keys: "bool | None" = None, honor_version_directive: "bool" = False, duplicate_keys: "str | None" = None) -> "YamlDocument":
    """
    Parse a YAML file and return an editable `YamlDocument`.

    One document: a file carrying a second one is refused with the reason key
    `multi-document-input`, and `parse_all_docs` is the route that reads a stream.
    """

def parse_stream(yaml: "str | bytes", on_event: "Callable[[dict[str, Any]], bool] | None" = None, max_depth: "int" = 1000, *, format: "str" = "yaml") -> "StreamIterator | None":
    """
    Event-stream parsing. With `on_event` callback, consumes events and returns `None`. Otherwise returns a lazy `StreamIterator`.

    `format` chooses the producer: `yaml` (the default), `json`, `jsonc`, `json5` or `toml`. Every
    producer reports the one vocabulary, so the dicts keep the same keys and only the fields a
    format has something to say about change. `style` is whatever that engine remembers: a JSON
    string reads `double_quoted` and a JSON number `plain`, JSON5 adds `single_quoted`, and a TOML
    literal `'…'` reads the same as a basic `"…"` because which quote was typed is not in its IR.
    `anchor` and `alias` stay YAML's own and never appear elsewhere. A `comment` event carries two
    keys about the note: `style` says whether the source gave the note a line of its own, and
    `owner` says which node the note is filed under and in which of its two slots — the node the
    consumer builds next (`following_leading`, `following_inline`) or the one it built last
    (`preceding_leading`, `preceding_inline`). `max_depth` bounds the YAML and
    JSON readers, which carry that knob; TOML's nesting limit is the intermediate representation's
    own. The accept/reject verdict is the same one the tree route reaches with the same detail,
    because it is the same scanner: a document `load_json` refuses raises here too.

    With `on_event` the events arrive as they are produced and returning `False` stops the producer,
    not merely the delivery loop. What can stop is the format's own fact: `json`/`jsonc`/`json5`
    stop scanning before the bytes of the next event, so a syntax error past that point is never
    reached; `toml` stops emitting from the intermediate representation its scan already built, so a
    refused document still raises — before any event is delivered. YAML's text producer is a push
    adapter over a scanner that cannot be aborted, so there `False` stops delivery after the whole
    document was parsed; `load_stream` is YAML's incremental surface. Without `on_event` the
    iterator materialises the document first.
    """

def read_markdown(path: "str", schema: "str" = "core", max_depth: "int" = 1000) -> "tuple[dict[Any, Any] | None, str]":
    """
    Read a Markdown file and extract YAML front matter, returning `(frontmatter, body)`.
    """

def read_markdown_str(content: "str", schema: "str" = "core", max_depth: "int" = 1000) -> "tuple[dict[Any, Any] | None, str]":
    """
    Extract YAML front matter from a Markdown string, returning `(frontmatter, body)`.
    """

def register_schema(name: "str", schema_yaml: "str") -> None:
    """
    Register a YAML Schema Language schema under a name.

    `schema_yaml` is a schema definition in YAML format:
    ```yaml
    name: myapp
    extends: core
    rules:
      - pattern: "^0x[0-9a-fA-F]+$"
        type: int
    ```
    Once registered, the schema can be used as `YAML(schema="myapp")`.
    """

def register_tag(name: "str", handler: "Any", priority: "int" = 0) -> None:
    """
    Register a custom tag handler.
    """

def register_type(name: "str", handler: "Any") -> None:
    """
    Register a custom type handler (Community Plugins).
    """

def remove_tag(name: "str") -> None:
    """
    Remove a specific tag handler.
    """

def remove_type(name: "str") -> None:
    """
    Remove a specific custom type handler.
    """

def safe_dump(data: "dict[str, Any] | list[Any]", share_aliases: "bool" = False) -> "str":
    """
    Serialize a Python dict/list to a YAML string.

    A tuple is read as a sequence, which is the shape the loader hands back for a YAML sequence
    key: `safe_dump(safe_load(text))` has to accept what `safe_load` produced.

    With `share_aliases = true`, a dict/list/tuple the object graph reaches more than once is
    emitted as `&id001` at its first appearance and `*id001` afterwards — the shape PyYAML and
    ruamel emit for the same graph. The default (`False`) emits the duplicated subtree, exactly
    the historical bytes, at no extra cost. Both modes refuse a cycle with `YamlMaxDepthError`:
    the default at the depth guard, `share_aliases` at the exact re-entry point, because an
    emitted recursive alias would read back as a `None` placeholder.
    """

def safe_load(yaml: "str", schema: "str | None" = None, max_depth: "int" = 1000, allow_duplicate_keys: "bool | None" = None, honor_version_directive: "bool" = False, duplicate_keys: "str | None" = None) -> "dict[Any, Any] | list[Any]":
    """
    Parse YAML into a Python dict/list, resolving anchors and merges.

    One document: an input carrying a second is refused with the reason key
    `multi-document-input`, and `safe_loads` is the route that reads a stream.

    `honor_version_directive=True` lets an explicit `%YAML 1.1` declaration pick
    the resolution profile; an explicit `schema` still wins.
    """

def safe_loads(yaml: "str", schema: "str | None" = None, max_depth: "int" = 1000, allow_duplicate_keys: "bool | None" = None, honor_version_directive: "bool" = False, duplicate_keys: "str | None" = None) -> "list[dict[Any, Any] | list[Any]]":
    """
    Parse a multi-document YAML stream into a list of dicts/lists.

    Each document negotiates its own `%YAML` declaration when
    `honor_version_directive=True`; an explicit `schema` wins for every one.
    """

def set_language(lang: "str") -> "None":
    """
    Set the error message language.
    """

def to_csv(yaml: "str", delimiter: "str" = ",") -> "str":
    """
    Render a YAML document as CSV text.

    Rejects the shapes CSV cannot hold (a scalar document, a mapping inside a
    cell, a row whose columns differ) with stable `csv-serialize-error`
    messages.
    """

def to_ini(yaml: "str") -> "str":
    """
    Render a YAML document as INI text.

    The YAML must be the hub shape the INI writer accepts: a mapping of
    sections, each a mapping of string keys to string values. INI has no
    quoting grammar, so scalar styles are dropped on write; shapes INI cannot
    hold (a non-mapping root, a sequence, a key or value with a newline) are
    refused with the localized `ini-serialize-error` carrying a stable
    `E-INI-xxx` code. Continuation lines (A3) are outside the closed domain.
    """

def to_toml(yaml: "str", schema: "str" = "core") -> "str":
    """
    Render a YAML document as TOML text. Rejects shapes TOML cannot hold
    (non-table root, null values, aliases, non-scalar keys) with stable
    `toml-serialize-error` messages.
    """

def to_xml(yaml: "str") -> "str":
    """
    Render a YAML document as XML text with the default options.

    The YAML must be the document shape `from_xml` returns: one mapping whose
    scalar key is the root element name. Unspellable shapes are refused with
    the localized `xml-serialize-error` carrying a stable write code.
    """

def validate_custom_types(obj: "Any") -> None:
    """
    Validate a Python object against all registered CustomType validators.

    Recursively walks dicts and lists. For each value that matches a
    registered type's `python_type`, calls the handler's `validate` method.
    Raises `ValueError` if any value fails validation.
    """

def __getattr__(name: str) -> Incomplete: ...

class YamlDuplicateKeyError(ValueError):
    path: str | None
    line: int | None
    col: int | None

class YamlEditError(ValueError):
    ...

class YamlMaxDepthError(ValueError):
    ...

class YamlParseError(ValueError):
    ...

class YamlPathError(ValueError):
    ...

class YamlSerializeError(ValueError):
    ...

class YamlTagError(ValueError):
    ...

class YamlTypeError(TypeError):
    ...

class YamlValidateError(ValueError):
    ...

class YamlTagSkip(YamlTagError):
    ...

