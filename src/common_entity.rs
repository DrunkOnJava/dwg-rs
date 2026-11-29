//! Common entity data (spec §19.4.1) — the shared preamble every
//! drawable entity (LINE, CIRCLE, INSERT, TEXT, ...) writes before
//! its type-specific body.
//!
//! # Stream shape
//!
//! After the object header (handle + extended data + size bits), every
//! entity writes a fixed preamble roughly in this order (R2004+):
//!
//! ```text
//! BS  object_type          -- read by the walker
//! RL  object_size          -- bits, read by the walker
//! H   handle               -- read by the walker
//! //  extended entity data: loops while size > 0
//!       BS   size_bits
//!       H    appid_handle
//!       RC*  app_data
//! B   graphics_present     -- if true, a size field + that many bytes
//!                             follow: RL up to R2007, BLL from R2010
//! BB  entmode              -- entity mode (see [`EntityMode`])
//! BL  num_reactors
//! B   no_xdictionary_handle (R2004+)
//! B   has_ds_binary_data   (R2013+; no further bits — see below)
//! CMC color                -- BS index + optional BL rgb + B name_flag + TV name
//! BD  linetype_scale
//! BB  ltype_flags
//! BB  plotstyle_flag       (R2000+)
//! BB  material_flag        (R2007+)
//! RC  shadow_flags         (R2007+)
//! B   has_full_visualstyle (R2010+)
//! B   has_face_visualstyle (R2010+)
//! B   has_edge_visualstyle (R2010+)
//! BS  invisibility
//! RC  lineweight           (R2000+)
//! ```
//!
//! After the preamble comes the entity-specific payload, then
//! handle references (owner/reactors/xdictionary/layer/linetype/...)
//! collected at the end of the record.
//!
//! # Measured: the R2013+ `has AcDs binary data` flag is followed by
//! nothing
//!
//! §20.4.1 lists the bit and stops, and this crate carried three
//! different readings of it (#54): this module consumed 0 bits,
//! `objects::modern` 16 and `tables::modern` an `RC`. The entity path
//! was untested — no entity record whose field list closes had ever
//! set the bit.
//!
//! Exactly **three** entity records in the whole corpus set it, all in
//! `sample_AC1032.dwg` (R2018): 3DSOLID `0xD65`, REGION `0xD69` and
//! 3DSOLID `0xD6A`. All three are §20.4.41 ACIS records, and with #61
//! their field list closes:
//!
//! | record | preamble ends | data ends | field list | delta |
//! |---|---|---|---|---|
//! | 3DSOLID `0xD65` | bit 82 | bit 437 | §20.4.41 + data-store block | 0 |
//! | REGION `0xD69` | bit 82 | bit 373 | §20.4.41 + data-store block | 0 |
//! | 3DSOLID `0xD6A` | bit 82 | bit 437 | §20.4.41 + data-store block | 0 |
//!
//! The preamble ends at bit 82 on all three with **0** bits consumed
//! after the flag, and every field it decodes carries the value every
//! other entity in the file carries — `entmode 2`, `num_reactors 0`,
//! `no_xdictionary true`, colour `0x0100`, linetype scale `1.0`, all
//! flag fields `0`, `invisibility 0`, `lineweight 0x1D`. Consuming 16
//! bits there moves the colour read to bit 67, where it decodes to
//! none of those, and leaves the §20.4.41 list 16 bits short of the
//! boundary. See [`crate::entities::modeler`] for the field list and
//! its value corroboration, and `examples/probe_acis_census.rs` for
//! the two readings printed side by side.
//!
//! # Scope
//!
//! This module decodes only the fields a viewer/writer realistically
//! needs: mode, layer flag, color indexing, lineweight, visibility.
//! Fields that are either redundant (they appear in the header) or
//! rarely consulted (visualstyle handles, material handles) are
//! *skipped* by advancing the cursor rather than surfaced in the
//! struct — the cursor ends up aligned on the entity payload no
//! matter which branch was taken, which is the important part.
//!
//! All non-preamble payload parsing is delegated to per-entity
//! modules (LINE, CIRCLE, etc.).

use crate::bitcursor::{BitCursor, Handle};
use crate::error::Result;
use crate::version::Version;

