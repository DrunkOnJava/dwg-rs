//! 3DFACE entity (ODA Open Design Specification for .dwg files v5.4
//! §20.4.32) — 3 or 4 point 3D face.
//!
//! # Stream shape
//!
//! R13-R14 write four `3BD` corners (10 to 13) and the invisible-edge
//! `BS` (70) unconditionally (ARCHITECTURE.md §7o, #227). R2000+:
//!
//! ```text
//! B    has_no_flag_ind         -- when set, no invisible-edge mask follows
//! B    z_is_zero               -- when set, the first corner's z is not stored
//! RD   corner_1.x              10
//! RD   corner_1.y              20
//! RD   corner_1.z              30   -- only when z_is_zero is clear
//! 3DD  corner_2                11   -- defaults to corner_1
//! 3DD  corner_3                12   -- defaults to corner_2
//! 3DD  corner_4                13   -- defaults to corner_3
//! BS   invisible_edges         70   -- only when has_no_flag_ind is clear
//! ```
//!
//! # Measured: the trailing corners are `3DD`, not `BD` deltas
//!
//! The previous reading treated corners 2-4 as `BD` offsets added to the
//! previous corner, and dropped corner 4 entirely when
//! `has_no_flag_ind` was set. §20.4.32 types them as `3DD` — "default
//! double" triples that reuse the previous corner as the default — and
//! makes only the invisible-edge `BS` conditional. On the 3DFACE record
//! of `sample_AC1032.dwg` (handle `0x322`) the `BD` reading hits a
//! reserved `11` bit pattern; the `3DD` reading closes the record
//! exactly on its data-stream boundary at bit 503.

use crate::bitcursor::BitCursor;
use crate::entities::{Point3D, read_bd3};
use crate::error::Result;
use crate::version::Version;

#[derive(Debug, Clone, PartialEq)]
pub struct ThreeDFace {
    pub corners: [Point3D; 4],
    pub invisible_edges: u16,
    pub is_triangle: bool,
}

/// Read a `3DD` (§2.6) — three `DD`s defaulting componentwise to `d`.
fn read_dd3(c: &mut BitCursor<'_>, d: Point3D) -> Result<Point3D> {
    Ok(Point3D {
        x: c.read_dd(d.x)?,
        y: c.read_dd(d.y)?,
        z: c.read_dd(d.z)?,
    })
}

/// Decodes the `ThreeDFace` payload that follows the common entity header.
pub fn decode(c: &mut BitCursor<'_>, version: Version) -> Result<ThreeDFace> {
    if version.is_r13_r14() {
        // §20.4.32: R13-R14 write four `3BD` corners and the invisible
        // edge flags unconditionally.
        let corners = [read_bd3(c)?, read_bd3(c)?, read_bd3(c)?, read_bd3(c)?];
        let invisible_edges = c.read_bs_u()?;
        let is_triangle = corners[3] == corners[2];
        return Ok(ThreeDFace {
            corners,
            invisible_edges,
            is_triangle,
        });
    }
    let has_no_flag = c.read_b()?;
    let z_is_zero = c.read_b()?;
    let c1 = Point3D {
        x: c.read_rd()?,
        y: c.read_rd()?,
        z: if z_is_zero { 0.0 } else { c.read_rd()? },
    };
    let c2 = read_dd3(c, c1)?;
    let c3 = read_dd3(c, c2)?;
    let c4 = read_dd3(c, c3)?;
    let invisible = if has_no_flag { 0u16 } else { c.read_bs_u()? };
    // A face whose fourth corner repeats the third is a triangle.
    let is_triangle = c4 == c3;
    Ok(ThreeDFace {
        corners: [c1, c2, c3, c4],
        invisible_edges: invisible,
        is_triangle,
    })
}
