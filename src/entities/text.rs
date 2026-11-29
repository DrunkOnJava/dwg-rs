//! TEXT entity (§20.4.3, type 1) — single-line annotation.
//!
//! # Stream shape (§20.4.3)
//!
//! ```text
//! R13-R14:
//!   BD   elevation
//!   2RD  insertion point                    10
//!   2RD  alignment point                    11
//!   3BD  extrusion                         210
//!   BD   thickness                          39
//!   BD   oblique angle                      51
//!   BD   rotation angle                     50
//!   BD   height                             40
//!   BD   width factor                       41
//!   TV   text                                1
//!   BS   generation, horizontal, vertical alignment   71, 72, 73
//! R2000+:
//!   RC   data flags; a SET bit means the field is NOT present
//!   RD   elevation          if !(flags & 0x01)
//!   2RD  insertion point                    10
//!   2DD  alignment point    if !(flags & 0x02), defaults the insertion point  11
//!   BE   extrusion                         210
//!   BT   thickness                          39
//!   RD   oblique angle      if !(flags & 0x04)   51
//!   RD   rotation angle     if !(flags & 0x08)   50
//!   RD   height                             40
//!   RD   width factor       if !(flags & 0x10)   41
//!   TV   text                                1
//!   BS   generation         if !(flags & 0x20)   71
//!   BS   horizontal align   if !(flags & 0x40)   72
//!   BS   vertical align     if !(flags & 0x80)   73
//! ```
//!
//! The STYLE handle follows in the handle stream. On R2007+ the `TV`
//! lives in the string stream and costs no data-stream bits.
//!
//! # Measured (2026-10-26, #226 / #62)
//!
//! The previous R2000+ reader inverted the data flags (it read a field
//! when its bit was *set*) and read the height and the three optional
//! angles and factors as `BD`; R13/R14 records went through the same
//! R2000+ reader. The R2007+ reader had the flags right and the height
//! as an `RD`, but still read oblique, rotation and width factor as
//! `BD` where §20.4.3 prints `RD` (#62). Every TEXT record of the old
//! corpus elides those three fields, so nothing showed it.
//!
//! The public corpus does exercise them, and §20.4.3 as printed closes
//! every TEXT record in it, from R14 to R2018. ARCHITECTURE.md §7v has
//! the table; `examples/probe_text.rs` compares the values with
//! AutoCAD's DXF exports.

use crate::bitcursor::BitCursor;
use crate::entities::{Point2D, Vec3D, read_bd3, read_be, read_bt, read_rd2};
use crate::error::{Error, Result};
use crate::string_stream;
use crate::tables::modern;
use crate::version::Version;

#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    pub elevation: f64,
    pub insertion_point: Point2D,
    pub alignment_point: Option<Point2D>,
    pub extrusion: Vec3D,
    pub thickness: f64,
    pub oblique_angle: f64,
    pub rotation_angle: f64,
    pub height: f64,
    pub width_factor: f64,
    pub text: String,
    pub generation: i16,
    pub h_align: i16,
    pub v_align: i16,
}

/// Decodes the §20.4.3 TEXT payload that follows the common entity
/// data, with the `TV` inline (R13 to R2004).
pub fn decode(c: &mut BitCursor<'_>, version: Version) -> Result<Text> {
    if version.is_r13_r14() {
        return read_r13_r14_fields(c, version);
    }
    read_r2000_fields(c, |c| read_tv(c, version))
}

/// The R13-R14 branch of §20.4.3: every field present, all `BD` apart
/// from the two `2RD` points.
fn read_r13_r14_fields(c: &mut BitCursor<'_>, version: Version) -> Result<Text> {
    let elevation = c.read_bd()?;
    let insertion_point = read_rd2(c)?;
    let alignment_point = Some(read_rd2(c)?);
    let extrusion = read_bd3(c)?;
    let thickness = c.read_bd()?;
    let oblique_angle = c.read_bd()?;
    let rotation_angle = c.read_bd()?;
    let height = c.read_bd()?;
    let width_factor = c.read_bd()?;
    let text = read_tv(c, version)?;
    let generation = c.read_bs()?;
    let h_align = c.read_bs()?;
    let v_align = c.read_bs()?;
    Ok(Text {
        elevation,
        insertion_point,
        alignment_point,
        extrusion,
        thickness,
        oblique_angle,
        rotation_angle,
        height,
        width_factor,
        text,
        generation,
        h_align,
        v_align,
    })
}

