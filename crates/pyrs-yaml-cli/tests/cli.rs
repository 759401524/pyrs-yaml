//! End-to-end tests over the built `pyq` binary (CARGO_BIN_EXE_ harness).
//! Pins the behaviors smoke-tested at introduction: comment preservation,
//! JSON key order, scalar resolution parity with to_dict, INI/TOML import
//! and process exit codes.

use std::io::Write;
use std::process::{Command, Stdio};

fn pyq() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pyq"))
}

fn run(args: &[&str]) -> (Option<i32>, String, String) {
    let out = pyq().args(args).output().expect("pyq failed to spawn");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn run_with_stdin(args: &[&str], input: &str) -> (Option<i32>, String, String) {
    let mut child = pyq()
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("pyq failed to spawn");
    // A CLI that refuses its arguments exits before it reads, so the write below
    // can legitimately fail with EPIPE - and `to_json_dialect_flags_conflict`
    // depends on exactly that refusal. Panicking here made that test a race: it
    // passed when the child happened to block on stdin and reddened `msrv-check`
    // when it did not (Os { code: 32, kind: BrokenPipe }). Nothing is being
    // tolerated away, because the assertions on the exit code and stderr still
    // have to hold; and taking the handle closes it before the wait, so a child
    // that does read sees end-of-file instead of hanging.
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input.as_bytes());
    }
    let out = child.wait_with_output().expect("pyq failed");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// A scratch dir no other test in this process shares: the harness runs tests on threads, and
/// `fs::write` truncates before it writes.
fn fixture_dir(prefix: &str) -> std::path::PathBuf {
    static SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let serial = SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("{prefix}-{}-{serial}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn fmt_preserves_comments_and_order() {
    let (code, out, err) = run_with_stdin(&["fmt", "-"], "a: 1  # keep\nb:\n  - x\n  - y\n");
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "a: 1  # keep\nb:\n  - x\n  - y\n");
}

#[test]
fn get_resolves_paths_with_negative_index() {
    let yaml = "servers:\n  - host: a\n  - host: b\n";
    let (_, out, _) = run_with_stdin(&["get", ".servers[-1].host", "-"], yaml);
    assert_eq!(out, "b\n");
}

#[test]
fn single_dot_is_the_whole_document() {
    let (code, out, err) = run_with_stdin(&["get", "."], "a: 1\nb: two\n");
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "a: 1\nb: two\n");
}

#[test]
fn wildcard_streams_all_matches_as_yaml_docs() {
    let (code, out, err) = run_with_stdin(&["get", ".a.*"], "a:\n  x: 1\n  y: two\n");
    assert_eq!(code, Some(0), "{err}");
    // one document per match, mapping key order preserved
    assert_eq!(out, "---\n1\n---\ntwo\n");
}

#[test]
fn verbs_pipeline_select_sort_unique_slice() {
    let doc =
        "s:\n  - {name: c, port: 1800}\n  - {name: a, port: 900}\n  - {name: b, port: 1500}\n";
    // select gates the stream, sort orders it, --json streams one value/line
    let (code, out, err) = run_with_stdin(
        &[
            "get",
            ".s[*]",
            "--select",
            "port >= 1000",
            "--sort-by",
            "name",
            "--json",
            "-",
        ],
        doc,
    );
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(
        out,
        "{\n  \"name\": \"b\",\n  \"port\": 1500\n}\n{\n  \"name\": \"c\",\n  \"port\": 1800\n}\n"
    );
    // desc reverses, take slices
    let (_, out, _) = run_with_stdin(
        &[
            "get",
            ".s[*]",
            "--sort-by",
            "name",
            "--desc",
            "--take",
            "1",
            "--json",
            "-",
        ],
        doc,
    );
    assert_eq!(out, "{\n  \"name\": \"c\",\n  \"port\": 1800\n}\n");
}

#[test]
fn verbs_join_and_errors() {
    let (_, out, _) = run_with_stdin(
        &["get", ".s[*]", "--join", ",", "--raw", "-"],
        "s:\n  - one\n  - two\n",
    );
    assert_eq!(out, "one,two\n");
    // join over mappings is rejected
    let (code, _, err) = run_with_stdin(&["get", ".s[*]", "--join", ",", "-"], "s:\n  - {a: 1}\n");
    assert_eq!(code, Some(1));
    assert!(err.contains("--join needs an all-scalar stream"), "{err}");
    // unparseable predicate
    let (code, _, err) = run_with_stdin(&["get", ".s[*]", "--select", "bogus", "-"], "s: []\n");
    assert_eq!(code, Some(1));
    assert!(err.contains("invalid predicate: bogus"), "{err}");
    // filters emptied the stream: distinct from a plain path miss
    let (code, _, err) = run_with_stdin(
        &["get", ".s[*]", "--select", "port > 1000", "-"],
        "s:\n  - {port: 1}\n",
    );
    assert_eq!(code, Some(1));
    assert!(err.contains("no matches after filters: .s[*]"), "{err}");
}

#[test]
fn wildcard_json_streams_one_value_per_line() {
    let (code, out, err) = run_with_stdin(
        &["get", ".servers[*].port", "--json"],
        "servers:\n  - port: 1\n  - port: 2\n",
    );
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "1\n2\n");
}

#[test]
fn to_json_preserves_key_order_and_types() {
    // Input via YAML (superset): order and typed values must survive.
    let yaml = "z: 1\na: \"two\"\nm: {k: [1, null, true]}\n";
    let (_, out, _) = run_with_stdin(&["to-json", "-"], yaml);
    let compact: String = out
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '\n')
        .collect();
    assert_eq!(
        compact, r#"{"z":1,"a":"two","m":{"k":[1,null,true]}}"#,
        "{out}"
    );
}