/// Entity mode — which table/block owns the entity and how its handle
/// references are encoded. Read from a 2-bit BB at the start of the
/// preamble.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityMode {
    /// `00` — entity is "by layer" (owner is the model/paper-space
    /// block record; layer handle is explicit at end of record).
    ByLayer,
    /// `01` — entity follows the previous entity in the block
    /// (owner handle is implicit; saves ~6 bytes).
    ByPreviousEntity,
    /// `10` — entity is in a block (owner handle explicit at end).
    InBlock,
    /// `11` — reserved per spec; treat as [`EntityMode::ByLayer`]
    /// for practical purposes and surface via [`CommonEntityData::raw_mode`].
    Reserved,
}

impl EntityMode {
    fn from_bb(bb: u8) -> Self {
        match bb {
            0b00 => Self::ByLayer,
            0b01 => Self::ByPreviousEntity,
            0b10 => Self::InBlock,
            _ => Self::Reserved,
        }
    }
}

/// Decoded common entity preamble.
///
/// Captures the fields most callers need to correctly interpret the
/// subsequent entity-specific payload. Unused/skipped fields are
/// *consumed* from the cursor but not surfaced — the cursor position
/// on return is always at the first bit of the entity-specific body.
#[derive(Debug, Clone)]
pub struct CommonEntityData {
    /// Raw 2-bit entity-mode code.
    pub raw_mode: u8,
    /// Parsed entity mode.
    pub mode: EntityMode,
    /// Reactor count (number of back-reference handles at the tail).
    pub num_reactors: u32,
    /// Whether an xdictionary handle is absent.
    pub no_xdictionary: bool,
    /// R2013+ `has AcDs binary data` — the record has an associated
    /// binary data record in the data-storage section (§24). The flag
    /// consumes no further bits; see the module docs for the three
    /// records that measure that.
    ///
    /// Kept as `binary_chain` for API compatibility with the earlier
    /// experimental reader.
    pub binary_chain: bool,
    /// Legacy pre-R2004 linetype marker compatibility field. Modern R2004+
    /// entity streams do not carry a separate "is on layer" data bit here.
    pub is_on_layer: bool,
    /// Legacy pre-R2004 linetype marker compatibility field. Modern R2004+
    /// streams use `ltype_flags` after linetype scale instead.
    pub non_fixed_ltype: bool,
    /// Raw 2-bit plot-style flag.
    pub plotstyle_flag: u8,
    /// Raw 2-bit material flag (R2007+, else 0).
    pub material_flag: u8,
    /// R2007+ shadow flags byte (0 for earlier versions).
    pub shadow_flags: u8,
    /// 16-bit "invisibility" mask (spec §19.4.1 bit 0 = invisible).
    pub invisibility: i16,
    /// `Nolinks`: when clear (R13 to R2000), the handle stream holds the
    /// previous and next entity handles before the layer.
    pub nolinks: bool,
    /// The entity colour's `BS` as stored: the index in the low byte; from
    /// R2004 the high byte flags a true colour (0x80), a colour book handle
    /// (0x40) and a transparency (0x20).
    pub color_raw: u16,
    /// R2004+: the `BL` that follows when the colour flags announce a true
    /// colour (`0xC2RRGGBB`).
    pub color_rgb: Option<u32>,
    /// R2004+: the transparency `BL` that follows when the colour flags
    /// announce one (`0x02AA....`, `0x01000000` by block).
    pub color_alpha: Option<u32>,
    /// The linetype scale (`BD`, DXF 48).
    pub ltype_scale: f64,
    /// R2000+: the linetype flags: 0 by layer, 1 by block, 2 continuous,
    /// 3 a linetype handle follows in the handle stream.
    pub ltype_flags: u8,
    /// R2010+: the full, face and edge visual style flags.
    pub visual_style_flags: [bool; 3],
    /// R2000+ lineweight byte (encoded — not millimeters, see
    /// `DxfLineweight` in §19.4.82). For pre-R2000, 0.
    pub lineweight: u8,
    /// Did a graphics preview block precede the mode bits? If true,
    /// the preview bytes have already been skipped past by this
    /// decoder.
    pub had_graphics: bool,
    /// Did extended entity data (XDATA) precede the mode bits? If
    /// true, it has been skipped past (appid + payload).
    pub had_extended_data: bool,
    /// R13/R14 only: the `RL` "size of object in bits, not including
    /// end handles" that §20.4.1 places **after** the graphics block,
    /// where R2000-R2007 put it in the object prologue instead.
    ///
    /// It is the same quantity
    /// [`crate::object::RawObject::obj_size_bits`] carries on
    /// R2000-R2007 — the bit at which the entity's data fields end and
    /// its handle references begin — so an R13/R14 decoder gets the
    /// same self-check the later releases get, just from a different
    /// place in the record. `None` on every release that puts the field
    /// in the prologue or replaces it with the R2010+ leading `MC`.
    pub data_end_bits: Option<u32>,
}

