//! MLEADERSTYLE object — the style record behind the MULTILEADER
//! entity (leader geometry, landing, arrowhead, text and block content).
//!
//! # There is no spec prescription for this object
//!
//! The ODA *Open Design Specification for .dwg files* v5.4.1 prescribes
//! `MLEADERSTYLE` at §20.4.87 (AcDbMLeaderStyle), with a DXF group for every
//! field (CLEANROOM.md, the 2026-10-26 correction to the MLEADERSTYLE entry).
//! The field list below follows it and is measured against the boundary the
//! format itself provides; where it departs from §20.4.87, on measured
//! evidence, the comment below says so.
//!
//! # The wire shape — measured
//!
//! ```text
//! BS   version                       -- R2010+ only
//! BS   content_type                  BS   draw_mleader_order_type
//! BS   draw_leader_order_type        BS   max_leader_segment_points
//! BD   first_segment_angle           BD   second_segment_angle
//! BS   leader_line_type              CMC  leader_line_color
//! BL   leader_lineweight             B    enable_landing
//! BD   landing_gap                   B    enable_dogleg
//! BD   dogleg_length                 TV   description
//! BD   arrowhead_size                TV   default_mtext_contents
//! BS   text_left_attachment          BS   text_right_attachment
//! BS   text_angle_type               BS   text_alignment_type
//! CMC  text_color                    BD   text_height
//! B    enable_frame_text             B    text_align_always_left
//! BD   align_space                   CMC  block_content_color
//! BD   block_content_scale_x         BD   block_content_scale_y
//! BD   block_content_scale_z         B    enable_block_content_scale
//! BD   block_content_rotation        B    enable_block_content_rotation
//! BS   block_content_connection      BD   scale
//! B    is_annotative                 B    overwrite_property_value
//! BD   break_gap_size
//! BS   text_attachment_direction     -- R2010+ only
//! BS   bottom_text_attachment_dir    -- R2010+ only
//! BS   top_text_attachment_dir       -- R2010+ only
//! B    extended_flag                 -- R2013+ only
//! ```
//!
//! The two bits after `scale` depart from §20.4.87, which lists `B 295`
//! ("property changed", its meaning "not totally clear") before `B 296`
//! (is annotative). AutoCAD's DXF export of the same drawings (the DXF
//! value oracle, #99) shows the stored order is the reverse: on every
//! MLEADERSTYLE where the two differ (14 of 49 records, R2000 to R2018),
//! the first bit is the export's 296 and the second its 295. Every other
//! field agrees with the export under its own DXF group. §20.4.87 also
//! lists the R2010+ attachments as 271, 273 (top), 272 (bottom); every
//! corpus record holds 9 in both, so that order is not measured here.
//!
//! `H` fields (leader linetype, arrow head, text style, block content)
//! live in the handle stream and cost no data-stream bits, so they do
//! not appear above; the field list is the data stream only.
//!
//! # Why this is not a guess
//!
//! Every record's data fields have to end exactly on the first bit of
//! its string stream (R2010+) or on its `RL` object-data-size (R2004),
//! the boundary `objects::modern::ObjectStream::finish` enforces. The
//! list above closes **all eleven** MLEADERSTYLE records of the corpus
//! with delta 0:
//!
//! | Release | Records | Budget | Delta |
//! |---|---|---|---|
//! | R2004 | 3 (`{arc,circle,line}_2004.dwg` handle 103) | 744 | 0 |
//! | R2010 | 3 (`*_2010.dwg` handle 103) | 692 | 0 |
//! | R2013 | 3 (`*_2013.dwg` handle 103) | 693 | 0 |
//! | R2018 | 2 (`sample_AC1032.dwg` handles 216, 229) | 693 / 749 | 0 |
//!
//! The three version switches are measured, not assumed. R2004 is
//! exactly one 10-bit `BS` shorter at the head and 22 bits shorter at
//! the tail than R2010; R2010 is exactly one bit shorter than R2013,
//! and the R2018 records reproduce the R2013 length.
//!
//! Corroboration from the decoded values of the `Standard` style — the
//! only style all four releases carry:
//!
//! - `leader_line_color`, `text_color` and `block_content_color` all
//!   decode as true-colour word `0xC1000000`, the ByBlock method octet;
//! - `leader_lineweight` decodes `-2`, the ByBlock lineweight sentinel;
//! - `landing_gap` decodes `0.09`, `dogleg_length` `0.36`,
//!   `arrowhead_size` `0.18`, `text_height` `0.18`, `break_gap_size`
//!   `0.125` — AutoCAD's shipped defaults for the `Standard` multileader
//!   style, to the last digit;
//! - the three block-content scales decode `1`, `1`, `1` and the
//!   overall `scale` `1`;
//! - `max_leader_segment_points` decodes `2` and both segment angle
//!   constraints `0`.
//!
//! A field list off by one bit reproduces none of that.
//!
//! # Naming
//!
//! The field **types, widths and order** above are measured. The
//! **names** follow the conventional `AcDbMLeaderStyle` property
//! ordering as recalled from Autodesk's public *DXF Reference*
//! (published documentation — see `CLEANROOM.md`); the values listed
//! above corroborate the leader, landing, arrowhead, text-height and
//! block-scale slots, while the attachment and flag slots are
//! positional labels. Treat them as labels for slots whose layout is
//! proven, not as verified semantics.
//!
//! # Versions
//!
//! R2004 through R2018 all decode. R13-R2000 are not reachable by this
//! crate's object walker, and MLEADERSTYLE post-dates them.