#[test]
fn json_input_roundtrips_unchanged() {
    let doc = r#"{"k": "true", "n": 42, "deep": {"arr": [1, null]}}"#;
    let (_, out, _) = run_with_stdin(&["to-json", "--input", "json", "-"], doc);
    let compact: String = out.chars().filter(|c| !c.is_whitespace()).collect();
    assert_eq!(compact, doc.replace(' ', ""));
}

#[test]
fn from_toml_emits_yaml_with_minimal_quoting() {
    let (_, out, err) = run_with_stdin(&["from-toml", "-"], "s = \"true\"\nport = 42\nn = 7\n");
    // Minimal, not blanket: `port` needs nothing and is plain. Two things do need
    // quotes, because an unquoted spelling would be a *different value* to a YAML
    // reader - `s`'s TOML string `"true"`, and the key `n`, which YAML 1.1 types as a
    // bool/null. A conversion may not change what a document means, so a key is quoted
    // by exactly the rule a value is.
    assert_eq!(out, "s: \"true\"\nport: 42\n\"n\": 7\n", "{err}");
}

#[test]
fn from_ini_keeps_values_as_strings() {
    let (_, out, _) = run_with_stdin(&["from-ini", "-"], "[srv]\nHost = 127.0.0.1\nPort = 8080\n");
    assert_eq!(
        out,
        "srv:\n  \"Host\": \"127.0.0.1\"\n  \"Port\": \"8080\"\n"
    );
}

#[test]
fn raw_flag_prints_bare_scalar() {
    let (_, out, _) = run_with_stdin(&["get", "--raw", ".a", "-"], "a: hello\n");
    assert_eq!(out, "hello\n");
}

#[test]
fn file_extension_drives_auto_input_format() {
    // A .toml path must be ingested as TOML without --input; also covers
    // the file-argument path of the harness (run()).
    let dir = fixture_dir("pyq");
    let f = dir.join("cfg.toml");
    std::fs::write(&f, "x = 1\n").unwrap();
    let (code, out, err) = run(&["to-json", f.to_str().unwrap()]);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, Some(0), "{err}");
    let compact: String = out.chars().filter(|c| !c.is_whitespace()).collect();
    assert_eq!(compact, r#"{"x":1}"#);
}

#[test]
fn missing_path_exits_nonzero() {
    let (code, _, err) = run_with_stdin(&["get", ".nope", "-"], "a: 1\n");
    assert_eq!(code, Some(1));
    // get reports the jq-style unified wording with the full path
    assert!(err.contains("path not found: .nope"), "{err}");
}

#[test]
fn to_toml_rejects_null_with_stable_message() {
    let (code, _, err) = run_with_stdin(&["to-toml", "-"], "k: null\n");
    assert_eq!(code, Some(1));
    assert!(err.contains("toml-cannot-represent-null"), "{err}");
}

#[test]
fn set_overwrites_value_and_keeps_comments() {
    let input = "a: 1  # keep\nb:\n  c: 2\n";
    let (_, out, err) = run_with_stdin(&["set", ".b.c", "99", "-"], input);
    assert_eq!(out, "a: 1  # keep\nb:\n  c: 99\n", "{err}");
}

#[test]
fn set_parses_typed_and_structured_values() {
    // Round-trip style fidelity: the value's own source style is kept,
    // exactly like `fmt` preserves layout.
    let (_, out, _) = run_with_stdin(&["set", ".x", "[1, two]", "-"], "x: 0\n");
    assert_eq!(out, "x: [1, two]\n");
    // quoted YAML value stays a string through the round-trip
    let (_, out, _) = run_with_stdin(&["set", ".x", "\"true\"", "-"], "x: 0\n");
    assert_eq!(out, "x: \"true\"\n");
}

#[test]
fn create_missing_grows_intermediate_mappings() {
    let (_, out, err) =
        run_with_stdin(&["set", "--create-missing", ".a.b.c", "1", "-"], "top: 0\n");
    assert_eq!(out, "top: 0\na:\n  b:\n    c: 1\n", "{err}");
    // without the flag the missing intermediate errors
    let (code, _, err) = run_with_stdin(&["set", ".a.b.c", "1", "-"], "top: 0\n");
    assert_eq!(code, Some(1), "{err}");
}

#[test]
fn set_replaces_whole_document_at_root() {
    // Flow input keeps flow style on output (round-trip fidelity).
    let (_, out, _) = run_with_stdin(&["set", "$", "{a: 1}", "-"], "old: stuff\n");
    assert_eq!(out, "{a: 1}\n");
    // block-style replacement value emits block
    let (_, out, _) = run_with_stdin(&["set", "$", "a: 1", "-"], "old: stuff\n");
    assert_eq!(out, "a: 1\n");
}

#[test]
fn delete_key_and_negative_index() {
    let input = "a: 1\nb: 2\nlist:\n  - x\n  - y\n";
    let (_, out, _) = run_with_stdin(&["delete", ".a", "-"], input);
    assert_eq!(out, "b: 2\nlist:\n  - x\n  - y\n");
    let (_, out, _) = run_with_stdin(&["delete", ".list[-2]", "-"], input);
    assert_eq!(out, "a: 1\nb: 2\nlist:\n  - y\n");
}

#[test]
fn delete_missing_key_exits_nonzero() {
    let (code, _, err) = run_with_stdin(&["delete", ".nope", "-"], "a: 1\n");
    assert_eq!(code, Some(1));
    assert!(err.contains("path not found: .nope"), "{err}");
}

#[test]
fn sort_keys_root_and_path() {
    let (code, out, err) = run_with_stdin(&["sort-keys", "$", "-"], "b: 2\na:\n  z: 1\n  y: 2\n");
    assert_eq!(code, Some(0), "{err}");
    // one level: root sorted, nested mapping keeps its order
    assert_eq!(out, "a:\n  z: 1\n  y: 2\nb: 2\n");
    let (_, out, _) = run_with_stdin(&["sort-keys", ".a", "-"], "b: 2\na:\n  z: 1\n  y: 2\n");
    assert_eq!(out, "b: 2\na:\n  y: 2\n  z: 1\n");
}

