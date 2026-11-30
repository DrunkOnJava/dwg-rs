//! VPORT table entry (ODA Open Design Specification v5.4.1 §20.4.64,
//! L6-08) — viewport preset for model-space layout.
//!
//! A VPORT stores the viewport's lower-left/upper-right screen
//! rectangle plus all camera/view parameters. The current active
//! viewport is the one named `*Active`.
//!
//! # Scope — rendering-essential subset
//!
//! Like VIEW (§20.4.60), VPORT carries a long tail of visual-style,
//! snap, and grid fields. This decoder covers the subset a renderer
//! needs to reconstruct the viewport camera + screen rectangle +
//! snap/grid state. The structure mirrors VIEW with additional
//! screen-rectangle, snap, and grid fields.
//!
//! | Slot   | Field              | Type | Notes                       |
//! |--------|--------------------|------|-----------------------------|
//! | 1      | view_height        | BD   |                             |
//! | 2      | view_width         | BD   | aspect ratio × view height  |
//! | 3,4    | view_center        | 2×BD |                             |
//! | 5..7   | view_target        | BD3  |                             |
//! | 8..10  | view_direction     | BD3  |                             |
//! | 11     | view_twist         | BD   |                             |
//! | 12     | lens_length        | BD   |                             |
//! | 13     | front_clip         | BD   |                             |
//! | 14     | back_clip          | BD   |                             |
//! | 15     | view_mode          | 4 B  | as DXF 71, with UCSFOLLOW   |
//! | 16     | render_mode        | RC   | 0..=6 visual style          |
//! | 17     | lower_left         | 2×RD | screen-space (0..1)         |
//! | 18     | upper_right        | 2×RD | screen-space (0..1)         |
//! | 19     | ucs_at_origin      | B    | display UCS icon at origin  |
//! | 20     | ucs_per_vport      | B    |                             |
//! | 21,22  | snap_base          | 2×RD |                             |
//! | 23,24  | snap_spacing       | 2×RD |                             |
//! | 25,26  | grid_spacing       | 2×RD |                             |
//! | 27     | snap_rotation      | BD   |                             |

//!
//! # Values in AutoCAD's terms (§20.4.64)
//!
//! Two fields are stored in a form the DXF does not use, and this module
//! converts both, as §20.4.64 prescribes; the DXF value oracle (#99) shows
//! the converted values equal AutoCAD's export on every VPORT of the corpus
//! (42 records, R2000 to R2018), where the stored ones disagreed on all 42:
//!
//! - The second `BD` "is actually the aspect ratio times the view height
//!   (40), so this number must be divided by the 40-value to produce the
//!   aspect ratio": it is kept as [`VportEntry::view_width`] and
//!   [`VportEntry::aspect_ratio`] divides. (`603.8576 / 297.0` is the
//!   `2.033190578158458` the R2013 export writes in group 41.)
//! - The view mode is four bits, "0: 71's bit 0 (1), 1: 71's bit 1 (2),
//!   2: 71's bit 2 (4), 3: OPPOSITE of 71's bit 4 (16)", in read order,
//!   with bit 3 (8) of group 71 coming from the later `UCSFOLLOW` bit.
//!   [`VportEntry::view_mode`] is that group-71 value. The `*Active` VPORTs
//!   store `0001` (front clip at the eye) and export `71 = 0`.

use crate::bitcursor::BitCursor;
use crate::entities::{Point2D, Point3D, read_bd3};
use crate::error::Result;
use crate::tables::{TableEntryHeader, modern, read_table_entry_header};
use crate::version::Version;

#[derive(Debug, Clone, PartialEq)]
pub struct VportEntry {
    pub header: TableEntryHeader,
    pub view_height: f64,
    /// The view's width: the stored `BD` §20.4.64 calls the aspect ratio,
    /// which it says holds the aspect ratio times the view height.
    pub view_width: f64,
    pub view_center: Point2D,
    pub view_target: Point3D,
    pub view_direction: Point3D,
    pub view_twist: f64,
    pub lens_length: f64,
    pub front_clip: f64,
    pub back_clip: f64,
    /// VIEWMODE as DXF group 71: perspective 1, front clip 2, back clip 4,
    /// UCS follow 8, front clip not at the eye 16 (see the module docs).
    pub view_mode: i16,
    pub render_mode: u8,
    pub lower_left: Point2D,
    pub upper_right: Point2D,
    pub ucs_at_origin: bool,
    pub ucs_per_vport: bool,
    pub snap_base: Point2D,
    pub snap_spacing: Point2D,
    pub grid_spacing: Point2D,
    pub snap_rotation: f64,
    /// VIEWRES circle zoom percent, DXF group 72 (`BS`).
    pub circle_zoom: i16,
    /// FASTZOOM, DXF group 73 (`B`).
    pub fast_zoom: bool,
    /// `UCSICON` as DXF group 74 (`BB`): 1 icon on, 2 icon at the UCS origin.
    pub ucs_icon: u8,
    /// SNAPMODE, DXF group 75 (`B`).
    pub snap_on: bool,
    /// GRIDMODE, DXF group 76 (`B`).
    pub grid_on: bool,
    /// SNAPSTYLE, DXF group 77 (`B`).
    pub snap_style: bool,
    /// SNAPISOPAIR, DXF group 78 (`BS`).
    pub snap_isopair: i16,
    /// The viewport's own UCS (R2000+), DXF groups 110 to 112, 79 and 146.
    pub ucs: Option<VportUcs>,
    /// The R2007+ lighting and grid block.
    pub lighting: Option<VportLighting>,
}

