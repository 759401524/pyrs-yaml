//! The XML engine's refusals: fourteen stable read codes and four write codes.
//!
//! Read variants name a line and column (or an option field) rather than only
//! a shape, because XML is edited by hand: the engine's job is to say *where*.
//! Write variants name the AST path instead: there are no source coordinates
//! for a shape the writer cannot spell.
//!
//! The codes are stable strings because the Python layer maps them onto the
//! localized `xml-parse-error` / `xml-serialize-error` catalog keys, and a
//! script matching on a code must not have to parse a message that is
//! translated four ways. `E-XML-001` through `E-XML-014` are parse refusals;
//! `E-XML-015` through `E-XML-018` are write refusals.

use alloc::string::String;
use core::fmt;

/// A read refusal from the XML engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum XmlError {
    /// `<!DOCTYPE` was seen; refused at the markup boundary (`E-XML-001`).
    DtdDeclared {
        /// 1-based line the token starts on.
        line: usize,
        /// 1-based column the token starts on.
        column: usize,
    },
    /// `<!ENTITY` was seen, inside or outside a DTD (`E-XML-002`).
    EntityDeclaration {
        /// 1-based line the token starts on.
        line: usize,
        /// 1-based column the token starts on.
        column: usize,
    },
    /// A named reference outside the five predefined ones (`E-XML-003`).
    UndeclaredEntity {
        /// The entity name between `&` and `;`.
        name: String,
        /// 1-based line of the `&`.
        line: usize,
        /// 1-based column of the `&`.
        column: usize,
    },
    /// Well-formedness failure the scanner/mapping cannot repair (`E-XML-004`).
    MalformedMarkup {
        /// 1-based line the defect starts on.
        line: usize,
        /// 1-based column the defect starts on.
        column: usize,
        /// What was wrong, in engine vocabulary.
        detail: String,
    },
    /// An end tag that does not match its open tag literally (`E-XML-005`).
    MismatchedEndTag {
        /// The open tag's QName.
        expected: String,
        /// The end tag's QName.
        found: String,
        /// 1-based line of the end tag.
        line: usize,
        /// 1-based column of the end tag.
        column: usize,
    },
    /// A second root-level element (`E-XML-006`).
    MultipleRoots {
        /// 1-based line of the second root.
        line: usize,
        /// 1-based column of the second root.
        column: usize,
    },
    /// A comment or PI outside the root element (`E-XML-007`).
    UnsupportedDocumentNode {
        /// `comment` or `processing-instruction`.
        kind: String,
        /// 1-based line of the node.
        line: usize,
        /// 1-based column of the node.
        column: usize,
    },
    /// An XML declaration other than version 1.0 / UTF-8 (`E-XML-008`).
    UnsupportedDeclaration {
        /// What was unsupported.
        detail: String,
    },
    /// The same attribute name twice on one element (`E-XML-009`).
    DuplicateAttribute {
        /// The duplicated attribute QName.
        name: String,
        /// 1-based line of the second occurrence.
        line: usize,
        /// 1-based column of the second occurrence.
        column: usize,
    },
    /// A numeric reference outside XML 1.0 valid characters (`E-XML-010`).
    InvalidCharacterReference {
        /// The reference text, e.g. `&#xD800;`.
        text: String,
        /// 1-based line of the `&`.
        line: usize,
        /// 1-based column of the `&`.
        column: usize,
    },
    /// Element nesting exceeded `XmlOptions::max_depth` (`E-XML-011`).
    DepthLimitExceeded {
        /// The configured cap.
        limit: usize,
    },
    /// Too many materialised nodes (`E-XML-012`).
    NodeLimitExceeded {
        /// The configured cap.
        limit: usize,
    },
    /// A QName prefix with no in-scope `xmlns:` binding (`E-XML-013`).
    UndeclaredPrefix {
        /// The prefix without a colon.
        prefix: String,
        /// 1-based line of the QName.
        line: usize,
        /// 1-based column of the QName.
        column: usize,
    },
    /// `XmlOptions::validate()` failed before any input was read (`E-XML-014`).
    InvalidOptions {
        /// `max_depth` or `max_nodes`.
        field: &'static str,
        /// Why the value is invalid.
        detail: String,
    },
    /// The document root is not a single scalar-keyed element mapping, or an
    /// element value is a sequence/alias where XML has no spelling (`E-XML-015`).
    UnsupportedRoot {
        /// What the root (or element) shape was, and what XML requires.
        detail: String,
    },
    /// A reserved key or content shape has no XML spelling (`E-XML-016`).
    UnsupportedShape {
        /// Where the offending node sits (`$.root.a`, ...).
        path: String,
        /// What cannot be spelled.
        detail: String,
    },
    /// An element/attribute name is not an XML `Name`, or its prefix is
    /// unbound (`E-XML-017`).
    InvalidName {
        /// The offending QName.
        name: String,
        /// Why it cannot be written.
        detail: String,
    },
    /// A value cannot be written without producing XML the reader refuses,
    /// or an output cap was exceeded (`E-XML-018`).
    UnspellableValue {
        /// Where the offending node sits (`$.root.a`, ...).
        path: String,
        /// What cannot be spelled.
        detail: String,
    },
}