#[test]
fn sort_keys_preserves_comments() {
    let (code, out, err) = run_with_stdin(&["sort-keys", "$", "-"], "# note\nz: 1\na: 2\n");
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "# note\na: 2\nz: 1\n");
}

#[test]
fn completion_emits_usable_scripts() {
    for shell in ["bash", "zsh", "fish", "powershell"] {
        let (code, out, err) = run(&["completion", shell]);
        assert_eq!(code, Some(0), "{shell}: {err}");
        assert!(out.contains("pyq"), "{shell} script should name the binary");
    }
    let (code, _, err) = run(&["completion", "ksh"]);
    assert_eq!(code, Some(2));
    assert!(err.contains("invalid value"), "{err}");
}

#[test]
fn rename_keeps_value_and_comments() {
    let (code, out, err) = run_with_stdin(&["rename", ".a", "b", "-"], "a: 1  # keep\n");
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "b: 1  # keep\n");
}

#[test]
fn move_relocates_subtree_to_existing_destination() {
    let doc = "a:\n  x: 1\nb:\n  y: 2\n";
    let (code, out, err) = run_with_stdin(&["move", ".a.x", ".b.x", "-"], doc);
    assert_eq!(code, Some(0), "{err}");
    // both splice units land: destination gains the node, the source line
    // disappears leaving `a:` (batch fix in move_path)
    assert_eq!(out, "a:\nb:\n  y: 2\n  x: 1\n");
}

#[test]
fn append_and_insert_sequences() {
    let doc = "s:\n  - one\n  - two\n";
    let (_, out, _) = run_with_stdin(&["append", ".s", "three", "-"], doc);
    assert_eq!(out, "s:\n  - one\n  - two\n  - three\n");
    let (_, out, _) = run_with_stdin(&["insert", ".s", "1", "zero", "-"], doc);
    assert_eq!(out, "s:\n  - one\n  - zero\n  - two\n");
}

#[test]
fn validate_reports_parse_failures() {
    let (code, out, _) = run_with_stdin(&["validate", "-"], "a: 1\n");
    assert_eq!(code, Some(0));
    assert_eq!(out, "ok\n");
    let (code, _, err) = run_with_stdin(&["validate", "-"], "b: [1,\n");
    assert_eq!(code, Some(1));
    assert!(err.contains("unclosed bracket"), "{err}");

    // The rule-language schema flag was retired with the validator; pyq only checks syntax.
    let (code, _, _) = run_with_stdin(&["validate", "--schema", "rules.yaml", "-"], "a: 1\n");
    assert_eq!(code, Some(2));
}

#[test]
fn frontmatter_extracts_yaml_and_splits_body() {
    let dir = fixture_dir("pyq-fm");
    let page = dir.join("page.md");
    let body = dir.join("body.md");
    std::fs::write(&page, "---\ntitle: Hi\ntags: [a, b]\n---\n# Body here\n").unwrap();
    let (code, out, err) = run(&[
        "frontmatter",
        page.to_str().unwrap(),
        "--body-out",
        body.to_str().unwrap(),
    ]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "title: Hi\ntags: [a, b]\n");
    assert_eq!(std::fs::read_to_string(&body).unwrap(), "# Body here\n");
    // a plain YAML file has no front matter
    let (code, _, err) = run_with_stdin(&["frontmatter", "-"], "a: 1\n");
    assert_eq!(code, Some(1));
    assert!(err.contains("no front matter"), "{err}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn all_docs_get_streams_matches_and_skips_misses() {
    let stream = "---\nname: doc1\n---\nname: doc2\n---\nother: x\n";
    let (code, out, err) = run_with_stdin(&["get", ".name", "-A", "-"], stream);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "---\ndoc1\n---\ndoc2\n");
    // fmt -A normalizes every document
    let (_, out, _) = run_with_stdin(&["fmt", "-A", "-"], "---\nb: 1\n---\na: 2\n");
    assert_eq!(out, "---\nb: 1\n---\na: 2\n");
}

#[test]
fn all_docs_set_edits_every_hit_and_pins_the_rest() {
    let stream = "---\nname: one\nweird:   1\n---\nname: two\n";
    let (code, out, err) = run_with_stdin(&["set", "-A", ".tag", "9", "-"], stream);
    assert_eq!(code, Some(0), "{err}");
    // doc 0 keeps its odd spacing verbatim around the spliced line
    assert!(out.contains("name: one\nweird:   1\ntag: 9"), "{out:?}");
    assert!(out.contains("name: two\ntag: 9"), "{out:?}");
    // the stream still round-trips as two documents with both edits
    let (_, check, _) = run_with_stdin(&["get", ".tag", "-A", "--json", "-"], &out);
    assert_eq!(check, "9\n9\n");
}

#[test]
fn all_docs_delete_skips_docs_without_the_path() {
    let stream = "---\na: 1\nkeep: y\n---\nb: 2\n";
    let (code, out, err) = run_with_stdin(&["delete", "-A", ".a", "-"], stream);
    assert_eq!(code, Some(0), "{err}");
    // doc 1 edited (last-key removal renders {} like single-doc), doc 2
    // byte-identical including its separator prelude
    assert!(out.contains("keep: y\n"), "{out:?}");
    assert!(out.contains("---\nb: 2\n"), "{out:?}");
    // all-miss is still an error
    let (code, _, err) = run_with_stdin(&["delete", "-A", ".zzz", "-"], stream);
    assert_eq!(code, Some(1));
    assert!(err.contains("path not found: .zzz"), "{err}");
}

#[test]
fn all_docs_create_missing_grows_every_document() {
    let (code, out, err) = run_with_stdin(
        &["set", "-A", "--create-missing", ".m.n", "7", "-"],
        "---\nx: 1\n---\ny: 2\n",
    );
    assert_eq!(code, Some(0), "{err}");
    let (_, check, _) = run_with_stdin(&["get", ".m.n", "-A", "--json", "-"], &out);
    assert_eq!(check, "7\n7\n");
}

