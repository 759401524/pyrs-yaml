//! The XML writer: shared `CustomNode` back to XML text.
//!
//! `R` denotes [`crate::from_xml`] and `W` this module. The round-trip contract
//! is deliberately layered:
//!
//! - **C0**: byte-exact `W(R(x)) == x` is not promised. The declaration, BOM,
//!   CDATA delimiters, entity spelling, self-closing vs explicit end tags,
//!   attribute quote style and inter-attribute whitespace are all absent from
//!   the tree, so no writer can reconstruct them.
//! - **C1**: for every tree `W` accepts, `R(W(t)) == C(t)`, where `C` is the
//!   closed eight-rule normalisation N1–N8 (see `canonicalize` in the test
//!   module).
//! - **C2**: `W(R(W(R(x)))) == W(R(x))`, and `W`'s output is always accepted
//!   by `R`. Both are enforced unconditionally in fuzz and property tiers.
//!
//! The output is deterministic: one line, no indentation, attributes in
//! insertion order separated by exactly one space, always double-quoted, and
//! every empty element spelled `<e/>`.
//!
//! # What the writer refuses
//!
//! A document that is not one scalar-keyed mapping (`E-XML-015`), a shape the
//! `+` convention cannot spell (`E-XML-016`), an invalid or unbound QName
//! (`E-XML-017`), and a value that would make the reader reject the output or
//! that exceeds an output cap (`E-XML-018`).

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use pyrs_ast::ast::{CustomNode, NodeMap, ScalarStyle};
use pyrs_schema::types::YamlType;

use crate::error::XmlError;
use crate::mapping::XmlOptions;
use crate::scanner::{is_name_char, is_name_start, is_valid_xml_char};

/// Render a document with the default options.
///
/// The input must be the shape `from_xml` returns: one mapping pair whose
/// scalar key is the root element's QName. A bare scalar has no XML spelling
/// as a document, so it is refused with `E-XML-015` rather than given a
/// synthesised root name.
///
/// ```
/// use pyrs_xml::{from_xml, to_xml};
/// let tree = from_xml("<a b='1'/>").unwrap();
/// assert_eq!(to_xml(&tree).unwrap(), "<a b=\"1\"/>");
/// ```
pub fn to_xml(node: &CustomNode) -> Result<String, XmlError> {
    to_xml_with_options(node, &XmlOptions::default())
}

/// Render a document with explicit options.
///
/// `comments = false` / `processing_instructions = false` drop the matching
/// `+c_*` / `+p_*` parts, and `max_depth` / `max_nodes` bound the emitted tree
/// so the output stays inside the reader's limits.
///
/// **Contract boundary**: C1 and C2 hold for the default options only. With
/// non-default content switches this function promises two narrower things:
/// the output is accepted by a reader configured with the *same* options, and
/// the pair is idempotent (`W_opts(R_opts(W_opts(R_opts(x)))) ==
/// W_opts(R_opts(x))`). Dropped `+c_/+p_` parts are intentionally outside
/// the default canonicalisation, so applying the default `C` here would
/// produce false failures.
pub fn to_xml_with_options(node: &CustomNode, options: &XmlOptions) -> Result<String, XmlError> {
    options.validate()?;
    let mut ctx = WriteContext::new(options.clone());
    emit_document(node, &mut ctx)
}

/// The writer's running state: prefix scopes copied from the reader's model,
/// plus the output caps.
struct WriteContext {
    options: XmlOptions,
    /// Declared prefixes of ancestor elements, outermost first. The element's
    /// own declarations are pushed before its QName is validated, just as
    /// `model::build` does.
    scopes: Vec<BTreeSet<String>>,
    depth: usize,
    nodes: usize,
}

impl WriteContext {
    fn new(options: XmlOptions) -> Self {
        Self {
            options,
            scopes: Vec::new(),
            depth: 0,
            nodes: 0,
        }
    }

    fn bump_node(&mut self, path: &str) -> Result<(), XmlError> {
        self.nodes += 1;
        if self.nodes > self.options.max_nodes {
            return Err(XmlError::UnspellableValue {
                path: path.to_string(),
                detail: format!("max_nodes {} exceeded", self.options.max_nodes),
            });
        }
        Ok(())
    }

    fn enter_depth(&mut self, path: &str) -> Result<(), XmlError> {
        if self.depth + 1 > self.options.max_depth {
            return Err(XmlError::UnspellableValue {
                path: path.to_string(),
                detail: format!("max_depth {} exceeded", self.options.max_depth),
            });
        }
        self.depth += 1;
        Ok(())
    }

    fn leave_depth(&mut self) {
        self.depth -= 1;
    }

