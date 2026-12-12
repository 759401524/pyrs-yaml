"""JSON/YAML conversion tests — from_dict, from_json."""

import json
import math
import pathlib

import pytest

import pyrs_yaml

# Every position a JSONC comment can sit in, measured against `to_yaml` - which keeps all of them -
# after `to_jsonc` and `to_json5` were found to drop three (issue #359). The dropped positions were
# the two the pair loop never consulted: a standalone note on a mapping's *value* node, and a
# line-end note carried by the *key* of a pair whose value is a collection. The writers read two of
# four slots, so this table names all four.
JSONC_COMMENT_POSITIONS = [
    ('// A\n{"k": 1}', "A"),
    ('{\n  // B\n  "k": 1\n}', "B"),
    ('{"k": 1 // C\n}', "C"),
    ('{"k": /* D */ 1}', "D"),
    ('{"a": [1, /* E */ 2]}', "E"),
    ('{"a": [1, 2] /* T */}', "T"),
    ('{"a": {"b": 1 /* G */}}', "G"),
    ('{"a": 1, /* X */ "b": 2}', "X"),
    ('{"a": 1, /* Y */ "b": [1, 2]}', "Y"),
    ('{"a": 1, /* Z */ "b": {"c": 2}}', "Z"),
    ('{"k": 1\n/* H */}', "H"),
]


class TestFromDict:
    """Test from_dict function"""

    @pytest.mark.parametrize(
        "data,checks",
        [
            ({"name": "John", "age": 30}, ["name: John", "30"]),
            ({"app": {"name": "myapp", "version": "1.0"}}, ["app:", "name: myapp"]),
            ({"items": [1, 2, 3]}, ["- 1", "- 2"]),
        ],
        ids=["simple", "nested", "list"],
    )
    def test_converts_dict_to_yaml(self, data, checks):
        yaml_str = pyrs_yaml.from_dict(data)
        for check in checks:
            assert check in yaml_str


class TestFromJson:
    """Test from_json function"""

    @pytest.mark.parametrize(
        "json_str,checks",
        [
            ('{"name": "Alice", "active": true}', ["name: Alice", "active: true"]),
            ('{"db": {"host": "localhost", "port": 5432}}', ["db:", "host: localhost"]),
            ('{"items": [1, 2, 3]}', ["- 1"]),
        ],
        ids=["simple", "nested", "array"],
    )
    def test_converts_json_to_yaml(self, json_str, checks):
        yaml_str = pyrs_yaml.from_json(json_str)
        for check in checks:
            assert check in yaml_str

    def test_rejects_invalid_json(self):
        with pytest.raises(pyrs_yaml.YamlParseError):
            pyrs_yaml.from_json("{invalid json}")


