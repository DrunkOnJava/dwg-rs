//! Entity decoders — spec §20.4.x.
//!
//! Each submodule parses one entity type's type-specific payload. The
//! caller is expected to have already consumed the object header
//! (type code, size, handle) and the common entity preamble
//! ([`crate::common_entity`]) before invoking a decoder here.
//!
//! # Coverage
//!
//! | Entity         | Module            | Spec section |
//! |----------------|-------------------|--------------|
//! | LINE           | [`self::line`]    | §20.4.21     |
//! | POINT          | [`point`]         | §20.4.31     |
//! | CIRCLE         | [`circle`]        | §20.4.20     |
//! | ARC            | [`arc`]           | §20.4.18     |
//! | ELLIPSE        | [`ellipse`]       | §20.4.39     |
//! | LWPOLYLINE     | [`lwpolyline`]    | §20.4.85     |
//! | MESH           | [`mesh`]          | —            |
//! | MLINE          | [`mline`]         | §20.4.50     |
//! | POLYFACE_MESH  | [`polyface_mesh`] | §20.4.33     |
//! | POLYGON_MESH   | [`polygon_mesh`]  | §20.4.34     |
//! | POLYLINE_3D    | [`polyline`]      | §20.4.17     |
//! | VERTEX_*       | [`vertex`]        | §20.4.11-15  |
//! | ACAD_TABLE     | [`acad_table`]    | §20.4.96.2   |
//! | SEQEND         | [`seqend`]        | §20.4.8      |
//! | SHAPE          | [`shape`]         | §20.4.37     |
//! | IMAGE          | [`image`]         | §20.4.80     |
//! | IMAGEDEF       | [`imagedef`]      | §20.4.81     |
//! | PROXY ENTITY   | [`proxy_entity_passthrough`] | §20.4.90 |
//! | TEXT           | [`text`]          | §20.4.3      |
//! | INSERT         | [`insert`]        | §20.4.9      |
//! | RAY            | [`ray`]           | §20.4.42     |
//! | XLINE          | [`xline`]         | §20.4.43     |
//! | SOLID          | [`solid`]         | §20.4.35     |
//! | 3DFACE         | [`three_d_face`]  | §20.4.32     |
//! | 3DSOLID        | [`three_d_solid`] | §20.4.41     |
//! | REGION         | [`region`]        | §20.4.41     |
//! | BODY           | [`body`]          | §20.4.41     |
//! | VIEWPORT (stub)| [`viewport`]      | §20.4.38     |
//!
//! # Shared types
//!
//! - [`Point2D`]: 2-element f64 coordinate pair.
//! - [`Point3D`]: 3-element f64 coordinate triple.
//! - [`Vec3D`]: 3D direction vector (same shape as `Point3D`, distinct
//!   semantically).
//! - [`read_be`]: the "extrusion / normal vector" shortcut of
//!   spec §2.11 (BE). Either defaults to `(0,0,1)` or reads 3 BDs.

use crate::bitcursor::BitCursor;
use crate::error::Result;
use crate::version::Version;

pub mod acad_table;
pub mod arc;
pub mod attdef;
pub mod attrib;
pub mod block;
pub mod body;
pub mod camera;
pub mod circle;
pub mod dimension;
pub mod dimension_aligned;
pub mod dimension_angular_2l;
pub mod dimension_angular_3p;
pub mod dimension_diameter;
pub mod dimension_linear;
pub mod dimension_ordinate;
pub mod dimension_radial;
pub mod dispatch;
pub mod ellipse;
pub mod endblk;
pub mod extruded_surface;
pub mod geodata;
pub mod hatch;
pub mod helix;
pub mod image;
pub mod imagedef;
pub mod insert;
pub mod leader;
pub mod light;
pub mod line;
pub mod lofted_surface;
pub mod lwpolyline;
pub mod mesh;
pub mod mleader;
pub mod mline;
pub mod modeler;
pub mod mtext;
pub mod ole2_frame;
pub mod point;
pub mod polyface_mesh;
pub mod polygon_mesh;
pub mod polyline;
pub mod proxy_entity_passthrough;
pub mod ray;
pub mod region;
pub mod revolved_surface;
pub mod seqend;
pub mod shape;
pub mod solid;
pub mod spline;
pub mod sun;
pub mod swept_surface;
pub mod text;
pub mod three_d_face;
pub mod three_d_solid;
pub mod tolerance;
pub mod trace;
pub mod underlay;
pub mod vertex;
pub mod viewport;
pub mod wipeout;
pub mod xline;

pub use dispatch::{
    DecodedEntity, DispatchSummary, decode_from_raw, decode_from_raw_with_class_map,
};

/// A 2D point: (x, y) in WCS (World Coordinate System).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point2D {
    pub x: f64,
    pub y: f64,
}

/// A 3D point: (x, y, z) in WCS.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point3D {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// A 3D vector — same shape as [`Point3D`], used to differentiate
/// direction/normal semantics in decoded entity shapes.
pub type Vec3D = Point3D;

/// Read a 3D point encoded as three BDs.
pub fn read_bd3(c: &mut BitCursor<'_>) -> Result<Point3D> {
    let x = c.read_bd()?;
    let y = c.read_bd()?;
    let z = c.read_bd()?;
    Ok(Point3D { x, y, z })
}

/// Read a 2D point encoded as two BDs.
pub fn read_bd2(c: &mut BitCursor<'_>) -> Result<Point2D> {
    let x = c.read_bd()?;
    let y = c.read_bd()?;
    Ok(Point2D { x, y })
}

/// Read a 3D point encoded as three RDs (raw doubles).
pub fn read_rd3(c: &mut BitCursor<'_>) -> Result<Point3D> {
    let x = c.read_rd()?;
    let y = c.read_rd()?;
    let z = c.read_rd()?;
    Ok(Point3D { x, y, z })
}

/// Read a 2D point encoded as two RDs.
pub fn read_rd2(c: &mut BitCursor<'_>) -> Result<Point2D> {
    let x = c.read_rd()?;
    let y = c.read_rd()?;
    Ok(Point2D { x, y })
}

/// Read a BE (BitExtrusion) per spec §2.11.
///
/// # Encoding
///
/// A single bit flag:
/// - `1` ⇒ extrusion = `(0, 0, 1)` (the common case — XY plane)
/// - `0` ⇒ three BDs follow for (x, y, z)
pub fn read_be(c: &mut BitCursor<'_>) -> Result<Vec3D> {
    if c.read_b()? {
        Ok(Vec3D {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        })
    } else {
        read_bd3(c)
    }
}

/// Read a BT (BitThickness) per spec §2.12 — defaults to 0.0 if the
/// one-bit flag is set; otherwise reads a BD.
pub fn read_bt(c: &mut BitCursor<'_>) -> Result<f64> {
    if c.read_b()? { Ok(0.0) } else { c.read_bd() }
}

/// Read a BE (§2.8) as `version` stores it: a bare `3BD` on R13-R14, the
/// flag-then-`3BD` form of [`read_be`] from R2000.
pub fn read_be_for(c: &mut BitCursor<'_>, version: Version) -> Result<Vec3D> {
    if version.is_r13_r14() {
        read_bd3(c)
    } else {
        read_be(c)
    }
}

/// Read a BT (§2.10) as `version` stores it: a bare `BD` on R13-R14, the
/// flag-then-`BD` form of [`read_bt`] from R2000.
pub fn read_bt_for(c: &mut BitCursor<'_>, version: Version) -> Result<f64> {
    if version.is_r13_r14() {
        c.read_bd()
    } else {
        read_bt(c)
    }
}