#[test]
fn to_json_all_docs_emits_a_json_array() {
    let (code, out, err) = run_with_stdin(&["to-json", "-A", "-"], "---\na: 1\n---\nb: two\n");
    assert_eq!(code, Some(0), "{err}");
    let compact: String = out.chars().filter(|c| !matches!(c, ' ' | '\n')).collect();
    assert_eq!(compact, "[{\"a\":1},{\"b\":\"two\"}]");
}

#[test]
fn edit_pins_layout_of_untouched_lines() {
    // The splice engine rewrites only the edited region: standalone notes
    // and odd inline spacing survive verbatim - the serializer alone
    // would normalize `demo   # inline` to two spaces. This is the
    // Python CLI's layout-pinning guarantee, now shared through the
    // core plan engine.
    let input = "# header\napp:\n  name: demo   # inline\n# trailing note\nport: 1\n";
    let (code, out, err) = run_with_stdin(&["set", ".port", "2", "-"], input);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(
        out,
        "# header\napp:\n  name: demo   # inline\n# trailing note\nport: 2\n"
    );
}

#[test]
fn inplace_rewrites_the_file() {
    let dir = fixture_dir("pyq-ip");
    let f = dir.join("cfg.yaml");
    std::fs::write(&f, "a: 1  # keep\n").unwrap();
    let (code, _, err) = run(&["set", "--inplace", ".b", "2", f.to_str().unwrap()]);
    let content = std::fs::read_to_string(&f).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(content, "a: 1  # keep\nb: 2\n");
}

#[test]
fn fmt_indent_flag_controls_block_indent() {
    let (code, out, err) = run_with_stdin(&["fmt", "--indent", "4", "-"], "a:\n  b:\n    c: 1\n");
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "a:\n    b:\n        c: 1\n", "{out:?}");
}

#[test]
fn fmt_sort_keys_orders_every_mapping() {
    let (code, out, err) =
        run_with_stdin(&["fmt", "--sort-keys", "-"], "b: 1\na:\n  d: 2\n  c: 3\n");
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "a:\n  c: 3\n  d: 2\nb: 1\n", "{out:?}");
}

#[test]
fn fmt_inplace_rewrites_the_file() {
    let dir = fixture_dir("pyq-fmtip");
    let f = dir.join("cfg.yaml");
    std::fs::write(&f, "a:\n  b: 1\n").unwrap();
    let (code, _, err) = run(&["fmt", "--indent", "4", "--inplace", f.to_str().unwrap()]);
    let content = std::fs::read_to_string(&f).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(content, "a:\n    b: 1\n", "{content:?}");
}

#[test]
fn to_json_jsonc_emits_carried_comments() {
    // YAML leading comment rides the AST `leading_comment` slot and the
    // JSONC writer re-emits it as a `//` note (#122 round-trip).
    let (code, out, err) = run_with_stdin(&["to-json", "--jsonc", "-"], "# note\na: 1\n");
    assert_eq!(code, Some(0), "{err}");
    assert!(out.starts_with("// note\n"), "{out:?}");
    assert!(out.contains("\"a\": 1"), "{out:?}");
    // plain JSON output still drops it (strict RFC 8259)
    let (_, plain, _) = run_with_stdin(&["to-json", "-"], "# note\na: 1\n");
    assert!(!plain.contains("note"), "{plain:?}");
}

#[test]
fn to_json_json5_restores_single_quotes() {
    // YAML 'x' parses to a SingleQuoted scalar; the JSON5 writer restores
    // the spelling (PR #121 dialect fidelity). Keys stay double-quoted here:
    // unquoted identifier keys are only restored for JSON5-sourced spellings.
    let (code, out, err) =
        run_with_stdin(&["to-json", "--json5", "--indent", "0", "-"], "b: 'x'\n");
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out.trim(), r#"{"b":'x'}"#, "{out:?}");
}

#[test]
fn to_json_dialect_flags_conflict() {
    let (code, _, err) = run_with_stdin(&["to-json", "--jsonc", "--json5", "-"], "a: 1\n");
    assert_eq!(code, Some(2));
    assert!(err.contains("cannot be used with"), "{err}");
}

#[test]
fn a_refusal_closes_stdin_before_the_harness_finishes_writing() {
    // The same call with input too large to park in the kernel's pipe buffer
    // (~64 KB), so the write is guaranteed to meet the closed pipe rather than
    // to slip through before the child exits. `run_with_stdin` used to panic on
    // that error - `write stdin: Os { code: 32, kind: BrokenPipe }` - which made
    // the test above a race that reddened `msrv-check` and passed locally. This
    // one is the deterministic version of the same interleaving: if the harness
    // stops tolerating EPIPE, it fails every time, on every platform.
    let big = "a: 1\n".repeat(40_000);
    let (code, _, err) = run_with_stdin(&["to-json", "--jsonc", "--json5", "-"], &big);
    assert_eq!(code, Some(2), "{err}");
    assert!(err.contains("cannot be used with"), "{err}");
}

#[test]
fn input_jsonc_extracts_values_past_comments() {
    // `// note` is not YAML-representable; only the native JSONC dialect
    // path can read this input at all.
    let (code, out, err) = run_with_stdin(
        &["get", "--input", "jsonc", ".a.b", "-"],
        "// note\n{\"a\": {\"b\": 7}}\n",
    );
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "7\n", "{out:?}");
}

#[test]
fn input_jsonc_round_trips_comments_to_jsonc() {
    // comments ride the AST slots from the JSONC parser straight into the
    // JSONC writer (#122 fidelity, now reachable from one command).
    let (code, out, err) = run_with_stdin(
        &["to-json", "--input", "jsonc", "--jsonc", "-"],
        "// keep me\n{\"a\": 1}\n",
    );
    assert_eq!(code, Some(0), "{err}");
    assert!(out.starts_with("// keep me\n"), "{out:?}");
    assert!(out.contains("\"a\": 1"), "{out:?}");
}

