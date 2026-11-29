//! POLYLINE entity (§20.4.16, §20.4.17, §20.4.33 and §20.4.34) — legacy 2D/3D/mesh polyline.
//!
//! A POLYLINE holds flags and global width/thickness fields; the
//! actual vertex data lives in a chain of [`crate::entities::vertex::Vertex`]
//! sub-entities referenced by handle in the object stream.
//!
//! Modern AutoCAD writes LWPOLYLINE instead of POLYLINE for 2D work;
//! this decoder covers the legacy path and POLYLINE_3D / PFACE /
//! POLYMESH variants that still appear in older files.
//!
//! # Stream shape (2D POLYLINE — common variant)
//!
//! ```text
//! BS   flag             -- bits: 0x01 closed, 0x02 curve-fit, 0x04 spline-fit,
//!                          0x08 3D polyline, 0x10 3D polymesh, 0x20 closed
//!                          in N direction, 0x40 polyface, 0x80 linetype
//!                          generated continuously
//! BS   curve_type        -- 5=quadratic B-spline, 6=cubic, 8=Bezier
//! BD   default_start_width
//! BD   default_end_width
//! BT   thickness
//! BD   elevation
//! BE   extrusion
//! ```

use crate::bitcursor::BitCursor;
use crate::entities::{Vec3D, read_be_for, read_bt_for};
use crate::error::Result;
use crate::version::Version;

/// POLYLINE_3D (§20.4.17) — the 3D polyline header.
///
/// Unlike [`Polyline`] (the 2D form) it carries no widths, thickness,
/// elevation or extrusion; the geometry lives entirely in the
/// `VERTEX_3D` sub-entities the record owns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Polyline3d {
    /// The two flag bytes, kept verbatim so a writer can re-emit them.
    pub flags: [u8; 2],
    /// R2004+ owned-object count — the `VERTEX_3D` sub-entities
    /// reachable through this record's handle stream. `None` before
    /// R2004, where the field is absent.
    pub num_owned_objects: Option<u32>,
}

/// Decode a POLYLINE_3D header from a cursor parked past the common
/// entity preamble.
///
/// # Stream shape — measured
///
/// ```text
/// RC   flags_1
/// RC   flags_2
/// BL   num_owned_objects   -- R2004+ only
/// ```
///
/// The one POLYLINE_3D record of `sample_AC1032.dwg` (handle `0x42B`)
/// has a 26-bit data-field budget, and this list lands on it exactly
/// (`delta 0`, `examples/probe_entity_field_list.rs`). Its owned-object
/// count decodes to **5**, and the five records that immediately follow
/// it in the object stream — handles `0x42C`..`0x430` — are exactly
/// five `VERTEX_3D` sub-entities, closed by a SEQEND at `0x431`. The
/// `BL` is the same R2004+ owned-object count
/// [`crate::tables::block_record`] reads; `BS` cannot be separated from
/// `BL` at a value of 5, so only the width and the value are claimed.
pub fn decode_3d(c: &mut BitCursor<'_>, version: Version) -> Result<Polyline3d> {
    let flags = [c.read_rc()?, c.read_rc()?];
    let num_owned_objects = if version.is_r2004_plus() {
        Some(c.read_bl()? as u32)
    } else {
        None
    };
    Ok(Polyline3d {
        flags,
        num_owned_objects,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Polyline {
    pub flag: u16,
    pub curve_type: i16,
    pub default_start_width: f64,
    pub default_end_width: f64,
    pub thickness: f64,
    pub elevation: f64,
    pub extrusion: Vec3D,
}

impl Polyline {
    /// Bit 0x01 of `flag`: the polyline is closed.
    pub fn is_closed(&self) -> bool {
        self.flag & 0x01 != 0
    }
    /// Bit 0x08 of `flag`: the polyline is a 3D polyline.
    pub fn is_3d(&self) -> bool {
        self.flag & 0x08 != 0
    }
    /// Bit 0x40 of `flag`: the polyline is a polyface mesh.
    pub fn is_polyface(&self) -> bool {
        self.flag & 0x40 != 0
    }
}

/// Decodes the `Polyline` payload that follows the common entity header.
///
/// Reads the R2000+ form; see [`decode_for`] for R13-R14, whose `BT` and `BE` are a bare `BD` and `3BD` (§2.8, §2.10).
pub fn decode(c: &mut BitCursor<'_>) -> Result<Polyline> {
    decode_for(c, Version::R2000)
}

/// Decodes the `Polyline` payload for `version`: the `BT` thickness and `BE` extrusion take their R13-R14 form (§2.8, §2.10) there.
pub fn decode_for(c: &mut BitCursor<'_>, version: Version) -> Result<Polyline> {
    let flag = c.read_bs_u()?;
    let curve_type = c.read_bs()?;
    let default_start_width = c.read_bd()?;
    let default_end_width = c.read_bd()?;
    let thickness = read_bt_for(c, version)?;
    let elevation = c.read_bd()?;
    let extrusion = read_be_for(c, version)?;
    Ok(Polyline {
        flag,
        curve_type,
        default_start_width,
        default_end_width,
        thickness,
        elevation,
        extrusion,
    })
}