class TestJsonDialects:
    """from_jsonc / from_json5 / load_json5 + to_jsonc / to_json5."""

    def test_from_jsonc_keeps_comments_as_yaml_notes(self):
        # Since #112/#115 a JSONC comment rides the AST's comment slots so that
        # `to_jsonc` can reproduce it; the YAML projection renders those slots as
        # `#` notes instead of throwing the information away. Every position the
        # reader can report a note from has to survive: after a value, above a key,
        # and trailing a key (which used to disappear with the key's own slot).
        after_value = pyrs_yaml.from_jsonc('{"a": 1 /* tail */, "b": 2}')
        above_key = pyrs_yaml.from_jsonc('{\n  // head\n  "a": 1\n}')
        after_key = pyrs_yaml.from_jsonc('{"a": 1, // note\n "b": 2}')
        assert "tail" in after_value
        assert "head" in above_key
        assert "note" in after_key
        # The notes cost nothing to the data, and each view is a fixed point.
        assert pyrs_yaml.safe_load(after_value) == {"a": 1, "b": 2}
        assert pyrs_yaml.safe_load(above_key) == {"a": 1}
        assert pyrs_yaml.safe_load(after_key) == {"a": 1, "b": 2}
        for text in (after_value, above_key, after_key):
            assert pyrs_yaml.parse(text).to_yaml() == text

    def test_duplicate_jsonc_key_keeps_both_notes(self):
        # A repeated name keeps the first key node and the last value, so the incoming key and the
        # value it replaced used to be dropped - and a note either of them owned went with them,
        # which is output that is perfectly stable and one note short of the input.
        src = '{\n  "a": 1 // first\n,\n  // before the repeat\n  "a": 2\n}'
        projected = pyrs_yaml.from_jsonc(src)
        assert "first" in projected, projected
        assert "before the repeat" in projected, projected
        assert pyrs_yaml.safe_load(projected) == {"a": 2}
        assert pyrs_yaml.parse(projected).to_yaml() == projected

    def test_stacked_jsonc_comments_all_survive(self):
        # A member may be introduced by any number of comment lines. The parser
        # kept a single pending note, so `// a` vanished and only `// b` came
        # back -- stable output, silently short one note, which is why the
        # round-trip tier could not see it either.
        stacked = pyrs_yaml.from_jsonc('// a\n// b\n{"k": 1}\n')
        assert "a" in stacked and "b" in stacked, stacked
        assert stacked.count("#") >= 2, stacked
        assert pyrs_yaml.parse(stacked).to_yaml() == stacked
        block = pyrs_yaml.from_jsonc('/* one */\n/* two */\n{"k": 1}\n')
        assert "one" in block and "two" in block, block
        assert pyrs_yaml.parse(block).to_yaml() == block

    def test_from_json5_accepts_wider_grammar(self):
        # unquoted keys, single-quoted strings, trailing comma
        yaml_str = pyrs_yaml.from_json5("{name: 'Alice', active: true,}")
        assert "name:" in yaml_str
        assert "Alice" in yaml_str

    def test_load_json5_line_continuation_and_quote_escape(self):
        # PR #127: JSON5 allows a backslash-newline line continuation and an
        # escaped single quote inside double-quoted strings. Parity check that
        # the string *value* matches what these forms should produce.
        cont = pyrs_yaml.load_json5('{"msg": "ab\\\ncd"}')
        assert cont == {"msg": "abcd"}
        esc = pyrs_yaml.load_json5('{"who": "it\\\'s"}')
        assert esc == {"who": "it's"}
        # Strict JSON / JSONC keep rejecting both forms.
        with pytest.raises(pyrs_yaml.YamlParseError):
            pyrs_yaml.load_jsonc('{"msg": "ab\\\ncd"}')
        with pytest.raises(pyrs_yaml.YamlParseError):
            pyrs_yaml.load_jsonc('{"who": "it\\\'s"}')

    def test_load_json5_accepts_unicode_whitespace(self):
        # PR #128: JSON5 treats NBSP, the Unicode Zs separators, the LS/PS
        # line terminators and ZWNBSP (U+FEFF) as structural whitespace.
        d = pyrs_yaml.load_json5("{\u00a0a:\u20031,\u2028b: 2\ufeff}")
        assert d == {"a": 1, "b": 2}
        with pytest.raises(pyrs_yaml.YamlParseError):
            pyrs_yaml.load_jsonc("{\u00a0a: 1}")
        with pytest.raises(pyrs_yaml.YamlParseError):
            pyrs_yaml.from_json("\u000c{}")

    def test_load_json5_accepts_unicode_identifier_keys(self):
        # PR #129: unquoted keys accept the full Unicode ID_Start / ID_Continue
        # set (accented Latin, CJK, Devanagari with combining marks).
        d = pyrs_yaml.load_json5("{\u00e9: 1, \u540d: 2, \u0939\u093f: 3}")
        assert d == {"\u00e9": 1, "\u540d": 2, "\u0939\u093f": 3}
        # Strict JSON / JSONC still require quoting a non-ASCII key.
        with pytest.raises(pyrs_yaml.YamlParseError):
            pyrs_yaml.load_jsonc("{\u00e9: 1}")

    def test_load_json5_returns_values(self):
        d = pyrs_yaml.load_json5("{a: 1, b: .5, c: 'str', d: [1, 2,],}")
        assert d == {"a": 1, "b": 0.5, "c": "str", "d": [1, 2]}

    def test_load_json5_resolves_exotic_numbers(self):
        # PR: JSON5 hex / leading-plus / Infinity / NaN are real numbers,
        # not strings (the Json5 value schema). to_json5 still round-trips
        # the original source spellings.
        d = pyrs_yaml.load_json5("{hex: 0x1F, plus: +7, inf: Infinity, nan: NaN, t: 5.}")
        assert d["hex"] == 31
        assert d["plus"] == 7
        assert d["inf"] == float("inf")
        assert d["nan"] != d["nan"]  # NaN
        assert d["t"] == 5.0
        # strict json load still treats those spellings as non-numbers
        assert pyrs_yaml.load_jsonc('{"hex": 1}')["hex"] == 1

    def test_load_json5_rejects_strict_only_via_options(self):
        # trailing comma is JSON5-only; the plain loader still rejects it.
        with pytest.raises(pyrs_yaml.YamlParseError):
            pyrs_yaml.from_json("{a: 1,}")

    def test_json5_key_refusal_names_the_bare_identifier(self):
        # The wording a Python caller reads is the dialect's own answer. JSON5 also takes a bare
        # identifier in key position, so its refusal must not demand a quote the grammar allows
        # without one; the narrow dialects keep demanding the quote.
        for loader in (pyrs_yaml.from_json5, pyrs_yaml.load_json5):
            with pytest.raises(pyrs_yaml.YamlParseError, match="bare identifier"):
                loader("{1: 2}")
        narrow = (
            pyrs_yaml.from_json,
            pyrs_yaml.load_json,
            pyrs_yaml.from_jsonc,
            pyrs_yaml.load_jsonc,
        )
        for loader in narrow:
            with pytest.raises(pyrs_yaml.YamlParseError, match="expected a quoted object key"):
                loader("{1: 2}")

    def test_from_json5_non_finite_survives_the_hub_as_a_number(self):
        """#312: a JSON5 infinity must mean the same thing in every reader of the hub.

        `from_json5` returns YAML text, and the core schema has no rule that reads the word
        `Infinity` as a float - it reads `.inf`. Keeping the source word meant the projection the
        engine hands to every other component disagreed with `load_json5` about the value's type:
        right in memory, a string after one round trip. The dialect's token is restored by
        `to_json5`, so the fix is not "emit a different word" but "the number stays a number".
        """
        for source, want in (
            ("{i: Infinity}", float("inf")),
            ("{i: +Infinity}", float("inf")),
            ("{i: -Infinity}", float("-inf")),
        ):
            hub = pyrs_yaml.from_json5(source)
            assert pyrs_yaml.parse(hub).to_dict() == {"i": want}, hub
            written = pyrs_yaml.parse(hub).to_json5()
            assert pyrs_yaml.load_json5(written) == {"i": want}, written
        nan_hub = pyrs_yaml.from_json5("{n: NaN}")
        assert math.isnan(pyrs_yaml.parse(nan_hub).to_dict()["n"]), nan_hub
        assert math.isnan(pyrs_yaml.load_json5(pyrs_yaml.parse(nan_hub).to_json5())["n"])
        # The hub spelling is the user-visible half of the contract, pinned so a future drift back to
        # the word is a red test rather than a silent regression.
        assert pyrs_yaml.from_json5("{i: Infinity}").strip() == "i: .inf"

    def test_strict_json_refuses_a_non_finite_float(self):
        """The ruling #312 left open: JSON has no literal for infinity or NaN.

        Quoting it emitted `"b": ".inf"`, which `load_json` hands back as text - a number turning into a
        string on the way out, indistinguishable from a document whose value really was that string.
        `null` (what `JSON.stringify` answers) is a different number, and a bare `Infinity` is text
        `load_json` rejects here by design. So the strict writers refuse, with a stable reason key a caller
        can match on; the dialect that owns the token still round-trips, and YAML is untouched.
        """
        for hub in ("b: .inf\n", "b: -.inf\n", "b: .nan\n"):
            doc = pyrs_yaml.parse(hub)
            for emit in (doc.to_json, doc.to_jsonc):
                with pytest.raises(pyrs_yaml.YamlSerializeError) as exc:
                    emit()
                assert "json-cannot-represent-non-finite" in str(exc.value)
            # The value survives somewhere in the family, which is what makes the refusal a routing
            # answer rather than a dead end.
            assert "Infinity" in doc.to_json5() or "NaN" in doc.to_json5()

        # Nested, not just at the root: the refusal has to reach through containers.
        nested = pyrs_yaml.parse("items:\n  - .inf\n  - 1\n")
        with pytest.raises(pyrs_yaml.YamlSerializeError):
            nested.to_json()
        assert nested.to_json5().count("Infinity") == 1

        # YAML owns these spellings, so dumping the same value is unaffected.
        assert pyrs_yaml.safe_load(pyrs_yaml.safe_dump({"b": math.inf})) == {"b": math.inf}
        # A string that merely looks like the hub's spelling is still a string, and still emits quoted.
        assert pyrs_yaml.parse('b: ".inf"\n').to_json() == '{\n  "b": ".inf"\n}'

    def test_document_to_jsonc_preserves_comments(self):
        doc = pyrs_yaml.parse("# above the key\nport: 8080\n")
        out = doc.to_jsonc()
        # The standalone note is emitted inside the object, on its own
        # line just before the pair it annotates.
        assert "// above the key" in out, out
        assert '"port": 8080' in out, out
        assert out.index("// above the key") < out.index('"port"'), out

    def test_a_note_after_the_document_reaches_both_json_dialects(self):
        # The document root is nobody's member, so the pair and element loops that emit every
        # other note never see it. Before the fix both writers returned `{\n  "a": 1\n}` here and
        # the note was simply gone; `fmt_pbt::prop_jsonc_writer_carries_every_note` is what found
        # the shape, on a hand-built tree whose root carried it.
        doc = pyrs_yaml.parse("a: 1\n# after\n")
        assert "after" in doc.to_yaml()
        for emit in (doc.to_jsonc, doc.to_json5):
            for layout, out in (("pretty", emit()), ("compact", emit(indent=0))):
                assert "// after" in out, f"{emit.__name__} ({layout}) dropped it: {out!r}"
                assert out.index("// after") > out.rindex("}"), (layout, out)

    def test_document_to_jsonc_and_json5_are_parseable(self):
        doc = pyrs_yaml.parse("a: 1\nb: [1, 2]\n")
        import json

        assert json.loads(doc.to_jsonc()) == {"a": 1, "b": [1, 2]}
        assert json.loads(doc.to_json5()) == {"a": 1, "b": [1, 2]}

    def test_jsonc_and_json5_keep_every_comment_position(self):
        pyjson5 = pytest.importorskip("pyjson5", reason="reference JSON5 parser not installed")
        missing = []
        for src, marker in JSONC_COMMENT_POSITIONS:
            doc = pyrs_yaml.parse(pyrs_yaml.from_jsonc(src))
            # The hub must hold it first: a note lost on the way in is a different defect, and
            # asserting it here keeps this test honest about which layer failed.
            assert marker in doc.to_yaml(), f"the hub lost {marker!r}: {src!r}"
            expected = pyjson5.loads(src)
            for emit in (doc.to_jsonc, doc.to_json5):
                # `indent=0` is the compact route, which used to keep the root node's leading note
                # and drop the same shape one member deeper - so the positions are checked in both
                # layouts, not just the default pretty one.
                for layout, out in (("pretty", emit()), ("compact", emit(indent=0))):
                    # Pretty writes a note on its own line as `// …`; the compact route has no line
                    # to spare and uses `/* … */`, because a `//` there is re-read as trailing the
                    # member it precedes - and two of them come back swapped (see `fmt_pbt`).
                    if f"// {marker}" not in out and f"/* {marker} */" not in out:
                        missing.append(f"{marker!r} dropped by {emit.__name__} ({layout}): {out!r}")
                        continue
                    # Printing the note is not enough - the text still has to parse, to the same
                    # document, which is what rules out "emit it somewhere legal" at any position.
                    assert pyjson5.loads(out) == expected, (
                        f"{emit.__name__} ({layout}) output no longer reads back: {out!r}"
                    )
        assert not missing, "comment positions dropped:\n  " + "\n  ".join(missing)

    def test_a_note_holding_the_block_terminator_cannot_end_its_own_comment(self):
        """The compact route comments with `/* … */`, so a note carrying `*/` has to be neutralised.

        Reachable without hostile intent: a YAML `#` note may contain `*/`, and writing it verbatim
        between `/*` and `*/` closes the comment early - the document no longer parses, or worse,
        parses to a different tree. The line-comment route keeps the text exactly.
        """
        pyjson5 = pytest.importorskip("pyjson5", reason="reference JSON5 parser not installed")
        doc = pyrs_yaml.parse("# x*/y\na: 1\n")
        assert "x*/y" in doc.to_yaml(), doc.to_yaml()
        for emit in (doc.to_jsonc, doc.to_json5):
            pretty, compact = emit(), emit(indent=0)
            assert "x*/y" in pretty, pretty
            assert pyjson5.loads(pretty) == {"a": 1}, pretty
            assert pyjson5.loads(compact) == {"a": 1}, compact


