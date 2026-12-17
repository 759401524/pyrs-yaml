//! Bidirectional XML <-> YAML engine — the hub's XML spoke.
//!
//! XML text goes in through [`from_xml`] and comes back out through
//! [`to_xml`], with the shared [`pyrs_ast::ast::CustomNode`] as the hub's
//! editable representation. There is no editing substrate in this crate:
//! edit the YAML hub, then write it back.
//!
//! ```
//! use pyrs_xml::{from_xml, to_xml};
//! let node = from_xml("<root id=\"7\"><name>Ada</name></root>").unwrap();
//! assert!(matches!(node, pyrs_ast::ast::CustomNode::Mapping { .. }));
//! assert_eq!(to_xml(&node).unwrap(), "<root id=\"7\"><name>Ada</name></root>");
//! ```
//!
//! # Round-trip contract (layered)
//!
//! - **C0**: byte-exact `W(R(x)) == x` is explicitly *not* promised — see the
//!   seven lexical normalisations below.
//! - **C1**: for every tree the writer accepts, `R(W(t)) == C(t)`, where `C`
//!   is the closed eight-rule normalisation (N1–N8).
//! - **C2**: for every input the reader accepts, `W(R(W(R(x)))) == W(R(x))`
//!   and the writer's output is always accepted by the reader.
//!
//! The contract holds for the default options. `to_xml_with_options` with
//! comments/PIs disabled has a narrower contract: its output is accepted by a
//! reader with the same options and is idempotent under that pair.
//!
//! # The key convention
//!
//! Structure that is not an element name carries a `+` prefix: `+@attr`,
//! `+content`, `+c_<n>` (comments), `+p_<n>` (processing instructions). `+` is
//! outside both the YAML plain-scalar indicators and the XML `Name`
//! production, so a reserved key can never collide with a real element name.
//! A text-only element with no attributes short-circuits to a plain scalar
//! instead of a `{+content: ...}` wrapper.
//!
//! # Infoset-preserving, not lexically lossless
//!
//! Element, attribute, comment, PI and character-data structure is kept. The
//! XML declaration, BOM, CDATA delimiters, entity spelling, self-closing vs
//! explicit end tags, attribute quote style and inter-attribute whitespace are
//! not: all seven are normalised away by the mapping.
//!
//! # DTD and entities are refused structurally
//!
//! There is no DTD table, no external fetch and no I/O dependency. A
//! `<!DOCTYPE` or `<!ENTITY` is refused at the `<!` classification step,
//! *before* any content is read — a parse-then-filter design would expand a
//! billion-laughs bomb before the filter could see the declaration. Only the
//! five predefined references and numeric character references are decoded;
//! every other `&name;` is a refusal.
//!
//! # `no_std`
//!
//! The crate is `#![no_std]` and uses `alloc`, so it builds for a target with
//! no standard library at all (`cargo build --no-default-features --target
//! thumbv7em-none-eabi -p pyrs-xml`). The `std` feature is on by default for
//! the host test harness.

#![no_std]

#[macro_use]
extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

pub mod error;
pub mod mapping;
pub mod model;
pub mod scanner;
pub mod writer;

pub use error::XmlError;
pub use mapping::{XmlOptions, from_xml, from_xml_with_options};
pub use writer::{to_xml, to_xml_with_options};
// `to_xml` is a real serializer symbol: SERIALIZER_RE (quality_matrix.py)
// intentionally detects it so the XML round-trip row moves from `n/a` to
// `yes`. Do not hide the export to keep that probe silent.
