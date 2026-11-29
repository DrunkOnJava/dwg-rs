//! TRACE entity (§19.4.50) — identical stream to SOLID.
//!
//! TRACE predates SOLID and shares the same serialization. Most
//! modern drawings don't write TRACE, but the entity-type dispatch
//! still needs to recognize it.

use crate::bitcursor::BitCursor;
use crate::entities::solid::Solid;
use crate::error::Result;
use crate::version::Version;

pub use crate::entities::solid::decode as decode_as_solid;

/// TRACE is a type alias for SOLID on the wire; this wrapper just
/// renames the returned struct for call sites that care.
#[derive(Debug, Clone, PartialEq)]
pub struct Trace(pub Solid);

/// Decodes the `Trace` payload that follows the common entity header.
pub fn decode(c: &mut BitCursor<'_>) -> Result<Trace> {
    Ok(Trace(decode_as_solid(c)?))
}

/// Decodes the §20.4.36 `Trace` payload for `version`: SOLID's stream, whose `BT` thickness and `BE` extrusion take their R13-R14 form there (§2.8, §2.10).
pub fn decode_for(c: &mut BitCursor<'_>, version: Version) -> Result<Trace> {
    Ok(Trace(crate::entities::solid::decode_for(c, version)?))
}