/// Consume the extended entity data (EED) chain — a stream of
/// `<BS size, H appid, RC*size payload>` groups terminated by
/// `size == 0` (§19.4.1). Returns whether any group was present.
///
/// Defensive cap: real XDATA payloads per object rarely exceed a few
/// hundred bytes per iteration. The `size` field is a `BS`, so one
/// iteration can read up to 64 KB. Bounding total iterations at 256
/// gives a per-object worst case of ~16 MB of XDATA reads — an order
/// of magnitude past anything observed in real drawings but still
/// bounded against adversarial streams that would otherwise spin the
/// loop indefinitely.
fn skip_extended_data(c: &mut BitCursor<'_>) -> Result<bool> {
    let max_iterations = crate::limits::active_parse_limits().max_xdata_iterations;
    let mut had_extended = false;
    for _ in 0..max_iterations {
        let size = c.read_bs_u()?;
        if size == 0 {
            return Ok(had_extended);
        }
        had_extended = true;
        // Appid handle (may be absolute or offset).
        let _appid: Handle = c.read_handle()?;
        // App-data payload: `size` raw chars (bounded above via iteration cap).
        for _ in 0..size {
            let _ = c.read_rc()?;
        }
    }
    Err(crate::error::Error::SectionMap(format!(
        "common object XDATA loop exceeded {max_iterations} iterations; \
         malformed or adversarial payload"
    )))
}

/// Size in bytes of the graphics-preview block that follows a set
/// `graphics present` flag in the common entity preamble (§19.4.1).
///
/// # Measured
///
/// Up to R2007 the size is an `RL`. From R2010 it is a `BLL` (§2.4).
/// On `sample_AC1032.dwg` (R2018) reading it as an `RL` yields sizes in
/// the millions of bytes for records only a few hundred bytes long, and
/// the preamble runs off the end of the record — the 20 errors of #42.
/// Reading it as a `BLL` lands every one of those records on a preamble
/// whose remaining fields match the values every plain entity in the
/// same file carries (`entmode = 2`, `num_reactors = 0`,
/// `no_xdictionary = true`, colour `0x0100`, linetype scale `1.0`, all
/// flag fields `0`, `invisibility = 0`, `lineweight = 0x1D`):
///
/// | record            | `BLL` prefix bits | size (bytes) | preamble ends |
/// |-------------------|-------------------|--------------|---------------|
/// | IMAGE `0x662`     | `001` + `8C`      | 140          | bit 1213      |
/// | WIPEOUT `0x44D`   | `001` + `8C`      | 140          | bit 1213      |
/// | MULTILEADER `0x66E` | `010` + `50 03` | 848          | bit 6885      |
/// | MESH `0x343`      | `010` + `28 25`   | 9512         | bit 76197     |
///
/// The preview block is what makes these records custom-class-only in
/// practice: AutoCAD writes proxy graphics for entities whose class is
/// not built in, so the `graphics present` flag is set on exactly the
/// MULTILEADER / MESH / ACAD_TABLE / WIPEOUT / IMAGE records and clear
/// on LINE / TEXT / MTEXT. Nothing about the *class* changes the
/// preamble; the graphics block is simply never exercised without one.
///
/// `examples/probe_entity_preamble.rs` prints both readings side by side.
fn read_graphics_size(c: &mut BitCursor<'_>, version: Version) -> Result<u64> {
    if version.is_r2010_plus() {
        c.read_bll()
    } else {
        Ok(c.read_rl()? as u64)
    }
}

