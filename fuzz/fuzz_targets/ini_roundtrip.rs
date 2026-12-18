//! parse -> write -> re-parse -> write -> re-parse -> write over arbitrary INI bytes.
//!
//! This is the INI sibling of `csv_roundtrip.rs`. `parse_ini` feeds the writer
//! and re-reads the result, then discards that tree; this target asks the harder
//! question — does the writer reach a **fixed point** instead of drifting on
//! every round?
//!
//! ```text
//! S0 = input,            A0 = parse(S0)
//! S1 = write(A0),        A1 = parse(S1)
//! S2 = write(A1),        A2 = parse(S2)
//! S3 = write(A2)
//! assert S2 == S3  (text settled)   and   A1 == A2  (semantics settled)
//! ```
//!
//! Two assertions, not one: text equality alone can hide a tree that is still
//! moving, and tree equality alone can hide a spelling that keeps drifting.
//! Neither is replaced by `let _ =`.
//!
//! # Why the fixed point starts at `A1`/`S2`, not at `A0`/`S1`
//!
//! The first write is where every normalisation happens. Comments, blank lines,
//! `=` vs `:` separators, edge whitespace, CRLF endings and duplicate keys are
//! all collapsed on the first `W(R(x))`; a canonical INI document changes on
//! that first round by design (byte-exact `W(R(x)) == x` is contract C0 and is
//! explicitly *not* promised). Only the settled rounds are asked to agree, the
//! same shape `csv_roundtrip.rs` guards for CSV and `yaml_roundtrip.rs` for YAML.
//!
//! # Pass and fail
//!
//! UTF-8 that does not decode passes. A typed reader refusal (`malformed INI
//! line`, `INI key before any section` — A3 continuation lines included) and a
//! documented writer refusal pass, mirroring the parse target. Every *re-parse*
//! of a writer output is a panic on failure, with the emitted text and the
//! original input attached: writer output that its own reader rejects is a bug
//! (the same structural defence as #865), never a `continue`.
//!
//! # The D1-D4 full domain
//!
//! The four ruled-on reader shapes — D1 `[]`, D2 `x]y`/`a[b`, D3 internal `\r`,
//! D4 `a]` spelled `[a] ]` — are ordinary writable shapes, so they reach these
//! assertions rather than being narrowed away by a typed-refusal guard. Keeping
//! them inside the ∀x domain is why the writer spells D4 instead of refusing it.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pyrs_ini::{ini_to_node, to_ini};

fuzz_target!(|data: &[u8]| {
    let Ok(s0) = std::str::from_utf8(data) else {
        return;
    };
    let Ok(a0) = ini_to_node(s0) else {
        return; // typed read refusal = pass
    };
    let Ok(s1) = to_ini(&a0) else {
        return; // typed write refusal = pass
    };
    let a1 = ini_to_node(&s1).unwrap_or_else(|e| {
        panic!("INI writer output failed to re-parse: {e}\n---\n{s1}\n---\n{s0}")
    });
    let s2 = to_ini(&a1)
        .unwrap_or_else(|e| panic!("INI writer rejected its own re-parsed tree: {e}\n---\n{s1}"));
    let a2 = ini_to_node(&s2).unwrap_or_else(|e| {
        panic!("INI second output failed to re-parse: {e}\n---\n{s2}\n---\n{s0}")
    });
    let s3 = to_ini(&a2).unwrap_or_else(|e| {
        panic!("INI writer rejected its own twice-reparsed tree: {e}\n---\n{s2}")
    });
    assert_eq!(
        s2, s3,
        "INI serialization is not a settled fixed point:\nfirst:\n{s2}\nsecond:\n{s3}"
    );
    assert_eq!(a1, a2, "INI parse/write did not settle as a tree");
});