impl XmlError {
    /// The stable code this refusal carries.
    pub fn code(&self) -> &'static str {
        match self {
            Self::DtdDeclared { .. } => "E-XML-001",
            Self::EntityDeclaration { .. } => "E-XML-002",
            Self::UndeclaredEntity { .. } => "E-XML-003",
            Self::MalformedMarkup { .. } => "E-XML-004",
            Self::MismatchedEndTag { .. } => "E-XML-005",
            Self::MultipleRoots { .. } => "E-XML-006",
            Self::UnsupportedDocumentNode { .. } => "E-XML-007",
            Self::UnsupportedDeclaration { .. } => "E-XML-008",
            Self::DuplicateAttribute { .. } => "E-XML-009",
            Self::InvalidCharacterReference { .. } => "E-XML-010",
            Self::DepthLimitExceeded { .. } => "E-XML-011",
            Self::NodeLimitExceeded { .. } => "E-XML-012",
            Self::UndeclaredPrefix { .. } => "E-XML-013",
            Self::InvalidOptions { .. } => "E-XML-014",
            Self::UnsupportedRoot { .. } => "E-XML-015",
            Self::UnsupportedShape { .. } => "E-XML-016",
            Self::InvalidName { .. } => "E-XML-017",
            Self::UnspellableValue { .. } => "E-XML-018",
        }
    }

    /// Whether the refusal came from the reader (`xml-parse-error`) or from
    /// the writer (`xml-serialize-error`). The Python binding uses this to
    /// choose the catalog key, so the classification belongs here.
    pub fn is_parse_error(&self) -> bool {
        matches!(
            self,
            Self::DtdDeclared { .. }
                | Self::EntityDeclaration { .. }
                | Self::UndeclaredEntity { .. }
                | Self::MalformedMarkup { .. }
                | Self::MismatchedEndTag { .. }
                | Self::MultipleRoots { .. }
                | Self::UnsupportedDocumentNode { .. }
                | Self::UnsupportedDeclaration { .. }
                | Self::DuplicateAttribute { .. }
                | Self::InvalidCharacterReference { .. }
                | Self::DepthLimitExceeded { .. }
                | Self::NodeLimitExceeded { .. }
                | Self::UndeclaredPrefix { .. }
                | Self::InvalidOptions { .. }
        )
    }
}

