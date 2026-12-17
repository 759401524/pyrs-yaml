//! CSV reader and writer, fuzzed together over the reader's half of the contract.
//!
//! The promise is narrow and absolute: a tree `from_csv` accepts must be writable by
//! `to_csv_text`, and the text that writer produces must be re-readable by the same reader.
//! A writer spelling drift that the reader no longer accepts is a bug the moment it lands,
//! not a documented exception. The other half of the contract — that the writer *settles*
//! instead of drifting on every round — is asserted by `csv_roundtrip.rs`, which discards
//! nothing: this target re-reads `to_csv_text`'s output only to check it is accepted, and
//! throws that second tree away. Both targets are needed; neither implies the other.
//!
//! Typed rejections pass. `from_csv` refuses an unterminated quote (`E-CSV-001`), a ragged
//! record (`E-CSV-002`) and a duplicate header name (`E-CSV-003`) with a position; those are
//! the reader's answers, not crashes. UTF-8 that does not decode passes for the same reason it
//! does in the other targets.
//!
//! A writer failure is a panic here, not a pass. The reader produces only scalars, nulls,
//! mappings and sequences of mappings, all of which the writer can spell; `E-CSV-004/005`
//! describe shapes of an arbitrary hub tree, not anything `from_csv` returns. This is why
//! the TOML parse target's "writer rejection is a pass" cannot be copied over: there it is
//! a noted/aliased hub node leaving 1.0 syntax, here it would be the reader breaking its
//! own product. The typed `CsvError` is reported in the panic along with both texts.
//!
//! Only the default API is used — no `CsvOptions`, delimiter, line terminator, header or
//! inference matrix. Option semantics already have their own tiers in
//! `tests/test_property_csv.py` and `tests/test_csv_spec_table.py`; an option matrix would
//! multiply the state `seed_reach::reaches` must describe, and it asserts a different byte
//! contract from the default one this target guards.
//!
//! U+FEFF needs no narrowing at the entry. The reader still strips a document-leading BOM
//! (`parser.rs:160`), but the writer now quotes a U+FEFF wherever it appears in a field
//! (`writer.rs::must_quote`), so a first column name that *is* a BOM is written as
//! `"\u{feff}",...` and re-read as that name instead of as a document mark. The
//! `"\u{feff}",\n1,2\n` shape - once a known defect that had to be excluded - is now a seed
//! (`bom-first-name.seed`) and asserts this target's promise. A genuine document BOM is
//! still stripped, covered by `parser.rs:532-536` and by `bom-document.seed`.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pyrs_csv::{from_csv, to_csv_text};

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let Ok(node) = from_csv(text) else {
        return; // typed rejection is a pass
    };
    let out = to_csv_text(&node).unwrap_or_else(|e| {
        panic!("CSV writer rejected a tree its own reader produced: {e}\n---\n{text}")
    });
    from_csv(&out).unwrap_or_else(|e| {
        panic!("CSV writer output failed to re-parse: {e}\n---\n{out}\n---\n{text}")
    });
});
