//! SWEPTSURFACE entity (no v5.4.1 prescription; L4-39 in the entity inventory).
//!
//! **Not dispatched (#475).** No permitted source for this field list is
//! recorded (CLEANROOM.md, 2026-11-29), so the dispatcher leaves the class's
//! records `Unhandled`; this decoder is kept until the class is derived from
//! AutoCAD's own output or removed.
//!
//! A swept surface is a profile translated along an arbitrary path
//! (another entity — line, arc, spline, polyline, …). Unlike
//! [`extruded_surface`](super::extruded_surface) the sweep path is
//! not a straight vector; the path entity's handle is stored
//! alongside the cached ACIS body.
//!
//! # Stream shape
//!
//! ```text
//! <SAT blob>                  -- crate::entities::modeler::decode_sat_blob
//! <handle> path_entity        -- reference to the sweep-path entity
//! BB       align_option       -- 0..3 alignment enum; see [`AlignOption`]
//! ```
//!
//! # Handle storage
//!
//! Per spec §2.13, the path entity reference is a
//! handle (4-bit code + 4-bit counter + up to 15 bytes). The handle
//! is consumed as raw bits at this point in the stream; resolution
//! into a concrete `RawObject` is deferred to a later pass once the
//! full object stream has been walked and a handle-to-offset map
//! assembled. Per-entity decoders intentionally do not resolve
//! handles — they record the reference for the caller.

use crate::bitcursor::{BitCursor, Handle};
use crate::entities::modeler::{SatBlob, decode_sat_blob};
use crate::error::{Error, Result};

/// Alignment option for the sweep path (BB enum).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignOption {
    /// 0 — do not align the profile to the path; profile keeps its
    /// original orientation throughout the sweep.
    NoAlignment,
    /// 1 — align the profile's normal to the path tangent.
    Normal,
    /// 2 — translate the profile to the path start without rotating.
    Translate,
    /// 3 — align the profile's Y axis to the path bank (roll the
    /// profile around the path tangent).
    ForcedAlignment,
}

impl AlignOption {
    /// Parses the sweep alignment option from its `BB` code (0 none, 1 normal, 2 translate, 3 forced).
    pub fn from_bb(v: u8) -> Result<Self> {
        match v {
            0 => Ok(Self::NoAlignment),
            1 => Ok(Self::Normal),
            2 => Ok(Self::Translate),
            3 => Ok(Self::ForcedAlignment),
            other => Err(Error::SectionMap(format!(
                "SWEPTSURFACE alignment option {other} not in 0..=3"
            ))),
        }
    }

    /// Encodes the alignment option back to its `BB` code.
    pub fn to_bb(self) -> u8 {
        match self {
            Self::NoAlignment => 0,
            Self::Normal => 1,
            Self::Translate => 2,
            Self::ForcedAlignment => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SweptSurface {
    /// Opaque ACIS SAT body — may be empty.
    pub sat: SatBlob,
    /// Raw handle reference to the path entity. Resolution deferred
    /// to the caller after the full handle map is built.
    pub path_handle: Handle,
    /// Profile-to-path alignment mode.
    pub align_option: AlignOption,
}

/// Decodes the `SweptSurface` payload that follows the common entity header.
pub fn decode(c: &mut BitCursor<'_>) -> Result<SweptSurface> {
    let sat = decode_sat_blob(c)?;
    let path_handle = c.read_handle()?;
    let align_option = AlignOption::from_bb(c.read_bb()?)?;
    Ok(SweptSurface {
        sat,
        path_handle,
        align_option,
    })
}