/// A VPORT's UCS block (§20.4.64, R2000+).
#[derive(Debug, Clone, PartialEq)]
pub struct VportUcs {
    /// UCS origin, DXF 110, 120, 130.
    pub origin: Point3D,
    /// UCS X axis, DXF 111, 121, 131.
    pub x_direction: Point3D,
    /// UCS Y axis, DXF 112, 122, 132.
    pub y_direction: Point3D,
    /// UCS elevation, DXF 146.
    pub elevation: f64,
    /// Orthographic type of the UCS, DXF 79.
    pub ortho_view_type: i16,
}

/// A VPORT's R2007+ lighting and grid fields (§20.4.64).
#[derive(Debug, Clone, PartialEq)]
pub struct VportLighting {
    /// Default lights on, DXF 292.
    pub use_default_lights: bool,
    /// Default lighting type, DXF 282.
    pub default_lighting_type: u8,
    /// Brightness, DXF 141.
    pub brightness: f64,
    /// Contrast, DXF 142.
    pub contrast: f64,
    /// The ambient colour's `BS` index (DXF 63 when the colour is indexed).
    pub ambient_color_index: u16,
    /// The ambient colour's `BL`: the top byte is the colour method (0xC2 a
    /// true colour, whose RGB is the low three bytes: DXF 421).
    pub ambient_color_rgb: u32,
    /// Grid flags, DXF 60.
    pub grid_flags: i16,
    /// Grid major, DXF 61.
    pub grid_major: i16,
}

// Legacy alias retained so callers keep compiling while they migrate to
// [`VportEntry`].
pub type VPort = VportEntry;

impl VportEntry {
    /// The aspect ratio, DXF group 41: [`view_width`](Self::view_width) over
    /// the view height (§20.4.64). `None` when the height is 0.
    pub fn aspect_ratio(&self) -> Option<f64> {
        (self.view_height != 0.0).then(|| self.view_width / self.view_height)
    }
}

/// DXF group 71 from §20.4.64's (and §20.4.60's) four view-mode bits
/// (first read first) and the `UCSFOLLOW` bit: bits 1, 2 and 4 as stored, 16 set when the fourth
/// bit is clear, 8 from `UCSFOLLOW`.
pub(crate) fn viewmode_from_bits(bits: u8, ucs_follow: bool) -> i16 {
    let mut mode = 0i16;
    if bits & 0b1000 != 0 {
        mode |= 1;
    }
    if bits & 0b0100 != 0 {
        mode |= 2;
    }
    if bits & 0b0010 != 0 {
        mode |= 4;
    }
    if bits & 0b0001 == 0 {
        mode |= 16;
    }
    if ucs_follow {
        mode |= 8;
    }
    mode
}