class TestJsonLoadFastPath:
    """The direct strict-JSON -> Python fast path in `load_jsonc`.

    Canonical documents (objects/arrays, i64 integers, JSON floats, booleans,
    null, escape-free strings) are built directly, skipping the AST round-trip.
    Any non-canonical construct must bail to the AST path and yield the
    identical value, so these cases guard both the fast path's correctness and
    its fallback. Floats use a correctly-rounded parse that matches CPython's
    ``float`` (what ``json.loads`` uses), so parity holds by construction.
    """

    def test_canonical_object_array_scalars(self):
        got = pyrs_yaml.load_jsonc(
            '{"s": "hi", "n": 42, "neg": -7, "z": 0, "t": true, "f": false, "nl": null, "arr": [1, 2, 3], "obj": {"k": "v"}}'
        )
        assert got == {
            "s": "hi",
            "n": 42,
            "neg": -7,
            "z": 0,
            "t": True,
            "f": False,
            "nl": None,
            "arr": [1, 2, 3],
            "obj": {"k": "v"},
        }

    def test_top_level_array_and_scalar(self):
        assert pyrs_yaml.load_jsonc('[1, true, null, "x"]') == [1, True, None, "x"]
        assert pyrs_yaml.load_jsonc("  123  ") == 123
        assert pyrs_yaml.load_jsonc("{}") == {}
        assert pyrs_yaml.load_jsonc("[]") == []

    @pytest.mark.parametrize(
        "token",
        [
            "1.5",
            "0.0",
            "-0.0",
            "2e3",
            "2E3",
            "2e+3",
            "2e-3",
            "-0.25",
            "0.5",
            "3.14159",
            "6.02e23",
            "1e400",
            "1e-400",
            "1.7976931348623157e308",
            "5e-324",
            "123456789.123456789",
            "-1.5e-10",
        ],
    )
    def test_float_parity_with_json_loads(self, token):
        # The float fast branch must produce exactly what json.loads produces
        # (correctly-rounded parse == CPython float): exponent forms, signed
        # zero, and overflow/underflow to inf/0.0 all included.
        doc = f'{{"v": {token}}}'
        got = pyrs_yaml.load_jsonc(doc)
        assert got == json.loads(doc)
        # Bit-exact sign for -0.0 / inf, where == hides the sign bit.
        assert math.copysign(1.0, got["v"]) == math.copysign(1.0, json.loads(doc)["v"])

    def test_floats_and_ints_mixed(self):
        got = pyrs_yaml.load_jsonc('{"a": 1.5, "b": 2e3, "c": -0.25, "i": 7}')
        assert got == {"a": 1.5, "b": 2000.0, "c": -0.25, "i": 7}

    @pytest.mark.parametrize(
        "raw,expected",
        [
            (r'{"s": "a\nb"}', {"s": "a\nb"}),
            (r'{"s": "a\tb"}', {"s": "a\tb"}),
            (r'{"s": "a\"b"}', {"s": 'a"b'}),
            (r'{"s": "a\\b"}', {"s": "a\\b"}),
            (r'{"s": "a\/b"}', {"s": "a/b"}),
            (r'{"s": "\b\f\r\n\t"}', {"s": "\b\f\r\n\t"}),
            ('{"s": "café \U0001f600"}', {"s": "café \U0001f600"}),  # raw multibyte passthrough
            (r'{"s": "\ud83d\ude00"}', {"s": "\U0001f600"}),  # \u -> bails to AST, combines
        ],
    )
    def test_string_escape_parity_with_json_loads(self, raw, expected):
        # The inline escape decoder must agree with json.loads; \u and any
        # construct it declines still route through the AST path unchanged.
        assert pyrs_yaml.load_jsonc(raw) == json.loads(raw) == expected

    def test_invalid_escape_still_errors(self):
        # `\q` is not a JSON escape: the fast path bails and the AST path raises,
        # matching json.loads.
        with pytest.raises(pyrs_yaml.YamlParseError):
            pyrs_yaml.load_jsonc(r'{"s": "a\qb"}')
        with pytest.raises(ValueError):
            json.loads(r'{"s": "a\qb"}')

    def test_mixed_canonical_stays_on_fast_path(self):
        # floats + simple escapes + raw non-ASCII together: every construct the
        # fast path handles, so the whole doc is built directly, equal to json.loads.
        doc = '{"a": 1.5, "b": "x\\ny\\tz", "c": "café", "d": [2e3, -0.25, true, null]}'
        assert pyrs_yaml.load_jsonc(doc) == json.loads(doc)

    @pytest.mark.parametrize(
        "doc,expected",
        [
            (r'{"s": "\u00e9", "n": 1}', {"s": "\u00e9", "n": 1}),  # unicode escape -> AST
            ('{"a": 1.5 // hi\n}', {"a": 1.5}),  # JSONC comment (strict json.loads rejects)
            (r'{"big": 99999999999999999999999}', {"big": "99999999999999999999999"}),  # >i64 -> source text
        ],
    )
    def test_declined_constructs_fall_back_transparently(self, doc, expected):
        # Each carries a construct the fast path declines; the WHOLE doc must
        # route through the AST path and yield the identical value - never a
        # partial/corrupt result. Guards the #146/#148 fallback invariant.
        assert pyrs_yaml.load_jsonc(doc) == expected

    def test_trailing_content_and_bad_tokens_still_error(self):
        with pytest.raises(pyrs_yaml.YamlParseError):
            pyrs_yaml.load_jsonc("{} extra")
        with pytest.raises(pyrs_yaml.YamlParseError):
            pyrs_yaml.load_jsonc('{"a": }')
        with pytest.raises(pyrs_yaml.YamlParseError):
            pyrs_yaml.load_jsonc("[1,]")  # trailing comma -> AST path rejects (JSONC has no trailing commas)

    def test_duplicate_keys_last_wins_first_position(self):
        got = pyrs_yaml.load_jsonc('{"a": 1, "b": 2, "a": 3}')
        assert got == {"a": 3, "b": 2}
        assert list(got) == ["a", "b"]  # first insertion position kept

    def test_leading_zero_is_rejected_by_ast_path(self):
        # `01` is invalid JSON; the fast path bails and the AST path errors.
        with pytest.raises(pyrs_yaml.YamlParseError):
            pyrs_yaml.load_jsonc("[01]")

    def test_out_of_i64_integer_keeps_existing_string_behavior(self):
        # Pre-existing pyrs behavior (unchanged by the fast path, which bails on
        # out-of-i64 ints): the huge integer is preserved as its source text.
        assert pyrs_yaml.load_jsonc('{"big": 99999999999999999999999}') == {"big": "99999999999999999999999"}


