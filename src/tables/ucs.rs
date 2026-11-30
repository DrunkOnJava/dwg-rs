//! UCS table entry (ODA Open Design Specification v5.4.1 §20.4.62,
//! L6-06) — user coordinate system.
//!
//! A UCS stores three 3D points (origin + X axis + Y axis) that
//! collectively define a new coordinate frame relative to WCS, plus an
//! optional orthographic view type and an optional base-UCS handle for
//! inheritance.
//!
//! # Stream shape
//!
//! ```text
//! entry header (TV name + xref bits)
//! BD3    origin
//! BD3    x_axis_direction
//! BD3    y_axis_direction
//! BD     elevation            -- R2000+; WCS Z of the origin plane
//! BS     ortho_view_type      -- R2000+; 0..=6 per §20.4.62 (0 none, 1 top,
//!                                 2 bottom, 3 front, 4 back, 5 left, 6 right)
//! H      base_ucs_handle      -- R2000+; 0 when this UCS is not inherited
//! ```
//!
//! On R13/R14 the record ends after the Y axis: §20.4.62 gives the
//! elevation and the orthographic fields to R2000+ only, and its own
//! example (§20.4.62.1, an R13/R14 record) closes on its `RL` boundary
//! there (#274; `tests/fixtures/spec-examples/r14-objects.tsv`). Those
//! records report elevation 0, ortho view type 0 and a null base handle.

use crate::bitcursor::{BitCursor, Handle};
use crate::entities::{Point3D, read_bd3};
use crate::error::{Error, Result};
use crate::tables::{TableEntryHeader, modern, read_table_entry_header};
use crate::version::Version;

/// Highest valid `ortho_view_type` value per ODA §20.4.62.
pub const MAX_ORTHO_VIEW_TYPE: i16 = 6;

#[derive(Debug, Clone, PartialEq)]
pub struct UcsEntry {
    pub header: TableEntryHeader,
    pub origin: Point3D,
    pub x_axis: Point3D,
    pub y_axis: Point3D,
    pub elevation: f64,
    pub ortho_view_type: i16,
    pub base_ucs_handle: Handle,
}

// Legacy alias retained so callers keep compiling while they migrate to
// [`UcsEntry`].
pub type Ucs = UcsEntry;

/// Decodes a `UcsEntry` table entry that follows the common object header.
pub fn decode(c: &mut BitCursor<'_>, version: Version) -> Result<UcsEntry> {
    let header = read_table_entry_header(c, version)?;
    let origin = read_bd3(c)?;
    let x_axis = read_bd3(c)?;
    let y_axis = read_bd3(c)?;
    if version.is_r13_r14() {
        return Ok(UcsEntry {
            header,
            origin,
            x_axis,
            y_axis,
            elevation: 0.0,
            ortho_view_type: 0,
            base_ucs_handle: Handle {
                code: 0,
                counter: 0,
                value: 0,
            },
        });
    }
    let elevation = c.read_bd()?;
    let ortho_view_type = c.read_bs()?;
    if !(0..=MAX_ORTHO_VIEW_TYPE).contains(&ortho_view_type) {
        return Err(Error::SectionMap(format!(
            "UCS ortho_view_type {ortho_view_type} outside 0..={MAX_ORTHO_VIEW_TYPE}"
        )));
    }
    let base_ucs_handle = c.read_handle()?;
    Ok(UcsEntry {
        header,
        origin,
        x_axis,
        y_axis,
        elevation,
        ortho_view_type,
        base_ucs_handle,
    })
}

/// Decode an R2007+ UCS whose name lives in the object's string stream
/// (ODA v5.4.1 §20.1 split layout, §20.4.62 UCS field table).
///
/// Data stream after the common object prefix:
///
/// ```text
/// B    64-flag
/// B    xref dependent
/// BD3  origin
/// BD3  x-axis direction
/// BD3  y-axis direction
/// BD   elevation
/// BS   orthographic view type
/// ```
///
/// The string stream carries only the entry name; the base-UCS handle
/// moved to the handle stream in R2007+, so it is reported as null.
///
/// # Unverified against a real file
///
/// The three sample corpora used to develop this port
/// (`sample_AC1032.dwg`, `line_2013.dwg`, `arc_2010.dwg`) contain no
/// UCS records, so this layout has not been confirmed on real bytes.
/// It is safe regardless: [`modern::SplitStream::finish`] rejects the
/// decode unless the field body lands exactly on the string stream, so
/// a wrong layout errors rather than returning invented values.
pub(crate) fn decode_modern_split_stream(
    payload: &[u8],
    object_body_start: usize,
    version: Version,
) -> Result<UcsEntry> {
    let mut split = modern::open_table_entry(payload, object_body_start, version)?;
    let (flag64, xref_index_plus_1, is_xref_dependent) = modern::read_entry_flags(&mut split.data)?;
    let origin = read_bd3(&mut split.data)?;
    let x_axis = read_bd3(&mut split.data)?;
    let y_axis = read_bd3(&mut split.data)?;
    let elevation = split.data.read_bd()?;
    let ortho_view_type = split.data.read_bs()?;
    split.finish("UCS")?;
    if !(0..=MAX_ORTHO_VIEW_TYPE).contains(&ortho_view_type) {
        return Err(Error::SectionMap(format!(
            "UCS ortho_view_type {ortho_view_type} outside 0..={MAX_ORTHO_VIEW_TYPE}"
        )));
    }
    let name = split.strings.read_tv()?;
    Ok(UcsEntry {
        header: TableEntryHeader {
            name,
            flag_64: flag64,
            xref_index_plus_1,
            is_xref_dependent,
        },
        origin,
        x_axis,
        y_axis,
        elevation,
        ortho_view_type,
        base_ucs_handle: Handle {
            code: 0,
            counter: 0,
            value: 0,
        },
    })
}