    fn push_scope(&mut self, attrs: &[(String, &str)]) {
        let mut own = BTreeSet::new();
        for (name, _) in attrs {
            if let Some(prefix) = name.strip_prefix("xmlns:") {
                own.insert(prefix.to_string());
            }
        }
        self.scopes.push(own);
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    /// `xml` and `xmlns` are bound by the specification; every other prefix
    /// must be declared on the element itself or on an ancestor.
    fn prefix_is_bound(&self, prefix: &str) -> bool {
        prefix == "xml"
            || prefix == "xmlns"
            || self.scopes.iter().rev().any(|scope| scope.contains(prefix))
    }
}

/// Whether a node is the hub's null shape.
///
/// The core parser keeps a plain `null` / `~` / empty scalar as a `Scalar`
/// (TOML's writer resolves it the same way); only an explicitly quoted node is
/// text. Treating plain null as empty is what makes
/// `W(safe_dump(load_xml(x))) == W(from_xml(x))` hold for a hub edit.
fn is_null_like(node: &CustomNode) -> bool {
    match node {
        CustomNode::Null { .. } => true,
        CustomNode::Scalar {
            value,
            style: ScalarStyle::Plain,
            ..
        } => matches!(
            pyrs_schema::schema::resolve_core_type(value.as_ref()),
            YamlType::Null
        ),
        _ => false,
    }
}

/// The classified contents of one element mapping.
struct Shape<'a> {
    /// `(attribute QName, value)` pairs in insertion order.
    attrs: Vec<(String, &'a str)>,
    /// The `+content` value, if present.
    content: Option<&'a CustomNode>,
    /// Ordinary element keys in insertion order. The value may be a sequence,
    /// which means repeated siblings.
    elements: Vec<(&'a str, &'a CustomNode)>,
}

/// Validate that `node` is exactly the document shape the reader produces and
/// render its single root element.
fn emit_document(node: &CustomNode, ctx: &mut WriteContext) -> Result<String, XmlError> {
    let CustomNode::Mapping { pairs, .. } = node else {
        return Err(XmlError::UnsupportedRoot {
            detail: "expected a single-key document mapping with a scalar root name".to_string(),
        });
    };
    if pairs.len() != 1 {
        return Err(XmlError::UnsupportedRoot {
            detail: format!(
                "document mapping must have exactly one root key, found {}",
                pairs.len()
            ),
        });
    }
    let Some((key, value)) = pairs.iter().next() else {
        return Err(XmlError::UnsupportedRoot {
            detail: "document mapping has no root key".to_string(),
        });
    };
    let CustomNode::Scalar { value: name, .. } = key else {
        return Err(XmlError::UnsupportedRoot {
            detail: "the root key must be a scalar QName".to_string(),
        });
    };
    if name.starts_with('+') {
        return Err(XmlError::UnsupportedRoot {
            detail: "a reserved key cannot be the document root".to_string(),
        });
    }
    emit_element(name.as_ref(), value, "$", ctx)
}

/// Split an element mapping into attributes, content and child elements,
/// enforcing the closed reserved-key whitelist (§2.4 of the design).
fn classify<'a>(value: &'a CustomNode, path: &str) -> Result<Shape<'a>, XmlError> {
    let mut shape = Shape {
        attrs: Vec::new(),
        content: None,
        elements: Vec::new(),
    };
    let pairs = match value {
        CustomNode::Mapping { pairs, .. } => pairs,
        CustomNode::Null { .. } | CustomNode::Scalar { .. } => {
            // A bare scalar/null element value is the reader's short-circuit
            // shape: it behaves exactly like a content-only mapping (N1/N8).
            // A plain YAML null is the hub's Null, not the text "null".
            if !is_null_like(value) {
                shape.content = Some(value);
            }
            return Ok(shape);
        }
        CustomNode::Sequence { .. } | CustomNode::Alias { .. } => {
            return Err(XmlError::UnsupportedRoot {
                detail: format!(
                    "{path} is a sequence or alias; XML has no element spelling for it"
                ),
            });
        }
    };

    let mut attr_names: BTreeSet<String> = BTreeSet::new();
    for (key, val) in pairs {
        let CustomNode::Scalar { value: word, .. } = key else {
            return Err(XmlError::UnsupportedShape {
                path: path.to_string(),
                detail: "a mapping key must be a scalar QName".to_string(),
            });
        };
        let word = word.as_ref();
        if let Some(attr) = word.strip_prefix("+@") {
            if attr_names.contains(attr) {
                return Err(XmlError::UnsupportedShape {
                    path: path.to_string(),
                    detail: format!("duplicate attribute name {attr:?}"),
                });
            }
            attr_names.insert(attr.to_string());
            let CustomNode::Scalar { value: text, .. } = val else {
                return Err(XmlError::UnsupportedShape {
                    path: path.to_string(),
                    detail: format!("attribute +@{attr} must be a scalar"),
                });
            };
            if is_null_like(val) {
                return Err(XmlError::UnsupportedShape {
                    path: path.to_string(),
                    detail: format!("attribute +@{attr} cannot be null"),
                });
            }
            shape.attrs.push((attr.to_string(), text.as_ref()));
        } else if word == "+content" {
            if shape.content.is_some() {
                return Err(XmlError::UnsupportedShape {
                    path: path.to_string(),
                    detail: "duplicate +content key".to_string(),
                });
            }
            shape.content = Some(val);
        } else if word.starts_with('+') {
            return Err(XmlError::UnsupportedShape {
                path: path.to_string(),
                detail: format!(
                    "unknown or misplaced reserved key {word:?}; +c_/+p_ are only valid inside +content"
                ),
            });
        } else {
            shape.elements.push((word, val));
        }
    }
    if shape.content.is_some() && !shape.elements.is_empty() {
        return Err(XmlError::UnsupportedShape {
            path: path.to_string(),
            detail: "element keys cannot be combined with +content".to_string(),
        });
    }
    Ok(shape)
}

/// Validate an XML `Name` and its in-scope prefix.
fn validate_name(name: &str, _path: &str, ctx: &WriteContext) -> Result<(), XmlError> {
    let mut chars = name.chars();
    let bad = match chars.next() {
        Some(first) => !is_name_start(first) || chars.any(|c| !is_name_char(c)),
        None => true,
    };
    if bad {
        return Err(XmlError::InvalidName {
            name: name.to_string(),
            detail: "not an XML 1.0 Name".to_string(),
        });
    }
    if let Some((prefix, _)) = name.split_once(':')
        && !ctx.prefix_is_bound(prefix)
    {
        return Err(XmlError::InvalidName {
            name: name.to_string(),
            detail: format!("namespace prefix {prefix:?} is not declared"),
        });
    }
    Ok(())
}

/// Render one element and its whole subtree.
fn emit_element(
    name: &str,
    value: &CustomNode,
    path: &str,
    ctx: &mut WriteContext,
) -> Result<String, XmlError> {
    ctx.bump_node(path)?;
    ctx.enter_depth(path)?;

    let shape = classify(value, path)?;
    ctx.push_scope(&shape.attrs);
    let result = emit_element_body(name, &shape, path, ctx);
    ctx.pop_scope();
    ctx.leave_depth();
    result
}

fn emit_element_body(
    name: &str,
    shape: &Shape<'_>,
    path: &str,
    ctx: &mut WriteContext,
) -> Result<String, XmlError> {
    validate_name(name, path, ctx)?;
    let mut out = String::new();
    out.push('<');
    out.push_str(name);
    for (attr, value) in &shape.attrs {
        validate_name(attr, path, ctx)?;
        out.push(' ');
        out.push_str(attr);
        out.push_str("=\"");
        out.push_str(&escape(value, path, EscapeTarget::Attribute)?);
        out.push('"');
    }

    let has_elements = !shape.elements.is_empty();
    let empty = match shape.content {
        None | Some(CustomNode::Null { .. }) => !has_elements,
        Some(CustomNode::Scalar { value, .. }) => {
            (value.is_empty() || is_null_like(shape.content.unwrap())) && !has_elements
        }
        Some(_) => false,
    };
    if empty {
        out.push_str("/>");
        return Ok(out);
    }

    out.push('>');
    if let Some(content) = shape.content {
        emit_content(content, path, ctx, &mut out)?;
    }
    for (child_name, child_value) in &shape.elements {
        let child_path = format!("{path}.{child_name}");
        match child_value {
            CustomNode::Sequence { items, .. } => {
                for (index, item) in items.iter().enumerate() {
                    let item_path = format!("{child_path}[{index}]");
                    out.push_str(&emit_element(child_name, item, &item_path, ctx)?);
                }
            }
            other => out.push_str(&emit_element(child_name, other, &child_path, ctx)?),
        }
    }
    out.push_str("</");
    out.push_str(name);
    out.push('>');
    Ok(out)
}