class TestLoadJson:
    """Strict-JSON loader — the `load_*` family counterpart of `load_jsonc`.

    Completes Pillar 1 CLI↔Binding parity: every loader in the family now has
    a strict JSON variant. The contract is *narrower* than `load_jsonc`:
    RFC 8259 grammar only, matching `json.loads` bit-for-bit on canonical
    inputs and raising on every JSONC/JSON5 extension (`//`, `/* */`,
    trailing commas, single quotes, bare `Infinity`/`NaN`, `0x…`).

    The fast path shares `json_fast::try_load` with `load_jsonc`; because
    the scanner bails on every non-canonical byte the widening risk is
    zero — anything the fast path accepts is also strict-valid, and
    anything it declines falls through to `from_json` (STRICT), never
    `from_jsonc`.
    """

    def test_canonical_matches_load_jsonc(self):
        doc = '{"s": "hi", "n": 42, "t": true, "nl": null, "arr": [1, 2, 3]}'
        assert pyrs_yaml.load_json(doc) == pyrs_yaml.load_jsonc(doc)

    @pytest.mark.parametrize(
        "doc",
        [
            '{"a":1,"b":[1,2,3]}',
            "[[1,2],[3,4]]",
            '"hello"',
            "null",
            "true",
            "123",
            "1.5e10",
            "-0.25",
            r'{"k":"a\nb"}',
            '{"k":"café"}',
        ],
    )
    def test_parity_with_json_loads(self, doc):
        assert pyrs_yaml.load_json(doc) == json.loads(doc)

    @pytest.mark.parametrize(
        "doc,label",
        [
            ('{"a":1 // hi\n}', "line-comment"),
            ('{"a":1 /* hi */}', "block-comment"),
            ('{"a":1,}', "trailing-comma-object"),
            ("[1,2,]", "trailing-comma-array"),
            ("{'a':1}", "single-quote"),
            ("Infinity", "bare-Infinity"),
            ("-Infinity", "bare-neg-Infinity"),
            ("NaN", "bare-NaN"),
            ("0x1F", "hex-int"),
            ("+.5", "leading-plus-float"),
            ("5.", "trailing-dot-float"),
        ],
    )
    def test_strict_rejects_jsonc_and_json5_extensions(self, doc, label):
        # Every one of these is accepted by `load_jsonc` / `load_json5` and
        # rejected by strict JSON. `load_json` must side with strictness.
        #
        # Oracle note: Python's `json.loads` is NOT a perfect RFC 8259
        # oracle — its default `allow_nan=True` emits/parsers the three
        # non-standard literals `NaN` / `Infinity` / `-Infinity` (json-py
        # historical behaviour). Our loader is stricter than the stdlib
        # here, matching the spec. For the three tokens we assert only
        # our own rejection; every other case cross-checks `json.loads`.
        with pytest.raises(pyrs_yaml.YamlParseError):
            pyrs_yaml.load_json(doc)
        if label in ("bare-Infinity", "bare-neg-Infinity", "bare-NaN"):
            assert json.loads(doc) != doc  # stdlib accepts — we intentionally do not
        else:
            with pytest.raises(ValueError):
                json.loads(doc)

    @pytest.mark.parametrize(
        "doc,expected",
        [
            (r'{"k":"\u00e9"}', {"k": "\u00e9"}),
            (r'{"k":"\ud83d\ude00"}', {"k": "\U0001f600"}),
            ("[01]", "__raises__"),  # leading zero: json.loads raises
            ('{"a": 007}', "__raises__"),
        ],
    )
    def test_declined_constructs_route_through_ast_strictly(self, doc, expected):
        # `\u` and multi-digit leading-zero ints bail the fast path; the AST
        # route (STRICT `from_json`) either produces the same value as
        # `json.loads` or raises where the stdlib raises.
        if expected == "__raises__":
            with pytest.raises(pyrs_yaml.YamlParseError):
                pyrs_yaml.load_json(doc)
            with pytest.raises(ValueError):
                json.loads(doc)
        else:
            got = pyrs_yaml.load_json(doc)
            assert got == expected == json.loads(doc)

    def test_out_of_i64_int_uses_ast_strict_path(self):
        # >i64 bails the fast path; the AST strict path preserves the same
        # source-text string form `load_jsonc` yields (no widening, no drift).
        assert pyrs_yaml.load_json('{"big": 99999999999999999999999}') == {"big": "99999999999999999999999"}

    def test_trailing_content_and_bad_tokens_still_error(self):
        with pytest.raises(pyrs_yaml.YamlParseError):
            pyrs_yaml.load_json("{} extra")
        with pytest.raises(pyrs_yaml.YamlParseError):
            pyrs_yaml.load_json('{"a": }')
        with pytest.raises(pyrs_yaml.YamlParseError):
            pyrs_yaml.load_json("[1,]")

    def test_duplicate_keys_last_wins_first_position(self):
        got = pyrs_yaml.load_json('{"a": 1, "b": 2, "a": 3}')
        assert got == {"a": 3, "b": 2}
        assert list(got) == ["a", "b"]

    def test_exported_from_package_and_all(self):
        # Pillar 1 completeness guard: `load_json` must be re-exported from
        # `pyrs_yaml` and advertised in `__all__`, alongside load_jsonc /
        # load_json5 / load_toml — otherwise the family parity is only nominal.
        import pyrs_yaml as pkg

        assert hasattr(pkg, "load_json")
        assert "load_json" in pkg.__all__
        for sibling in ("load_jsonc", "load_json5", "load_toml"):
            assert sibling in pkg.__all__