/// Read the **non-entity** object's common data (§19.4.2), advancing
/// past it, and return the reactor count.
///
/// Symbol-table entries, dictionaries and the other non-drawable
/// objects share this shorter prefix — no graphics block and no
/// entity mode, but the same EED chain, reactor count and
/// xdictionary-missing flag an entity carries:
///
/// ```text
/// //  extended entity data: loops while size > 0
/// RL  object data size in bits  (R13/R14 — §20.1)
/// BL  num_reactors
/// B   no_xdictionary_handle  (R2004+)
/// B   has_ds_binary_data     (R2013+)
/// ```
///
/// The cursor must be positioned immediately after the object handle.
///
/// # Measured
///
/// `examples/probe_r2004_object_prefix.rs` reads the four candidate
/// prefixes at that position for every LAYER / STYLE / LTYPE / APPID
/// record of `line_2004.dwg`. Only `EED + BL + B` yields readable
/// names — `0`, `Standard`, `Annotative`, `ACAD`, `AcadAnnotative`,
/// `ByBlock`, `ByLayer`, `Continuous`. Dropping the `BL` (a 5-bit
/// prefix becoming 3) shifts every name into an unreadable length
/// prefix of 65-73 characters.
pub fn read_common_object_data(c: &mut BitCursor<'_>, version: Version) -> Result<u32> {
    Ok(read_common_object_data_full(c, version)?.num_reactors)
}

/// What [`read_common_object_data_full`] recovers from §19.4.2 / §20.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CommonObjectData {
    /// `BL num_reactors`.
    pub num_reactors: u32,
    /// R2004+: `B` XDic Missing Flag, set when no extension dictionary handle
    /// is stored. Always `false` before R2004, which store the handle (it may
    /// be NULL).
    pub no_xdictionary: bool,
    /// R13/R14 only: the `RL` object-data-size-in-bits §20.1 places
    /// between the EED chain and the reactor count. It is the bit at
    /// which the record's data fields end, the same quantity
    /// R2000-R2007 record in the object prologue.
    pub data_end_bits: Option<u32>,
}

/// [`read_common_object_data`] plus the R13/R14 data-stream boundary.
///
/// Callers that want to check a pre-R2007 record's field list against
/// its own boundary need the `RL` this returns; on R2000-R2007 the same
/// value is already on
/// [`crate::object::RawObject::obj_size_bits`], so this field is `None`
/// there.
pub fn read_common_object_data_full(
    c: &mut BitCursor<'_>,
    version: Version,
) -> Result<CommonObjectData> {
    skip_extended_data(c)?;
    // §20.1 "R13-R14: RL Size of object data in bits" — the non-entity
    // counterpart of the field R2000-R2007 put in the object prologue.
    // Measured plausible (`0 < RL <= payload bits` and past the cursor) on
    // all 285 non-entity records of every R14 corpus file.
    let data_end_bits = if matches!(version, Version::R14) {
        Some(c.read_rl()?)
    } else {
        None
    };
    let num_reactors = c.read_bl()? as u32;
    let no_xdictionary = if version.is_r2004_plus() {
        c.read_b()?
    } else {
        false
    };
    if matches!(version, Version::R2013 | Version::R2018) {
        let _has_ds_binary_data = c.read_b()?;
    }
    Ok(CommonObjectData {
        num_reactors,
        no_xdictionary,
        data_end_bits,
    })
}

/// Read the common entity preamble from `c`, advancing past it.
///
/// The cursor must be positioned at the start of the extended-data
/// loop — i.e. immediately after the object header handle. On return,
/// it points at the entity-specific payload.
///
/// This is version-aware: fields added in R2004 / R2007 / R2010 are
/// read only for versions that include them.
pub fn read_common_entity_data(
    c: &mut BitCursor<'_>,
    version: Version,
) -> Result<CommonEntityData> {
    // -- Extended data loop --------------------------------------------------
    let had_extended = skip_extended_data(c)?;

    // -- Graphics preview ----------------------------------------------------
    // The size of the preview block is an `RL` up to R2007 and a `BLL`
    // (§2.4 — three-bit byte count, then that many little-endian bytes)
    // from R2010 on. See [`read_graphics_size`] for the measurement.
    let had_graphics = c.read_b()?;
    if had_graphics {
        let gfx_size = read_graphics_size(c, version)?;
        // Skip exactly gfx_size bytes.
        for _ in 0..gfx_size {
            let _ = c.read_rc()?;
        }
    }

    // -- R13/R14 object size ------------------------------------------------
    // §20.4.1 lists "Obj size RL — size of object in bits, not including
    // end handles" twice: once under "R2000+ Only" before the handle, and
    // once under "R13-R14 Only" here, after the graphics block. The walker
    // reads the first form; this is the second.
    //
    // Measured on all three R14 corpus files: reading it produces an
    // `Entmode` / `Numreactors` / colour / linetype-scale run whose values
    // match what every other release records for the same objects, and
    // skipping it leaves every field from `Entmode` on 32 bits out of
    // phase. `examples/probe_r13_r14_prefix.rs` prints both readings.
    let data_end_bits = if matches!(version, Version::R14) {
        Some(c.read_rl()?)
    } else {
        None
    };

    let mut common = read_entity_mode_onwards(c, version, had_extended, had_graphics)?;
    common.data_end_bits = data_end_bits;
    Ok(common)
}