/// Emit the `+content` value of an element.
fn emit_content(
    content: &CustomNode,
    path: &str,
    ctx: &mut WriteContext,
    out: &mut String,
) -> Result<(), XmlError> {
    match content {
        CustomNode::Null { .. } => Ok(()),
        CustomNode::Scalar { value, .. } => {
            if value.is_empty() || is_null_like(content) {
                return Ok(());
            }
            flush_text(value.as_ref(), path, ctx, out)
        }
        CustomNode::Sequence { items, .. } => emit_parts(items, path, ctx, out),
        CustomNode::Mapping { .. } | CustomNode::Alias { .. } => Err(XmlError::UnsupportedShape {
            path: path.to_string(),
            detail: "+content must be a scalar, null or sequence of parts".to_string(),
        }),
    }
}

/// Emit `+content` sequence parts. Adjacent scalars are joined into one text
/// run so the reader sees the same number of text tokens (and therefore the
/// same node count) as the writer counted.
fn emit_parts(
    items: &[CustomNode],
    path: &str,
    ctx: &mut WriteContext,
    out: &mut String,
) -> Result<(), XmlError> {
    let mut pending = String::new();
    for (index, item) in items.iter().enumerate() {
        let item_path = format!("{path}[+content][{index}]");
        match item {
            CustomNode::Scalar { value, .. } => {
                if !value.is_empty() && !is_null_like(item) {
                    pending.push_str(value.as_ref());
                }
            }
            CustomNode::Mapping { pairs, .. } => {
                if let Some((key, val)) = part_key(pairs, &item_path)? {
                    if key.starts_with("+c_") {
                        if !ctx.options.comments {
                            continue;
                        }
                        flush_pending(&mut pending, &item_path, ctx, out)?;
                        emit_comment(val, &item_path, ctx, out)?;
                    } else if key.starts_with("+p_") {
                        if !ctx.options.processing_instructions {
                            continue;
                        }
                        flush_pending(&mut pending, &item_path, ctx, out)?;
                        emit_pi(val, &item_path, ctx, out)?;
                    } else {
                        flush_pending(&mut pending, &item_path, ctx, out)?;
                        out.push_str(&emit_element(key, val, &item_path, ctx)?);
                    }
                }
            }
            CustomNode::Null { .. } | CustomNode::Sequence { .. } | CustomNode::Alias { .. } => {
                return Err(XmlError::UnsupportedShape {
                    path: item_path,
                    detail: "a +content part must be a scalar or a single-key mapping".to_string(),
                });
            }
        }
    }
    flush_pending(&mut pending, path, ctx, out)
}

/// A part mapping must carry exactly one scalar key. The `+c_<n>` / `+p_<n>`
/// subscript is accepted in any decimal form and ignored: the reader regenerates
/// it in document order (O5).
fn part_key<'a>(
    pairs: &'a NodeMap<CustomNode, CustomNode>,
    path: &str,
) -> Result<Option<(&'a str, &'a CustomNode)>, XmlError> {
    if pairs.len() != 1 {
        return Err(XmlError::UnsupportedShape {
            path: path.to_string(),
            detail: "a +content part mapping must have exactly one key".to_string(),
        });
    }
    let Some((key, val)) = pairs.iter().next() else {
        return Ok(None);
    };
    let CustomNode::Scalar { value: word, .. } = key else {
        return Err(XmlError::UnsupportedShape {
            path: path.to_string(),
            detail: "a +content part key must be a scalar".to_string(),
        });
    };
    let word = word.as_ref();
    if let Some(rest) = word
        .strip_prefix("+c_")
        .or_else(|| word.strip_prefix("+p_"))
        && (rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(XmlError::UnsupportedShape {
            path: path.to_string(),
            detail: format!("{word:?} must end in decimal digits"),
        });
    }
    Ok(Some((word, val)))
}

fn flush_pending(
    pending: &mut String,
    path: &str,
    ctx: &mut WriteContext,
    out: &mut String,
) -> Result<(), XmlError> {
    if !pending.is_empty() {
        let text = core::mem::take(pending);
        flush_text(&text, path, ctx, out)?;
    }
    Ok(())
}

fn flush_text(
    text: &str,
    path: &str,
    ctx: &mut WriteContext,
    out: &mut String,
) -> Result<(), XmlError> {
    ctx.bump_node(path)?;
    out.push_str(&escape(text, path, EscapeTarget::Text)?);
    Ok(())
}

/// Emit a comment part, refusing a body the reader would reject.
fn emit_comment(
    value: &CustomNode,
    path: &str,
    ctx: &mut WriteContext,
    out: &mut String,
) -> Result<(), XmlError> {
    let CustomNode::Scalar { value: body, .. } = value else {
        return Err(XmlError::UnsupportedShape {
            path: path.to_string(),
            detail: "a +c_ part must hold a scalar body".to_string(),
        });
    };
    let body = body.as_ref();
    check_chars(body, path)?;
    if body.contains("--") {
        return Err(XmlError::UnspellableValue {
            path: path.to_string(),
            detail: "a comment body cannot contain '--'".to_string(),
        });
    }
    ctx.bump_node(path)?;
    out.push_str("<!--");
    out.push_str(body);
    out.push_str("-->");
    Ok(())
}

