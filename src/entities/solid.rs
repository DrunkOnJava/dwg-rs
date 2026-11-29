//! SOLID entity (§19.4.43) — 3 or 4 corner filled quad/triangle.
//!
//! # Stream shape
//!
//! ```text
//! BT  thickness
//! BD  elevation          -- z coordinate shared by all 4 corners
//! RD  corner_1.x
//! RD  corner_1.y
//! RD  corner_2.x
//! RD  corner_2.y
//! RD  corner_3.x
//! RD  corner_3.y
//! RD  corner_4.x
//! RD  corner_4.y
//! BE  extrusion
//! ```
//!
//! When a SOLID represents a triangle, corner_3 == corner_4. The
//! coordinate order defines a bow-tie when naively connected — real
//! renderers draw the implicit "quadrilateral" 1–2–4–3 (yes, swapped)
//! per AutoCAD's convention.

use crate::bitcursor::BitCursor;
use crate::entities::{Point2D, Vec3D, read_be_for, read_bt_for};
use crate::error::Result;
use crate::version::Version;

#[derive(Debug, Clone, PartialEq)]
pub struct Solid {
    pub thickness: f64,
    pub elevation: f64,
    pub corners: [Point2D; 4],
    pub extrusion: Vec3D,
}

/// Decodes the `Solid` payload that follows the common entity header.
///
/// Reads the R2000+ form; see [`decode_for`] for R13-R14, whose `BT` and `BE` are a bare `BD` and `3BD` (§2.8, §2.10).
pub fn decode(c: &mut BitCursor<'_>) -> Result<Solid> {
    decode_for(c, Version::R2000)
}

/// Decodes the `Solid` payload for `version`: the `BT` thickness and `BE` extrusion take their R13-R14 form (§2.8, §2.10) there.
pub fn decode_for(c: &mut BitCursor<'_>, version: Version) -> Result<Solid> {
    let thickness = read_bt_for(c, version)?;
    let elevation = c.read_bd()?;
    let mut corners = [Point2D::default(); 4];
    for corner in &mut corners {
        corner.x = c.read_rd()?;
        corner.y = c.read_rd()?;
    }
    let extrusion = read_be_for(c, version)?;
    Ok(Solid {
        thickness,
        elevation,
        corners,
        extrusion,
    })
}
