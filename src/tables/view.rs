//! VIEW table entry (ODA Open Design Specification v5.4.1 §20.4.60,
//! L6-07) — named saved 3D camera setup.
//!
//! # Scope — rendering-essential subset
//!
//! VIEW is one of the richest symbol-table entries (§20.4.60 lists ~25
//! fields, with ~10 gated on R2007+ perspective/visual-style work). For
//! the initial read pipeline we implement the fields a 2D/3D viewer or
//! round-trip tool needs to reproduce the camera and its clipping:
//!
//! | Slot  | Field              | Type |
//! |-------|--------------------|------|
//! | 1     | view_height        | BD   |
//! | 2     | view_width         | BD   |
//! | 3,4   | view_center        | RD × 2 (2D screen-space) |
//! | 5..7  | target             | BD3  |
//! | 8..10 | view_direction     | BD3  |
//! | 11    | twist_angle        | BD (radians) |
//! | 12    | lens_length        | BD (mm for 35mm equivalent) |
//! | 13    | front_clip         | BD   |
//! | 14    | back_clip          | BD   |
//! | 15    | view_mode          | 4 bits (§20.4.60), as DXF 71 |
//! | 16    | render_mode        | RC (0..=6 visual style) |
//! | 17    | is_paperspace      | B    |
//! | 18    | is_associated_ucs  | B    |
//!
//! Fields past slot 18 (visual style handle, camera object handle,
//! shade plot handle, etc) are deferred — they are version-gated and
//! carry handles whose resolution needs the object map. A richer
//! decoder can layer on top of this one by continuing from the cursor
//! position where [`decode`] leaves it.

use crate::bitcursor::BitCursor;
use crate::entities::{Point2D, Point3D, read_bd3};
use crate::error::Result;
use crate::tables::vport::viewmode_from_bits;
use crate::tables::{TableEntryHeader, modern, read_table_entry_header};
use crate::version::Version;

#[derive(Debug, Clone, PartialEq)]
pub struct ViewEntry {
    pub header: TableEntryHeader,
    pub view_height: f64,
    pub view_width: f64,
    pub view_center: Point2D,
    pub target: Point3D,
    pub view_direction: Point3D,
    pub twist_angle: f64,
    pub lens_length: f64,
    pub front_clip: f64,
    pub back_clip: f64,
    /// DXF group 71 (§20.4.60): of the four stored bits, the first three
    /// are 71's bits 1, 2 and 4 and the fourth is the opposite of its bit
    /// 16; bit 8 "can not be specified" on a VIEW and is never set.
    pub view_mode: i16,
    pub render_mode: u8,
    pub is_paperspace: bool,
    pub is_associated_ucs: bool,
    /// The associated UCS, DXF groups 110 to 112, 79 and 146, present when
    /// [`is_associated_ucs`](Self::is_associated_ucs) is set.
    pub ucs: Option<crate::tables::vport::VportUcs>,
    /// R2007+: whether the camera plots, DXF group 73.
    pub camera_plottable: Option<bool>,
}

// Legacy alias retained so callers keep compiling while they migrate to
// [`ViewEntry`].
pub type View = ViewEntry;

/// Decodes a pre-R2007 `ViewEntry` (§20.4.60) that follows the common object header.
///
/// §20.4.60's list, without the R2007+ lighting block: the view centre is
/// a `2RD` ("not bit-pair coded"), the view mode four bits (as VPORT's),
/// the render mode an `RC` from R2000, and from R2000 an associated-UCS bit
/// followed, when set, by the UCS origin, axes, elevation and orthographic
/// type. The previous list read the centre as two `BD`s, the view mode as a
/// `BS` and no UCS block, so the ACadSharp R2000 and R2004 VIEW records
/// errored on a reserved `BD` code; with this list they close on their
/// `RL` boundary (#256).
pub fn decode(c: &mut BitCursor<'_>, version: Version) -> Result<ViewEntry> {
    let header = read_table_entry_header(c, version)?;
    let view_height = c.read_bd()?;
    let view_width = c.read_bd()?;
    let vcx = c.read_rd()?;
    let vcy = c.read_rd()?;
    let target = read_bd3(c)?;
    let view_direction = read_bd3(c)?;
    let twist_angle = c.read_bd()?;
    let lens_length = c.read_bd()?;
    let front_clip = c.read_bd()?;
    let back_clip = c.read_bd()?;
    let view_mode = viewmode_from_bits(modern::read_4bits(c)?, false);
    let r2000_plus = !version.is_r13_r14();
    let render_mode = if r2000_plus { c.read_rc()? } else { 0 };
    let is_paperspace = c.read_b()?;
    let is_associated_ucs = if r2000_plus { c.read_b()? } else { false };
    let ucs = if is_associated_ucs {
        Some(crate::tables::vport::VportUcs {
            origin: read_bd3(c)?,
            x_direction: read_bd3(c)?,
            y_direction: read_bd3(c)?,
            elevation: c.read_bd()?,
            ortho_view_type: c.read_bs()?,
        })
    } else {
        None
    };
    Ok(ViewEntry {
        header,
        view_height,
        view_width,
        view_center: Point2D { x: vcx, y: vcy },
        target,
        view_direction,
        twist_angle,
        lens_length,
        front_clip,
        back_clip,
        view_mode,
        render_mode,
        is_paperspace,
        is_associated_ucs,
        ucs,
        camera_plottable: None,
    })
}