use crate::error::Result;
use crate::objects::color::{self, ObjectColor};
use crate::objects::modern;
use crate::version::Version;

/// A decoded MLEADERSTYLE record.
#[derive(Debug, Clone, PartialEq)]
pub struct AcadMLeaderStyle {
    /// Style-format version; `2` in every record measured. R2010+ only,
    /// `0` on older releases which do not store it.
    pub version: i16,
    /// Content kind (`2` = mtext on the shipped `Standard` style).
    pub content_type: i16,
    /// Multileader draw-order selector.
    pub draw_mleader_order_type: i16,
    /// Leader draw-order selector.
    pub draw_leader_order_type: i16,
    /// Maximum number of leader segment points.
    pub max_leader_segment_points: i32,
    /// First segment angle constraint, radians.
    pub first_segment_angle: f64,
    /// Second segment angle constraint, radians.
    pub second_segment_angle: f64,
    /// Leader line kind (`1` = straight on the shipped style).
    pub leader_line_type: i16,
    /// Leader line colour.
    pub leader_line_color: ObjectColor,
    /// Leader lineweight; `-2` is ByBlock.
    pub leader_lineweight: i32,
    /// Whether the leader ends in a landing.
    pub enable_landing: bool,
    /// Gap between the landing and the content.
    pub landing_gap: f64,
    /// Whether the leader has a dogleg.
    pub enable_dogleg: bool,
    /// Dogleg length.
    pub dogleg_length: f64,
    /// Style description.
    pub description: String,
    /// Arrowhead size.
    pub arrowhead_size: f64,
    /// Default MTEXT contents for new multileaders.
    pub default_mtext_contents: String,
    /// Text attachment on the left (positional name).
    pub text_left_attachment: i16,
    /// Text attachment on the right (positional name).
    pub text_right_attachment: i16,
    /// Text angle selector (positional name).
    pub text_angle_type: i16,
    /// Text alignment selector (positional name).
    pub text_alignment_type: i16,
    /// Text colour.
    pub text_color: ObjectColor,
    /// Text height.
    pub text_height: f64,
    /// Whether the text is framed.
    pub enable_frame_text: bool,
    /// Whether text is always aligned left (positional name).
    pub text_align_always_left: bool,
    /// Alignment space.
    pub align_space: f64,
    /// Block-content colour.
    pub block_content_color: ObjectColor,
    /// Block-content scale, X.
    pub block_content_scale_x: f64,
    /// Block-content scale, Y.
    pub block_content_scale_y: f64,
    /// Block-content scale, Z.
    pub block_content_scale_z: f64,
    /// Whether the block-content scale is honoured.
    pub enable_block_content_scale: bool,
    /// Block-content rotation, radians.
    pub block_content_rotation: f64,
    /// Whether the block-content rotation is honoured.
    pub enable_block_content_rotation: bool,
    /// Block-content connection selector (positional name).
    pub block_content_connection_type: i16,
    /// Overall style scale.
    pub scale: f64,
    /// Overwrite-property flag (DXF 295). Stored after
    /// [`is_annotative`](Self::is_annotative): see the module docs.
    pub overwrite_property_value: bool,
    /// Annotative flag (DXF 296). Stored first of the two flags that
    /// follow the scale.
    pub is_annotative: bool,
    /// Break gap size.
    pub break_gap_size: f64,
    /// Text attachment direction (positional name). R2010+ only.
    pub text_attachment_direction: i16,
    /// Bottom text attachment direction (positional name). R2010+ only.
    pub bottom_text_attachment_direction: i16,
    /// Top text attachment direction (positional name). R2010+ only.
    pub top_text_attachment_direction: i16,
    /// The single further flag R2013 added at the tail; its meaning is
    /// not determined. `false` on releases that do not store it.
    pub extended_flag: bool,
}