class TestJson5LoadFastPath:
    """`load_json5` shares `json_fast::try_load` with `load_json` and `load_jsonc`.

    Measured on one 123 B canonical document — the same bytes, the same value: 0.473 µs through
    the fast path against 2.063 µs through the AST round-trip, so the one loader in the family
    that never got the shortcut was paying 4.4x for a route its siblings skip. JSON5 is a
    superset of strict JSON, so every document the fast path accepts is valid JSON5 with the
    same resolved value; everything the dialect adds bails the *whole* document — never partway —
    onto the AST path that owns `.5`, `0x…`, `+7`, `Infinity`, single quotes, unquoted keys and
    comments.
    """

    @pytest.mark.parametrize(
        "doc",
        [
            '{"s": "hi", "n": 42, "neg": -7, "z": 0, "t": true, "f": false, "nl": null}',
            '{"arr": [1, 2, 3], "obj": {"k": "v"}}',
            "[[1,2],[3,4]]",
            '"hello"',
            "null",
            "123",
            "1.5e10",
            "-0.25",
            "1.0",
            '{"k": "café"}',
            r'{"esc": "a\nb"}',
        ],
    )
    def test_canonical_subset_agrees_with_both_authorities(self, doc):
        pyjson5 = pytest.importorskip("pyjson5", reason="reference JSON5 parser not installed")
        # `json.loads` is strict JSON's authority, `pyjson5` is JSON5's; on canonical bytes they
        # agree, so the accepted subset has exactly one value to match — whichever path built it.
        assert pyrs_yaml.load_json5(doc) == json.loads(doc) == pyjson5.loads(doc)

    def test_duplicate_keys_keep_the_siblings_resolution(self):
        doc = '{"a": 1, "b": 2, "a": 3}'
        got = pyrs_yaml.load_json5(doc)
        assert got == {"a": 3, "b": 2}
        assert list(got) == ["a", "b"]
        assert got == pyrs_yaml.load_json(doc)

    def test_out_of_range_int_still_bails_to_the_ast_path(self):
        # >i64 is outside what the fast path builds, so the documented source-text form survives
        # the reroute — and `load_json`, which always bails here, says the same thing.
        doc = '{"big": 99999999999999999999999}'
        assert pyrs_yaml.load_json5(doc) == {"big": "99999999999999999999999"} == pyrs_yaml.load_json(doc)

    @pytest.mark.parametrize(
        "doc",
        [
            "{server: {host: '0.0.0.0', port: 8080}}",
            '{"a": 1, /* note */ "b": 2}',
            "[1, 2, 3,]",
            r'{"esc": "aA"}',
        ],
    )
    def test_dialect_forms_still_reach_the_ast_parser(self, doc):
        pyjson5 = pytest.importorskip("pyjson5", reason="reference JSON5 parser not installed")
        assert pyrs_yaml.load_json5(doc) == pyjson5.loads(doc)

    def test_one_dialect_byte_moves_the_whole_document_off_the_fast_path(self):
        # The fast path accepts `1.5e10` on its own; the hex beside it has to take the entire
        # document to the AST parser, so the two spellings resolve under one path and cannot
        # drift apart — which is the fallback claim, not a comment about style.
        assert pyrs_yaml.load_json5('{"e": 1.5e10, "hex": 0xFF}') == {"e": 15000000000.0, "hex": 255}

    def test_json5_number_family_still_resolves_after_the_probe(self):
        pyjson5 = pytest.importorskip("pyjson5", reason="reference JSON5 parser not installed")
        doc = '{"hex": 0xFF, "lead": .5, "plus": +7}'
        assert pyrs_yaml.load_json5(doc) == {"hex": 255, "lead": 0.5, "plus": 7} == pyjson5.loads(doc)


