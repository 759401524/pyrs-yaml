//! Convert `StreamEvent` to Python dict for stream parsing API.

use crate::ast::ScalarStyle;
use crate::parser::{NoteOwner, StreamEvent, StreamEventType};

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::PyDict;

/// Set `key` to `value` if present, otherwise to `None`. `key` is a
/// pre-interned attribute name so the dict insert reuses a cached string
/// object instead of allocating a fresh Python str per event field.
fn set_item_or_none<'a>(
    dict: &Bound<'a, PyDict>,
    py: Python<'a>,
    key: &Bound<'a, PyAny>,
    value: Option<&str>,
) -> PyResult<()> {
    match value {
        Some(v) => dict.set_item(key, v),
        None => dict.set_item(key, py.None()),
    }
}

/// The Python spelling of a note's owner.
///
/// The direction reads in the consumer's build order, so a consumer that
/// rebuilds a tree knows which node to file the note under: the one it builds
/// next (`following_*`) or the one it built last (`preceding_*`).
fn owner_str(owner: NoteOwner) -> &'static str {
    match owner {
        NoteOwner::FollowingLeading => "following_leading",
        NoteOwner::FollowingInline => "following_inline",
        NoteOwner::PrecedingLeading => "preceding_leading",
        NoteOwner::PrecedingInline => "preceding_inline",
    }
}

/// Helper: set common event fields (type, value, style, anchor, tag) on a dict.
pub(crate) fn fill_event_dict<'a>(
    dict: &Bound<'a, PyDict>,
    py: Python<'a>,
    event_type: &str,
    value: Option<&str>,
    style: Option<&str>,
    anchor: Option<&str>,
    tag: Option<&str>,
) -> PyResult<()> {
    dict.set_item(intern!(py, "type"), event_type)?;
    set_item_or_none(dict, py, intern!(py, "value"), value)?;
    set_item_or_none(dict, py, intern!(py, "style"), style)?;
    set_item_or_none(dict, py, intern!(py, "anchor"), anchor)?;
    set_item_or_none(dict, py, intern!(py, "tag"), tag)?;
    Ok(())
}

/// Convert a `StreamEvent` to a Python dict.
pub(crate) fn stream_event_to_py_dict<'a>(
    py: Python<'a>,
    event: &StreamEvent,
) -> PyResult<Bound<'a, PyDict>> {
    let dict = PyDict::new(py);
    // `line`/`column` say where a reader is; `offset`/`end` say which source bytes the event
    // names. Both are on every event: an event that names no text has `end == offset`.
    dict.set_item(intern!(py, "line"), event.line)?;
    dict.set_item(intern!(py, "column"), event.column)?;
    dict.set_item(intern!(py, "offset"), event.offset)?;
    dict.set_item(intern!(py, "end"), event.end)?;

    match &event.event_type {
        StreamEventType::StreamStart => {
            fill_event_dict(&dict, py, "stream_start", None, None, None, None)?;
        }
        StreamEventType::StreamEnd => {
            fill_event_dict(&dict, py, "stream_end", None, None, None, None)?;
        }
        StreamEventType::DocumentStart => {
            fill_event_dict(&dict, py, "document_start", None, None, None, None)?;
        }
        StreamEventType::DocumentEnd => {
            fill_event_dict(&dict, py, "document_end", None, None, None, None)?;
        }
        StreamEventType::Scalar {
            value,
            style,
            anchor,
            tag,
        } => {
            let style_str = match style {
                ScalarStyle::Plain => "plain",
                ScalarStyle::SingleQuoted => "single_quoted",
                ScalarStyle::DoubleQuoted => "double_quoted",
                ScalarStyle::Literal => "literal",
                ScalarStyle::Folded => "folded",
            };
            let anchor_str = anchor.as_deref();
            let tag_str = tag.as_ref().map(|t| t.to_string());
            fill_event_dict(
                &dict,
                py,
                "scalar",
                Some(value),
                Some(style_str),
                anchor_str,
                tag_str.as_deref(),
            )?;
        }
        StreamEventType::MappingStart {
            anchor,
            tag,
            flow: _,
        } => {
            let anchor_str = anchor.as_deref();
            let tag_str = tag.as_ref().map(|t| t.to_string());
            fill_event_dict(
                &dict,
                py,
                "mapping_start",
                None,
                None,
                anchor_str,
                tag_str.as_deref(),
            )?;
        }
        StreamEventType::MappingEnd => {
            fill_event_dict(&dict, py, "mapping_end", None, None, None, None)?;
        }
        StreamEventType::SequenceStart {
            anchor,
            tag,
            flow: _,
        } => {
            let anchor_str = anchor.as_deref();
            let tag_str = tag.as_ref().map(|t| t.to_string());
            fill_event_dict(
                &dict,
                py,
                "sequence_start",
                None,
                None,
                anchor_str,
                tag_str.as_deref(),
            )?;
        }
        StreamEventType::SequenceEnd => {
            fill_event_dict(&dict, py, "sequence_end", None, None, None, None)?;
        }
        StreamEventType::Alias { name } => {
            fill_event_dict(&dict, py, "alias", Some(name), None, None, None)?;
        }
        StreamEventType::Comment {
            text,
            owns_line,
            owner,
        } => {
            // `style` answers the source's own question - did the note have a
            // line to itself - and `owner` answers the tree's: which node the
            // note is filed under, and in which of its two slots.
            let style_str = if *owns_line { "standalone" } else { "inline" };
            fill_event_dict(
                &dict,
                py,
                "comment",
                Some(text.as_ref()),
                Some(style_str),
                None,
                None,
            )?;
            dict.set_item(intern!(py, "owner"), owner_str(*owner))?;
        }
    }

    // The flow flag is a container fact, but every event dict carries the key
    // so a consumer never has to ask whether this event was the kind that
    // could have one - the same convention `value`/`style`/`anchor`/`tag`
    // already follow.
    let flow = match &event.event_type {
        StreamEventType::MappingStart { flow, .. }
        | StreamEventType::SequenceStart { flow, .. } => *flow,
        _ => false,
    };
    dict.set_item(intern!(py, "flow"), flow)?;
    Ok(dict)
}