#[test]
fn input_json5_restores_spellings() {
    // JSON5 source spellings (single-quoted key + value, trailing comma)
    // survive parse -> re-emit through the dialect writers.
    let (code, out, err) = run_with_stdin(
        &[
            "to-json", "--input", "json5", "--json5", "--indent", "0", "-",
        ],
        "{name: 'x', v: .5,}\n",
    );
    assert_eq!(code, Some(0), "{err}");
    let body = out.trim();
    assert!(body.contains("'x'"), "{body:?}");
    assert!(body.contains(".5"), "{body:?}");
}

#[test]
fn auto_detects_jsonc_and_json5_extensions() {
    let dir = fixture_dir("pyq-dialect");
    let c = dir.join("cfg.jsonc");
    let five = dir.join("old.json5");
    std::fs::write(&c, "// hi\n{\"a\": 1}\n").unwrap();
    std::fs::write(&five, "{a: 'z',}\n").unwrap();
    let (code1, out1, err1) = run(&["get", ".a", c.to_str().unwrap()]);
    let (code2, out2, err2) = run(&["get", ".a", five.to_str().unwrap()]);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code1, Some(0), "{err1}");
    assert_eq!(out1, "1\n", "{out1:?}");
    assert_eq!(code2, Some(0), "{err2}");
    // the JSON5 single-quote style rides the AST into the YAML emission
    assert_eq!(out2, "'z'\n", "{out2:?}");
}

#[test]
fn all_docs_rejects_dialect_inputs() {
    let (code, _, err) = run_with_stdin(&["to-json", "-A", "--input", "jsonc", "-"], "{\"a\": 1}");
    assert_eq!(code, Some(1));
    assert!(
        err.contains("--all-docs only applies to YAML or JSON"),
        "{err}"
    );
}

// --- CSV / TSV -----------------------------------------------------------------
//
// The table verbs: the header row names the columns, the cells keep their
// spelling, and the two refusals the engine owns are refusals here too -
// exit 1 with a `pyq:` message, never a repaired file.

#[test]
fn from_csv_turns_the_header_row_into_the_keys() {
    let (_, out, _) = run_with_stdin(&["from-csv", "-"], "id,name\n1,web-1\n");
    assert_eq!(out, "- id: 1\n  name: web-1\n");
}

#[test]
fn from_csv_keeps_a_leading_zero() {
    // The spelling travels: the cell resolves to the integer 7 and is still
    // written back as `007`.
    let (_, out, _) = run_with_stdin(&["from-csv", "-"], "code\n007\n");
    assert_eq!(out, "- code: 007\n");
}

#[test]
fn from_csv_reads_a_tsv_by_extension() {
    let dir = fixture_dir("pyq-csv");
    let path = dir.join("rows.tsv");
    std::fs::write(&path, "id\tname\n1\tweb-1\n").unwrap();
    let (code, out, err) = run(&["from-csv", path.to_str().unwrap()]);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "- id: 1\n  name: web-1\n");
}

#[test]
fn from_csv_reads_a_tsv_when_asked() {
    let (_, out, _) = run_with_stdin(&["from-csv", "--input", "tsv", "-"], "id\tname\n1\tweb-1\n");
    assert_eq!(out, "- id: 1\n  name: web-1\n");
}

#[test]
fn from_csv_without_a_header_row_makes_sequences() {
    let (_, out, _) = run_with_stdin(&["from-csv", "--no-header", "-"], "1,2\n");
    assert_eq!(out, "- \n  - 1\n  - 2\n");
}

#[test]
fn from_csv_without_inference_keeps_the_cells_as_strings() {
    let (_, out, _) = run_with_stdin(&["from-csv", "--no-infer", "-"], "a\ntrue\n007\n");
    assert_eq!(out, "- a: \"true\"\n- a: \"007\"\n");
}

#[test]
fn to_csv_writes_a_table() {
    let (_, out, _) = run_with_stdin(&["to-csv", "-"], "- id: 1\n  name: web-1\n");
    assert_eq!(out, "id,name\n1,web-1\n");
}

#[test]
fn to_csv_without_a_header_row_writes_the_rows_only() {
    let (_, out, _) = run_with_stdin(&["to-csv", "--no-header", "-"], "- id: 1\n  name: web-1\n");
    assert_eq!(out, "1,web-1\n");
}

#[test]
fn to_csv_writes_a_tsv_when_asked() {
    let (_, out, _) = run_with_stdin(
        &["to-csv", "--input", "tsv", "-"],
        "- id: 1\n  name: web-1\n",
    );
    assert_eq!(out, "id\tname\n1\tweb-1\n");
}

#[test]
fn from_csv_refuses_a_ragged_row() {
    let (code, out, err) = run_with_stdin(&["from-csv", "-"], "a,b\n1\n");
    assert_eq!(code, Some(1));
    assert_eq!(out, "");
    assert!(err.starts_with("pyq: "), "{err}");
    assert!(err.contains("ragged row"), "{err}");
}

#[test]
fn from_csv_refuses_a_duplicate_column() {
    let (code, out, err) = run_with_stdin(&["from-csv", "-"], "a,a\n1,2\n");
    assert_eq!(code, Some(1));
    assert_eq!(out, "");
    assert!(err.starts_with("pyq: "), "{err}");
    assert!(err.contains("duplicate header"), "{err}");
}

#[test]
fn to_csv_refuses_a_shape_csv_cannot_hold() {
    let (code, out, err) = run_with_stdin(&["to-csv", "-"], "just a scalar\n");
    assert_eq!(code, Some(1));
    assert_eq!(out, "");
    assert!(err.starts_with("pyq: "), "{err}");
    assert!(err.contains("unsupported shape"), "{err}");
}