class TestLoadJsonLines:
    """`load_json_lines` — the line-delimited (NDJSON / JSON Lines) value iterator.

    The engine has described one document per line since #599 (`pyrs_json::parse_documents`); this
    is the Python surface over that contract, so what is pinned here is what only shows at this
    tier: each value equals what `load_json` returns for the same line, the stream is walked as it
    is consumed rather than up front, and a refusal names its own line and stays on it rather than
    moving past it.
    """

    def test_each_value_is_what_load_json_gives_for_that_line(self):
        lines = ['{"i": 0}', "[1, 2, 3]", '"text"', "null", "-0.25", '{"k": "名字"}']
        text = "\n".join(lines) + "\n"
        assert list(pyrs_yaml.load_json_lines(text)) == [pyrs_yaml.load_json(line) for line in lines]

    @pytest.mark.parametrize(
        "line",
        [
            '{"s": "hi", "n": 42, "t": true, "nl": null}',
            "[[1,2],[3,4]]",
            '"\\u00e9"',
            "1.5e10",
            "123",
        ],
    )
    def test_parity_with_json_loads_line_by_line(self, line):
        # The same record twice, so the per-line route is exercised more than once per case.
        assert list(pyrs_yaml.load_json_lines(f"{line}\n{line}\n")) == [json.loads(line)] * 2

    def test_the_stream_is_walked_as_it_is_consumed(self):
        # Laziness is the surface's point: a caller that stops early never meets - or pays for - a
        # record further down, so the malformed last line stays invisible until it is reached.
        stream = pyrs_yaml.load_json_lines('{"a": 1}\n{"b": 2}\nnot json at all\n')
        assert next(stream) == {"a": 1}
        assert next(stream) == {"b": 2}
        with pytest.raises(pyrs_yaml.YamlParseError):
            next(stream)

    def test_a_refusal_names_its_line_and_does_not_move_past_it(self):
        stream = pyrs_yaml.load_json_lines('{"a": 1}\n \t\n{"b": 2}\n')
        assert next(stream) == {"a": 1}
        for _ in range(2):
            with pytest.raises(pyrs_yaml.YamlParseError, match="line 2"):
                next(stream)

    def test_a_value_that_needs_the_next_line_is_refused(self):
        # Valid JSON as one document, but line 1 leaves the object open: a record this format does
        # not define, so neither line is served.
        with pytest.raises(pyrs_yaml.YamlParseError, match="line 1"):
            list(pyrs_yaml.load_json_lines('{"a": 1,\n"b": 2}\n'))

    def test_crlf_reads_like_lf(self):
        assert list(pyrs_yaml.load_json_lines('{"a": 1}\r\n[2]\r\n')) == [{"a": 1}, [2]]

    def test_no_final_break_adds_no_empty_record(self):
        assert list(pyrs_yaml.load_json_lines('{"a": 1}\n{"b": 2}')) == [{"a": 1}, {"b": 2}]
        # A file ending in two breaks does have a blank last line, and the blank is refused.
        with pytest.raises(pyrs_yaml.YamlParseError, match="line 2"):
            list(pyrs_yaml.load_json_lines('{"a": 1}\n\n'))

    def test_empty_input_yields_nothing(self):
        assert list(pyrs_yaml.load_json_lines("")) == []

    def test_later_lines_keep_their_numbering_over_multi_byte_text(self):
        # Line numbers count lines, not bytes, so a record's position must not drift because an
        # earlier value was written in characters wider than one byte.
        with pytest.raises(pyrs_yaml.YamlParseError, match="line 3"):
            list(pyrs_yaml.load_json_lines('{"k": "名字"}\n{"k": "值"}\n{oops}\n'))

    def test_strict_rejects_the_dialect_extensions_on_every_line(self):
        # Nothing the iterator accepts is wider than what `load_json` accepts for that line: both
        # routes are asked, so a widening in the line walk is a failure rather than a belief.
        for line in ["// note", "{'a': 1}", '{"a": 1,}', "Infinity", "0xFF", "[1,]"]:
            with pytest.raises(pyrs_yaml.YamlParseError):
                list(pyrs_yaml.load_json_lines(f"{line}\n"))
            with pytest.raises(pyrs_yaml.YamlParseError):
                pyrs_yaml.load_json(line)

    def test_iterator_protocol_and_type(self):
        stream = pyrs_yaml.load_json_lines('{"a": 1}\n')
        assert isinstance(stream, pyrs_yaml.JsonLines)
        assert iter(stream) is stream
        assert next(stream) == {"a": 1}
        with pytest.raises(StopIteration):
            next(stream)
        assert list(stream) == []

    def test_one_line_is_the_whole_document(self):
        doc = '{"a": [1, 2.5, true], "b": "café"}'
        assert list(pyrs_yaml.load_json_lines(doc)) == [pyrs_yaml.load_json(doc)]


