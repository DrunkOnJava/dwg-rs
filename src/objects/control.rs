//! Control objects (§20.4.51 to §20.4.69) — table owners.
//!
//! A `*_CONTROL` object owns all entries in its corresponding
//! symbol table:
//!
//! | Control type    | Owned entries                     | Spec |
//! |-----------------|-----------------------------------|------|
//! | BLOCK_CONTROL   | BLOCK_HEADER (block definitions)  | §20.4.51 |
//! | LAYER_CONTROL   | LAYER                             | §20.4.53 |
//! | STYLE_CONTROL   | STYLE                             | §20.4.55 |
//! | LTYPE_CONTROL   | LTYPE                             | §20.4.57 |
//! | VIEW_CONTROL    | VIEW                              | §20.4.59 |
//! | UCS_CONTROL     | UCS                               | §20.4.61 |
//! | VPORT_CONTROL   | VPORT                             | §20.4.63 |
//! | APPID_CONTROL   | APPID                             | §20.4.65 |
//! | DIMSTYLE_CONTROL| DIMSTYLE                          | §20.4.67 |
//! | VP_ENT_HDR_CONTROL | VIEWPORT_ENTITY_HEADER         | §20.4.69 |
//!
//! Nine of the ten have the same one-field body:
//!
//! ```text
//! BL  num_entries
//! ```
//!
//! The handles to the owned entries live *after* the body and are
//! collected by the generic object-handle reader; this decoder only
//! reads the count.
//!
//! # Measured: DIMSTYLE_CONTROL carries one extra `RC`
//!
//! DIMSTYLE_CONTROL — and only DIMSTYLE_CONTROL — spends eight more
//! bits after `num_entries`. Evidence, reading from the end of the
//! common object data to each record's data-stream boundary:
//!
//! | File | Record | Budget | `BL num_entries` | Left over |
//! |---|---|---|---|---|
//! | `arc_2004.dwg` | DIMSTYLE_CONTROL | 18 bits | 10 bits (3) | 8 bits (`RC` = 1) |
//! | `arc_2013.dwg` | DIMSTYLE_CONTROL | 19 bits | 10 bits (3) | 8 bits (`RC` = 1) + trailer |
//! | `sample_AC1032.dwg` | DIMSTYLE_CONTROL | 19 bits | 10 bits (6) | 8 bits (`RC` = 4) + trailer |
//! | same files | the other nine controls | 2-11 bits | 2-10 bits | 0 bits (+ trailer) |
//!
//! What the byte means is not determinable from three observations of
//! two distinct values, so it is surfaced verbatim as
//! [`Control::dimstyle_trailing_rc`] rather than named after a guess.

use crate::bitcursor::BitCursor;
use crate::error::Result;
use crate::object_type::ObjectType;
use crate::objects::modern;
use crate::version::Version;

/// A control object — holds the entry count. The actual entry handles
/// are attached via the object's handle-reference list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Control {
    pub num_entries: u32,
    /// The extra `RC` DIMSTYLE_CONTROL records carry after
    /// `num_entries`; `None` for the other nine control types. See the
    /// module docs for the measurement.
    pub dimstyle_trailing_rc: Option<u8>,
}

/// Decodes the `Control` payload that follows the common object header.
///
/// This reads the nine-of-ten shape; for DIMSTYLE_CONTROL use
/// [`decode_dimstyle`], which also consumes the measured trailing `RC`.
pub fn decode(c: &mut BitCursor<'_>) -> Result<Control> {
    let num_entries = c.read_bl()? as u32;
    Ok(Control {
        num_entries,
        dimstyle_trailing_rc: None,
    })
}

/// Decodes a DIMSTYLE_CONTROL payload — `BL num_entries` plus the
/// measured trailing `RC` (see the module docs).
pub fn decode_dimstyle(c: &mut BitCursor<'_>) -> Result<Control> {
    let num_entries = c.read_bl()? as u32;
    let dimstyle_trailing_rc = Some(c.read_rc()?);
    Ok(Control {
        num_entries,
        dimstyle_trailing_rc,
    })
}

/// Decode a `*_CONTROL` object straight from its raw payload, checking
/// its data fields end exactly on the data-stream boundary.
pub(crate) fn decode_object(
    payload: &[u8],
    body_start: usize,
    inline_data_end: Option<usize>,
    version: Version,
    kind: ObjectType,
) -> Result<Control> {
    let mut split = modern::open(payload, body_start, inline_data_end, version)?;
    // The extra `RC` is not there on R14: the DIMSTYLE_CONTROL record of
    // every R14 corpus file has a budget of exactly 10 bits from the end
    // of its common object data to its `RL` boundary, which the `BL
    // num_entries` (tag `01` + `RC 3`) fills on its own. Reading the byte
    // there overshoots by 8, which is the delta those records reported.
    let out = if kind == ObjectType::DimStyleControl && !version.is_r13_r14() {
        decode_dimstyle(&mut split.data)?
    } else {
        decode(&mut split.data)?
    };
    split.finish(kind.short_label())?;
    Ok(out)
}
