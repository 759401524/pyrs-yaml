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
fn to_xml_is_a_subcommand() {
    let (code, out, err) = run_with_stdin(&["to-xml", "-"], "r:\n  a: 1\n  b: two\n");
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "<r><a>1</a><b>two</b></r>", "{out}");
    assert!(err.is_empty(), "{err}");
    assert!(pyrs_xml::from_xml(&out).is_ok(), "{out}");
}

#[test]
fn to_ini_is_a_subcommand() {
    let (code, out, err) = run_with_stdin(&["to-ini", "-"], "s:\n  a: 1\n  b: two\n");
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "[s]\na = 1\nb = two\n", "{out}");
    assert!(err.is_empty(), "{err}");
    // The canonical output is readable by the paired reader, and a second
    // parse/write is a fixed point (C2 at the CLI edge).
    let (code, yaml, err) = run_with_stdin(&["from-ini", "-"], &out);
    assert_eq!(code, Some(0), "{err}");
    let (code, out2, err) = run_with_stdin(&["to-ini", "-"], &yaml);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out2, out, "{out2}");
}

#[test]
fn to_ini_accepts_a_file_argument() {
    let dir = fixture_dir("pyq-to-ini");
    let path = dir.join("doc.yaml");
    std::fs::write(&path, "s:\n  a: 1\n").unwrap();
    let (code, out, err) = run(&["to-ini", path.to_str().unwrap()]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "[s]\na = 1\n", "{out}");
}