/// The R2000+ branch of §20.4.3. `read_text` reads the `TV` at its
/// place in the field order: inline before R2007, nothing (the caller
/// takes it from the string stream) from R2007.
fn read_r2000_fields(
    c: &mut BitCursor<'_>,
    read_text: impl FnOnce(&mut BitCursor<'_>) -> Result<String>,
) -> Result<Text> {
    let flag = c.read_rc()?;
    let elevation = if flag & 0x01 == 0 { c.read_rd()? } else { 0.0 };
    let insertion_point = read_rd2(c)?;
    let alignment_point = if flag & 0x02 == 0 {
        Some(Point2D {
            x: c.read_dd(insertion_point.x)?,
            y: c.read_dd(insertion_point.y)?,
        })
    } else {
        None
    };
    let extrusion = read_be(c)?;
    let thickness = read_bt(c)?;
    let oblique_angle = if flag & 0x04 == 0 { c.read_rd()? } else { 0.0 };
    let rotation_angle = if flag & 0x08 == 0 { c.read_rd()? } else { 0.0 };
    let height = c.read_rd()?;
    let width_factor = if flag & 0x10 == 0 { c.read_rd()? } else { 1.0 };
    let text = read_text(c)?;
    let generation = if flag & 0x20 == 0 { c.read_bs()? } else { 0 };
    let h_align = if flag & 0x40 == 0 { c.read_bs()? } else { 0 };
    let v_align = if flag & 0x80 == 0 { c.read_bs()? } else { 0 };
    Ok(Text {
        elevation,
        insertion_point,
        alignment_point,
        extrusion,
        thickness,
        oblique_angle,
        rotation_angle,
        height,
        width_factor,
        text,
        generation,
        h_align,
        v_align,
    })
}

/// Decode an R2007+ TEXT whose string lives in the object's string
/// stream (ODA v5.4.1 §19.1 split layout, §20.4.3 TEXT field table).
///
/// `object_body_start` is the bit just past the object header; this
/// consumes the common entity preamble itself. Every field is read
/// from the data stream except `text`, which comes from the string
/// stream, and the decode is rejected unless the data fields land
/// exactly on the string-stream start bit.
///
/// # Measured: `height` is an `RD`, not a `BD`
///
/// The TEXT records of `sample_AC1032.dwg` all carry `DataFlags = 0xFF`
/// — every optional field elided — leaving only the flag byte, the
/// `2RD` insertion point, `BE`, `BT` and the height. In object #236
/// that leaves bits 218..284 of the payload, and the height reads as a
/// clean `1.0` only when taken as a raw 64-bit `RD` starting at bit
/// 220, i.e. with `BE` and `BT` occupying one bit each and no `BD`
/// type code in front of the height, as §20.4.3 prints it. The
/// R2000-R2004 [`decode`] now reads the same field list.
pub fn decode_modern_split_stream(
    payload: &[u8],
    object_body_start: usize,
    version: Version,
) -> Result<Text> {
    let (mut strings, string_start) = modern::open_entity(payload, version)?;
    let mut c = BitCursor::new(payload);
    string_stream::seek(&mut c, object_body_start)?;
    crate::common_entity::read_common_entity_data(&mut c, version)?;

    let mut text = read_modern_fields(&mut c)?;
    let at = c.position_bits();
    if at != string_start {
        return Err(modern::misaligned("TEXT", at, string_start));
    }
    text.text = strings.read_tv()?;
    Ok(text)
}

/// Read the R2007+ TEXT field body from the data stream, leaving
/// [`Text::text`] empty for the caller to fill from the string stream.
///
/// Shared with ATTRIB (§20.4.4) and ATTDEF (§20.4.5), whose records
/// begin with exactly this field list.
pub fn read_modern_fields(c: &mut BitCursor<'_>) -> Result<Text> {
    read_r2000_fields(c, |_| Ok(String::new()))
}

/// Read a variable-text (TV) field. R2007+ uses UTF-16LE with length
/// counted in codepoint shorts (excluding NUL). Prior versions use
/// 8-bit MBCS-or-ASCII.
fn read_tv(c: &mut BitCursor<'_>, version: Version) -> Result<String> {
    let len = c.read_bs_u()? as usize;
    if len == 0 {
        return Ok(String::new());
    }
    if version.is_r2007_plus() {
        // UTF-16LE, `len` 16-bit units.
        let mut units = Vec::with_capacity(len);
        for _ in 0..len {
            let lo = c.read_rc()? as u16;
            let hi = c.read_rc()? as u16;
            units.push((hi << 8) | lo);
        }
        // Strip trailing NUL if present.
        if units.last() == Some(&0) {
            units.pop();
        }
        String::from_utf16(&units)
            .map_err(|_| Error::SectionMap("TEXT string is not valid UTF-16".into()))
    } else {
        let mut bytes = Vec::with_capacity(len);
        for _ in 0..len {
            bytes.push(c.read_rc()?);
        }
        if bytes.last() == Some(&0) {
            bytes.pop();
        }
        Ok(crate::code_page::decode_active(&bytes))
    }
}