/// Read the common entity preamble from the **entity-mode bits** on —
/// i.e. everything after the EED chain and the graphics-preview block.
///
/// This is the form an *embedded* entity takes. §20.4.4 says an R2018+
/// multi-line ATTRIB writes "all fields of an embedded MTEXT object …
/// starting from the Entmode (entity mode)", so the embedded record has
/// no length, no type code, no handle, no EED chain and no graphics
/// block — it starts here.
pub(crate) fn read_entity_mode_onwards(
    c: &mut BitCursor<'_>,
    version: Version,
    had_extended: bool,
    had_graphics: bool,
) -> Result<CommonEntityData> {
    // -- Entity mode ---------------------------------------------------------
    let raw_mode = c.read_bb()?;
    let mode = EntityMode::from_bb(raw_mode);

    // -- Reactors + object-dict markers -------------------------------------
    let num_reactors = c.read_bl()? as u32;
    let no_xdictionary = if version.is_r2004_plus() {
        c.read_b()?
    } else {
        true
    };
    // R2013+ `has AcDs binary data`. The flag is followed by no
    // further bits — measured on 3DSOLID 0xD65 / 0xD6A and REGION
    // 0xD69 of `sample_AC1032.dwg`, the only three entity records in
    // the corpus that set it; see the module docs.
    let binary_chain = if matches!(version, Version::R2013 | Version::R2018) {
        c.read_b()?
    } else {
        false
    };

    // R13/R14 carry a separate by-layer linetype marker before the modern
    // ltype_flags field existed. R2004+ does not; those releases encode this
    // in ltype_flags below, after linetype_scale.
    let (is_on_layer, non_fixed_ltype) = if matches!(version, Version::R14) {
        let is_by_layer_linetype = c.read_b()?;
        (true, !is_by_layer_linetype)
    } else {
        (true, false)
    };

    // R13-R2000 carry a "nolinks" bit before color. The current public struct
    // has no stable place for it, but it must still be consumed on legacy
    // streams so color starts at the right bit.
    let nolinks = if matches!(version, Version::R14 | Version::R2000) {
        c.read_b()?
    } else {
        true
    };

    // -- CMC entity color (§2.11) -------------------------------------------
    // R2004+ stores a raw BS whose high bits flag optional alpha/RGB/name
    // suffixes. Color handles live in the handle stream, so they are noted by
    // the flags but do not consume data-stream bits here.
    let color_raw = c.read_bs_u()?;
    let mut color_rgb = None;
    let mut color_alpha = None;
    if version.is_r2004_plus() {
        let color_flags = color_raw >> 8;
        // §2.11's order: the RGB word, then the transparency. The twin of a LINE
        // writes `420 8404418` and `440 16777216` where the stream reads
        // 0xC2802142 and 0x01000000 in this order; the other order assigns the
        // two to each other.
        if color_flags & 0x40 == 0 && color_flags & 0x80 != 0 {
            color_rgb = Some(c.read_bl()? as u32);
        }
        if color_flags & 0x20 != 0 {
            color_alpha = Some(c.read_bl()? as u32);
        }
        if color_flags & 0x41 == 0x41 {
            let _name = crate::tables::read_tv(c, version)?;
        }
        if color_flags & 0x42 == 0x42 {
            let _book_name = crate::tables::read_tv(c, version)?;
        }
    }

    // -- BD linetype_scale (default 1.0 → BB tag 01, 2 bits) ----------------
    let ltype_scale = c.read_bd()?;

    // -- BB ltype_flags + BB plotstyle_flags (R2000+) -----------------------
    // §20.4.1 lists both under "R2000+"; R13/R14 encode the same
    // information in the `Isbylayerlt` bit read above and have no
    // plot-style concept at all. Reading them there put every R14 entity
    // four bits past its invisibility field.
    let (ltype_flags, plotstyle_flag) =
        if version.is_r2004_plus() || matches!(version, Version::R2000) {
            (c.read_bb()?, c.read_bb()?)
        } else {
            (0, 0)
        };

    // -- Material + shadow (R2007+) -----------------------------------------
    // shadow_flags is an RC in modern DWG streams. Earlier local experiments
    // tried BB, but that masked a separate two-bit overread before CMC color
    // and left R2013/R2018 entity bodies misaligned.
    let (material_flag, shadow_flags) = if version.is_r2007_plus() {
        (c.read_bb()?, c.read_rc()?)
    } else {
        (0u8, 0u8)
    };

    // -- Visual-style flags (R2010+) ----------------------------------------
    let mut visual_style_flags = [false; 3];
    if version.is_r2010_plus() {
        visual_style_flags = [c.read_b()?, c.read_b()?, c.read_b()?];
    }

    // -- Invisibility + lineweight ------------------------------------------
    let invisibility = c.read_bs()?;
    let lineweight = if matches!(
        version,
        Version::R2000
            | Version::R2004
            | Version::R2007
            | Version::R2010
            | Version::R2013
            | Version::R2018
    ) {
        c.read_rc()?
    } else {
        0
    };

    Ok(CommonEntityData {
        raw_mode,
        mode,
        num_reactors,
        no_xdictionary,
        binary_chain,
        is_on_layer,
        non_fixed_ltype,
        plotstyle_flag,
        material_flag,
        shadow_flags,
        invisibility,
        nolinks,
        color_raw,
        color_rgb,
        color_alpha,
        ltype_scale,
        ltype_flags,
        visual_style_flags,
        lineweight,
        had_graphics,
        had_extended_data: had_extended,
        data_end_bits: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bitwriter::BitWriter;

    /// Synthesize a minimal entity preamble (R2018, no graphics, no
    /// XDATA, ByLayer mode, no reactors, default flags), read it back,
    /// and verify round-trip.
    #[test]
    fn roundtrip_minimal_r2018_preamble() {
        let mut w = BitWriter::new();
        // Extended data: length 0 terminates the loop.
        w.write_bs_u(0);
        // Graphics present: false.
        w.write_b(false);
        // Entity mode: ByLayer (0b00).
        w.write_bb(0b00);
        // num_reactors = 0.
        w.write_bl(0);
        // no_xdictionary = true; has_ds_data is R2013+.
        w.write_b(true);
        w.write_b(false);
        // CMC color — BS index, BYLAYER (tag 10 → 2 bits, value 0)
        w.write_bs(0);
        // BD linetype_scale — 1.0 (tag 01 → 2 bits)
        w.write_bd(1.0);
        // BB ltype_flags
        w.write_bb(0b00);
        // plotstyle_flag
        w.write_bb(0b00);
        // material_flag, shadow_flags (R2007+)
        w.write_bb(0b00);
        w.write_rc(0b00);
        // visualstyle full/face/edge (R2010+)
        w.write_b(false);
        w.write_b(false);
        w.write_b(false);
        // invisibility, lineweight
        w.write_bs(0);
        w.write_rc(0);

        let bytes = w.into_bytes();
        let mut c = BitCursor::new(&bytes);
        let ce = read_common_entity_data(&mut c, Version::R2018).unwrap();
        assert_eq!(ce.mode, EntityMode::ByLayer);
        assert!(!ce.had_graphics);
        assert!(!ce.had_extended_data);
        assert_eq!(ce.num_reactors, 0);
        assert!(ce.no_xdictionary);
        assert!(ce.is_on_layer);
        assert_eq!(ce.invisibility, 0);
        assert_eq!(ce.lineweight, 0);
    }

    #[test]
    fn roundtrip_with_graphics_and_xdata() {
        let mut w = BitWriter::new();
        // XDATA: one 2-byte payload + appid handle + terminator
        w.write_bs_u(2);
        w.write_handle(5, 0x42);
        w.write_rc(0xAA);
        w.write_rc(0xBB);
        w.write_bs_u(0); // terminator
        // Graphics: present, 3 bytes. R2010+ sizes the block with a BLL.
        w.write_b(true);
        w.write_bll(3).unwrap();
        w.write_rc(0x11);
        w.write_rc(0x22);
        w.write_rc(0x33);
        // Entity mode: InBlock (0b10).
        w.write_bb(0b10);
        w.write_bl(2); // 2 reactors
        w.write_b(false); // has xdict
        w.write_b(true); // has_ds_data
        // CMC color — BYLAYER
        w.write_bs(0);
        // BD linetype_scale — 1.0
        w.write_bd(1.0);
        // BB ltype_flags
        w.write_bb(0b00);
        w.write_bb(0b01);
        w.write_bb(0b10);
        w.write_rc(0b11);
        w.write_b(false);
        w.write_b(false);
        w.write_b(false);
        w.write_bs(1);
        w.write_rc(0x05);

        let bytes = w.into_bytes();
        let mut c = BitCursor::new(&bytes);
        let ce = read_common_entity_data(&mut c, Version::R2018).unwrap();
        assert!(ce.had_extended_data);
        assert!(ce.had_graphics);
        assert_eq!(ce.mode, EntityMode::InBlock);
        assert_eq!(ce.num_reactors, 2);
        assert!(!ce.no_xdictionary);
        assert!(ce.binary_chain);
        assert!(ce.is_on_layer);
        assert!(!ce.non_fixed_ltype);
        assert_eq!(ce.plotstyle_flag, 0b01);
        assert_eq!(ce.material_flag, 0b10);
        assert_eq!(ce.shadow_flags, 0b11);
        assert_eq!(ce.invisibility, 1);
        assert_eq!(ce.lineweight, 0x05);
    }

    /// The R2018 shape measured on `sample_AC1032.dwg`: a 140-byte
    /// graphics-preview block sized by a `BLL` (`001` + `0x8C`), then a
    /// preamble carrying the values every entity in that file shares.
    ///
    /// Written with the same size field read as an `RL` this record
    /// claims millions of bytes of preview and the reader runs off the
    /// end — the failure mode of #42.
    #[test]
    fn r2018_graphics_block_is_sized_by_a_bll() {
        let mut w = BitWriter::new();
        w.write_bs_u(0); // no XDATA
        w.write_b(true); // graphics present
        w.write_bll(140).unwrap();
        for i in 0..140u16 {
            w.write_rc(i as u8);
        }
        let after_graphics = w.position_bits();
        w.write_bb(0b10); // entmode = InBlock
        w.write_bl(0); // num_reactors
        w.write_b(true); // no xdictionary
        w.write_b(false); // no AcDs binary data
        w.write_bs_u(0x0100); // CMC colour, no suffixes
        w.write_bd(1.0); // linetype scale
        w.write_bb(0b00); // ltype flags
        w.write_bb(0b00); // plotstyle flag
        w.write_bb(0b00); // material flag
        w.write_rc(0); // shadow flags
        w.write_b(false);
        w.write_b(false);
        w.write_b(false);
        w.write_bs(0); // invisibility
        w.write_rc(0x1D); // lineweight (BYLAYER)
        let end = w.position_bits();

        // 1 BS tag + 1 flag bit + 3 count bits + 8 length bits + 140 bytes.
        assert_eq!(after_graphics, 2 + 1 + 3 + 8 + 140 * 8);

        let bytes = w.into_bytes();
        let mut c = BitCursor::new(&bytes);
        let ce = read_common_entity_data(&mut c, Version::R2018).unwrap();
        assert!(ce.had_graphics);
        assert!(!ce.had_extended_data);
        assert_eq!(ce.mode, EntityMode::InBlock);
        assert_eq!(ce.num_reactors, 0);
        assert!(ce.no_xdictionary);
        assert_eq!(ce.invisibility, 0);
        assert_eq!(ce.lineweight, 0x1D);
        assert_eq!(c.position_bits(), end);
    }

    /// Up to R2007 the same block is sized by an `RL`.
    #[test]
    fn r2004_graphics_block_is_sized_by_an_rl() {
        let mut w = BitWriter::new();
        w.write_bs_u(0);
        w.write_b(true);
        w.write_rl(4);
        for _ in 0..4 {
            w.write_rc(0xEE);
        }
        w.write_bb(0b00);
        w.write_bl(0);
        w.write_b(true);
        w.write_bs_u(0x0100);
        w.write_bd(1.0);
        w.write_bb(0b00);
        w.write_bb(0b00);
        w.write_bs(0);
        w.write_rc(0x1D);
        let end = w.position_bits();

        let bytes = w.into_bytes();
        let mut c = BitCursor::new(&bytes);
        let ce = read_common_entity_data(&mut c, Version::R2004).unwrap();
        assert!(ce.had_graphics);
        assert_eq!(ce.mode, EntityMode::ByLayer);
        assert_eq!(ce.lineweight, 0x1D);
        assert_eq!(c.position_bits(), end);
    }
}