class TestLoadJsonDuplicateKeys:
    """The opt-in rejection lives in the strict parser, not in a second scan."""

    def test_repeated_member_name_is_rejected(self):
        with pytest.raises(pyrs_yaml.YamlDuplicateKeyError, match="key"):
            pyrs_yaml.load_json('{"key":1,"key":2}', duplicate_keys="error")

    def test_names_are_compared_after_escape_decoding(self):
        with pytest.raises(pyrs_yaml.YamlDuplicateKeyError, match="key"):
            pyrs_yaml.load_json('{"key":1,"\\u006bey":2}', duplicate_keys="error")
        assert pyrs_yaml.load_json('{"key":1,"other":2}', duplicate_keys="error") == {
            "key": 1,
            "other": 2,
        }

    def test_nested_objects_are_checked_but_sibling_objects_are_not(self):
        with pytest.raises(pyrs_yaml.YamlDuplicateKeyError, match="k"):
            pyrs_yaml.load_json('{"a":1,"outer":{"k":1,"k":2}}', duplicate_keys="error")
        doc = '{"a":{"k":1},"b":{"k":2}}'
        assert pyrs_yaml.load_json(doc, duplicate_keys="error") == {"a": {"k": 1}, "b": {"k": 2}}

    @pytest.mark.parametrize("doc", ["{key:1}", '{"key":1,}', '{"key":1} // c'])
    def test_only_the_error_policy_is_asked_to_reject(self, doc):
        # These are grammar failures, not duplicate-key findings: the contract
        # keeps the JSON parse-error mapping for every non-duplicate ParseError.
        with pytest.raises(pyrs_yaml.YamlParseError) as caught:
            pyrs_yaml.load_json(doc, duplicate_keys="error")
        assert type(caught.value) is pyrs_yaml.YamlParseError
        assert "duplicate key" not in str(caught.value)

    def test_non_duplicate_parse_errors_keep_the_json_mapping(self):
        """Guard MaxDepthExceeded -> YamlParseError, not the generic mapper.

        The exception *type* is the observable contract: the i18n key
        `json-parse-error` is only a lookup key and never appears in str(exc).
        Replacing load_json's explicit match with `parse_error_to_py_err`
        would turn this into YamlMaxDepthError, so this assertion catches that
        mapping drift without depending on message text.
        """
        deep = "[" * 1500 + "0" + "]" * 1500
        with pytest.raises(pyrs_yaml.YamlParseError) as caught:
            pyrs_yaml.load_json(deep, duplicate_keys="error")
        assert type(caught.value) is pyrs_yaml.YamlParseError

    def test_default_and_other_policies_keep_last_wins(self):
        doc = '{"a":1,"b":2,"a":3}'
        for policy in (None, "as_is", "last_wins"):
            result = pyrs_yaml.load_json(doc, duplicate_keys=policy)
            assert result == {"a": 3, "b": 2}
            assert list(result) == ["a", "b"]
        # `first_wins` is the one value that changes: same first position, first value.
        result = pyrs_yaml.load_json(doc, duplicate_keys="first_wins")
        assert result == {"a": 1, "b": 2}
        assert list(result) == ["a", "b"]

    def test_the_opt_in_route_is_one_parse_without_an_event_walk(self):
        source = (pathlib.Path(__file__).resolve().parent.parent / "crates/pyrs-yaml/src/py/functions.rs").read_text(
            encoding="utf-8"
        )
        start = source.index("pub(crate) fn load_json(")
        body = source[start : source.index("\n#[pyfunction]", start)]
        assert "fast_eligible" in body, "the fast path is policy-gated, not flag-gated"
        assert body.count("from_json_with_options(") == 1, "one strict parse, no second scan"
        assert "parse_stream" not in body, "duplicate rejection must not use the event stream"


