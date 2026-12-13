//! JSON ⇄ `CustomNode` projection via the core native engine.
//!
//! The CLI's JSON surface now delegates entirely to the `pyrs-json` crate
//! (RFC 8259 grammar, exact line/col errors, verbatim number spelling). The
//! historical `serde_json::Value` intermediate is gone.

use pyrs_json::{JsonDuplicateKeys, JsonParseOptions, from_json_with_options};
use pyrs_yaml_core::ast::CustomNode;
use pyrs_yaml_core::error::ParseError;

/// AST -> compact JSON text.
pub fn node_to_json(node: &CustomNode) -> Result<String, String> {
    pyrs_json::to_json_text(node).map_err(|e| e.to_string())
}

/// AST -> pretty JSON text with `indent` spaces per level.
pub fn node_to_json_pretty(node: &CustomNode, indent: usize) -> Result<String, String> {
    pyrs_json::to_json_text_pretty(node, indent).map_err(|e| e.to_string())
}

/// AST -> JSONC text (comments carried on the AST re-emitted as
/// `//` / `/* */` notes; see the #122 comment-preservation work).
pub fn node_to_jsonc(node: &CustomNode) -> Result<String, String> {
    pyrs_json::to_jsonc_text(node).map_err(|e| e.to_string())
}

/// JSONC variant of [`node_to_json_pretty`].
pub fn node_to_jsonc_pretty(node: &CustomNode, indent: usize) -> Result<String, String> {
    pyrs_json::to_jsonc_text_pretty(node, indent).map_err(|e| e.to_string())
}

/// AST -> JSON5 text (single-quoted strings where safer, JSON5 number
/// spellings, comments).
pub fn node_to_json5(node: &CustomNode) -> Result<String, String> {
    pyrs_json::to_json5_text(node).map_err(|e| e.to_string())
}

/// JSON5 variant of [`node_to_json_pretty`].
pub fn node_to_json5_pretty(node: &CustomNode, indent: usize) -> Result<String, String> {
    pyrs_json::to_json5_text_pretty(node, indent).map_err(|e| e.to_string())
}

/// Parse JSON text into the AST with the CLI's minimum-quoting policy:
/// strings that would re-resolve (numbers, bool words, null words) are
/// emitted as DoubleQuoted scalars by the core parser; everything else is
/// Plain.
pub fn json_to_node(text: &str) -> Result<CustomNode, String> {
    pyrs_json::from_json(text).map_err(|e| format!("JSON parse error: {e}"))
}

/// JSONC variant of [`json_to_node`]: accepts `// line` and `/* block */`
/// comments alongside the strict RFC 8259 grammar.
pub fn json_to_node_jsonc(text: &str) -> Result<CustomNode, String> {
    pyrs_json::from_jsonc(text).map_err(|e| format!("JSON parse error: {e}"))
}

/// JSON5 variant of [`json_to_node`]: additionally accepts trailing
/// commas, single-quoted strings, and unquoted identifier keys.
pub fn json_to_node_json5(text: &str) -> Result<CustomNode, String> {
    pyrs_json::from_json5(text).map_err(|e| format!("JSON parse error: {e}"))
}

/// Translate the CLI's four spellings into the engine's single policy enum.
///
/// The literals and the refusal text are byte-for-byte the ones the Python
/// `duplicate_policy` uses; this is the CLI's only input-adaptation point,
/// not a second definition of the policy semantics.
pub(crate) fn parse_duplicate_keys(name: &str) -> Result<JsonDuplicateKeys, String> {
    match name {
        "as_is" => Ok(JsonDuplicateKeys::AsIs),
        "error" => Ok(JsonDuplicateKeys::Error),
        "last_wins" => Ok(JsonDuplicateKeys::LastWins),
        "first_wins" => Ok(JsonDuplicateKeys::FirstWins),
        other => Err(format!(
            "unknown duplicate_keys {other:?}; expected as_is, error, last_wins or first_wins"
        )),
    }
}