#[test]
fn to_csv_refuses_a_nested_mapping_in_a_cell() {
    // The document is spelled out line by line so the indentation of the
    // nested mapping cannot be lost to an escape.
    let input = ["- a:", "    b: 1", ""].join("\n");
    let (code, out, err) = run_with_stdin(&["to-csv", "-"], &input);
    assert_eq!(code, Some(1));
    assert_eq!(out, "");
    assert!(err.contains("unsupported cell"), "{err}");
}

#[test]
fn the_csv_verbs_round_trip_a_document() {
    // The claim the corpus defends, over the CLI: CSV -> YAML -> CSV is the
    // same document. (The corpus carries the byte-for-byte version of this;
    // here the shape of the round trip is what is pinned.)
    let (_, yaml, _) = run_with_stdin(&["from-csv", "-"], "id,name\n007,web-1\n");
    let (_, csv, _) = run_with_stdin(&["to-csv", "-"], &yaml);
    assert_eq!(csv, "id,name\n007,web-1\n");
}

#[test]
fn a_csv_file_is_readable_by_the_ordinary_verbs() {
    // The extension decides, so `get` reads a table too.
    let dir = fixture_dir("pyq-csv-get");
    let path = dir.join("table.csv");
    std::fs::write(&path, "id,name\n1,web-1\n").unwrap();
    let (code, out, err) = run(&["get", "$[0].name", path.to_str().unwrap()]);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "web-1\n");
}

#[test]
fn from_xml_emits_yaml() {
    let (code, out, err) = run_with_stdin(
        &["from-xml", "-"],
        "<root><name>Ada</name><item>a</item><item>b</item></root>",
    );
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "root:\n  name: Ada\n  item:\n    - a\n    - b\n");
}

#[test]
fn from_xml_get_and_json_use_the_shared_tail() {
    let xml = "<root><a>7</a></root>";
    let (_, out, _) = run_with_stdin(&["from-xml", "--get", ".root.a", "-"], xml);
    assert_eq!(out, "\"7\"\n");
    let (_, json, err) = run_with_stdin(&["from-xml", "--json", "-"], xml);
    assert_eq!(
        json, "{\n  \"root\": {\n    \"a\": \"7\"\n  }\n}\n",
        "{err}"
    );
}

#[test]
fn from_xml_no_comments_and_no_pi_drop_only_those_parts() {
    let xml = "<root><!--note--><?pi go?><a>1</a></root>";
    let (_, both, _) = run_with_stdin(&["from-xml", "-"], xml);
    assert!(both.contains("+c_0"), "{both}");
    assert!(both.contains("+p_1"), "{both}");
    let (_, none, _) = run_with_stdin(&["from-xml", "--no-comments", "--no-pi", "-"], xml);
    assert!(!none.contains("+c_"), "{none}");
    assert!(!none.contains("+p_"), "{none}");
    assert!(none.contains("a: \"1\""), "{none}");
}

#[test]
fn from_xml_refuses_a_dtd_with_exit_one() {
    let (code, out, err) = run_with_stdin(
        &["from-xml", "-"],
        "<!DOCTYPE root [<!ENTITY x 'boom'>]><root>&x;</root>",
    );
    assert_eq!(code, Some(1), "{err}");
    assert!(out.is_empty(), "{out}");
    assert!(err.contains("pyq:"), "{err}");
    assert!(err.contains("DTD declaration refused"), "{err}");
}

#[test]
fn to_xml_is_not_a_subcommand() {
    let (code, out, err) = run(&["to-xml", "-"]);
    assert_eq!(code, Some(2), "{err}");
    assert!(out.is_empty(), "{out}");
    // An unknown first word falls into the compatibility shell, which
    // refuses it by name with exit 2; no XML document is ever emitted.
    assert!(err.contains("pyq:"), "{err}");
}

#[test]
fn an_xml_file_is_read_by_the_ordinary_verbs_via_extension() {
    let dir = fixture_dir("pyq-xml-get");
    let path = dir.join("doc.xml");
    std::fs::write(&path, b"<root><a>ok</a></root>").unwrap();
    let (code, out, err) = run(&["get", ".root.a", path.to_str().unwrap()]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "ok\n");
}

#[test]
fn help_flags_show_the_same_full_help() {
    let (short_code, short, short_err) = run(&["-h"]);
    let (long_code, long, long_err) = run(&["--help"]);
    assert_eq!(short_code, Some(0), "{short_err}");
    assert_eq!(long_code, Some(0), "{long_err}");
    assert_eq!(short, long, "`-h` and `--help` must match line for line");
    assert!(short.starts_with(
        "jq/yq-style processor for YAML, JSON/JSONC/JSON5, TOML, INI, CSV/TSV and XML"
    ));
    assert!(short.contains("Native grammar:"), "{short}");
    assert!(short.contains("Compatibility shell:"), "{short}");
    assert!(short.contains("Examples:"), "{short}");
    assert!(
        short.contains("https://759401524.github.io/pyrs-yaml/"),
        "{short}"
    );
}

#[test]
fn no_arguments_show_examples_and_the_docs_link() {
    // clap reports the missing subcommand on stderr with exit 2, but the help
    // it prints there is the same concise screen plus examples and the link.
    let (code, out, err) = run(&[]);
    assert_eq!(code, Some(2), "{err}");
    assert!(out.is_empty(), "{out}");
    assert!(err.starts_with(
        "jq/yq-style processor for YAML, JSON/JSONC/JSON5, TOML, INI, CSV/TSV and XML"
    ));
    assert!(err.contains("Examples:"), "{err}");
    assert!(
        err.contains("https://759401524.github.io/pyrs-yaml/"),
        "{err}"
    );
}