/// Decode an MLEADERSTYLE straight from its raw object payload, taking
/// its `TV` fields from the R2007+ string stream and checking that the
/// data fields end exactly on the data-stream boundary.
pub fn decode_object(
    payload: &[u8],
    body_start: usize,
    inline_data_end: Option<usize>,
    version: Version,
) -> Result<AcadMLeaderStyle> {
    let mut s = modern::open(payload, body_start, inline_data_end, version)?;
    let has_version = version.is_r2010_plus();
    let style_version = if has_version { s.data.read_bs()? } else { 0 };
    let content_type = s.data.read_bs()?;
    let draw_mleader_order_type = s.data.read_bs()?;
    let draw_leader_order_type = s.data.read_bs()?;
    let max_leader_segment_points = s.data.read_bl()?;
    let first_segment_angle = s.data.read_bd()?;
    let second_segment_angle = s.data.read_bd()?;
    let leader_line_type = s.data.read_bs()?;
    let leader_line_color = color::read(&mut s.data, &mut s.strings, version)?;
    let leader_lineweight = s.data.read_bl()?;
    let enable_landing = s.data.read_b()?;
    let landing_gap = s.data.read_bd()?;
    let enable_dogleg = s.data.read_b()?;
    let dogleg_length = s.data.read_bd()?;
    let description = modern::read_tv(&mut s.data, &mut s.strings, version)?;
    let arrowhead_size = s.data.read_bd()?;
    let default_mtext_contents = modern::read_tv(&mut s.data, &mut s.strings, version)?;
    let text_left_attachment = s.data.read_bs()?;
    let text_right_attachment = s.data.read_bs()?;
    let text_angle_type = s.data.read_bs()?;
    let text_alignment_type = s.data.read_bs()?;
    let text_color = color::read(&mut s.data, &mut s.strings, version)?;
    let text_height = s.data.read_bd()?;
    let enable_frame_text = s.data.read_b()?;
    let text_align_always_left = s.data.read_b()?;
    let align_space = s.data.read_bd()?;
    let block_content_color = color::read(&mut s.data, &mut s.strings, version)?;
    let block_content_scale_x = s.data.read_bd()?;
    let block_content_scale_y = s.data.read_bd()?;
    let block_content_scale_z = s.data.read_bd()?;
    let enable_block_content_scale = s.data.read_b()?;
    let block_content_rotation = s.data.read_bd()?;
    let enable_block_content_rotation = s.data.read_b()?;
    let block_content_connection_type = s.data.read_bs()?;
    let scale = s.data.read_bd()?;
    // Measured against AutoCAD's DXF (#99): the first of the two bits is
    // the annotative flag (296), the second the overwrite flag (295).
    let is_annotative = s.data.read_b()?;
    let overwrite_property_value = s.data.read_b()?;
    let break_gap_size = s.data.read_bd()?;
    let (
        text_attachment_direction,
        bottom_text_attachment_direction,
        top_text_attachment_direction,
    ) = if has_version {
        (s.data.read_bs()?, s.data.read_bs()?, s.data.read_bs()?)
    } else {
        (0, 0, 0)
    };
    let extended_flag = if matches!(version, Version::R2013 | Version::R2018) {
        s.data.read_b()?
    } else {
        false
    };
    s.finish("MLEADERSTYLE")?;
    Ok(AcadMLeaderStyle {
        version: style_version,
        content_type,
        draw_mleader_order_type,
        draw_leader_order_type,
        max_leader_segment_points,
        first_segment_angle,
        second_segment_angle,
        leader_line_type,
        leader_line_color,
        leader_lineweight,
        enable_landing,
        landing_gap,
        enable_dogleg,
        dogleg_length,
        description,
        arrowhead_size,
        default_mtext_contents,
        text_left_attachment,
        text_right_attachment,
        text_angle_type,
        text_alignment_type,
        text_color,
        text_height,
        enable_frame_text,
        text_align_always_left,
        align_space,
        block_content_color,
        block_content_scale_x,
        block_content_scale_y,
        block_content_scale_z,
        enable_block_content_scale,
        block_content_rotation,
        enable_block_content_rotation,
        block_content_connection_type,
        scale,
        overwrite_property_value,
        is_annotative,
        break_gap_size,
        text_attachment_direction,
        bottom_text_attachment_direction,
        top_text_attachment_direction,
        extended_flag,
    })
}