/// Decodes a `VportEntry` table entry that follows the common object header.
///
/// Reads the same field table as the R2007+ split-stream decoder
/// below, minus the R2007+ lighting / ambient-colour block and the two
/// trailing grid `BS` words, and with the entry name still inline.
///
/// # Measured
///
/// The `*Active` VPORT of `line_2004.dwg` has `obj_size = 1240` bits
/// with its common object data ending at bit 113. Only this field
/// list consumes exactly the remaining 1127 bits; the previous
/// abbreviated list (2×`BD` view centre, `BS` view mode, and no UCS
/// or grid tail) ran off the end of the record.
pub fn decode(c: &mut BitCursor<'_>, version: Version) -> Result<VportEntry> {
    let header = read_table_entry_header(c, version)?;
    let view_height = c.read_bd()?;
    let view_width = c.read_bd()?;
    let view_center = Point2D {
        x: c.read_rd()?,
        y: c.read_rd()?,
    };
    let view_target = read_bd3(c)?;
    let view_direction = read_bd3(c)?;
    let view_twist = c.read_bd()?;
    let lens_length = c.read_bd()?;
    let front_clip = c.read_bd()?;
    let back_clip = c.read_bd()?;
    let view_mode_bits = modern::read_4bits(c)?;
    // §20.4.64 gates `Render Mode RC 281` on R2000+; R13/R14 go
    // straight from the view mode to the lower-left corner.
    let render_mode = if version.is_r13_r14() {
        0
    } else {
        c.read_rc()?
    };
    let lower_left = Point2D {
        x: c.read_rd()?,
        y: c.read_rd()?,
    };
    let upper_right = Point2D {
        x: c.read_rd()?,
        y: c.read_rd()?,
    };
    let ucs_follow = c.read_b()?;
    let circle_zoom = c.read_bs()?;
    let fast_zoom = c.read_b()?;
    let ucs_icon = c.read_bb()?;
    let grid_on = c.read_b()?;
    let grid_spacing = Point2D {
        x: c.read_rd()?,
        y: c.read_rd()?,
    };
    let snap_on = c.read_b()?;
    let snap_style = c.read_b()?;
    let snap_isopair = c.read_bs()?;
    let snap_rotation = c.read_bd()?;
    let snap_base = Point2D {
        x: c.read_rd()?,
        y: c.read_rd()?,
    };
    let snap_spacing = Point2D {
        x: c.read_rd()?,
        y: c.read_rd()?,
    };
    // §20.4.64 gates the whole per-viewport UCS block on R2000+ as
    // well. Reading it on R14 walked the `*Active` record off the end
    // of its payload with one bit to spare.
    let (ucs_per_vport, ucs) = if version.is_r13_r14() {
        (false, None)
    } else {
        let _unknown = c.read_b()?;
        let ucs_per_vport = c.read_b()?;
        let ucs = VportUcs {
            origin: read_bd3(c)?,
            x_direction: read_bd3(c)?,
            y_direction: read_bd3(c)?,
            elevation: c.read_bd()?,
            ortho_view_type: c.read_bs()?,
        };
        (ucs_per_vport, Some(ucs))
    };
    Ok(VportEntry {
        header,
        view_height,
        view_width,
        view_center,
        view_target,
        view_direction,
        view_twist,
        lens_length,
        front_clip,
        back_clip,
        view_mode: viewmode_from_bits(view_mode_bits, ucs_follow),
        render_mode,
        lower_left,
        upper_right,
        ucs_at_origin: ucs_icon & 0x02 != 0,
        ucs_per_vport,
        snap_base,
        snap_spacing,
        grid_spacing,
        snap_rotation,
        circle_zoom,
        fast_zoom,
        ucs_icon,
        snap_on,
        grid_on,
        snap_style,
        snap_isopair,
        ucs,
        lighting: None,
    })
}