class TestJsonFamilyDuplicateKeys:
    """AC1-AC8: the three loaders answer all four policies after one parse."""

    LOADERS = (pyrs_yaml.load_json, pyrs_yaml.load_jsonc, pyrs_yaml.load_json5)
    QUIET = (None, "as_is", "last_wins")

    @pytest.mark.parametrize("loader", LOADERS)
    @pytest.mark.parametrize("policy", QUIET)
    def test_last_wins_is_the_dialect_default(self, loader, policy):
        result = loader('{"a":1,"b":2,"a":3}', duplicate_keys=policy)
        assert result == {"a": 3, "b": 2}
        assert list(result) == ["a", "b"]

    @pytest.mark.parametrize("loader", LOADERS)
    def test_first_wins_keeps_the_first_value_at_the_first_position(self, loader):
        result = loader('{"a":1,"b":2,"a":3}', duplicate_keys="first_wins")
        assert result == {"a": 1, "b": 2}
        assert list(result) == ["a", "b"]

    @pytest.mark.parametrize("loader", LOADERS)
    def test_error_reports_the_decoded_name(self, loader):
        with pytest.raises(pyrs_yaml.YamlDuplicateKeyError) as caught:
            loader('{"key":1,"\\u006bey":2}', duplicate_keys="error")
        assert type(caught.value) is pyrs_yaml.YamlDuplicateKeyError
        assert "key" in str(caught.value)

    @pytest.mark.parametrize("loader", LOADERS)
    def test_as_is_never_refuses_and_matches_last_wins(self, loader):
        doc = '{"k":1,"k":2}'
        assert loader(doc, duplicate_keys="as_is") == loader(doc, duplicate_keys="last_wins")

    @pytest.mark.parametrize("loader", LOADERS)
    @pytest.mark.parametrize(
        "policy,expected",
        [
            ("error", None),
            ("first_wins", {"key": 1}),
            ("last_wins", {"key": 2}),
            ("as_is", {"key": 2}),
        ],
    )
    def test_escaped_names_are_compared_after_decoding(self, loader, policy, expected):
        doc = '{"key":1,"\\u006bey":2}'
        if policy == "error":
            with pytest.raises(pyrs_yaml.YamlDuplicateKeyError):
                loader(doc, duplicate_keys=policy)
        else:
            assert loader(doc, duplicate_keys=policy) == expected

    @pytest.mark.parametrize("policy", ["error", "first_wins", "last_wins"])
    def test_json5_escape_and_identifier_forms_name_one_key(self, policy):
        docs = [
            "{key:1,'\\x6bey':2}",
            '{key:1,"\\u006bey":2}',
            "{'key':1,key:2}",
        ]
        for doc in docs:
            if policy == "error":
                with pytest.raises(pyrs_yaml.YamlDuplicateKeyError):
                    pyrs_yaml.load_json5(doc, duplicate_keys=policy)
            else:
                expected = {"key": 1 if policy == "first_wins" else 2}
                assert pyrs_yaml.load_json5(doc, duplicate_keys=policy) == expected, doc

    @pytest.mark.parametrize("loader", LOADERS)
    def test_nested_objects_are_checked_but_siblings_are_not(self, loader):
        nested = '{"a":1,"outer":{"k":1,"k":2}}'
        with pytest.raises(pyrs_yaml.YamlDuplicateKeyError, match="k"):
            loader(nested, duplicate_keys="error")
        assert loader(nested, duplicate_keys="first_wins") == {"a": 1, "outer": {"k": 1}}
        assert loader(nested, duplicate_keys="last_wins") == {"a": 1, "outer": {"k": 2}}
        siblings = '{"a":{"k":1},"b":{"k":2}}'
        for policy in ("error", "first_wins", "last_wins", "as_is"):
            assert loader(siblings, duplicate_keys=policy) == {"a": {"k": 1}, "b": {"k": 2}}

    @pytest.mark.parametrize("policy", [None, "as_is", "error", "last_wins", "first_wins"])
    @pytest.mark.parametrize("doc", ["{key:1}", '{"a":1,}', '{"a":1} // c'])
    def test_strict_grammar_is_unchanged_by_any_policy(self, doc, policy):
        with pytest.raises(pyrs_yaml.YamlParseError) as caught:
            pyrs_yaml.load_json(doc, duplicate_keys=policy)
        assert type(caught.value) is pyrs_yaml.YamlParseError

    @pytest.mark.parametrize("policy", [None, "as_is", "error", "last_wins", "first_wins"])
    def test_jsonc_keeps_its_comment_and_trailing_comma_boundary(self, policy):
        assert pyrs_yaml.load_jsonc('{"a":1, /* c */ "b":2}', duplicate_keys=policy) == {
            "a": 1,
            "b": 2,
        }
        with pytest.raises(pyrs_yaml.YamlParseError):
            pyrs_yaml.load_jsonc('{"a":1,}', duplicate_keys=policy)

    @pytest.mark.parametrize("policy", [None, "as_is", "error", "last_wins", "first_wins"])
    def test_json5_extensions_are_still_accepted(self, policy):
        assert pyrs_yaml.load_json5("{a:1,'b':2,/*c*/ d:3,}", duplicate_keys=policy) == {
            "a": 1,
            "b": 2,
            "d": 3,
        }
        numbers = pyrs_yaml.load_json5("{hex:0x1F,plus:+7,inf:Infinity,nan:NaN,lead:.5}", duplicate_keys=policy)
        assert numbers["hex"] == 31 and numbers["plus"] == 7 and numbers["lead"] == 0.5
        assert numbers["inf"] == float("inf") and math.isnan(numbers["nan"])

    @pytest.mark.parametrize("loader", LOADERS)
    @pytest.mark.parametrize("policy", [None, "as_is", "error", "last_wins", "first_wins"])
    def test_non_duplicate_errors_keep_the_exact_parse_error_type(self, loader, policy):
        deep = "[" * 1500 + "0" + "]" * 1500
        with pytest.raises(pyrs_yaml.YamlParseError) as caught:
            loader(deep, duplicate_keys=policy)
        assert type(caught.value) is pyrs_yaml.YamlParseError

    @pytest.mark.parametrize("loader", LOADERS)
    def test_unknown_policy_lists_all_four_values(self, loader):
        with pytest.raises(pyrs_yaml.YamlParseError) as caught:
            loader('{"a":1}', duplicate_keys="typo")
        assert type(caught.value) is pyrs_yaml.YamlParseError
        assert "as_is, error, last_wins or first_wins" in str(caught.value)

    @pytest.mark.parametrize("loader", LOADERS)
    @pytest.mark.parametrize("policy", [None, "as_is", "error", "last_wins", "first_wins"])
    def test_fast_path_and_ast_fallback_agree(self, loader, policy):
        canonical = loader('{"a":1,"b":2}', duplicate_keys=policy)
        # A Unicode escape forces the AST reader even for the quiet policies.
        fallback = loader('{"\\u0061":1,"b":2}', duplicate_keys=policy)
        assert fallback == canonical

    def test_noted_key_split_is_a_duplicate_under_error_and_first_wins(self):
        # The comment splits the two key nodes, so only the close-time fold can
        # see the repeat. This was silently last-wins before the policy hook.
        doc = '{"a":1, /*c*/ "a":2}'
        with pytest.raises(pyrs_yaml.YamlDuplicateKeyError, match="a"):
            pyrs_yaml.load_jsonc(doc, duplicate_keys="error")
        assert pyrs_yaml.load_jsonc(doc, duplicate_keys="first_wins") == {"a": 1}
        assert pyrs_yaml.load_jsonc(doc) == {"a": 2}

    def test_source_keeps_the_policy_out_of_the_hot_path(self):
        project = pathlib.Path(__file__).resolve().parent.parent
        engine = (project / "crates/pyrs-json/src/parser.rs").read_text(encoding="utf-8")
        assert "refuses()" not in engine
        assert "JsonDuplicateKeys" in engine
        source = (project / "crates/pyrs-yaml/src/py/functions.rs").read_text(encoding="utf-8")
        for name in ("load_json", "load_jsonc", "load_json5"):
            start = source.index(f"pub(crate) fn {name}(")
            body = source[start : source.index("\n#[pyfunction]", start)]
            assert "fast_eligible" in body, f"{name} must gate its byte fast path"
            assert "JsonDuplicateKeys::Error | JsonDuplicateKeys::FirstWins" in body
            assert body.count("from_json_with_options(") == 1, f"{name}: one parse only"
            assert body.count("json_load_error") == 1, f"{name}: shared error mapping"
            assert "parse_stream" not in body
        json5_body = source[
            source.index("pub(crate) fn load_json5(") : source.index(
                "\n#[pyfunction]", source.index("pub(crate) fn load_json5(")
            )
        ]
        assert json5_body.count("json_fast::try_load") == 1
        assert json5_body.count("json5_fast::try_load") == 1


class TestDuplicateKeyDiagnostics:
    """Every JSON dialect reports the same structured refusal on the error policy."""

    @pytest.mark.parametrize(
        ("loader", "doc", "path", "col"),
        [
            (
                pyrs_yaml.load_json,
                '{"outer":{"k":1,"k":2}}',
                "$.outer.k",
                16,
            ),
            (
                pyrs_yaml.load_jsonc,
                '{"outer":{"k":1,"k":2}}',
                "$.outer.k",
                16,
            ),
            (
                pyrs_yaml.load_json5,
                "{\"outer\":{k:1,'k':2}}",
                "$.outer.k",
                14,
            ),
        ],
        ids=["json", "jsonc", "json5"],
    )
    def test_nested_duplicate_has_path_and_position(self, loader, doc, path, col):
        with pytest.raises(pyrs_yaml.YamlDuplicateKeyError) as exc_info:
            loader(doc, duplicate_keys="error")
        exc = exc_info.value
        assert str(exc) == "duplicate key: k"
        assert exc.path == path
        assert exc.line == 0
        assert exc.col == col
        assert type(exc) is pyrs_yaml.YamlDuplicateKeyError

    def test_comment_fold_keeps_path_and_uses_object_end_position(self):
        with pytest.raises(pyrs_yaml.YamlDuplicateKeyError) as exc_info:
            pyrs_yaml.load_jsonc('{"outer":{"a":1, /*c*/ "a":2}}', duplicate_keys="error")
        exc = exc_info.value
        assert exc.path == "$.outer.a"
        assert (exc.line, exc.col) == (0, 28)
