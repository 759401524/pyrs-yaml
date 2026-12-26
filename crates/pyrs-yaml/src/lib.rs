//! # pyrs-yaml
//!
//! High-performance Python library for YAML, TOML, JSON, JSONC, JSON5, CSV/TSV, bidirectional INI and
//! bidirectional XML with perfect round-trip support.
//! Built on top of pyrs-yaml-core, pyrs-json, and pyrs-toml.

// Explicit re-exports from pyrs-yaml-core (no wildcard — each module must be
// opted in to keep the public API surface intentional).
pub use pyrs_yaml_core::{ast, editing, error, i18n, parser, serializer, splice};

pub mod py;

// PyO3 exception types
pyo3::create_exception!(pyrs_yaml, YamlParseError, pyo3::exceptions::PyValueError);
pyo3::create_exception!(
    pyrs_yaml,
    YamlSerializeError,
    pyo3::exceptions::PyValueError
);
pyo3::create_exception!(pyrs_yaml, YamlTypeError, pyo3::exceptions::PyTypeError);
pyo3::create_exception!(pyrs_yaml, YamlValidateError, pyo3::exceptions::PyValueError);
pyo3::create_exception!(pyrs_yaml, YamlEditError, pyo3::exceptions::PyValueError);
pyo3::create_exception!(pyrs_yaml, YamlPathError, pyo3::exceptions::PyValueError);
pyo3::create_exception!(pyrs_yaml, YamlMaxDepthError, pyo3::exceptions::PyValueError);
pyo3::create_exception!(
    pyrs_yaml,
    YamlDuplicateKeyError,
    pyo3::exceptions::PyValueError
);
pyo3::create_exception!(pyrs_yaml, YamlTagError, pyo3::exceptions::PyValueError);
pyo3::create_exception!(pyrs_yaml, YamlTagSkip, crate::YamlTagError);