#[test]
fn subcommand_help_stays_subcommand_specific() {
    let (code, out, err) = run(&["from-xml", "-h"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(out.contains("Read XML text and emit YAML"), "{out}");
    assert!(!out.contains("Native grammar:"), "{out}");
}

// --- Typo hints ---------------------------------------------------------------

#[test]
fn a_misspelled_native_command_suggests_the_verb() {
    let (code, out, err) = run(&["fro-xml"]);
    assert_eq!(code, Some(2), "{err}");
    assert!(out.is_empty(), "{out}");
    assert_eq!(
        err.trim_end(),
        "pyq: unknown command 'fro-xml'; did you mean 'from-xml'?"
    );
    let (code, _, err) = run(&["from-xm"]);
    assert_eq!(code, Some(2), "{err}");
    assert!(err.contains("did you mean 'from-xml'"), "{err}");
}

#[test]
fn to_xml_still_refuses_without_a_suggestion() {
    // XML is read-only in this slice: `to-xml` must keep its documented
    // refusal even though it is two edits from the real `to-toml` verb.
    let (code, out, err) = run(&["to-xml"]);
    assert_eq!(code, Some(2), "{err}");
    assert!(out.is_empty(), "{out}");
    assert!(err.contains("pyq:"), "{err}");
    assert!(!err.contains("did you mean"), "{err}");
}

#[test]
fn a_compat_expression_typo_suggests_a_supported_form() {
    let (code, out, err) = run(&["slect(.a > 1)", "f.yaml"]);
    assert_eq!(code, Some(2), "{err}");
    assert!(out.is_empty(), "{out}");
    assert!(err.contains("did you mean 'select(.a > 1)'"), "{err}");
}

#[test]
fn a_valid_compat_path_gets_no_suggestion() {
    let (code, out, err) = run_with_stdin(&[".a.b"], "a:\n  b: 1\n");
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "1\n");
    assert!(!err.contains("did you mean"), "{err}");
}

#[test]
fn piped_stdin_still_reads_as_a_filter() {
    // The TTY guard must not turn an ordinary pipe into a help screen.
    let (code, out, err) = run_with_stdin(&["from-csv", "-"], "id,name\n1,web-1\n");
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "- id: 1\n  name: web-1\n");
}

// --- R12: `from-json --duplicate-keys` ---------------------------------------

/// Run `from-json` with the given options and a stdin document.
fn from_json(args: &[&str], input: &str) -> (Option<i32>, String, String) {
    let mut argv = vec!["from-json"];
    argv.extend_from_slice(args);
    argv.push("-");
    run_with_stdin(&argv, input)
}

#[test]
fn from_json_help_lists_the_four_policies_and_the_default() {
    let (code, out, err) = run(&["from-json", "--help"]);
    assert_eq!(code, Some(0), "{err}");
    // clap wraps long help lines to the terminal width; compare a normalized
    // form so the assertion is about content, not the wrapping column.
    let help = out.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(help.contains("--duplicate-keys <POLICY>"), "{help}");
    assert!(
        help.contains("[possible values: as_is, error, last_wins, first_wins]"),
        "{help}"
    );
    assert!(help.contains("[default: as_is]"), "{help}");
    // Q3: the help states that the policy is a parse-time choice, so --json
    // reads back the policy's result rather than the raw input.
    assert!(
        help.contains("re-serialization reflects the chosen policy too"),
        "{help}"
    );
}