#[test]
fn to_ini_refusals_are_typed_and_a_typo_gets_a_hint() {
    // A sequence is not a document mapping, so the writer refuses it with its
    // own stable code instead of inventing a section.
    let (code, out, err) = run_with_stdin(&["to-ini", "-"], "- 1\n- 2\n");
    assert_eq!(code, Some(1), "{err}");
    assert!(out.is_empty(), "{out}");
    assert!(err.contains("E-INI-001"), "{err}");

    // The command is native, so a near-miss points at it.
    let (code, _, err) = run(&["to-in"]);
    assert_eq!(code, Some(2), "{err}");
    assert!(err.contains("did you mean 'to-ini'"), "{err}");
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
        short.contains("https://Malone-Dev-X.github.io/pyrs-yaml/"),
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
        err.contains("https://Malone-Dev-X.github.io/pyrs-yaml/"),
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
fn to_xml_refusals_are_typed_and_a_typo_gets_a_hint() {
    // A sequence is not a document mapping, so the writer refuses it with its
    // own stable code instead of inventing a root element.
    let (code, out, err) = run_with_stdin(&["to-xml", "-"], "- 1\n- 2\n");
    assert_eq!(code, Some(1), "{err}");
    assert!(out.is_empty(), "{out}");
    assert!(err.contains("E-XML-015"), "{err}");

    // The command is native now, so a near-miss points at it.
    let (code, _, err) = run(&["to-xm"]);
    assert_eq!(code, Some(2), "{err}");
    assert!(err.contains("did you mean 'to-xml'"), "{err}");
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

// --- R14: `--input jsonc|json5 --duplicate-keys` ----------------------------

/// The two JSON-family dialects this change covers. Both carry a repeated
/// member name; JSON5 additionally exercises its extended syntax.
const R14_JSONC: &str = r#"{"a":1, /*c*/ "a":2}"#;
const R14_JSON5: &str = "{a:1, '\\x61':2,}";

/// `(dialect, source, compact last JSON, compact first JSON,
///  get last, get first, to-toml first)`. The JSONC case keeps the block
/// comment on the surviving scalar, so the non-JSON emitters differ from
/// the JSON5 case; that is carried explicitly rather than assumed away.
const R14_DIALECTS: &[(&str, &str, &str, &str, &str, &str, &str)] = &[
    (
        "jsonc",
        R14_JSONC,
        "{\"a\":2}\n",
        "{\"a\":1}\n",
        "2  # c\n",
        "1  # c\n",
        "a = 1 # c\n",
    ),
    (
        "json5",
        R14_JSON5,
        "{\"a\":2}\n",
        "{\"a\":1}\n",
        "2\n",
        "1\n",
        "a = 1\n",
    ),
];

fn r14_to_json(dialect: &str, policy: &str, input: &str) -> (Option<i32>, String, String) {
    run_with_stdin(
        &[
            "to-json",
            "--input",
            dialect,
            "--duplicate-keys",
            policy,
            "--indent",
            "0",
            "-",
        ],
        input,
    )
}

fn r14_to_json_default(dialect: &str, input: &str) -> (Option<i32>, String, String) {
    run_with_stdin(
        &["to-json", "--input", dialect, "--indent", "0", "-"],
        input,
    )
}

fn r14_get(dialect: &str, policy: &str, input: &str) -> (Option<i32>, String, String) {
    run_with_stdin(
        &[
            "get",
            ".a",
            "--input",
            dialect,
            "--duplicate-keys",
            policy,
            "-",
        ],
        input,
    )
}

/// clap help must advertise the flag on every command that exposes it, and
/// must not advertise it on ToCsv (whose `--input` is an output dialect).
fn r14_assert_help(command: &str, has_flag: bool) {
    let (code, out, err) = run(&[command, "--help"]);
    assert_eq!(code, Some(0), "{command}: {err}");
    let help = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if has_flag {
        assert!(
            help.contains("--duplicate-keys <POLICY>"),
            "{command}: {help}"
        );
        assert!(
            help.contains("[possible values: as_is, error, last_wins, first_wins]"),
            "{command}: {help}"
        );
        assert!(help.contains("[default: as_is]"), "{command}: {help}");
    } else {
        assert!(!help.contains("--duplicate-keys"), "{command}: {help}");
    }
}

#[test]
fn r14_every_exposed_command_lists_the_policy_in_help() {
    // Q2: the five flattened commands plus Validate expose it; ToCsv does not.
    for command in ["to-json", "get", "diff", "merge", "to-toml", "validate"] {
        r14_assert_help(command, true);
    }
    r14_assert_help("to-csv", false);
}

#[test]
fn r14_invalid_and_kebab_case_policies_are_rejected_with_exit_two() {
    for command in ["to-json", "get", "validate"] {
        for bad in ["bogus", "first-wins"] {
            let mut argv = vec![command, "--duplicate-keys", bad, "-"];
            if command == "get" {
                argv.insert(1, ".a");
            }
            let (code, out, err) = run_with_stdin(&argv, r#"{"a":1}"#);
            assert_eq!(code, Some(2), "{command} {bad}: {err}");
            assert!(out.is_empty(), "{command} {bad}: {out}");
            assert!(
                err.contains("invalid value") && err.contains("--duplicate-keys <POLICY>"),
                "{command} {bad}: {err}"
            );
            assert!(err.contains("as_is, error, last_wins, first_wins"), "{err}");
        }
    }
}

#[test]
fn r14_default_is_byte_identical_to_as_is_and_last_wins() {
    // AC2/AC5: omitting the flag is exactly the streaming dialect default,
    // which is also what the two explicit spellings produce.
    for (dialect, source, last, _, get_last, _, _) in R14_DIALECTS {
        let (code, default, err) = r14_to_json_default(dialect, source);
        assert_eq!(code, Some(0), "{dialect}: {err}");
        assert_eq!(default, *last, "{dialect}");
        for policy in ["as_is", "last_wins"] {
            let (code, out, err) = r14_to_json(dialect, policy, source);
            assert_eq!(code, Some(0), "{dialect} {policy}: {err}");
            assert_eq!(out, default, "{dialect} {policy}");
            assert!(err.is_empty(), "{err}");
        }
        let (code, default_get, err) =
            run_with_stdin(&["get", ".a", "--input", dialect, "-"], source);
        assert_eq!(code, Some(0), "{dialect}: {err}");
        assert_eq!(default_get, *get_last, "{dialect}");
        let (code, out, err) = r14_get(dialect, "as_is", source);
        assert_eq!(code, Some(0), "{err}");
        assert_eq!(out, default_get, "{dialect} as_is");
    }
}

#[test]
fn r14_four_policies_across_two_dialects_for_to_json_and_get() {
    // AC3/AC4/AC5/AC7: 4 policies x 2 dialects, on the two representative
    // commands. --indent 0 makes the emitted value directly comparable.
    for (dialect, source, last, first, get_last, get_first, _) in R14_DIALECTS {
        for (policy, expected, get_expected) in [
            ("as_is", *last, *get_last),
            ("last_wins", *last, *get_last),
            ("first_wins", *first, *get_first),
        ] {
            let (code, out, err) = r14_to_json(dialect, policy, source);
            assert_eq!(code, Some(0), "{dialect} {policy}: {err}");
            assert_eq!(out, expected, "{dialect} {policy}");
            assert!(err.is_empty(), "{err}");

            let (code, out, err) = r14_get(dialect, policy, source);
            assert_eq!(code, Some(0), "{dialect} {policy}: {err}");
            assert_eq!(out, get_expected, "{dialect} {policy}");
        }
        let (code, out, err) = r14_to_json(dialect, "error", source);
        assert_eq!(code, Some(1), "{dialect} error: {err}");
        assert!(out.is_empty(), "{dialect} error: {out}");
        assert!(
            err.contains("pyq: JSON parse error: duplicate key: a at $.a"),
            "{dialect} error: {err}"
        );
        assert!(err.contains("(line ") && err.contains("0-indexed"), "{err}");

        let (code, out, err) = r14_get(dialect, "error", source);
        assert_eq!(code, Some(1), "{dialect} error: {err}");
        assert!(out.is_empty(), "{dialect} error: {out}");
        assert!(err.contains("duplicate key: a"), "{err}");
    }
}

#[test]
fn r14_error_policy_only_refuses_duplicate_keys() {
    // AC4/AC6: JSONC comments and JSON5 trailing commas are still accepted
    // under `error`; no document-level syntax is tightened by the policy.
    for (dialect, source, expected) in [
        ("jsonc", r#"{"a":1, /*c*/ "b":2}"#, "{\"a\":1,\"b\":2}\n"),
        ("json5", "{a:1, b:'x',}", "{\"a\":1,\"b\":\"x\"}\n"),
    ] {
        let (code, out, err) = r14_to_json(dialect, "error", source);
        assert_eq!(code, Some(0), "{dialect}: {err}");
        assert_eq!(out, expected, "{dialect}");
        assert!(err.is_empty(), "{err}");
    }
    // A malformed document keeps its original diagnostic and exit code.
    let (code, out, err) = r14_to_json("jsonc", "error", r#"{"a":}"#);
    assert_eq!(code, Some(1), "{err}");
    assert!(out.is_empty(), "{out}");
    assert_eq!(
        err.trim_end(),
        "pyq: JSON parse error: expected a JSON value at line 1 column 6"
    );
}

#[test]
fn r14_key_position_stays_stable_and_nested_paths_are_precise() {
    // AC5/AC7: the repeat never moves `a` behind `b`; only its value changes.
    let source = r#"{"a":1,"b":2,"a":3}"#;
    for (policy, expected) in [
        ("as_is", "{\"a\":3,\"b\":2}\n"),
        ("last_wins", "{\"a\":3,\"b\":2}\n"),
        ("first_wins", "{\"a\":1,\"b\":2}\n"),
    ] {
        let (code, out, err) = r14_to_json("jsonc", policy, source);
        assert_eq!(code, Some(0), "{policy}: {err}");
        assert_eq!(out, expected, "{policy}");
    }
    // AC6: the refused key's full path is reported; sibling same-named keys
    // in different objects are not duplicates.
    let (code, out, err) = r14_to_json("json5", "error", "{outer:{k:1,'k':2,},}");
    assert_eq!(code, Some(1), "{err}");
    assert!(out.is_empty(), "{out}");
    assert!(err.contains("duplicate key: k at $.outer.k"), "{err}");
    assert!(err.contains("0-indexed"), "{err}");
    let (code, out, err) = r14_to_json("jsonc", "error", r#"{"a":{"k":1},"b":{"k":2}}"#);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "{\"a\":{\"k\":1},\"b\":{\"k\":2}}\n");
}

#[test]
fn r14_input_opts_matches_from_json_byte_for_byte() {
    // AC8: the two CLI paths share the engine and the policy translation, so
    // whole-document JSON (`get '$' --json` vs `from-json --json`) is equal.
    for (dialect, source, _, _, _, _, _) in R14_DIALECTS {
        let flag = format!("--{dialect}");
        for policy in ["as_is", "error", "last_wins", "first_wins"] {
            let (code_a, out_a, err_a) = run_with_stdin(
                &[
                    "get",
                    "$",
                    "--input",
                    dialect,
                    "--duplicate-keys",
                    policy,
                    "--json",
                    "-",
                ],
                source,
            );
            let (code_b, out_b, err_b) = run_with_stdin(
                &[
                    "from-json",
                    flag.as_str(),
                    "--duplicate-keys",
                    policy,
                    "--json",
                    "-",
                ],
                source,
            );
            assert_eq!(code_a, code_b, "{dialect} {policy}: {err_a} / {err_b}");
            assert_eq!(out_a, out_b, "{dialect} {policy}");
            // Refusals agree down to the diagnostic string on both paths.
            assert_eq!(err_a, err_b, "{dialect} {policy}");
        }
    }
}

#[test]
fn r14_command_family_smoke_validate_toml_diff_and_merge() {
    for (dialect, source, _, _, _, _, toml_first) in R14_DIALECTS {
        // Validate: success prints `ok`; the refusal is the same JSON error.
        let (code, out, err) = run_with_stdin(
            &[
                "validate",
                "--input",
                dialect,
                "--duplicate-keys",
                "first_wins",
                "-",
            ],
            source,
        );
        assert_eq!(code, Some(0), "{dialect}: {err}");
        assert_eq!(out, "ok\n", "{dialect}");
        let (code, out, err) = run_with_stdin(
            &[
                "validate",
                "--input",
                dialect,
                "--duplicate-keys",
                "error",
                "-",
            ],
            source,
        );
        assert_eq!(code, Some(1), "{dialect}: {err}");
        assert!(out.is_empty(), "{out}");
        assert!(err.contains("duplicate key: a"), "{err}");

        // ToToml: the winning value is the one emitted.
        let (code, out, err) = run_with_stdin(
            &[
                "to-toml",
                "--input",
                dialect,
                "--duplicate-keys",
                "first_wins",
                "-",
            ],
            source,
        );
        assert_eq!(code, Some(0), "{dialect}: {err}");
        assert_eq!(out, *toml_first, "{dialect}: {out}");
    }

    // Diff/Merge are two-document commands: one shared policy is applied to
    // both inputs in base -> head order. `.json5` extensions make the format
    // explicit without a flag, exercising the Auto -> Json5 dispatch too.
    let dir = fixture_dir("r14-command-family");
    let base = dir.join("base.json5");
    let head = dir.join("head.json5");
    std::fs::write(&base, "{a:1,'a':2,}").unwrap();
    std::fs::write(&head, "{b:3,}").unwrap();
    let base = base.to_str().unwrap();
    let head = head.to_str().unwrap();

    let (code, out, err) = run(&[
        "diff",
        "--input",
        "json5",
        "--duplicate-keys",
        "error",
        base,
        head,
    ]);
    assert_eq!(code, Some(1), "{err}");
    assert!(out.is_empty(), "{out}");
    assert!(err.contains("duplicate key: a"), "{err}");

    let (code, out, err) = run(&[
        "merge",
        "--input",
        "json5",
        "--duplicate-keys",
        "last_wins",
        base,
        head,
    ]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "a: 2\nb: 3\n", "last_wins: {out}");
    let (code, out, err) = run(&[
        "merge",
        "--input",
        "json5",
        "--duplicate-keys",
        "first_wins",
        base,
        head,
    ]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "a: 1\nb: 3\n", "first_wins: {out}");

    // A clean head with an equal first value makes `first_wins` a no-diff.
    let equal_head = dir.join("equal.json5");
    std::fs::write(&equal_head, "{a:1,}").unwrap();
    let equal_head = equal_head.to_str().unwrap();
    let (code, out, err) = run(&[
        "diff",
        "--input",
        "json5",
        "--duplicate-keys",
        "first_wins",
        base,
        equal_head,
    ]);
    assert_eq!(code, Some(0), "first_wins diff: {err}");
    assert!(out.is_empty(), "first_wins diff: {out}");
    let (code, out, err) = run(&[
        "diff",
        "--input",
        "json5",
        "--duplicate-keys",
        "last_wins",
        base,
        equal_head,
    ]);
    assert_eq!(code, Some(1), "last_wins diff: {err}");
    assert_eq!(out, "~ .a: 2 -> 1\n", "last_wins diff: {out}");
}

#[test]
fn r14_to_csv_keeps_the_historical_default_without_the_flag() {
    // Q2: ToCsv deliberately does not expose the policy; a `.jsonc` source
    // still takes the dialect default (last-wins) through Auto dispatch.
    let dir = fixture_dir("r14-to-csv");
    let file = dir.join("dup.jsonc");
    std::fs::write(&file, r#"{"a":1,"a":2}"#).unwrap();
    let file = file.to_str().unwrap();
    let (code, out, err) = run(&["to-csv", file]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "a\n2\n", "{out}");
    let (code, _, err) = run(&["to-csv", "--duplicate-keys", "error", file]);
    assert_eq!(code, Some(2), "{err}");
    assert!(err.contains("unexpected argument"), "{err}");
}

#[test]
fn r14_stdin_needs_an_explicit_input_for_json_dialects() {
    // Q4: without `--input jsonc|json5`, stdin falls to the YAML engine,
    // which already refuses repeated keys; the flag cannot reach JSON.
    let (code, out, err) = run_with_stdin(
        &[
            "to-json",
            "--duplicate-keys",
            "first_wins",
            "--indent",
            "0",
            "-",
        ],
        r#"{"a":1,"a":2}"#,
    );
    assert_eq!(code, Some(1), "{err}");
    assert!(out.is_empty(), "{out}");
    assert!(err.contains("pyq: duplicate key: a"), "{err}");
    assert!(!err.contains("JSON parse error"), "{err}");

    for (dialect, source, _, first, _, _, _) in R14_DIALECTS {
        let (code, out, err) = r14_to_json(dialect, "first_wins", source);
        assert_eq!(code, Some(0), "{dialect}: {err}");
        assert_eq!(out, *first, "{dialect}");
    }
}

#[test]
fn r14_all_docs_leaves_the_policy_unconsumed() {
    // Q6: `--all-docs` refuses JSONC explicitly, and the whole refusal is
    // identical for every policy - that arm is untouched by the unified
    // engine and keeps its original no-op assertion.
    let mut base = vec![
        "to-json",
        "--input",
        "jsonc",
        "--all-docs",
        "--indent",
        "0",
        "-",
    ];
    let (code, plain_out, plain_err) = run_with_stdin(&base, r#"{"a":1,"a":2}"#);
    assert_eq!(code, Some(1), "{plain_err}");
    for policy in ["as_is", "error", "first_wins"] {
        base.extend_from_slice(&["--duplicate-keys", policy]);
        let (code_p, out, err) = run_with_stdin(&base, r#"{"a":1,"a":2}"#);
        assert_eq!(code_p, code, "jsonc {policy}");
        assert_eq!(out, plain_out, "jsonc {policy}");
        assert_eq!(err, plain_err, "jsonc {policy}");
        base.truncate(base.len() - 2);
    }

    // OQ5=A' expectation migration: JSON is single-document and now takes
    // the pyrs-json path under `--all-docs`, so the policy IS consumed here.
    // Exact exit/stdout/stderr triples; nothing is reduced to "value only".
    let dup = r#"{"a":1,"a":2}"#;
    let all_docs_json = |policy: Option<&str>| -> (Option<i32>, String, String) {
        let mut argv = vec!["to-json", "--input", "json", "--all-docs", "--indent", "0"];
        if let Some(policy) = policy {
            argv.extend_from_slice(&["--duplicate-keys", policy]);
        }
        argv.push("-");
        run_with_stdin(&argv, dup)
    };
    // `--all-docs` always wraps its documents in a JSON array, even when
    // the JSON family contributes exactly one document.
    for (policy, expected_out) in [
        (None, "[{\"a\":2}]\n"),
        (Some("as_is"), "[{\"a\":2}]\n"),
        (Some("last_wins"), "[{\"a\":2}]\n"),
        (Some("first_wins"), "[{\"a\":1}]\n"),
    ] {
        let label = policy.unwrap_or("default");
        let (code, out, err) = all_docs_json(policy);
        assert_eq!(code, Some(0), "json {label}: {err}");
        assert_eq!(out, expected_out, "json {label} stdout");
        assert_eq!(err, "", "json {label} stderr");
    }
    let (code, out, err) = all_docs_json(Some("error"));
    assert_eq!(code, Some(1), "json error: {err}");
    assert_eq!(out, "", "json error stdout");
    assert_eq!(
        err, "pyq: JSON parse error: duplicate key: a at $.a (line 0, col 7, 0-indexed)\n",
        "json error stderr"
    );
}

#[test]
fn r14_native_argv_carries_the_new_option_through_compat() {
    // Q8: a pyq-shaped argv goes through compat::plan and then clap; the new
    // long option must survive unchanged. (`arg0` is unstable on stable Rust,
    // so the binary's own name is used as the compat shell's invocation name.)
    let mut child = pyq()
        .args([
            "to-json",
            "--input",
            "jsonc",
            "--duplicate-keys",
            "first_wins",
            "--indent",
            "0",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("pyq failed to spawn");
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(R14_JSONC.as_bytes());
    }
    let out = child.wait_with_output().expect("pyq failed");
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "{\"a\":1}\n");
    assert!(out.stderr.is_empty());
}

/// One pre-change observation: name, argv, stdin, exit, stdout, stderr.
type Golden<'a> = (
    &'a str,
    &'a [&'a str],
    &'a str,
    Option<i32>,
    &'a str,
    &'a str,
);
/// The file-dispatch variant owns its argv because the paths are per-test.
type FileGolden<'a> = (&'a str, Vec<&'a str>, Option<i32>, &'a str, &'a str);

/// AC2 golden: each row was captured from the pre-change binary at baseline
/// `b4236915e` with no `--duplicate-keys` on the argv. A regression that
/// changes any of exit/stdout/stderr fails here even if the new default still
/// looks "plausible". The two `.json` file rows below were migrated to the
/// unified-engine contract by the MAIN decision (N4): an auto-detected `.json`
/// now uses pyrs-json's last-wins default, so `to-json` emits `{"a":2}` and
/// `validate` prints `ok`. Every other row remains the untouched pre-change
/// observation; the assertion is still an exact three-way byte comparison.
const R14_BASELINE_GOLDENS: &[Golden<'static>] = &[
    (
        "to-json jsonc dup",
        &["to-json", "--input", "jsonc", "--indent", "0", "-"],
        r#"{"a":1, /*c*/ "a":2}"#,
        Some(0),
        "{\"a\":2}\n",
        "",
    ),
    (
        "to-json jsonc clean",
        &["to-json", "--input", "jsonc", "--indent", "0", "-"],
        r#"{"a":1, /*c*/ "b":2}"#,
        Some(0),
        "{\"a\":1,\"b\":2}\n",
        "",
    ),
    (
        "to-json jsonc pretty",
        &["to-json", "--input", "jsonc", "-"],
        r#"{"a":1, /*c*/ "a":2}"#,
        Some(0),
        "{\n  \"a\": 2\n}\n",
        "",
    ),
    (
        "get jsonc dup",
        &["get", ".a", "--input", "jsonc", "-"],
        r#"{"a":1, /*c*/ "a":2}"#,
        Some(0),
        "2  # c\n",
        "",
    ),
    (
        "get jsonc clean",
        &["get", ".a", "--input", "jsonc", "-"],
        r#"{"a":1, /*c*/ "b":2}"#,
        Some(0),
        "1\n",
        "",
    ),
    (
        "get json jsonc dup",
        &["get", "$", "--input", "jsonc", "--json", "-"],
        r#"{"a":1, /*c*/ "a":2}"#,
        Some(0),
        "{\n  \"a\": 2\n}\n",
        "",
    ),
    (
        "validate jsonc dup",
        &["validate", "--input", "jsonc", "-"],
        r#"{"a":1, /*c*/ "a":2}"#,
        Some(0),
        "ok\n",
        "",
    ),
    (
        "to-toml jsonc dup",
        &["to-toml", "--input", "jsonc", "-"],
        r#"{"a":1, /*c*/ "a":2}"#,
        Some(0),
        "a = 2 # c\n",
        "",
    ),
    (
        "to-json jsonc all-docs",
        &["to-json", "--input", "jsonc", "--all-docs", "-"],
        r#"{"a":1, /*c*/ "a":2}"#,
        Some(1),
        "",
        "pyq: --all-docs only applies to YAML or JSON input\n",
    ),
    (
        "to-json json5 dup",
        &["to-json", "--input", "json5", "--indent", "0", "-"],
        "{a:1, '\\x61':2,}",
        Some(0),
        "{\"a\":2}\n",
        "",
    ),
    (
        "to-json json5 clean",
        &["to-json", "--input", "json5", "--indent", "0", "-"],
        "{a:1, b:'x',}",
        Some(0),
        "{\"a\":1,\"b\":\"x\"}\n",
        "",
    ),
    (
        "to-json json5 pretty",
        &["to-json", "--input", "json5", "-"],
        "{a:1, '\\x61':2,}",
        Some(0),
        "{\n  \"a\": 2\n}\n",
        "",
    ),
    (
        "get json5 dup",
        &["get", ".a", "--input", "json5", "-"],
        "{a:1, '\\x61':2,}",
        Some(0),
        "2\n",
        "",
    ),
    (
        "get json5 clean",
        &["get", ".a", "--input", "json5", "-"],
        "{a:1, b:'x',}",
        Some(0),
        "1\n",
        "",
    ),
    (
        "get json json5 dup",
        &["get", "$", "--input", "json5", "--json", "-"],
        "{a:1, '\\x61':2,}",
        Some(0),
        "{\n  \"a\": 2\n}\n",
        "",
    ),
    (
        "validate json5 dup",
        &["validate", "--input", "json5", "-"],
        "{a:1, '\\x61':2,}",
        Some(0),
        "ok\n",
        "",
    ),
    (
        "to-toml json5 dup",
        &["to-toml", "--input", "json5", "-"],
        "{a:1, '\\x61':2,}",
        Some(0),
        "a = 2\n",
        "",
    ),
    (
        "to-json json5 all-docs",
        &["to-json", "--input", "json5", "--all-docs", "-"],
        "{a:1, '\\x61':2,}",
        Some(1),
        "",
        "pyq: --all-docs only applies to YAML or JSON input\n",
    ),
    (
        "to-json stdin plain dup",
        &["to-json", "--indent", "0", "-"],
        r#"{"a":1,"a":2}"#,
        Some(1),
        "",
        "pyq: duplicate key: a\n",
    ),
    (
        "to-json stdin yaml",
        &["to-json", "--indent", "0", "-"],
        "a: 1\nb: 2\n",
        Some(0),
        "{\"a\":1,\"b\":2}\n",
        "",
    ),
];

#[test]
fn r14_default_output_matches_pre_change_baseline() {
    for (name, argv, stdin, exit, stdout, stderr) in R14_BASELINE_GOLDENS {
        let (code, out, err) = run_with_stdin(argv, stdin);
        assert_eq!(code, *exit, "{name} exit\nstderr: {err}");
        assert_eq!(out, *stdout, "{name} stdout");
        assert_eq!(err, *stderr, "{name} stderr");
    }

    // File-dispatch cases use a per-test scratch dir: exit/stdout/stderr are
    // again the baseline values, with the paths substituted at run time.
    let dir = fixture_dir("r14-baseline");
    for (file, text) in [
        ("dup.jsonc", R14_JSONC),
        ("dup.json5", R14_JSON5),
        ("dup.yaml", "a: 1\n"),
        ("dup.json", r#"{"a":1,"a":2}"#),
        ("base.jsonc", R14_JSONC),
        ("head.jsonc", r#"{"b":2}"#),
    ] {
        std::fs::write(dir.join(file), text).unwrap();
    }
    let path = |name: &str| dir.join(name).to_str().unwrap().to_owned();
    let p_jsonc = path("dup.jsonc");
    let p_json5 = path("dup.json5");
    let p_yaml = path("dup.yaml");
    let p_json = path("dup.json");
    let p_base = path("base.jsonc");
    let p_head = path("head.jsonc");

    let file_cases: &[FileGolden<'_>] = &[
        (
            "to-json auto jsonc",
            vec!["to-json", "--indent", "0", p_jsonc.as_str()],
            Some(0),
            "{\"a\":2}\n",
            "",
        ),
        (
            "validate auto jsonc",
            vec!["validate", "--input", "auto", p_jsonc.as_str()],
            Some(0),
            "ok\n",
            "",
        ),
        (
            "to-json auto json5",
            vec!["to-json", "--indent", "0", p_json5.as_str()],
            Some(0),
            "{\"a\":2}\n",
            "",
        ),
        (
            "validate auto json5",
            vec!["validate", "--input", "auto", p_json5.as_str()],
            Some(0),
            "ok\n",
            "",
        ),
        (
            "to-json auto yaml",
            vec!["to-json", "--indent", "0", p_yaml.as_str()],
            Some(0),
            "{\"a\":1}\n",
            "",
        ),
        (
            "validate auto yaml",
            vec!["validate", "--input", "auto", p_yaml.as_str()],
            Some(0),
            "ok\n",
            "",
        ),
        (
            "to-json auto json",
            vec!["to-json", "--indent", "0", p_json.as_str()],
            Some(0),
            "{\"a\":2}\n",
            "",
        ),
        (
            "validate auto json",
            vec!["validate", "--input", "auto", p_json.as_str()],
            Some(0),
            "ok\n",
            "",
        ),
        (
            "to-json auto json error",
            vec![
                "to-json",
                "--indent",
                "0",
                "--duplicate-keys",
                "error",
                p_json.as_str(),
            ],
            Some(1),
            "",
            "pyq: JSON parse error: duplicate key: a at $.a (line 0, col 7, 0-indexed)\n",
        ),
        (
            "diff auto jsonc",
            vec!["diff", p_base.as_str(), p_head.as_str()],
            Some(1),
            "- .a: 2\n+ .b: 2\n",
            "",
        ),
        (
            "merge auto jsonc",
            vec!["merge", p_base.as_str(), p_head.as_str()],
            Some(0),
            "a: 2  # c\nb: 2\n",
            "",
        ),
    ];
    let paths: Vec<String> = [
        path("dup.jsonc"),
        path("dup.json5"),
        path("dup.yaml"),
        path("dup.json"),
        path("base.jsonc"),
        path("head.jsonc"),
    ]
    .into_iter()
    .collect();
    for (name, argv, exit, stdout, stderr) in file_cases {
        let owned: Vec<String> = argv.iter().map(|s| s.to_string()).collect();
        let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
        // Sanity: every path in the table is one of our scratch fixtures.
        for arg in &refs {
            if arg.contains(std::path::MAIN_SEPARATOR) {
                assert!(
                    paths.iter().any(|p| p == arg),
                    "{name}: unexpected path {arg}"
                );
            }
        }
        let (code, out, err) = run(&refs);
        assert_eq!(code, *exit, "{name} exit\nstderr: {err}");
        assert_eq!(out, *stdout, "{name} stdout");
        assert_eq!(err, *stderr, "{name} stderr");
    }
}

// --- Unified JSON engine (post-decision contract) ---------------------------
//
// The JSON family (`--input json|jsonc|json5`) now shares the pyrs-json
// engine, the four duplicate-key policies and the JSON-style diagnostics.
// These are the targeted counter-tests for that decision; the R14 goldens
// above remain exact byte comparisons with their expectations migrated only
// where the decision explicitly authorized it.

#[test]
fn json_input_applies_all_four_duplicate_key_policies() {
    let dup = r#"{"a":1,"a":2}"#;
    for (policy, expected) in [
        ("as_is", "{\"a\":2}\n"),
        ("last_wins", "{\"a\":2}\n"),
        ("first_wins", "{\"a\":1}\n"),
    ] {
        let (code, out, err) = run_with_stdin(
            &[
                "to-json",
                "--input",
                "json",
                "--duplicate-keys",
                policy,
                "--indent",
                "0",
                "-",
            ],
            dup,
        );
        assert_eq!(code, Some(0), "json {policy}: {err}");
        assert_eq!(out, expected, "json {policy} stdout");
        assert_eq!(err, "", "json {policy} stderr");
    }
    let (code, out, err) = run_with_stdin(
        &[
            "to-json",
            "--input",
            "json",
            "--duplicate-keys",
            "error",
            "--indent",
            "0",
            "-",
        ],
        dup,
    );
    assert_eq!(code, Some(1), "{err}");
    assert_eq!(out, "", "refusal must leave stdout empty");
    assert_eq!(
        err,
        "pyq: JSON parse error: duplicate key: a at $.a (line 0, col 7, 0-indexed)\n",
    );

    // Nested repeats report the full path, not just the bare key.
    let nested = r#"{"a":{"b":1,"b":2}}"#;
    let (code, out, err) = run_with_stdin(
        &[
            "to-json",
            "--input",
            "json",
            "--duplicate-keys",
            "error",
            "--indent",
            "0",
            "-",
        ],
        nested,
    );
    assert_eq!(code, Some(1), "{err}");
    assert_eq!(out, "");
    assert!(err.contains("duplicate key: b at $.a.b"), "{err}");
    assert!(err.contains("0-indexed"), "{err}");
}

#[test]
fn json_family_cli_three_way_parity() {
    // (a) --input json, (b) --input jsonc, (c) from-json --json (the R12
    // entrance pinned to the Python API). All three use one engine now, so
    // every policy gives byte-identical output and diagnostics. The Python
    // API leg is the separate tests/test_json_engine_parity.py gate.
    for text in [
        r#"{"a":1,"a":2}"#,
        r#"{"a":1,"b":2,"a":3}"#,
        r#"{"outer":{"k":1,"k":2}}"#,
    ] {
        for policy in ["as_is", "error", "last_wins", "first_wins"] {
            let via_input = |dialect: &str| {
                run_with_stdin(
                    &[
                        "get",
                        "$",
                        "--input",
                        dialect,
                        "--duplicate-keys",
                        policy,
                        "--json",
                        "-",
                    ],
                    text,
                )
            };
            let via_from_json = run_with_stdin(
                &["from-json", "--json", "--duplicate-keys", policy, "-"],
                text,
            );
            let a = via_input("json");
            let b = via_input("jsonc");
            assert_eq!(a, b, "json vs jsonc: {text} {policy}");
            assert_eq!(a, via_from_json, "input vs from-json: {text} {policy}");
        }
    }
}

#[test]
fn json_input_preserves_number_spellings_across_the_family() {
    // AC7: no f64 round-trip. The big-double sample is the one the Python
    // API cannot match (it returns a rounded float); see N6 in the parity
    // test file. Within the CLI family every spelling is verbatim.
    for spelling in [
        "1e3",
        "1.0",
        "-0",
        "0.123456789012345678901234567890123456789",
        "1e400",
    ] {
        let text = format!(r#"{{"v":{spelling}}}"#);
        let expected = format!("{{\n  \"v\": {spelling}\n}}\n");
        for dialect in ["json", "jsonc"] {
            let (code, out, err) =
                run_with_stdin(&["get", "$", "--input", dialect, "--json", "-"], &text);
            assert_eq!(code, Some(0), "{dialect} {spelling}: {err}");
            assert_eq!(out, expected, "{dialect} {spelling} stdout");
            assert_eq!(err, "", "{dialect} {spelling} stderr");
        }
        let (code, out, err) = run_with_stdin(&["from-json", "--json", "-"], &text);
        assert_eq!(code, Some(0), "from-json {spelling}: {err}");
        assert_eq!(out, expected, "from-json {spelling} stdout");
    }
}

#[test]
fn json_input_reports_every_read_failure_in_json_style() {
    // N5: the YAML-engine loopholes are gone. Every one of these used to be
    // accepted by `--input json`; they now refuse with a uniform message,
    // exit 1 and an empty stdout, exactly like --input jsonc.
    for text in [
        r#"{"a":}"#,
        r#"{"a":1,}"#,
        "{a:1}",
        "{",
        "[1,2",
        r#"{"a":1} {"b":2}"#,
        r#"{"v":0x1F}"#,
        r#"{"v":010}"#,
        r#"{"v":.5}"#,
        "// note\n{\"a\":1}",
    ] {
        let (code, out, err) =
            run_with_stdin(&["to-json", "--input", "json", "--indent", "0", "-"], text);
        assert_eq!(code, Some(1), "{text:?}: expected refusal, got {out:?}");
        assert_eq!(out, "", "{text:?}: stdout must be empty");
        assert!(
            err.starts_with("pyq: JSON parse error: "),
            "{text:?}: {err}"
        );
    }
    // The canonical syntax error keeps the exact R14 jsonc wording.
    let (_, _, err) = run_with_stdin(
        &["to-json", "--input", "json", "--indent", "0", "-"],
        r#"{"a":}"#,
    );
    assert_eq!(
        err,
        "pyq: JSON parse error: expected a JSON value at line 1 column 6\n"
    );
}

#[test]
fn json_input_all_docs_refuses_yaml_streams_but_reads_single_documents() {
    let stream = "---\n{\"v\":1}\n---\n{\"v\":2}\n";
    for argv in [
        vec![
            "to-json",
            "--input",
            "json",
            "--all-docs",
            "--indent",
            "0",
            "-",
        ],
        vec!["validate", "--input", "json", "-"],
    ] {
        let (code, out, err) = run_with_stdin(&argv, stream);
        assert_eq!(code, Some(1), "{argv:?}: {out}");
        assert_eq!(out, "", "{argv:?}: stdout must be empty");
        assert!(
            err.contains("--input json --all-docs does not accept YAML multi-document streams")
                && err.contains("'---'"),
            "{argv:?}: {err}"
        );
    }
    // A single document is still read through the same engine in stream mode.
    let (code, out, err) = run_with_stdin(
        &[
            "to-json",
            "--input",
            "json",
            "--all-docs",
            "--indent",
            "0",
            "-",
        ],
        r#"{"a":1,"a":2}"#,
    );
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(out, "[{\"a\":2}]\n");
    assert_eq!(err, "");

    // Auto detection must not reopen the split: a .json file with --all-docs
    // refuses the same YAML separator instead of falling back to parse_all.
    let dir = fixture_dir("pyq-json-alldocs");
    let file = dir.join("stream.json");
    std::fs::write(&file, stream).unwrap();
    let file = file.to_str().unwrap();
    let (code, out, err) = run(&["to-json", "--all-docs", "--indent", "0", file]);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, Some(1), "{err}");
    assert_eq!(out, "");
    assert!(err.contains("YAML multi-document streams"), "{err}");
}

#[test]
fn validate_json_input_aligns_with_duplicate_policy_and_auto() {
    let dup = r#"{"a":1,"a":2}"#;
    for policy in ["as_is", "last_wins", "first_wins"] {
        let (code, out, err) = run_with_stdin(
            &[
                "validate",
                "--input",
                "json",
                "--duplicate-keys",
                policy,
                "-",
            ],
            dup,
        );
        assert_eq!(code, Some(0), "validate {policy}: {err}");
        assert_eq!(out, "ok\n");
        assert_eq!(err, "");
    }
    let (code, out, err) = run_with_stdin(
        &[
            "validate",
            "--input",
            "json",
            "--duplicate-keys",
            "error",
            "-",
        ],
        dup,
    );
    assert_eq!(code, Some(1), "{err}");
    assert_eq!(out, "");
    assert_eq!(
        err,
        "pyq: JSON parse error: duplicate key: a at $.a (line 0, col 7, 0-indexed)\n"
    );
}

#[test]
fn auto_json_file_and_explicit_stdin_json_share_the_default() {
    let dir = fixture_dir("pyq-json-auto");
    let file = dir.join("dup.json");
    std::fs::write(&file, r#"{"a":1,"a":2}"#).unwrap();
    let file = file.to_str().unwrap();
    let via_auto = run(&["to-json", "--indent", "0", file]);
    let via_explicit = run_with_stdin(
        &["to-json", "--input", "json", "--indent", "0", "-"],
        r#"{"a":1,"a":2}"#,
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        via_auto, via_explicit,
        "auto .json must equal explicit json"
    );
    assert_eq!(via_auto.0, Some(0), "{:?}", via_auto.2);
    assert_eq!(via_auto.1, "{\"a\":2}\n");

    // stdin without an extension still lands on YAML (R14 Q4, unchanged).
    let (code, out, err) = run_with_stdin(
        &[
            "to-json",
            "--duplicate-keys",
            "first_wins",
            "--indent",
            "0",
            "-",
        ],
        r#"{"a":1,"a":2}"#,
    );
    assert_eq!(code, Some(1), "{err}");
    assert_eq!(out, "");
    assert_eq!(err, "pyq: duplicate key: a\n");
}

#[test]
fn schema_is_a_no_op_for_the_json_family() {
    // OQ3: pyrs-json's verbatim reader is the single authority; --schema
    // remains a YAML-only knob and must not change a JSON-family read.
    let text = r#"{"v":1e3,"w":-0,"x":1.0}"#;
    let mut baseline: Option<(Option<i32>, String, String)> = None;
    for schema in ["core", "json", "failsafe", "yaml11"] {
        let (code, out, err) = run_with_stdin(
            &[
                "to-json", "--input", "json", "--schema", schema, "--indent", "0", "-",
            ],
            text,
        );
        assert_eq!(code, Some(0), "schema {schema}: {err}");
        assert_eq!(out, "{\"v\":1e3,\"w\":-0,\"x\":1.0}\n", "schema {schema}");
        assert_eq!(err, "");
        baseline.get_or_insert((code, out, err));
    }
    let (code, out, err) =
        run_with_stdin(&["to-json", "--input", "json", "--indent", "0", "-"], text);
    assert_eq!(Some((code, out, err)), baseline);
}

#[test]
fn help_describes_the_json_family_policy_and_no_stale_jsonc_only_claim() {
    for command in [
        "to-json",
        "get",
        "diff",
        "merge",
        "to-toml",
        "validate",
        "from-json",
    ] {
        let (code, out, err) = run(&[command, "--help"]);
        assert_eq!(code, Some(0), "{command}: {err}");
        let help = out.replace('\n', " ");
        assert!(
            help.contains("--duplicate-keys <POLICY>"),
            "{command}: {help}"
        );
        if command == "from-json" {
            continue;
        }
        assert!(
            !help.contains("only to JSONC/JSON5") && !help.contains("JSONC/JSON5 readers"),
            "{command}: stale policy scope in help: {help}"
        );
        assert!(
            help.contains("JSON-family input") || help.contains("JSON family"),
            "{command}: help must describe the unified JSON family: {help}"
        );
    }
}