/// Emit a processing-instruction part: `<?target data?>` or `<?target?>`.
fn emit_pi(
    value: &CustomNode,
    path: &str,
    ctx: &mut WriteContext,
    out: &mut String,
) -> Result<(), XmlError> {
    let CustomNode::Mapping { pairs, .. } = value else {
        return Err(XmlError::UnsupportedShape {
            path: path.to_string(),
            detail: "a +p_ part must be a mapping with target and data".to_string(),
        });
    };
    if pairs.len() != 2 {
        return Err(XmlError::UnsupportedShape {
            path: path.to_string(),
            detail: "a +p_ part must have exactly target and data".to_string(),
        });
    }
    let mut target: Option<&str> = None;
    let mut data: Option<&str> = None;
    for (key, val) in pairs {
        let CustomNode::Scalar { value: word, .. } = key else {
            return Err(XmlError::UnsupportedShape {
                path: path.to_string(),
                detail: "a +p_ part key must be a scalar".to_string(),
            });
        };
        let CustomNode::Scalar { value: text, .. } = val else {
            return Err(XmlError::UnsupportedShape {
                path: path.to_string(),
                detail: "a +p_ part value must be a scalar".to_string(),
            });
        };
        match word.as_ref() {
            "target" => target = Some(text.as_ref()),
            "data" => data = Some(text.as_ref()),
            other => {
                return Err(XmlError::UnsupportedShape {
                    path: path.to_string(),
                    detail: format!("unknown +p_ part key {other:?}"),
                });
            }
        }
    }
    let (Some(target), Some(data)) = (target, data) else {
        return Err(XmlError::UnsupportedShape {
            path: path.to_string(),
            detail: "a +p_ part must have both target and data".to_string(),
        });
    };
    if target.is_empty() || !target.chars().all(is_name_char) || target.eq_ignore_ascii_case("xml")
    {
        return Err(XmlError::UnspellableValue {
            path: path.to_string(),
            detail: format!("{target:?} is not a legal processing-instruction target"),
        });
    }
    check_chars(target, path)?;
    check_chars(data, path)?;
    if data.contains("?>") {
        return Err(XmlError::UnspellableValue {
            path: path.to_string(),
            detail: "processing-instruction data cannot contain '?>'".to_string(),
        });
    }
    ctx.bump_node(path)?;
    out.push_str("<?");
    out.push_str(target);
    if !data.is_empty() {
        out.push(' ');
        out.push_str(data);
    }
    out.push_str("?>");
    Ok(())
}

#[derive(Clone, Copy)]
enum EscapeTarget {
    Text,
    Attribute,
}