impl fmt::Display for XmlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The stable code travels with the message: the Python binding puts
        // Display in the localized detail, and scripts match on the code.
        write!(f, "{}: ", self.code())?;
        match self {
            Self::DtdDeclared { line, column } => {
                write!(f, "DTD declaration refused at line {line}, column {column}")
            }
            Self::EntityDeclaration { line, column } => {
                write!(
                    f,
                    "entity declaration refused at line {line}, column {column}"
                )
            }
            Self::UndeclaredEntity { name, line, column } => write!(
                f,
                "undeclared entity &{name}; at line {line}, column {column}"
            ),
            Self::MalformedMarkup {
                line,
                column,
                detail,
            } => write!(f, "malformed XML at line {line}, column {column}: {detail}"),
            Self::MismatchedEndTag {
                expected,
                found,
                line,
                column,
            } => write!(
                f,
                "mismatched end tag at line {line}, column {column}: expected </{expected}>, found </{found}>"
            ),
            Self::MultipleRoots { line, column } => {
                write!(f, "multiple root elements at line {line}, column {column}")
            }
            Self::UnsupportedDocumentNode { kind, line, column } => write!(
                f,
                "document-level {kind} is unsupported at line {line}, column {column}"
            ),
            Self::UnsupportedDeclaration { detail } => {
                write!(f, "unsupported XML declaration: {detail}")
            }
            Self::DuplicateAttribute { name, line, column } => {
                write!(
                    f,
                    "duplicate attribute {name} at line {line}, column {column}"
                )
            }
            Self::InvalidCharacterReference { text, line, column } => write!(
                f,
                "invalid character reference {text} at line {line}, column {column}"
            ),
            Self::DepthLimitExceeded { limit } => {
                write!(f, "XML depth limit {limit} exceeded")
            }
            Self::NodeLimitExceeded { limit } => {
                write!(f, "XML node limit {limit} exceeded")
            }
            Self::UndeclaredPrefix {
                prefix,
                line,
                column,
            } => write!(
                f,
                "undeclared namespace prefix {prefix:?} at line {line}, column {column}"
            ),
            Self::InvalidOptions { field, detail } => {
                write!(f, "invalid XML option {field}: {detail}")
            }
            Self::UnsupportedRoot { detail } => {
                write!(f, "unsupported XML document root: {detail}")
            }
            Self::UnsupportedShape { path, detail } => {
                write!(f, "unsupported XML shape at {path}: {detail}")
            }
            Self::InvalidName { name, detail } => {
                write!(f, "invalid XML name {name:?}: {detail}")
            }
            Self::UnspellableValue { path, detail } => {
                write!(f, "unspellable XML value at {path}: {detail}")
            }
        }
    }
}

impl core::error::Error for XmlError {}

#[cfg(test)]
mod tests {
    use super::XmlError;
    use alloc::string::ToString;

