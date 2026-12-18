//! Reader and writer fuzzed together over the reader's half of the INI contract:
//! a tree `ini_to_node` accepts must be writable by `to_ini`, and that text must
//! be re-readable by the same reader. The fixed point is `ini_roundtrip`'s job.
//!
//! This is the INI sibling of `parse_csv.rs`. The promise is narrow and absolute:
//! a writer that cannot spell a tree its own reader just produced is a bug the
//! moment it lands, not a documented exception. This target re-reads `to_ini`'s
//! output only to check it is accepted, then throws that second tree away; the
//! writer's *settling* is asserted separately by `ini_roundtrip.rs`. Both are
//! needed and neither implies the other.
//!
//! # Contract and the D1-D4 boundary
//!
//! `R` = `pyrs_ini::ini_to_node`, `W` = `pyrs_ini::to_ini`, `x` = INI bytes.
//! The reader emits a deterministic shape: a top-level plain mapping of
//! `{ section: { "key": "value" } }` with plain section names and double-quoted
//! key/value scalars. Every shape the reader can emit is one the writer can
//! spell — this is the whole point of keeping reader and writer in one crate.
//! In particular the four ruled-on edges are **normal, writable shapes**, not
//! reasons to add a typed-refusal guard that would silently skip them:
//!
//! - **D1** an empty section name (`[]`) writes back as `[]` and reads as `""`.
//! - **D2** a key holding `]` or a non-leading `[` (`x]y`, `a[b`) is data; only
//!   a *leading* `[` is section syntax and the reader never emits such a key.
//! - **D3** an internal `\r` is data; only edge whitespace (and `\n`) is a
//!   write refusal, because only those are what `trim()` would destroy.
//! - **D4** a section name ending in `]` is reader-produced (e.g. `[a] ]`),
//!   and the writer spells it with a separating space (`a]` -> `[a] ]`) so the
//!   reader returns the original name.
//!
//! Refusing any of those here would turn a correct reader product into a
//! panic, which is exactly the defect this target exists to catch.
//!
//! # Pass and fail
//!
//! UTF-8 that does not decode passes; a typed reader refusal (`malformed INI
//! line`, `INI key before any section`) passes, since the reader never handed
//! the writer a tree. A writer failure or a failed re-read is a panic with both
//! texts attached — a writer spelling drift is the bug, not an exception to be
//! narrowed away. A3 continuation lines are outside the closed loop: the reader
//! refuses them before the writer is ever called (typed refusal = pass).
//!
//! Only the default, option-free API is used: INI has no delimiter/quoting
//! matrix, so there is no option state for `seed_reach::reaches` to describe.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pyrs_ini::{ini_to_node, to_ini};

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let Ok(node) = ini_to_node(text) else {
        return; // typed parse refusal = pass
    };
    let out = to_ini(&node).unwrap_or_else(|e| {
        panic!("INI writer rejected a tree its own reader produced: {e}\n---\n{text}")
    });
    ini_to_node(&out).unwrap_or_else(|e| {
        panic!("INI writer output failed to re-parse: {e}\n---\n{out}\n---\n{text}")
    });
});
