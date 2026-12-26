//! `parse_xml`: the XML reader path of the bidirectional XML engine under arbitrary bytes.
//!
//! Two paths, one question — does either one crash?
//!   * default (`from_xml`, max_depth=256 / max_nodes=1M): the scanner and mapper's ordinary
//!     panic surface — DTD/ENTITY boundary refusal, malformed markup, QName/entity decode,
//!     comments/PIs, and the `+`-prefix mapping tree up to the 256-level cap.
//!   * tight cap (`from_xml_with_options`, max_depth=1 / max_nodes=3): the E-XML-011 /
//!     E-XML-012 branches, which a small fuzz input cannot reach under the default caps.
//!
//! A typed `XmlError` from either path is a pass — this parse-only target covers the reader half of
//! the bidirectional engine, so every refusal is the engine's answer. A panic, stack overflow or
//! OOM is a bug. Non-UTF-8 bytes return
//! before either call: the engine's contract starts at `&str` (same as `parse_schema.rs`).
//! Both calls are held in `let _ =`, so every seed reaches the no-panic assertion — like
//! `parse_schema`, this target belongs in `seed_reach`'s `EXPLAINED_ABSENT` list, not in
//! `SKIP_ON_REFUSAL`.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pyrs_xml::{XmlOptions, from_xml, from_xml_with_options};

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };

    let tight = XmlOptions {
        max_depth: 1,
        max_nodes: 3,
        ..XmlOptions::default() // comments/PI flags stay at their defaults
    };

    // Both paths run unconditionally. A typed Err is the answer being asked for,
    // never a reason to skip — so no `continue`, no result inspection.
    let _ = from_xml(text);
    let _ = from_xml_with_options(text, &tight);
});