/// Render a JSON read failure, keeping the historical prefix and message for
/// every non-duplicate error. A refused duplicate additionally surfaces the
/// diagnostics the engine attaches (`path` / `line` / `col`, 0-indexed); the
/// `Display` of `DuplicateKeyInfo` carries the key alone, so they are read
/// explicitly and degrade gracefully when unavailable.
fn render_json_error(e: ParseError) -> String {
    match e {
        ParseError::DuplicateKey(info) => {
            let mut msg = format!("JSON parse error: duplicate key: {}", info.key);
            if let Some(path) = &info.path {
                msg.push_str(&format!(" at {path}"));
            }
            if let (Some(line), Some(col)) = (info.line, info.col) {
                msg.push_str(&format!(" (line {line}, col {col}, 0-indexed)"));
            }
            msg
        }
        other => format!("JSON parse error: {other}"),
    }
}

/// Parse one strict JSON document under an explicit duplicate-key policy.
pub fn json_to_node_with_policy(
    text: &str,
    policy: JsonDuplicateKeys,
) -> Result<CustomNode, String> {
    parse_with_policy(text, policy, JsonParseOptions::STRICT)
}

/// JSONC variant of [`json_to_node_with_policy`].
pub fn json_to_node_jsonc_with_policy(
    text: &str,
    policy: JsonDuplicateKeys,
) -> Result<CustomNode, String> {
    parse_with_policy(text, policy, JsonParseOptions::JSONC)
}

/// JSON5 variant of [`json_to_node_with_policy`].
pub fn json_to_node_json5_with_policy(
    text: &str,
    policy: JsonDuplicateKeys,
) -> Result<CustomNode, String> {
    parse_with_policy(text, policy, JsonParseOptions::JSON5)
}

/// One policy-aware parse: only `duplicate_keys` is overridden, so the
/// dialect's grammar knobs stay exactly as the engine defines them.
fn parse_with_policy(
    text: &str,
    policy: JsonDuplicateKeys,
    dialect: JsonParseOptions,
) -> Result<CustomNode, String> {
    from_json_with_options(
        text,
        JsonParseOptions {
            duplicate_keys: policy,
            ..dialect
        },
    )
    .map_err(render_json_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_duplicate_keys_is_the_single_input_translation_point() {
        assert_eq!(parse_duplicate_keys("as_is"), Ok(JsonDuplicateKeys::AsIs));
        assert_eq!(parse_duplicate_keys("error"), Ok(JsonDuplicateKeys::Error));
        assert_eq!(
            parse_duplicate_keys("last_wins"),
            Ok(JsonDuplicateKeys::LastWins)
        );
        assert_eq!(
            parse_duplicate_keys("first_wins"),
            Ok(JsonDuplicateKeys::FirstWins)
        );
        assert_eq!(
            parse_duplicate_keys("bogus"),
            Err(
                "unknown duplicate_keys \"bogus\"; expected as_is, error, last_wins or first_wins"
                    .to_string()
            )
        );
    }

    #[test]
    fn dialect_presets_default_to_as_is_and_the_policy_path_matches_the_default() {
        for preset in [
            JsonParseOptions::STRICT,
            JsonParseOptions::JSONC,
            JsonParseOptions::JSON5,
        ] {
            assert_eq!(preset.duplicate_keys, JsonDuplicateKeys::AsIs);
        }
        let text = r#"{"a":1,"a":2}"#;
        let default = json_to_node(text).expect("default parse");
        let explicit =
            json_to_node_with_policy(text, JsonDuplicateKeys::AsIs).expect("explicit AsIs parse");
        assert_eq!(
            node_to_json(&default).expect("default emit"),
            node_to_json(&explicit).expect("explicit emit")
        );
    }

    #[test]
    fn policy_entries_apply_the_engine_semantics() {
        let text = r#"{"a":1,"a":2}"#;
        for (policy, expected) in [
            (JsonDuplicateKeys::AsIs, "\"a\":2"),
            (JsonDuplicateKeys::LastWins, "\"a\":2"),
            (JsonDuplicateKeys::FirstWins, "\"a\":1"),
        ] {
            let node = json_to_node_with_policy(text, policy).expect("accepted parse");
            let emitted = node_to_json(&node).expect("emit");
            assert!(emitted.contains(expected), "{policy:?}: {emitted}");
        }
        let err = json_to_node_with_policy(text, JsonDuplicateKeys::Error).unwrap_err();
        assert!(err.contains("duplicate key: a at $.a"), "{err}");
        assert!(err.contains("0-indexed"), "{err}");
    }
}
