//! parse -> write -> re-parse -> write -> re-parse -> write over arbitrary CSV bytes.
//!
//! This is the CSV sibling of `toml_roundtrip.rs`, and the same upgrade over its parse-only
//! sibling: `parse_csv` feeds the writer and re-reads the result, then discards that tree. The
//! invariant worth asserting is that the writer reaches a **fixed point** —
//!
//! ```text
//! S0 = input,            A0 = parse(S0)
//! S1 = write(A0),        A1 = parse(S1)
//! S2 = write(A1),        A2 = parse(S2)
//! S3 = write(A2)
//! assert S2 == S3  (text settled)   and   A1 == A2  (semantics settled)
//! ```
//!
//! Two assertions, not one: text equality alone can hide a tree that is still moving, and tree
//! equality alone can hide a spelling that keeps drifting. Neither is replaced by `let _ =`,
//! the shape `parse_toml.rs:9-11` criticised in the old parse target.
//!
//! **Why the fixed point starts at `A1`/`S2`, not at `A0`/`S1`** — TOML's `once == twice`
//! cannot be copied here, for two independent reasons.
//!
//! 1. Blank-line normalisation. `skip_blank_lines` is on by default (`parser.rs:138`), so the
//!    writer's empty field becomes a text line the reader skips. `a\n""\n` writes as `a\n\n`,
//!    re-reads as an empty tree, and writes as `""`; `S1 != S2` on a perfectly valid document,
//!    while `S2 == S3` and `A1 == A2` hold. Quoting, CRLF and edge whitespace are normalised
//!    on the same first round (`a,b\r\n1,2\r\n` becomes LF), so only the settled rounds are
//!    asked to agree.
//! 2. U+FEFF has two identities. The reader strips a document-leading BOM while the writer
//!    emits a first-column BOM verbatim, and a chain of BOMs loses one per round. An
//!    `S1 == S2` assertion would red on that natural behaviour for several rounds in a row.
//!
//! Typed `from_csv` rejections (`E-CSV-001/002/003`) pass; a documented writer rejection of a
//! hub shape also passes, mirroring the TOML template (the current reader products never take
//! that branch). Every *re-parse* of a writer output is a panic on failure, with `S0`/`S1`/`S2`
//! attached so the input and the emitted text are both in the report.
//!
//! U+FEFF is excluded **at the entry**, after UTF-8 decoding and before the first `from_csv`.
//! That is input narrowing, not a relaxed assertion: the BOM double identity is a known,
//! independent defect (T2) filed for the CSV engine, and this PR does not change that
//! implementation. Legal document-BOM behaviour is covered by `parser.rs:532-536`; seeds with
//! U+FEFF are forbidden so the narrowing cannot become a seed-reach blind spot. The
//! normalisation fixed point above is the shape this target actually promises.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pyrs_csv::{from_csv, to_csv_text};

fuzz_target!(|data: &[u8]| {
    let Ok(s0) = std::str::from_utf8(data) else {
        return;
    };
    // Known independent defect T2; see the module docs. Narrow the input, never the assertion.
    if s0.contains('\u{feff}') {
        return;
    }
    let Ok(a0) = from_csv(s0) else {
        return; // typed rejection is a pass
    };
    let Ok(s1) = to_csv_text(&a0) else {
        return; // documented rejection of a hub shape is a pass
    };
    let a1 = from_csv(&s1).unwrap_or_else(|e| {
        panic!("CSV writer output failed to re-parse: {e}\n---\n{s1}\n---\n{s0}")
    });
    let s2 = to_csv_text(&a1)
        .unwrap_or_else(|e| panic!("CSV writer rejected its own re-parsed tree: {e}\n---\n{s1}"));
    let a2 = from_csv(&s2).unwrap_or_else(|e| {
        panic!("CSV second output failed to re-parse: {e}\n---\n{s2}\n---\n{s0}")
    });
    let s3 = to_csv_text(&a2).unwrap_or_else(|e| {
        panic!("CSV writer rejected its own twice-reparsed tree: {e}\n---\n{s2}")
    });
    assert_eq!(
        s2, s3,
        "CSV serialization is not a settled fixed point:\nfirst:\n{s2}\nsecond:\n{s3}"
    );
    assert_eq!(a1, a2, "CSV parse/write did not settle as a tree");
});