/// Escape the four characters the reader decodes, and refuse any code point
/// outside XML 1.0's `Char` production — numeric character references would
/// still be refused by the reader, so there is no escape hatch here.
fn escape(value: &str, path: &str, target: EscapeTarget) -> Result<String, XmlError> {
    check_chars(value, path)?;
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match (c, target) {
            ('&', _) => out.push_str("&amp;"),
            ('<', _) => out.push_str("&lt;"),
            ('>', _) => out.push_str("&gt;"),
            ('"', EscapeTarget::Attribute) => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    Ok(out)
}

fn check_chars(value: &str, path: &str) -> Result<(), XmlError> {
    for c in value.chars() {
        if !is_valid_xml_char(c as u32) {
            return Err(XmlError::UnspellableValue {
                path: path.to_string(),
                detail: format!("U+{:04X} is not an XML 1.0 character", c as u32),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{to_xml, to_xml_with_options};
    use crate::mapping::{
        XmlOptions, from_xml, from_xml_with_options, name_key, reserved_key, xml_scalar,
    };
    use crate::scanner::is_xml_whitespace;
    use alloc::format;
    use alloc::string::{String, ToString};
    use alloc::vec::Vec;
    use pyrs_ast::ast::{CustomNode, NodeMap, NodeMeta};

    fn scalar(value: &str) -> CustomNode {
        xml_scalar(value)
    }

    fn seq(items: Vec<CustomNode>) -> CustomNode {
        CustomNode::Sequence {
            items,
            flow_style: false,
            meta: NodeMeta::default(),
        }
    }

    fn mapping(pairs: Vec<(CustomNode, CustomNode)>) -> CustomNode {
        let mut out = NodeMap::default();
        for (key, value) in pairs {
            out.insert(key, value);
        }
        CustomNode::Mapping {
            pairs: out,
            flow_style: false,
            meta: NodeMeta::default(),
        }
    }

    fn doc(name: &str, value: CustomNode) -> CustomNode {
        mapping(vec![(name_key(name), value)])
    }

    fn root(node: &CustomNode) -> &CustomNode {
        match node {
            CustomNode::Mapping { pairs, .. } => pairs.values().next().expect("one root"),
            _ => panic!("document must be a mapping"),
        }
    }

    fn settled(input: &str) -> String {
        let first = to_xml(&from_xml(input).unwrap()).unwrap();
        let a1 = from_xml(&first).unwrap();
        let second = to_xml(&a1).unwrap();
        let a2 = from_xml(&second).unwrap();
        let third = to_xml(&a2).unwrap();
        assert_eq!(second, third, "not a text fixed point:\n{second}\n{third}");
        assert_eq!(a1, a2, "not a tree fixed point");
        first
    }

    // ---------- C0: three byte spellings, one deterministic output ----------

    #[test]
    fn lexical_variants_collapse_to_one_spelling() {
        let variants = [
            "<a b='1'/>",
            "<?xml version=\"1.0\"?>\n<a b=\"1\"></a>",
            "<a   b = '1'  />",
        ];
        let outputs = variants
            .iter()
            .map(|x| to_xml(&from_xml(x).unwrap()).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(outputs[0], "<a b=\"1\"/>");
        assert!(outputs.iter().all(|s| s == &outputs[0]));
        // C0: the canonical spelling is deliberately not the third input.
        assert_ne!(outputs[0], variants[2]);
    }

    // ---------- C1: N1-N8, one example each ----------

    #[test]
    fn n1_wrapper_only_scalar_becomes_a_scalar() {
        let tree = doc("n", mapping(vec![(reserved_key("+content"), scalar("hi"))]));
        assert_eq!(to_xml(&tree).unwrap(), "<n>hi</n>");
        let back = from_xml(&to_xml(&tree).unwrap()).unwrap();
        assert_eq!(*root(&back), scalar("hi"));
    }

    #[test]
    fn n2_all_element_parts_drop_the_wrapper() {
        let part = mapping(vec![(name_key("e"), scalar("x"))]);
        let tree = doc(
            "r",
            mapping(vec![(reserved_key("+content"), seq(vec![part]))]),
        );
        assert_eq!(to_xml(&tree).unwrap(), "<r><e>x</e></r>");
        let back = from_xml(&to_xml(&tree).unwrap()).unwrap();
        assert_eq!(*root(&back), mapping(vec![(name_key("e"), scalar("x"))]));
    }

    #[test]
    fn n3a_adjacent_text_parts_merge() {
        let tree = doc(
            "r",
            mapping(vec![(
                reserved_key("+content"),
                seq(vec![scalar("a"), scalar("b")]),
            )]),
        );
        assert_eq!(to_xml(&tree).unwrap(), "<r>ab</r>");
        let back = from_xml(&to_xml(&tree).unwrap()).unwrap();
        assert_eq!(*root(&back), scalar("ab"));
    }

    #[test]
    fn n3b_layout_whitespace_drops_next_to_elements() {
        let part = mapping(vec![(name_key("e"), scalar("x"))]);
        let tree = doc(
            "r",
            mapping(vec![(
                reserved_key("+content"),
                seq(vec![scalar(" \n "), part, scalar("\t")]),
            )]),
        );
        assert_eq!(to_xml(&tree).unwrap(), "<r> \n <e>x</e>\t</r>");
        let back = from_xml(&to_xml(&tree).unwrap()).unwrap();
        assert_eq!(*root(&back), mapping(vec![(name_key("e"), scalar("x"))]));
        // Without an element child the same whitespace is significant data.
        assert_eq!(settled("<a> </a>"), "<a> </a>");
    }

    #[test]
    fn n4_comment_and_pi_subscripts_are_regenerated() {
        let comment = mapping(vec![(reserved_key("+c_99"), scalar("note"))]);
        let mut pi_inner = NodeMap::default();
        pi_inner.insert(reserved_key("target"), scalar("p"));
        pi_inner.insert(reserved_key("data"), scalar("go"));
        let pi = mapping(vec![(
            reserved_key("+p_7"),
            CustomNode::Mapping {
                pairs: pi_inner,
                flow_style: false,
                meta: NodeMeta::default(),
            },
        )]);
        let tree = doc(
            "r",
            mapping(vec![(reserved_key("+content"), seq(vec![comment, pi]))]),
        );
        assert_eq!(to_xml(&tree).unwrap(), "<r><!--note--><?p go?></r>");
        let back = from_xml(&to_xml(&tree).unwrap()).unwrap();
        let keys = match root(&back) {
            CustomNode::Mapping { pairs, .. } => match &pairs[&reserved_key("+content")] {
                CustomNode::Sequence { items, .. } => items
                    .iter()
                    .map(|part| match part {
                        CustomNode::Mapping { pairs, .. } => {
                            let key = pairs.keys().next().unwrap();
                            match key {
                                CustomNode::Scalar { value, .. } => value.to_string(),
                                _ => "?".to_string(),
                            }
                        }
                        _ => "?".to_string(),
                    })
                    .collect::<Vec<_>>(),
                _ => vec![],
            },
            _ => vec![],
        };
        assert_eq!(keys, ["+c_0", "+p_1"]);
    }

    #[test]
    fn n5_null_content_collapses_to_empty_element() {
        let tree = doc(
            "r",
            mapping(vec![
                (reserved_key("+@k"), scalar("v")),
                (
                    reserved_key("+content"),
                    CustomNode::Null {
                        meta: NodeMeta::default(),
                    },
                ),
            ]),
        );
        assert_eq!(to_xml(&tree).unwrap(), "<r k=\"v\"/>");
    }

    #[test]
    fn n6_attrs_plus_scalar_stay_a_wrapper() {
        let tree = doc(
            "r",
            mapping(vec![
                (reserved_key("+@k"), scalar("v")),
                (reserved_key("+content"), scalar("hi")),
            ]),
        );
        assert_eq!(to_xml(&tree).unwrap(), "<r k=\"v\">hi</r>");
        let back = from_xml(&to_xml(&tree).unwrap()).unwrap();
        assert_eq!(*root(&back), *root(&tree));
    }

    #[test]
    fn n7_pi_leading_whitespace_is_trimmed_by_the_reader() {
        let mut pi_inner = NodeMap::default();
        pi_inner.insert(reserved_key("target"), scalar("p"));
        pi_inner.insert(reserved_key("data"), scalar("  go"));
        let pi = mapping(vec![(
            reserved_key("+p_0"),
            CustomNode::Mapping {
                pairs: pi_inner,
                flow_style: false,
                meta: NodeMeta::default(),
            },
        )]);
        let tree = doc(
            "r",
            mapping(vec![(reserved_key("+content"), seq(vec![pi]))]),
        );
        let written = to_xml(&tree).unwrap();
        assert_eq!(written, "<r><?p   go?></r>");
        let back = from_xml(&written).unwrap();
        let back_again = to_xml(&back).unwrap();
        assert_eq!(back_again, "<r><?p go?></r>");
        assert_eq!(to_xml(&from_xml(&back_again).unwrap()).unwrap(), back_again);
    }

    #[test]
    fn n8_empty_scalar_becomes_an_empty_element() {
        let tree = doc("r", scalar(""));
        assert_eq!(to_xml(&tree).unwrap(), "<r/>");
        let back = from_xml(&to_xml(&tree).unwrap()).unwrap();
        assert!(matches!(root(&back), CustomNode::Null { .. }));
    }

    #[test]
    fn plain_yaml_null_is_the_hub_null_not_the_text_null() {
        let mut plain = scalar("null");
        if let CustomNode::Scalar { style, .. } = &mut plain {
            *style = pyrs_ast::ast::ScalarStyle::Plain;
        }
        assert_eq!(to_xml(&doc("r", plain.clone())).unwrap(), "<r/>");
        let mut quoted = plain;
        if let CustomNode::Scalar { style, .. } = &mut quoted {
            *style = pyrs_ast::ast::ScalarStyle::DoubleQuoted;
        }
        assert_eq!(to_xml(&doc("r", quoted)).unwrap(), "<r>null</r>");
    }

    // ---------- useful shapes ----------

    #[test]
    fn repeated_siblings_and_empty_elements_are_spelled_once() {
        // A YAML hub may write two same-named keys with different scalar
        // styles; IndexMap keeps both, and the writer emits them as repeated
        // siblings, which the reader folds into one sequence key (N2's merge).
        let duplicate_tree = doc(
            "r",
            mapping(vec![
                (name_key("item"), scalar("a")),
                (name_key("item"), seq(vec![scalar("a"), scalar("b")])),
                (
                    name_key("empty"),
                    CustomNode::Null {
                        meta: NodeMeta::default(),
                    },
                ),
            ]),
        );
        let tree = doc(
            "r",
            mapping(vec![
                (name_key("item"), seq(vec![scalar("a"), scalar("b")])),
                (
                    name_key("empty"),
                    CustomNode::Null {
                        meta: NodeMeta::default(),
                    },
                ),
            ]),
        );
        assert_eq!(to_xml(&duplicate_tree).unwrap(), to_xml(&tree).unwrap());
        assert_eq!(
            to_xml(&tree).unwrap(),
            "<r><item>a</item><item>b</item><empty/></r>"
        );
        assert_eq!(
            settled("<r><item>a</item><item>b</item><empty/></r>"),
            to_xml(&tree).unwrap()
        );
    }

    #[test]
    fn qname_prefixes_are_validated_against_own_and_ancestor_scope() {
        let tree = doc(
            "p:r",
            mapping(vec![
                (reserved_key("+@xmlns:p"), scalar("urn:test")),
                (name_key("p:c"), scalar("x")),
            ]),
        );
        let output = to_xml(&tree).unwrap();
        assert_eq!(output, "<p:r xmlns:p=\"urn:test\"><p:c>x</p:c></p:r>");
        assert!(from_xml(&output).is_ok());
        let unbound = doc("p:r", mapping(vec![(name_key("p:c"), scalar("x"))]));
        assert_eq!(to_xml(&unbound).unwrap_err().code(), "E-XML-017");
    }

    #[test]
    fn escaping_covers_text_and_attributes() {
        let tree = doc(
            "r",
            mapping(vec![
                (reserved_key("+@a"), scalar("\"<&>'")),
                (reserved_key("+content"), scalar("a<&>]]>")),
            ]),
        );
        let output = to_xml(&tree).unwrap();
        assert_eq!(
            output,
            "<r a=\"&quot;&lt;&amp;&gt;'\">a&lt;&amp;&gt;]]&gt;</r>"
        );
        assert_eq!(to_xml(&from_xml(&output).unwrap()).unwrap(), output);
    }

    // ---------- write refusals ----------

    #[test]
    fn every_write_refusal_is_reachable_and_not_a_parse_error() {
        let bare = CustomNode::Scalar {
            value: "x".into(),
            style: pyrs_ast::ast::ScalarStyle::Plain,
            chomping: pyrs_ast::ast::Chomping::Clip,
            block_indent: None,
            meta: NodeMeta::default(),
        };
        let cases: [(&str, CustomNode, &str); 9] = [
            ("015 bare scalar", bare.clone(), "E-XML-015"),
            (
                "015 two roots",
                mapping(vec![
                    (name_key("a"), scalar("x")),
                    (name_key("b"), scalar("y")),
                ]),
                "E-XML-015",
            ),
            (
                "015 sequence value",
                doc("r", seq(vec![scalar("x")])),
                "E-XML-015",
            ),
            (
                "016 reserved key",
                doc("r", mapping(vec![(reserved_key("+foo"), scalar("x"))])),
                "E-XML-016",
            ),
            (
                "016 content plus element",
                doc(
                    "r",
                    mapping(vec![
                        (reserved_key("+content"), scalar("x")),
                        (name_key("e"), scalar("y")),
                    ]),
                ),
                "E-XML-016",
            ),
            (
                "016 mapping attribute",
                doc("r", mapping(vec![(reserved_key("+@a"), mapping(vec![]))])),
                "E-XML-016",
            ),
            ("017 bad name", doc("1r", scalar("x")), "E-XML-017"),
            (
                "018 double hyphen",
                doc(
                    "r",
                    mapping(vec![(
                        reserved_key("+content"),
                        seq(vec![mapping(vec![(reserved_key("+c_0"), scalar("a--b"))])]),
                    )]),
                ),
                "E-XML-018",
            ),
            (
                "018 illegal character",
                doc("r", scalar("\u{0000}")),
                "E-XML-018",
            ),
        ];
        for (label, tree, code) in cases {
            let error = to_xml(&tree).unwrap_err();
            assert_eq!(error.code(), code, "{label}");
            assert!(!error.is_parse_error(), "{label}");
        }
    }

    #[test]
    fn caps_produce_write_refusals_and_the_output_stays_readable() {
        let tree = doc(
            "r",
            mapping(vec![(
                name_key("a"),
                mapping(vec![(name_key("b"), scalar("x"))]),
            )]),
        );
        let tight = XmlOptions {
            max_depth: 2,
            ..XmlOptions::default()
        };
        assert_eq!(
            to_xml_with_options(&tree, &tight).unwrap_err().code(),
            "E-XML-018"
        );
        let tight = XmlOptions {
            max_nodes: 2,
            ..XmlOptions::default()
        };
        assert_eq!(
            to_xml_with_options(&tree, &tight).unwrap_err().code(),
            "E-XML-018"
        );
        assert!(from_xml(&to_xml(&tree).unwrap()).is_ok());
        let zero = XmlOptions {
            max_nodes: 0,
            ..XmlOptions::default()
        };
        assert_eq!(
            to_xml_with_options(&tree, &zero).unwrap_err().code(),
            "E-XML-014"
        );
    }

    // ---------- C2: fixed point over representative reader inputs ----------

    #[test]
    fn writer_output_is_accepted_and_settles_in_one_write() {
        let inputs = [
            "<a/>",
            "<a b='1'/>",
            "<a>007</a>",
            "<a><b>1</b><b>2</b></a>",
            "<r><name>Ada</name><item>a</item><item>b</item><!--note--><?pi go?><p>Hello <b>x</b>!</p><empty/></r>",
            "<a x='1'>text<b>y</b>tail</a>",
            "<p:r xmlns:p='urn:x'><p:c>v</p:c></p:r>",
            "<a>&lt;&amp;&gt;</a>",
            "<a> </a>",
            "<r><!--c--><?p d?><e/></r>",
        ];
        for input in inputs {
            let first = settled(input);
            assert!(from_xml(&first).is_ok(), "{input} -> {first}");
        }
    }

    #[test]
    fn options_matrix_settles_under_the_matching_reader() {
        let input = "<r a='1'><!--c--><?p d?>text<b>x</b></r>";
        let base = from_xml(input).unwrap();
        for (comments, pi) in [(true, true), (false, true), (true, false), (false, false)] {
            let options = XmlOptions {
                comments,
                processing_instructions: pi,
                ..XmlOptions::default()
            };
            let s1 = to_xml_with_options(&base, &options).unwrap();
            let a1 = from_xml_with_options(&s1, &options).unwrap();
            let s2 = to_xml_with_options(&a1, &options).unwrap();
            let a2 = from_xml_with_options(&s2, &options).unwrap();
            let s3 = to_xml_with_options(&a2, &options).unwrap();
            assert_eq!(s2, s3, "options {comments}/{pi}: {s2} != {s3}");
            assert_eq!(a1, a2, "options {comments}/{pi}");
            assert_eq!(s1.contains("<!--c-->"), comments, "{s1}");
            assert_eq!(s1.contains("<?p d?>"), pi, "{s1}");
        }
    }

    // ---------- C1 oracle: closed N1-N8 canonicalisation ----------

    /// The eight closed normalisations, applied to a writer-accepted tree.
    /// Scalars are rebuilt with `xml_scalar` so styles match the reader's
    /// deterministic re-emission; no rule outside N1–N8 exists here.
    #[cfg(test)]
    pub(crate) fn canonicalize(doc: &CustomNode, options: &XmlOptions) -> CustomNode {
        let CustomNode::Mapping { pairs, .. } = doc else {
            panic!("C is only defined on document mappings");
        };
        assert_eq!(pairs.len(), 1, "C is only defined on single-root documents");
        let (key, value) = pairs.iter().next().unwrap();
        let CustomNode::Scalar { value: name, .. } = key else {
            panic!("C is only defined on scalar root names");
        };
        let mut counter = 0usize;
        mapping(vec![(
            name_key(name.as_ref()),
            canon_elem(value, &mut counter, options),
        )])
    }

    #[derive(Debug)]
    enum CanonPart {
        Text(String),
        Element(String, CustomNode),
        Comment(String),
        Pi(String, String),
    }

    fn canon_elem(v: &CustomNode, counter: &mut usize, options: &XmlOptions) -> CustomNode {
        match v {
            CustomNode::Null { .. } => CustomNode::Null {
                meta: NodeMeta::default(),
            },
            CustomNode::Scalar { value, .. } => {
                if value.is_empty() || is_null_like(v) {
                    null()
                } else {
                    scalar(value.as_ref())
                }
            }
            CustomNode::Alias { .. } | CustomNode::Sequence { .. } => {
                panic!("not in the C domain")
            }
            CustomNode::Mapping { pairs, .. } => {
                let mut attrs = Vec::new();
                let mut content = None;
                let mut elements = Vec::new();
                for (key, val) in pairs {
                    let CustomNode::Scalar { value: word, .. } = key else {
                        panic!("non-scalar key is not in the C domain")
                    };
                    let word = word.as_ref();
                    if let Some(attr) = word.strip_prefix("+@") {
                        let CustomNode::Scalar { value, .. } = val else {
                            panic!("non-scalar attribute is not in the C domain")
                        };
                        attrs.push((reserved_key(&format!("+@{attr}")), scalar(value.as_ref())));
                    } else if word == "+content" {
                        content = Some(val);
                    } else if word.starts_with('+') {
                        panic!("unknown reserved key is not in the C domain")
                    } else {
                        elements.push((word.to_string(), val));
                    }
                }
                let Some(content) = content else {
                    let mut out = attrs;
                    for (name, val) in elements {
                        out.push((name_key(&name), canon_child(val, counter, options)));
                    }
                    return collapse_elements(mapping(out));
                };
                assert!(
                    elements.is_empty(),
                    "content plus elements is not in the C domain"
                );
                match content {
                    CustomNode::Null { .. } => {
                        if attrs.is_empty() {
                            null()
                        } else {
                            mapping(attrs)
                        }
                    }
                    CustomNode::Scalar { value, .. } => {
                        if value.is_empty() || is_null_like(content) {
                            // N8 then N5: an empty text has no XML spelling.
                            return if attrs.is_empty() {
                                null()
                            } else {
                                mapping(attrs)
                            };
                        }
                        if attrs.is_empty() {
                            scalar(value.as_ref())
                        } else {
                            let mut out = attrs;
                            out.push((reserved_key("+content"), scalar(value.as_ref())));
                            mapping(out)
                        }
                    }
                    CustomNode::Sequence { items, .. } => {
                        let mut parts: Vec<CanonPart> = Vec::new();
                        for item in items {
                            match item {
                                CustomNode::Scalar { value, .. } => {
                                    if value.is_empty() {
                                        continue;
                                    }
                                    match parts.last_mut() {
                                        Some(CanonPart::Text(last)) => {
                                            last.push_str(value.as_ref())
                                        }
                                        _ => parts.push(CanonPart::Text(value.to_string())),
                                    }
                                }
                                CustomNode::Mapping { pairs, .. } => {
                                    assert_eq!(pairs.len(), 1, "bad part");
                                    let (key, val) = pairs.iter().next().unwrap();
                                    let CustomNode::Scalar { value: word, .. } = key else {
                                        panic!("bad part key")
                                    };
                                    let word = word.as_ref();
                                    if let Some(body_name) = word.strip_prefix("+c_") {
                                        if !options.comments {
                                            continue;
                                        }
                                        assert!(!body_name.is_empty(), "bad comment part");
                                        let CustomNode::Scalar { value, .. } = val else {
                                            panic!("bad comment body")
                                        };
                                        parts.push(CanonPart::Comment(value.to_string()));
                                    } else if let Some(pi_name) = word.strip_prefix("+p_") {
                                        if !options.processing_instructions {
                                            continue;
                                        }
                                        assert!(!pi_name.is_empty(), "bad pi part");
                                        let CustomNode::Mapping { pairs, .. } = val else {
                                            panic!("bad pi part")
                                        };
                                        let target = pairs[&reserved_key("target")].clone();
                                        let data = pairs[&reserved_key("data")].clone();
                                        let CustomNode::Scalar { value: target, .. } = target
                                        else {
                                            panic!("bad pi target")
                                        };
                                        let CustomNode::Scalar { value: data, .. } = data else {
                                            panic!("bad pi data")
                                        };
                                        let trimmed =
                                            data.as_ref().trim_start_matches(is_xml_whitespace);
                                        parts.push(CanonPart::Pi(
                                            target.to_string(),
                                            trimmed.to_string(),
                                        ));
                                    } else {
                                        parts.push(CanonPart::Element(
                                            word.to_string(),
                                            canon_elem(val, counter, options),
                                        ));
                                    }
                                }
                                _ => panic!("not in the C domain"),
                            }
                        }
                        let has_element = parts
                            .iter()
                            .any(|part| matches!(part, CanonPart::Element(..)));
                        if has_element {
                            parts.retain(|part| match part {
                                CanonPart::Text(text) => !text.chars().all(is_xml_whitespace),
                                _ => true,
                            });
                        }
                        let all_elements = parts
                            .iter()
                            .all(|part| matches!(part, CanonPart::Element(..)));
                        if all_elements {
                            let mut out = attrs;
                            for part in parts {
                                let CanonPart::Element(name, value) = part else {
                                    unreachable!("guarded above")
                                };
                                out.push((name_key(&name), value));
                            }
                            return collapse_elements(mapping(out));
                        }
                        if parts.is_empty() {
                            return if attrs.is_empty() {
                                null()
                            } else {
                                mapping(attrs)
                            };
                        }
                        // A lone text part takes the reader's short-circuit
                        // branch (N1), not the +content-sequence branch.
                        if parts.len() == 1 {
                            if let CanonPart::Text(ref text) = parts[0] {
                                if attrs.is_empty() {
                                    return scalar(text);
                                }
                                let mut out = attrs;
                                out.push((reserved_key("+content"), scalar(text)));
                                return mapping(out);
                            }
                        }
                        // Mixed parts stay a +content sequence: element parts
                        // are single-key mappings, not top-level keys.
                        let mut items = Vec::with_capacity(parts.len());
                        for part in parts {
                            match part {
                                CanonPart::Text(text) => items.push(scalar(&text)),
                                CanonPart::Comment(body) => {
                                    items.push(mapping(vec![(
                                        reserved_key(&format!("+c_{}", *counter)),
                                        scalar(&body),
                                    )]));
                                    *counter += 1;
                                }
                                CanonPart::Pi(target, data) => {
                                    let inner = mapping(vec![
                                        (reserved_key("target"), scalar(&target)),
                                        (reserved_key("data"), scalar(&data)),
                                    ]);
                                    items.push(mapping(vec![(
                                        reserved_key(&format!("+p_{}", *counter)),
                                        inner,
                                    )]));
                                    *counter += 1;
                                }
                                CanonPart::Element(name, value) => {
                                    items.push(mapping(vec![(name_key(&name), value)]));
                                }
                            }
                        }
                        let mut out = attrs;
                        out.push((reserved_key("+content"), seq(items)));
                        collapse_elements(mapping(out))
                    }
                    _ => panic!("not in the C domain"),
                }
            }
        }
    }

    fn canon_child(v: &CustomNode, counter: &mut usize, options: &XmlOptions) -> CustomNode {
        match v {
            CustomNode::Sequence { items, .. } => seq(items
                .iter()
                .map(|item| canon_elem(item, counter, options))
                .collect()),
            other => canon_elem(other, counter, options),
        }
    }

    fn null() -> CustomNode {
        CustomNode::Null {
            meta: NodeMeta::default(),
        }
    }

    /// Reader `insert_child` merges repeated names under one sequence key.
    /// This keeps C1 exact for hand-written trees with two same-named keys.
    fn collapse_elements(node: CustomNode) -> CustomNode {
        let CustomNode::Mapping { pairs, .. } = node else {
            return node;
        };
        let mut out: NodeMap<CustomNode, CustomNode> = NodeMap::default();
        for (key, value) in pairs {
            if let Some(CustomNode::Scalar { value: word, .. }) = match &key {
                CustomNode::Scalar { .. } => Some(&key),
                _ => None,
            } {
                if !word.as_ref().starts_with('+') {
                    match out.get_mut(&key) {
                        Some(CustomNode::Sequence { items, .. }) => items.push(value),
                        Some(existing) => {
                            let first = core::mem::replace(existing, null());
                            *existing = seq(vec![first, value]);
                        }
                        None => {
                            out.insert(key, value);
                        }
                    }
                    continue;
                }
            }
            out.insert(key, value);
        }
        CustomNode::Mapping {
            pairs: out,
            flow_style: false,
            meta: NodeMeta::default(),
        }
    }

    #[test]
    fn c1_holds_for_every_writer_accepted_shape() {
        let part = mapping(vec![(name_key("e"), scalar("x"))]);
        let mut pi_inner = NodeMap::default();
        pi_inner.insert(reserved_key("target"), scalar("p"));
        pi_inner.insert(reserved_key("data"), scalar("d"));
        let pi = mapping(vec![(
            reserved_key("+p_4"),
            CustomNode::Mapping {
                pairs: pi_inner,
                flow_style: false,
                meta: NodeMeta::default(),
            },
        )]);
        let trees = [
            doc(
                "r",
                CustomNode::Null {
                    meta: NodeMeta::default(),
                },
            ),
            doc("r", scalar("text")),
            doc("r", scalar("")),
            doc("r", mapping(vec![(reserved_key("+@k"), scalar("v"))])),
            doc(
                "r",
                mapping(vec![
                    (reserved_key("+@k"), scalar("v")),
                    (reserved_key("+content"), scalar("text")),
                ]),
            ),
            doc(
                "r",
                mapping(vec![(reserved_key("+content"), scalar("text"))]),
            ),
            doc(
                "r",
                mapping(vec![
                    (name_key("a"), scalar("1")),
                    (name_key("a"), seq(vec![scalar("1"), scalar("2")])),
                ]),
            ),
            doc(
                "r",
                mapping(vec![(reserved_key("+content"), seq(vec![part, pi]))]),
            ),
            doc(
                "r",
                mapping(vec![(reserved_key("+content"), seq(vec![scalar(" ")]))]),
            ),
            doc(
                "r",
                mapping(vec![(
                    reserved_key("+content"),
                    seq(vec![scalar("a"), scalar("b")]),
                )]),
            ),
            doc(
                "r",
                mapping(vec![(
                    reserved_key("+content"),
                    CustomNode::Null {
                        meta: NodeMeta::default(),
                    },
                )]),
            ),
        ];
        let options = XmlOptions::default();
        for tree in trees {
            let written = to_xml(&tree).unwrap();
            let read = from_xml(&written).unwrap();
            let expected = canonicalize(&tree, &options);
            assert_eq!(
                *root(&read),
                *root(&expected),
                "tree: {tree:?}, xml: {written}"
            );
        }
    }
}