/// Decode an R2007+ VIEW whose name lives in the object's string stream
/// (ODA v5.4.1 §20.1 split layout, §20.4.60 VIEW field table).
///
/// Data stream after the common object prefix:
///
/// ```text
/// B     64-flag
/// B     xref dependent
/// BD    view height
/// BD    view width
/// 2RD   view center
/// BD3   target
/// BD3   view direction
/// BD    twist angle
/// BD    lens length
/// BD    front clip
/// BD    back clip
/// 4BITS view mode
/// RC    render mode
/// B     use default lights          (R2007+)
/// RC    default lighting type       (R2007+)
/// BD    brightness                  (R2007+)
/// BD    contrast                    (R2007+)
/// CMC   ambient colour              (R2007+, full BS/BL/RC form)
/// B     paper-space flag
/// B     associated UCS
///   if set: BD3 origin, BD3 x-direction, BD3 y-direction,
///           BD elevation, BS orthographic view type
/// B     camera plottable            (R2007+)
/// ```
///
/// Only the fields already surfaced by [`ViewEntry`] are kept; the
/// R2007+ lighting block and the associated-UCS block are consumed so
/// the body lands on the string stream, which
/// [`modern::SplitStream::finish`] then verifies.
///
/// Reconstructed from the `view_custom` record of `sample_AC1032.dwg`
/// (the only VIEW in the sample corpus): view height 106.9159, width
/// 234.1224, centre (65.6976, 15.9301), target (0,0,0), direction
/// (0,0,1), lens length 50.0, ambient colour RGB 0x333333, identity
/// associated UCS.
pub(crate) fn decode_modern_split_stream(
    payload: &[u8],
    object_body_start: usize,
    version: Version,
) -> Result<ViewEntry> {
    let mut split = modern::open_table_entry(payload, object_body_start, version)?;
    let (flag64, xref_index_plus_1, is_xref_dependent) = modern::read_entry_flags(&mut split.data)?;
    let c = &mut split.data;
    let view_height = c.read_bd()?;
    let view_width = c.read_bd()?;
    let view_center = Point2D {
        x: c.read_rd()?,
        y: c.read_rd()?,
    };
    let target = read_bd3(c)?;
    let view_direction = read_bd3(c)?;
    let twist_angle = c.read_bd()?;
    let lens_length = c.read_bd()?;
    let front_clip = c.read_bd()?;
    let back_clip = c.read_bd()?;
    let view_mode = viewmode_from_bits(modern::read_4bits(c)?, false);
    let render_mode = c.read_rc()?;
    let _use_default_lights = c.read_b()?;
    let _default_lighting_type = c.read_rc()?;
    let _brightness = c.read_bd()?;
    let _contrast = c.read_bd()?;
    let _ambient_color = modern::read_cmc_full(c)?;
    let is_paperspace = c.read_b()?;
    let is_associated_ucs = c.read_b()?;
    let ucs = if is_associated_ucs {
        Some(crate::tables::vport::VportUcs {
            origin: read_bd3(c)?,
            x_direction: read_bd3(c)?,
            y_direction: read_bd3(c)?,
            elevation: c.read_bd()?,
            ortho_view_type: c.read_bs()?,
        })
    } else {
        None
    };
    let camera_plottable = c.read_b()?;
    split.finish("VIEW")?;
    let name = split.strings.read_tv()?;
    Ok(ViewEntry {
        header: TableEntryHeader {
            name,
            flag_64: flag64,
            xref_index_plus_1,
            is_xref_dependent,
        },
        view_height,
        view_width,
        view_center,
        target,
        view_direction,
        twist_angle,
        lens_length,
        front_clip,
        back_clip,
        view_mode,
        render_mode,
        is_paperspace,
        is_associated_ucs,
        ucs,
        camera_plottable: Some(camera_plottable),
    })
}
