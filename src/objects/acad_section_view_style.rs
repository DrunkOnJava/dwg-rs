//! ACDBSECTIONVIEWSTYLE object — the style record behind a model
//! documentation *section view* (identifier, cutting-plane arrows,
//! view label, and the cut-surface hatch).
//!
//! # There is no spec prescription for this object
//!
//! The ODA *Open Design Specification for .dwg files* v5.4.1 has **no
//! §20.4 entry** for `ACDBSECTIONVIEWSTYLE`; its object-prescription
//! chapter runs from `20.4.1 Common Entity Data` to `20.4.104 XRECORD`
//! and stops. The field list below was derived from AutoCAD's own DWG
//! and DXF output (`CLEANROOM.md`, `ARCHITECTURE.md` §7d.4 and §7bw,
//! #409) against both the data-stream boundary and AutoCAD's DXF
//! exports of the same handles.
//!
//! # The wire shape — measured
//!
//! ```text
//! BS   unknown_head                  -- AcDbModelDocViewStyle DXF 70 (0)
//! TV   name                          -- AcDbModelDocViewStyle DXF 3
//! B    model_doc_flag                -- AcDbModelDocViewStyle DXF 290 (0)
//! TV   name_alias                    -- R2018 only; AcDbModelDocViewStyle DXF 300
//! BL   r2018_unknown                 -- R2018 only; AcDbModelDocViewStyle DXF 90 (0)
//! BS   section_version               -- AcDbSectionViewStyle DXF 70 (0)
//! BL   flags                         -- AcDbSectionViewStyle DXF 90 (78 Imperial, 102 Metric)
//! CMC  identifier_color              BD   identifier_height
//! CMC  arrow_symbol_color            BD   arrow_symbol_size
//! TV   identifier_exclude_characters BD   identifier_offset
//! BS   cutting_plane_line_weight     CMC  cutting_plane_line_color
//! BS   end_line_weight               CMC  end_line_color
//! BD   end_line_length               BD   end_line_overshoot
//! CMC  view_label_color              BD   view_label_text_height
//! BS   view_label_position           BD   view_label_offset
//! BS   view_label_attachment         TV   view_label_pattern
//! CMC  hatch_color                   CMC  hatch_background_color
//! TV   hatch_pattern_name
//! BD   hatch_scale                   -- 71=4 DXF 40 (1.0)
//! BL   hatch_transparency            -- 71=4 DXF 90 (0)
//! B    hatch_flag_a                  -- 71=4 first DXF 290 (0)
//! B    hatch_flag_b                  -- 71=4 second DXF 290 (0)
//! BL   identifier_tail_int_a         -- 71=1 first DXF 90 after identifier_offset (3 / 0)
//! BD   identifier_tail_size          -- 71=1 DXF 40 after identifier_offset (0.18 / 2.5)
//! BL   identifier_tail_int_b         -- 71=1 second DXF 90 after identifier_offset (1 / 0)
//! BD   end_line_middle_size          -- 71=2 middle DXF 40 between end-line sizes (0.0 / 2.5)
//! BL   hatch_angle_count             -- 71=4 DXF 90 (6)
//! hatch_angle_count x BD hatch_angles -- 71=4 DXF 40s (radians)
//! ```
//!
//! `H` fields (text styles, arrow blocks, linetypes) live in the handle
//! stream and cost no data-stream bits, so they do not appear; this is
//! the data stream only.
//!
//! # Why this is not a guess
//!
//! Every record's data fields have to end exactly on the first bit of
//! its string stream (R2007+) or on its `RL` object-data-size (R14 to
//! R2004) — the boundary `objects::modern::ObjectStream::finish`
//! enforces — and from R2007 the string stream must be exhausted. The
//! list above closes **all 68** `ACDBSECTIONVIEWSTYLE` records of the
//! pinned public corpus across every release from R14 to R2018 with
//! delta 0 and zero unread strings:
//!
//! | Release | DWG records | Budget (Imperial24 / Metric50) | Delta | Paired with DXF | Values compared | Differ |
//! |---|---:|---|---:|---:|---:|---:|
//! | R14 | 13 | 2303 / 2047 | 0 | 0 | 0 | 0 |
//! | R2000 | 10 | 2303 / 2047 | 0 | 9 | 306 | 0 |
//! | R2004 | 13 | 2581 / 2325 | 0 | 9 | 369 | 0 |
//! | R2007 | 9 | 1261 / 1301 | 0 | 9 | 369 | 0 |
//! | R2010 | 9 | 1261 / 1301 | 0 | 9 | 369 | 0 |
//! | R2013 | 9 | 1261 / 1301 | 0 | 9 | 369 | 0 |
//! | R2018 | 5 | 1263 / 1303 | 0 | 3 | 129 | 0 |
//!
//! All 48 paired records (R2000 to R2018) match AutoCAD's DXF exports
//! on all 1,911 non-handle, non-block-marker groups (`examples/probe_section_view_style.rs`):
//!
//! - `flags` decodes `78` (`0x4E`) on `Imperial24` and `102` (`0x66`)
//!   on `Metric50`, matching `AcDbSectionViewStyle` group 90;
//! - `hatch_scale` decodes `1.0`, `hatch_transparency` decodes `0`,
//!   `hatch_flag_a` and `hatch_flag_b` decode `false`, and
//!   `hatch_angle_count` decodes `6` on every record;
//! - the four fields between `hatch_flag_b` and `hatch_angle_count`
//!   account for the +48-bit tail difference between `Imperial24` (436
//!   tail bits) and `Metric50` (484 tail bits) and equal the export's
//!   `71 = 1` groups (`3, 0.18, 1` vs `0, 2.5, 0`) and `71 = 2` middle
//!   size (`0.0` vs `2.5`) to the last digit;
//! - the six trailing `BD`s decode `0.0`, `1.5707963267948966`,
//!   `0.2617993877991494`, `1.3089969389957472`, `-0.2617993877991494`
//!   and `1.8325957145940461` — 0°, 90°, 15°, 75°, −15° and 105° in
//!   radians, matching all six `40` groups of the export's `71 = 4`
//!   hatch block;
//! - `identifier_exclude_characters` decodes `I, O, Q, S, X, Z`,
//!   `hatch_pattern_name` decodes `ANSI31`, lineweights decode `25`
//!   and `50`, and `hatch_background_color` decodes `0xC8000000`
//!   ("no colour", DXF colour 257) on R2004+ and index `257` before
//!   R2004.
//!
//! # Naming and unverified widths
//!
//! The field **types, widths and order** are measured against the
//! corpus's DWG and DXF twins. The **names** follow the vocabulary of
//! AutoCAD's Section View Style dialog (published product
//! documentation — see `CLEANROOM.md`) where corroborated by values,
//! and positional labels (`unknown_*`, `*_flag*`, `*_tail_*`,
//! `*_middle_size`) where the corpus values alone do not pin a
//! semantic name. Every corpus value in a DXF group 90 slot is under
//! 256, where `BL` and `BS` are bit-identical; `BL` follows DXF group
//! 90's 32-bit integer type, and the 32-bit form is unexercised on the
//! corpus.

