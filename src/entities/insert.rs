//! INSERT entity (ODA Open Design Specification for .dwg files v5.4
//! §20.4.9) — block reference.
//!
//! An INSERT places one instance of a BLOCK (external or internal)
//! at a specific insertion point with optional scale and rotation.
//!
//! # Stream shape
//!
//! ```text
//! 3BD  insertion_point       10
//! R13-R14:
//!   BD   x, y, z scale       41, 42, 43
//! R2000+:
//!   BB   data_flags              -- how the scale is stored, below
//!   ...  scale data
//! BD   rotation              50
//! 3BD  extrusion             210
//! B    has_attribs           66
//! (R2004+, and only when has_attribs)
//!   BL owned_object_count
//! B    (undocumented — see below)
//! ```
//!
//! `data_flags` selects one of four scale encodings (§20.4.9):
//!
//! | flags | meaning |
//! |-------|---------|
//! | `11`  | scale is `(1, 1, 1)`; nothing stored |
//! | `01`  | x is `1.0`; y and z are `DD`s defaulting to `1.0` |
//! | `10`  | x is an `RD`; y and z equal x |
//! | `00`  | x is an `RD`; y and z are `DD`s defaulting to x |
//!
//! R14 writes the three scales as plain `BD`s (§20.4.9 "R13-R14
//! Only"); reading them through the data flags failed all 12 R14
//! INSERTs of the public corpus (ARCHITECTURE.md §7o, #227).
//!
//! The previous reading of this entity used `BD` scale components, a
//! `BE` extrusion and no owned-object count. On `sample_AC1032.dwg`
//! that overran three of the four INSERT records and mis-scaled the
//! fourth.
//!
//! # Measured: the owned-object count is conditional
//!
//! §20.4.9 tags `Owned Object Count` `R2004+` with no further guard.
//! On the four R2018 INSERT records of `sample_AC1032.dwg` the count
//! appears **only** when `has_attribs` is set:
//!
//! | handle | data flags | x scale | rotation | has_attribs | count | ends | boundary |
//! |--------|-----------|---------|----------|-------------|-------|------|----------|
//! | `0x660` | `10` | 2.5 | 3.9269908 | false | — | 405 | 405 |
//! | `0x661` | `10` | 2.5 | 3.9269908 | false | — | 405 | 405 |
//! | `0xC9E` | `10` | 2.5 | 3.9269908 | false | — | 405 | 405 |
//! | `0x79C` | `10` | 4.1911332 | 0 | true | 3 | 309 | 309 |
//!
//! Reading the count unconditionally leaves `0x660` one bit short of a
//! `BL`. (These records carry no string stream, so their boundary is
//! the bit *before* the `strings present` trailer flag — see
//! [`crate::string_stream::data_field_end`].)

use crate::bitcursor::BitCursor;
use crate::entities::{Point3D, Vec3D, read_bd3};
use crate::error::Result;
use crate::version::Version;

/// Maximum `owned_object_count` accepted — an INSERT owns one ATTRIB
/// per attribute definition of its block.
pub const MAX_OWNED_OBJECTS: u32 = 65_536;

#[derive(Debug, Clone, PartialEq)]
pub struct Insert {
    pub insertion_point: Point3D,
    pub scale: Point3D,
    pub rotation: f64,
    pub extrusion: Vec3D,
    /// `B 66` — ATTRIB sub-entities follow this INSERT.
    pub has_attribs: bool,
    /// `BL` owned-object count (R2004+, only when `has_attribs`).
    pub owned_object_count: u32,
}

/// Decodes the §20.4.9 INSERT payload that follows the common entity
/// data.
pub fn decode(c: &mut BitCursor<'_>, version: Version) -> Result<Insert> {
    let insertion_point = read_bd3(c)?;
    let scale = if version.is_r13_r14() {
        // §20.4.9: R13-R14 write the three scales as plain `BD`s.
        read_bd3(c)?
    } else {
        read_r2000_scale(c)?
    };
    let rotation = c.read_bd()?;
    let extrusion = read_bd3(c)?;
    let has_attribs = c.read_b()?;
    let owned_object_count = if has_attribs && version.is_r2004_plus() {
        let n = c.read_bl_u()?;
        if n > MAX_OWNED_OBJECTS {
            return Err(crate::error::Error::SectionMap(format!(
                "INSERT owned_object_count {n} exceeds cap {MAX_OWNED_OBJECTS}"
            )));
        }
        n
    } else {
        0
    };
    Ok(Insert {
        insertion_point,
        scale,
        rotation,
        extrusion,
        has_attribs,
        owned_object_count,
    })
}

/// MINSERT (§20.4.10): an INSERT repeated over a grid of columns and rows.
#[derive(Debug, Clone, PartialEq)]
pub struct MInsert {
    /// The INSERT fields it opens with, as §20.4.10 prints them.
    pub insert: Insert,
    /// `BS 70` — number of columns.
    pub num_cols: u16,
    /// `BS 71` — number of rows.
    pub num_rows: u16,
    /// `BD 44` — distance between columns.
    pub col_spacing: f64,
    /// `BD 45` — distance between rows.
    pub row_spacing: f64,
}

/// Decodes the §20.4.10 MINSERT payload that follows the common entity
/// data: the INSERT fields, then `BS` columns, `BS` rows, `BD` column
/// spacing and `BD` row spacing.
pub fn decode_minsert(c: &mut BitCursor<'_>, version: Version) -> Result<MInsert> {
    let insert = decode(c, version)?;
    let num_cols = c.read_bs_u()?;
    let num_rows = c.read_bs_u()?;
    let col_spacing = c.read_bd()?;
    let row_spacing = c.read_bd()?;
    Ok(MInsert {
        insert,
        num_cols,
        num_rows,
        col_spacing,
        row_spacing,
    })
}

/// The R2000+ scale (§20.4.9): `BB` data flags selecting which of the
/// three factors are stored, as `RD` / `DD`.
fn read_r2000_scale(c: &mut BitCursor<'_>) -> Result<Point3D> {
    let data_flags = c.read_bb()?;
    Ok(match data_flags {
        0b11 => Point3D {
            x: 1.0,
            y: 1.0,
            z: 1.0,
        },
        0b01 => Point3D {
            x: 1.0,
            y: c.read_dd(1.0)?,
            z: c.read_dd(1.0)?,
        },
        0b10 => {
            let x = c.read_rd()?;
            Point3D { x, y: x, z: x }
        }
        _ => {
            let x = c.read_rd()?;
            Point3D {
                x,
                y: c.read_dd(x)?,
                z: c.read_dd(x)?,
            }
        }
    })
}