#[test]
fn from_json_rejects_unknown_and_kebab_case_policies_with_exit_two() {
    for bad in ["bogus", "first-wins"] {
        let (code, out, err) = from_json(&["--duplicate-keys", bad], r#"{"a":1}"#);
        assert_eq!(code, Some(2), "policy {bad:?}: {err}");
        assert!(out.is_empty(), "{out}");
        assert!(
            err.contains("invalid value") && err.contains("--duplicate-keys <POLICY>"),
            "{err}"
        );
        assert!(err.contains("as_is, error, last_wins, first_wins"), "{err}");
    }
}

#[test]
fn from_json_default_is_byte_identical_to_as_is_and_last_wins() {
    // AC2/AC3: every dialect's no-flag path matches both explicit spellings
    // byte for byte, and keeps the historic last-wins output.
    let cases: &[(&[&str], &str)] = &[
        (&[], r#"{"a":1,"a":2}"#),
        (&["--jsonc"], r#"{"a":1, /*c*/ "a":2}"#),
        (&["--json5"], "{a:1, '\\x61':2,}"),
    ];
    for (flags, input) in cases {
        let mut base = vec!["--json"];
        base.extend_from_slice(flags);
        let (code, default, err) = from_json(&base, input);
        assert_eq!(code, Some(0), "{err}");
        assert_eq!(default, "{\n  \"a\": 2\n}\n", "{default}");
        for explicit in ["as_is", "last_wins"] {
            let mut argv = base.clone();
            argv.extend_from_slice(&["--duplicate-keys", explicit]);
            let (code, out, err) = from_json(&argv, input);
            assert_eq!(code, Some(0), "{err}");
            assert_eq!(out, default, "policy {explicit}");
            assert!(err.is_empty(), "{err}");
        }
    }
}

#[test]
fn from_json_policy_matrix_across_three_dialects() {
    // AC6/AC7: four policies x strict / JSONC / JSON5. The first-wins and
    // last-wins values are compared through --json so a policy that only
    // touched the YAML emitter cannot pass.
    let cases: &[(&[&str], &str)] = &[
        (&[], r#"{"a":1,"a":2}"#),
        (&["--jsonc"], r#"{"a":1, /*c*/ "a":2}"#),
        (&["--json5"], "{a:1, '\\x61':2,}"),
    ];
    for (flags, input) in cases {
        let mut accept_args = vec!["--json"];
        accept_args.extend_from_slice(flags);
        for (policy, expected) in [
            ("first_wins", "{\n  \"a\": 1\n}\n"),
            ("last_wins", "{\n  \"a\": 2\n}\n"),
        ] {
            let mut argv = accept_args.clone();
            argv.extend_from_slice(&["--duplicate-keys", policy]);
            let (code, out, err) = from_json(&argv, input);
            assert_eq!(code, Some(0), "{policy} {flags:?}: {err}");
            assert_eq!(out, expected, "{policy} {flags:?}");
            assert!(err.is_empty(), "{err}");
        }
        let mut refuse_args = accept_args;
        refuse_args.extend_from_slice(&["--duplicate-keys", "error"]);
        let (code, out, err) = from_json(&refuse_args, input);
        assert_eq!(code, Some(1), "{flags:?}: {err}");
        assert!(out.is_empty(), "{out}");
        assert!(
            err.contains("pyq: JSON parse error: duplicate key: a"),
            "{err}"
        );
        assert!(err.contains(" at $.a"), "{err}");
        assert!(err.contains("(line "), "{err}");
        assert!(err.contains("col "), "{err}");
        assert!(err.contains("0-indexed"), "{err}");
    }
}

#[test]
fn from_json_error_policy_only_refuses_duplicates() {
    // AC4: a clean document under `error` succeeds in every dialect, and a
    // non-duplicate syntax fault keeps its original refusal text.
    let cases: &[(&[&str], &str, &str)] = &[
        (&[], r#"{"a":1,"b":2}"#, "a: 1\nb: 2\n"),
        (&["--jsonc"], r#"{"a":1, /*c*/ "b":2}"#, "a: 1\nb: 2  # c\n"),
        (&["--json5"], "{a:1, b:'x',}", "a: 1\nb: 'x'\n"),
    ];
    for (flags, input, expected) in cases {
        let mut argv = vec!["--duplicate-keys", "error"];
        argv.extend_from_slice(flags);
        let (code, out, err) = from_json(&argv, input);
        assert_eq!(code, Some(0), "{flags:?}: {err}");
        assert_eq!(out, *expected, "{flags:?}");
        assert!(err.is_empty(), "{err}");
    }
    let (code, out, err) = from_json(&["--duplicate-keys", "error"], r#"{"a":}"#);
    assert_eq!(code, Some(1), "{err}");
    assert!(out.is_empty(), "{out}");
    assert_eq!(
        err.trim_end(),
        "pyq: JSON parse error: expected a JSON value at line 1 column 6"
    );
}

#[test]
fn from_json_error_diagnostic_carries_the_nested_path() {
    let (code, out, err) = from_json(&["--duplicate-keys", "error"], r#"{"outer":{"k":1,"k":2}}"#);
    assert_eq!(code, Some(1), "{err}");
    assert!(out.is_empty(), "{out}");
    assert!(err.contains("duplicate key: k at $.outer.k"), "{err}");
    assert!(err.contains("(line "), "{err}");
    // Same name under two sibling objects is not a duplicate.
    let (code, out, err) = from_json(
        &["--duplicate-keys", "error"],
        r#"{"a":{"k":1},"b":{"k":2}}"#,
    );
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "a:\n  k: 1\nb:\n  k: 2\n");
}

#[test]
fn from_json_error_decodes_escaped_keys_before_comparing() {
    // \uXXXX (strict) and \xNN (JSON5) normalize to the same key name.
    let (code, out, err) = from_json(&["--duplicate-keys", "error"], r#"{"a":1,"\u0061":2}"#);
    assert_eq!(code, Some(1), "{err}");
    assert!(out.is_empty(), "{out}");
    assert!(err.contains("duplicate key: a at $.a"), "{err}");
}

#[test]
fn from_json_policies_keep_the_first_key_position() {
    // AC3/AC5: a repeat never moves `a` behind `b`; only the winning value
    // changes. The JSON emitter makes the order observable.
    let input = r#"{"a":1,"b":2,"a":3}"#;
    for (policy, expected) in [
        ("as_is", "{\n  \"a\": 3,\n  \"b\": 2\n}\n"),
        ("last_wins", "{\n  \"a\": 3,\n  \"b\": 2\n}\n"),
        ("first_wins", "{\n  \"a\": 1,\n  \"b\": 2\n}\n"),
    ] {
        let (code, out, err) = from_json(&["--json", "--duplicate-keys", policy], input);
        assert_eq!(code, Some(0), "{policy}: {err}");
        assert_eq!(out, expected, "{policy}");
    }
}

#[test]
fn from_json_first_wins_rehomes_a_comment_onto_the_survivor() {
    // The engine moves the dropped pair's note to the kept value; the CLI
    // must not lose it while applying the policy.
    let (code, out, err) = from_json(
        &["--jsonc", "--duplicate-keys", "first_wins"],
        r#"{"a":/*x*/1,"a":2}"#,
    );
    assert_eq!(code, Some(0), "{err}");
    assert!(out.contains("a: 1"), "{out}");
    assert!(out.contains("# x"), "{out}");
}

#[test]
fn from_json_policy_composes_with_get_and_verbs() {
    let (code, out, err) = from_json(
        &["--duplicate-keys", "first_wins", "--get", "$.a"],
        r#"{"a":1,"a":2}"#,
    );
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "1\n");
    let (code, out, err) = from_json(
        &[
            "--duplicate-keys",
            "first_wins",
            "--json",
            "--select",
            ".a == 1",
        ],
        r#"{"a":1,"a":2}"#,
    );
    assert_eq!(code, Some(0), "{err}");
    assert!(out.contains("\"a\": 1"), "{out}");
    assert!(!out.contains("\"a\": 2"), "{out}");
}

#[test]
fn from_json_native_argv_carries_the_new_option_through_compat() {
    // Q8: `from-json` is a native command, so the compat shell must hand the
    // argv to clap untouched - including the new long option.
    let (code, out, err) = from_json(
        &["--duplicate-keys", "first_wins", "--json"],
        r#"{"a":1,"a":2}"#,
    );
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "{\n  \"a\": 1\n}\n");
    // --json5 still subsumes --jsonc when a policy is present.
    let (code, out, err) = from_json(
        &[
            "--json5",
            "--jsonc",
            "--duplicate-keys",
            "first_wins",
            "--json",
        ],
        "{a:1, '\\x61':2,}",
    );
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "{\n  \"a\": 1\n}\n");
}