    #[test]
    fn every_refusal_carries_its_own_code() {
        let cases: [(XmlError, &str); 18] = [
            (XmlError::DtdDeclared { line: 1, column: 1 }, "E-XML-001"),
            (
                XmlError::EntityDeclaration { line: 1, column: 1 },
                "E-XML-002",
            ),
            (
                XmlError::UndeclaredEntity {
                    name: "x".to_string(),
                    line: 1,
                    column: 1,
                },
                "E-XML-003",
            ),
            (
                XmlError::MalformedMarkup {
                    line: 1,
                    column: 1,
                    detail: "x".to_string(),
                },
                "E-XML-004",
            ),
            (
                XmlError::MismatchedEndTag {
                    expected: "a".to_string(),
                    found: "b".to_string(),
                    line: 1,
                    column: 1,
                },
                "E-XML-005",
            ),
            (XmlError::MultipleRoots { line: 1, column: 1 }, "E-XML-006"),
            (
                XmlError::UnsupportedDocumentNode {
                    kind: "comment".to_string(),
                    line: 1,
                    column: 1,
                },
                "E-XML-007",
            ),
            (
                XmlError::UnsupportedDeclaration {
                    detail: "x".to_string(),
                },
                "E-XML-008",
            ),
            (
                XmlError::DuplicateAttribute {
                    name: "x".to_string(),
                    line: 1,
                    column: 1,
                },
                "E-XML-009",
            ),
            (
                XmlError::InvalidCharacterReference {
                    text: "&#xD800;".to_string(),
                    line: 1,
                    column: 1,
                },
                "E-XML-010",
            ),
            (XmlError::DepthLimitExceeded { limit: 2 }, "E-XML-011"),
            (XmlError::NodeLimitExceeded { limit: 2 }, "E-XML-012"),
            (
                XmlError::UndeclaredPrefix {
                    prefix: "p".to_string(),
                    line: 1,
                    column: 1,
                },
                "E-XML-013",
            ),
            (
                XmlError::InvalidOptions {
                    field: "max_depth",
                    detail: "x".to_string(),
                },
                "E-XML-014",
            ),
            (
                XmlError::UnsupportedRoot {
                    detail: "x".to_string(),
                },
                "E-XML-015",
            ),
            (
                XmlError::UnsupportedShape {
                    path: "$.r".to_string(),
                    detail: "x".to_string(),
                },
                "E-XML-016",
            ),
            (
                XmlError::InvalidName {
                    name: "1x".to_string(),
                    detail: "x".to_string(),
                },
                "E-XML-017",
            ),
            (
                XmlError::UnspellableValue {
                    path: "$.r".to_string(),
                    detail: "x".to_string(),
                },
                "E-XML-018",
            ),
        ];
        for (error, code) in cases {
            assert_eq!(error.code(), code);
        }
    }

    #[test]
    fn read_refusals_are_parse_errors_and_write_refusals_are_not() {
        let read: [XmlError; 14] = [
            XmlError::DtdDeclared { line: 1, column: 1 },
            XmlError::EntityDeclaration { line: 1, column: 1 },
            XmlError::UndeclaredEntity {
                name: "x".to_string(),
                line: 1,
                column: 1,
            },
            XmlError::MalformedMarkup {
                line: 1,
                column: 1,
                detail: "x".to_string(),
            },
            XmlError::MismatchedEndTag {
                expected: "a".to_string(),
                found: "b".to_string(),
                line: 1,
                column: 1,
            },
            XmlError::MultipleRoots { line: 1, column: 1 },
            XmlError::UnsupportedDocumentNode {
                kind: "comment".to_string(),
                line: 1,
                column: 1,
            },
            XmlError::UnsupportedDeclaration {
                detail: "x".to_string(),
            },
            XmlError::DuplicateAttribute {
                name: "x".to_string(),
                line: 1,
                column: 1,
            },
            XmlError::InvalidCharacterReference {
                text: "&#0;".to_string(),
                line: 1,
                column: 1,
            },
            XmlError::DepthLimitExceeded { limit: 1 },
            XmlError::NodeLimitExceeded { limit: 1 },
            XmlError::UndeclaredPrefix {
                prefix: "p".to_string(),
                line: 1,
                column: 1,
            },
            XmlError::InvalidOptions {
                field: "max_depth",
                detail: "x".to_string(),
            },
        ];
        for error in read {
            assert!(error.is_parse_error(), "{error}");
        }
        let write: [XmlError; 4] = [
            XmlError::UnsupportedRoot {
                detail: "x".to_string(),
            },
            XmlError::UnsupportedShape {
                path: "$.r".to_string(),
                detail: "x".to_string(),
            },
            XmlError::InvalidName {
                name: "x".to_string(),
                detail: "x".to_string(),
            },
            XmlError::UnspellableValue {
                path: "$.r".to_string(),
                detail: "x".to_string(),
            },
        ];
        for error in write {
            assert!(!error.is_parse_error(), "{error}");
        }
    }

    #[test]
    fn a_refusal_names_its_position() {
        let error = XmlError::MalformedMarkup {
            line: 7,
            column: 3,
            detail: "bad name".to_string(),
        };
        let text = error.to_string();
        assert!(text.contains('7'), "{text}");
        assert!(text.contains('3'), "{text}");
    }
}