use crate::error::{Error, Result};
use crate::objects::color::{self, ObjectColor};
use crate::objects::modern;
use crate::version::Version;

/// A decoded ACDBSECTIONVIEWSTYLE record.
#[derive(Debug, Clone, PartialEq)]
pub struct AcadSectionViewStyle {
    /// Leading `BS` (`AcDbModelDocViewStyle` DXF group 70); `0` in
    /// every corpus record. Positional name.
    pub unknown_head: i16,
    /// Style name (`AcDbModelDocViewStyle` DXF group 3).
    pub name: String,
    /// `B` flag (`AcDbModelDocViewStyle` DXF group 290); `false` in
    /// every corpus record. Positional name.
    pub model_doc_flag: bool,
    /// Second name `TV` (`AcDbModelDocViewStyle` DXF group 300), R2018
    /// only; repeats [`name`](Self::name) in every R2018 corpus record
    /// and is empty before R2018.
    pub name_alias: String,
    /// R2018-only `BL` (`AcDbModelDocViewStyle` DXF group 90); `0` in
    /// every corpus record. Positional name.
    pub r2018_unknown: i32,
    /// `BS` (`AcDbSectionViewStyle` DXF group 70); `0` in every corpus
    /// record. Positional name.
    pub section_version: i16,
    /// Style flag word (`AcDbSectionViewStyle` DXF group 90); `78` on
    /// `Imperial24` and `102` on `Metric50`.
    pub flags: i32,
    /// Identifier text colour.
    pub identifier_color: ObjectColor,
    /// Identifier text height.
    pub identifier_height: f64,
    /// Cutting-plane arrow colour.
    pub arrow_symbol_color: ObjectColor,
    /// Cutting-plane arrow size.
    pub arrow_symbol_size: f64,
    /// Identifier letters excluded from automatic naming.
    pub identifier_exclude_characters: String,
    /// Identifier offset.
    pub identifier_offset: f64,
    /// Cutting-plane lineweight, hundredths of a millimetre.
    pub cutting_plane_line_weight: i16,
    /// Cutting-plane colour.
    pub cutting_plane_line_color: ObjectColor,
    /// End-line lineweight, hundredths of a millimetre.
    pub end_line_weight: i16,
    /// End-line colour.
    pub end_line_color: ObjectColor,
    /// End-line length.
    pub end_line_length: f64,
    /// End-line overshoot (positional name).
    pub end_line_overshoot: f64,
    /// View-label colour.
    pub view_label_color: ObjectColor,
    /// View-label text height.
    pub view_label_text_height: f64,
    /// View-label position selector (positional name).
    pub view_label_position: i16,
    /// View-label offset.
    pub view_label_offset: f64,
    /// View-label attachment selector (positional name).
    pub view_label_attachment: i16,
    /// View-label field expression.
    pub view_label_pattern: String,
    /// Cut-surface hatch colour.
    pub hatch_color: ObjectColor,
    /// Cut-surface hatch background colour; `0xC8______` — the "no
    /// colour" method (DXF colour 257) — in every R2004+ corpus record.
    pub hatch_background_color: ObjectColor,
    /// Cut-surface hatch pattern name; `ANSI31` in every corpus record.
    pub hatch_pattern_name: String,
    /// Cut-surface hatch scale (`71 = 4` DXF group 40); `1.0` in every
    /// corpus record.
    pub hatch_scale: f64,
    /// Cut-surface hatch transparency (`71 = 4` DXF group 90); `0` in
    /// every corpus record.
    pub hatch_transparency: i32,
    /// First hatch flag (`71 = 4` first DXF group 290); `false` in
    /// every corpus record. Positional name.
    pub hatch_flag_a: bool,
    /// Second hatch flag (`71 = 4` second DXF group 290); `false` in
    /// every corpus record. Positional name.
    pub hatch_flag_b: bool,
    /// First integer after [`identifier_offset`](Self::identifier_offset)
    /// in the export's `71 = 1` block (DXF group 90); `3` on
    /// `Imperial24` and `0` on `Metric50`. Positional name.
    pub identifier_tail_int_a: i32,
    /// Size after [`identifier_offset`](Self::identifier_offset) in the
    /// export's `71 = 1` block (DXF group 40); `0.18` on `Imperial24`
    /// and `2.5` on `Metric50`. Positional name.
    pub identifier_tail_size: f64,
    /// Second integer after
    /// [`identifier_offset`](Self::identifier_offset) in the export's
    /// `71 = 1` block (DXF group 90); `1` on `Imperial24` and `0` on
    /// `Metric50`. Positional name.
    pub identifier_tail_int_b: i32,
    /// Middle size between [`end_line_length`](Self::end_line_length)
    /// and [`end_line_overshoot`](Self::end_line_overshoot) in the
    /// export's `71 = 2` block (DXF group 40); `0.0` on `Imperial24`
    /// and `2.5` on `Metric50`. Positional name.
    pub end_line_middle_size: f64,
    /// Number of cutting-plane angles stored in
    /// [`hatch_angles`](Self::hatch_angles) (`71 = 4` DXF group 90);
    /// `6` in every corpus record.
    pub hatch_angle_count: i32,
    /// Cutting-plane hatch angles in radians (`71 = 4` DXF groups 40).
    pub hatch_angles: Vec<f64>,
}

