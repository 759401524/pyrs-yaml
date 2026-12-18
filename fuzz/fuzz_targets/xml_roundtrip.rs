//! `xml_roundtrip`: parse -> write -> re-parse -> write -> re-parse -> write
//! over arbitrary UTF-8 bytes.
//!
//! XML is the one spoke whose byte-level round trip is impossible: the
//! declaration, BOM, CDATA delimiters, entity spelling, self-closing form,
//! attribute quote style and inter-attribute whitespace are all normalised
//! away by the reader. The contract that *is* measurable is the settled text:
//!
//! ```text
//! x  = input,            A0 = R(x)       typed parse refusal = pass
//! S1 = W(A0),            A1 = R(S1)      panic here = writer output the reader rejects
//! S2 = W(A1),            A2 = R(S2)
//! S3 = W(A2)
//! assert S2 == S3  (text fixed point)   and   A1 == A2  (semantics fixed point)
//! ```
//!
//! The fixed point starts at `S2`, the same place `csv_roundtrip` and
//! `toml_roundtrip` start. `S1 == S2` is deliberately **not** asserted: layout
//! whitespace in a mixed-content element is dropped by the reader, so the
//! first write can legitimately differ from the second while the text is
//! already settled from then on.
//!
//! Every re-parse of a writer output panics on failure instead of returning:
//! the writer's output being accepted by its own reader is invariant 1 of the
//! layered contract, so a `let _ =` here would hide exactly the bug this
//! target exists to catch. Typed refusals from `R(x)` or `W(A0)` are passes.
//! DTD/external-entity inputs are refused at the reader's `<!` boundary and
//! never reach the writer. Only default options are exercised here; the
//! `comments=false` / `pi=false` matrix belongs to the property tier.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pyrs_xml::{from_xml, to_xml};

fuzz_target!(|data: &[u8]| {
    let Ok(x) = std::str::from_utf8(data) else {
        return;
    };
    let Ok(a0) = from_xml(x) else {
        return; // typed parse refusal is a pass
    };
    let Ok(s1) = to_xml(&a0) else {
        return; // typed write refusal is a pass
    };
    let a1 = from_xml(&s1).unwrap_or_else(|e| {
        panic!("writer output was refused by the reader: {e}\n--- s1 ---\n{s1}\n--- input ---\n{x}")
    });
    let s2 = to_xml(&a1)
        .unwrap_or_else(|e| panic!("writer refused its own re-parsed tree: {e}\n---\n{s1}"));
    let a2 = from_xml(&s2).unwrap_or_else(|e| {
        panic!("second writer output was refused by the reader: {e}\n--- s2 ---\n{s2}\n--- input ---\n{x}")
    });
    let s3 = to_xml(&a2)
        .unwrap_or_else(|e| panic!("writer refused its twice-reparsed tree: {e}\n---\n{s2}"));
    assert_eq!(
        s2, s3,
        "XML serialization is not a settled fixed point:\nfirst:\n{s2}\nsecond:\n{s3}"
    );
    assert_eq!(a1, a2, "XML parse/write did not settle as a tree");
});