/// Decode an R2007+ VPORT whose name lives in the object's string
/// stream (ODA v5.4.1 §20.1 split layout, §20.4.64 VPORT field table).
///
/// Data stream after the common object prefix:
///
/// ```text
/// B     64-flag
/// B     xref dependent
/// BD    view height
/// BD    view width          (§20.4.64's "aspect ratio"; see the module docs)
/// 2RD   view center
/// BD3   view target
/// BD3   view direction
/// BD    view twist
/// BD    lens length
/// BD    front clip
/// BD    back clip
/// 4BITS view mode
/// RC    render mode
/// B     use default lights        (R2007+)
/// RC    default lighting type     (R2007+)
/// BD    brightness                (R2007+)
/// BD    contrast                  (R2007+)
/// CMC   ambient colour            (R2007+, full BS/BL/RC form)
/// 2RD   lower left
/// 2RD   upper right
/// B     UCSFOLLOW
/// BS    circle zoom percent
/// B     fast zoom
/// BB    UCSICON
/// B     grid on
/// 2RD   grid spacing
/// B     snap on
/// B     snap style
/// BS    snap isopair
/// BD    snap rotation
/// 2RD   snap base
/// 2RD   snap spacing
/// B     unknown
/// B     UCS per viewport
/// BD3   ucs origin
/// BD3   ucs x-direction
/// BD3   ucs y-direction
/// BD    ucs elevation
/// BS    ucs orthographic view type
/// BS    grid flags                (R2007+)
/// BS    grid major                (R2007+)
/// ```
///
/// # Reconstructed from bytes
///
/// Verified against the `*Active` VPORT of `sample_AC1032.dwg`
/// (R2018), `line_2013.dwg` (R2013) and `arc_2010.dwg` (R2010). The
/// three files agree bit-for-bit on the flag words: the 23 bits after
/// the screen rectangle read `B 0`, `BS 1000` (the VIEWRES circle-zoom
/// default), `B 1`, `BB 3` (UCSICON on + at origin), `B 1`; the six
/// bits between grid spacing and snap base read `B 0`, `B 0`,
/// `BS 0`, `BD 0.0`; the UCS block reads origin `(0,0,0)`,
/// x-direction `(1,0,0)`, y-direction `(0,1,0)`, elevation `0.0`; and
/// the trailing `BS` values read `0`, `3`, `5` — the last matching the
/// `GRIDMAJOR` default. The
/// second `BD` is documented as an aspect ratio but observes as the
/// view *width*: `line_2013.dwg` reports height 297.0 with that field
/// 603.8576 and centre x 301.9288 = 603.8576 / 2.
///
/// `ucs_at_origin` is taken from bit 1 of `UCSICON`; the UCS block is
/// consumed but not surfaced by [`VportEntry`].
pub(crate) fn decode_modern_split_stream(
    payload: &[u8],
    object_body_start: usize,
    version: Version,
) -> Result<VportEntry> {
    let mut split = modern::open_table_entry(payload, object_body_start, version)?;
    let (flag64, xref_index_plus_1, is_xref_dependent) = modern::read_entry_flags(&mut split.data)?;
    let c = &mut split.data;
    let view_height = c.read_bd()?;
    let view_width = c.read_bd()?;
    let view_center = Point2D {
        x: c.read_rd()?,
        y: c.read_rd()?,
    };
    let view_target = read_bd3(c)?;
    let view_direction = read_bd3(c)?;
    let view_twist = c.read_bd()?;
    let lens_length = c.read_bd()?;
    let front_clip = c.read_bd()?;
    let back_clip = c.read_bd()?;
    let view_mode_bits = modern::read_4bits(c)?;
    // §20.4.64 gates `Render Mode RC 281` on R2000+; R13/R14 go
    // straight from the view mode to the lower-left corner.
    let render_mode = if version.is_r13_r14() {
        0
    } else {
        c.read_rc()?
    };
    let use_default_lights = c.read_b()?;
    let default_lighting_type = c.read_rc()?;
    let brightness = c.read_bd()?;
    let contrast = c.read_bd()?;
    let (ambient_color_index, ambient_color_rgb, _ambient_color_flags) = modern::read_cmc_full(c)?;
    let lower_left = Point2D {
        x: c.read_rd()?,
        y: c.read_rd()?,
    };
    let upper_right = Point2D {
        x: c.read_rd()?,
        y: c.read_rd()?,
    };
    let ucs_follow = c.read_b()?;
    let circle_zoom = c.read_bs()?;
    let fast_zoom = c.read_b()?;
    let ucs_icon = c.read_bb()?;
    let grid_on = c.read_b()?;
    let grid_spacing = Point2D {
        x: c.read_rd()?,
        y: c.read_rd()?,
    };
    let snap_on = c.read_b()?;
    let snap_style = c.read_b()?;
    let snap_isopair = c.read_bs()?;
    let snap_rotation = c.read_bd()?;
    let snap_base = Point2D {
        x: c.read_rd()?,
        y: c.read_rd()?,
    };
    let snap_spacing = Point2D {
        x: c.read_rd()?,
        y: c.read_rd()?,
    };
    let _unknown = c.read_b()?;
    let ucs_per_vport = c.read_b()?;
    let ucs = VportUcs {
        origin: read_bd3(c)?,
        x_direction: read_bd3(c)?,
        y_direction: read_bd3(c)?,
        elevation: c.read_bd()?,
        ortho_view_type: c.read_bs()?,
    };
    let grid_flags = c.read_bs()?;
    let grid_major = c.read_bs()?;
    split.finish("VPORT")?;
    let name = split.strings.read_tv()?;
    Ok(VportEntry {
        header: TableEntryHeader {
            name,
            flag_64: flag64,
            xref_index_plus_1,
            is_xref_dependent,
        },
        view_height,
        view_width,
        view_center,
        view_target,
        view_direction,
        view_twist,
        lens_length,
        front_clip,
        back_clip,
        view_mode: viewmode_from_bits(view_mode_bits, ucs_follow),
        render_mode,
        lower_left,
        upper_right,
        ucs_at_origin: ucs_icon & 0x02 != 0,
        ucs_per_vport,
        snap_base,
        snap_spacing,
        grid_spacing,
        snap_rotation,
        circle_zoom,
        fast_zoom,
        ucs_icon,
        snap_on,
        grid_on,
        snap_style,
        snap_isopair,
        ucs: Some(ucs),
        lighting: Some(VportLighting {
            use_default_lights,
            default_lighting_type,
            brightness,
            contrast,
            ambient_color_index,
            ambient_color_rgb,
            grid_flags,
            grid_major,
        }),
    })
}