/// Decode an ACDBSECTIONVIEWSTYLE straight from its raw object payload,
/// taking its `TV` fields from the R2007+ string stream and checking
/// that the data fields end exactly on the data-stream boundary and
/// exhaust the string stream.
pub fn decode_object(
    payload: &[u8],
    body_start: usize,
    inline_data_end: Option<usize>,
    version: Version,
) -> Result<AcadSectionViewStyle> {
    const WHAT: &str = "ACDBSECTIONVIEWSTYLE";
    let mut s = modern::open(payload, body_start, inline_data_end, version)?;
    let r2018 = matches!(version, Version::R2018);
    let unknown_head = s.data.read_bs()?;
    let name = modern::read_tv(&mut s.data, &mut s.strings, version)?;
    let model_doc_flag = s.data.read_b()?;
    let (name_alias, r2018_unknown) = if r2018 {
        (
            modern::read_tv(&mut s.data, &mut s.strings, version)?,
            s.data.read_bl()?,
        )
    } else {
        (String::new(), 0)
    };
    let section_version = s.data.read_bs()?;
    let flags = s.data.read_bl()?;
    let identifier_color = color::read(&mut s.data, &mut s.strings, version)?;
    let identifier_height = s.data.read_bd()?;
    let arrow_symbol_color = color::read(&mut s.data, &mut s.strings, version)?;
    let arrow_symbol_size = s.data.read_bd()?;
    let identifier_exclude_characters = modern::read_tv(&mut s.data, &mut s.strings, version)?;
    let identifier_offset = s.data.read_bd()?;
    let cutting_plane_line_weight = s.data.read_bs()?;
    let cutting_plane_line_color = color::read(&mut s.data, &mut s.strings, version)?;
    let end_line_weight = s.data.read_bs()?;
    let end_line_color = color::read(&mut s.data, &mut s.strings, version)?;
    let end_line_length = s.data.read_bd()?;
    let end_line_overshoot = s.data.read_bd()?;
    let view_label_color = color::read(&mut s.data, &mut s.strings, version)?;
    let view_label_text_height = s.data.read_bd()?;
    let view_label_position = s.data.read_bs()?;
    let view_label_offset = s.data.read_bd()?;
    let view_label_attachment = s.data.read_bs()?;
    let view_label_pattern = modern::read_tv(&mut s.data, &mut s.strings, version)?;
    let hatch_color = color::read(&mut s.data, &mut s.strings, version)?;
    let hatch_background_color = color::read(&mut s.data, &mut s.strings, version)?;
    let hatch_pattern_name = modern::read_tv(&mut s.data, &mut s.strings, version)?;
    let hatch_scale = s.data.read_bd()?;
    let hatch_transparency = s.data.read_bl()?;
    let hatch_flag_a = s.data.read_b()?;
    let hatch_flag_b = s.data.read_b()?;
    let identifier_tail_int_a = s.data.read_bl()?;
    let identifier_tail_size = s.data.read_bd()?;
    let identifier_tail_int_b = s.data.read_bl()?;
    let end_line_middle_size = s.data.read_bd()?;
    let hatch_angle_count = s.data.read_bl()?;
    let angle_count = usize::try_from(hatch_angle_count).map_err(|_| {
        Error::SectionMap(format!(
            "{WHAT} claims negative hatch_angle_count {hatch_angle_count}"
        ))
    })?;
    // Each `BD` consumes at least two bits (`01` for 1.0, `10` for 0.0), so
    // any larger count cannot fit in the remaining payload.
    if angle_count > s.data.remaining_bits() / 2 {
        return Err(Error::SectionMap(format!(
            "{WHAT} hatch_angle_count {angle_count} exceeds the {} bits the record holds",
            s.data.remaining_bits()
        )));
    }
    let mut hatch_angles = Vec::with_capacity(angle_count);
    for _ in 0..angle_count {
        hatch_angles.push(s.data.read_bd()?);
    }
    s.finish(WHAT)?;
    if s.strings.as_ref().is_some_and(|st| !st.is_exhausted()) {
        return Err(Error::SectionMap(format!(
            "{WHAT} string stream holds entries its field list never read"
        )));
    }
    Ok(AcadSectionViewStyle {
        unknown_head,
        name,
        model_doc_flag,
        name_alias,
        r2018_unknown,
        section_version,
        flags,
        identifier_color,
        identifier_height,
        arrow_symbol_color,
        arrow_symbol_size,
        identifier_exclude_characters,
        identifier_offset,
        cutting_plane_line_weight,
        cutting_plane_line_color,
        end_line_weight,
        end_line_color,
        end_line_length,
        end_line_overshoot,
        view_label_color,
        view_label_text_height,
        view_label_position,
        view_label_offset,
        view_label_attachment,
        view_label_pattern,
        hatch_color,
        hatch_background_color,
        hatch_pattern_name,
        hatch_scale,
        hatch_transparency,
        hatch_flag_a,
        hatch_flag_b,
        identifier_tail_int_a,
        identifier_tail_size,
        identifier_tail_int_b,
        end_line_middle_size,
        hatch_angle_count,
        hatch_angles,
    })
}
