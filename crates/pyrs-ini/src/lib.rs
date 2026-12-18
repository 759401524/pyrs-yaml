//! INI read/write over the shared `pyrs-ast` tree.
//!
//! `ini_to_node` is the reader migrated verbatim from `pyrs-yaml-cli`; its
//! error strings are part of a frozen golden contract and must not change.
//! `to_ini` is the deterministic writer: an all-quoted `CustomNode` tree is
//! rendered as `[section]` / `key = value` lines with LF endings, no BOM,
//! no comments and no continuation lines.
//!
//! # Contract (see `.workbuddy/ini-writer-design.md` §0, §2, §3)
//!
//! - **C0** byte-exact `W(R(x)) == x` is explicitly *not* promised. Comments,
//!   separator spelling, indentation, trailing blanks, line endings and
//!   reader-version-specific tail comments are not fields of the tree.
//! - **C1** `R(W(t)) == C_R(t)` for every tree the writer accepts, where
//!   `C_R` is the closed normalization in [`writer::canonicalize`].
//! - **C2** the text fixed point `W(R(W(R(x)))) == W(R(x))`.
//!
//! A3 continuation lines are outside the closed loop: the reader refuses
//! them and the writer never emits them. A `DEFAULT` section is an ordinary
//! section (no inheritance).

pub mod error;
pub mod reader;
pub mod writer;

pub use error::IniError;
pub use reader::ini_to_node;
pub use writer::to_ini;
