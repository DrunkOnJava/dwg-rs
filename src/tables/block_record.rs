//! BLOCK_HEADER (aka BLOCK_RECORD) table entry (ODA spec v5.4.1
//! §20.4.52) — the record for a block definition. Holds the block's
//! name, base point, and the handles of its first/last entities.
//!
//! # Stream shape
//!
//! ```text
//! entry header (name + xref bits)
//! B      is_anonymous
//! B      has_attribs
//! B      is_xref           -- block references external file
//! B      xref_overlay      -- for xref blocks, overlay vs attach
//! B      is_loaded_xref    -- xref has resolved
//! (R2004+)
//!   BL   num_owned_objects
//! BD3    base_point
//! TV     xref_path         -- filesystem path for xref blocks
//! (R2004+)
//!   RC*  insert_count_bytes  -- until 0x00 terminator; lets older
//!                               readers skip the count
//!   TV   description
//!   BL   preview_bytes + that many RC
//! (R2007+)
//!   BS   insert_units
//!   B    explodable
//!   RC   block_scaling
//! ```
//!
//! # The stored name is a stem for auto-generated blocks (#70)
//!
//! On R2007+ the entry name lives in the record's string stream
//! (§19.1) as the first of three `TV` slots — name, xref path,
//! description. That slot is **not** always the block's full name.
//! For blocks AutoCAD names itself — the anonymous `*D<n>` / `*T<n>` /
//! `*U<n>` families and the second and later `*Paper_Space<n>` layout
//! blocks — the BLOCK_HEADER stores only the stem and the generated
//! numeric suffix appears solely on the `BLOCK` sentinel entity that
//! opens the definition.
//!
//! ## Measured, then ground-truthed
//!
//! `examples/probe_block_names.rs` reads both records' string streams
//! positionally. On `arc_2013.dwg` the two BLOCK_HEADERs at handles
//! 0x6C and 0x74 are byte-identical apart from their own handle and
//! their handle streams; both store the 12-unit string `*Paper_Space`
//! in a string stream whose §19.1 trailer declares exactly 206 bits
//! (10-bit `BS` length + 192 bits of UTF-16 + two empty `TV` slots at
//! 2 bits each). There is no room for, and no other copy of, a
//! suffix: a 13-unit `*Paper_Space0` would need 222. Their `BLOCK`
//! sentinels at 0x6D and 0x75 read `*Paper_Space` and
//! `*Paper_Space0`.
//!
//! AutoCAD's own DXF twin of that file — `arc_2013.dxf` in the public
//! `nextgis/dwg_samples` repository, the same drawing exported by the
//! producer — names the two BLOCK_RECORDs `*Paper_Space` (handle
//! `6C`) and `*Paper_Space0` (handle `74`). The `BLOCK` sentinel is
//! therefore the authority and the BLOCK_HEADER slot is the stem.
//! The same split holds on all 27 block definitions of
//! `sample_AC1032.dwg`, where the header stem is a prefix of the
//! sentinel name in 27/27 cases and the remainder is decimal digits
//! every time.
//!
//! ## Not an artefact of the string stream
//!
//! The split predates the R2007 split-stream layout. `arc_R14.dwg`,
//! `arc_2000.dwg` and `arc_2004.dwg` store their names *inline* and
//! show exactly the same disagreement: BLOCK_HEADER `0x74` reads
//! `*Paper_Space` where its `BLOCK` sentinel `0x75` reads
//! `*Paper_Space0`. Whatever the R2007+ string stream does or does not
//! do, the BLOCK_HEADER field simply does not carry the generated
//! suffix.
//!
//! A decoder cannot recover the suffix from the BLOCK_HEADER alone, so
//! [`block_sentinel_handle_of`] surfaces the handle the record's own
//! handle stream gives the `BLOCK` entity and
//! [`crate::graph::resolve_block_names`] performs the join. R13/R14
//! records carry neither the §19.1 trailer nor the `RL` object-data
//! size, so the join declines to resolve them and their stored name
//! stands.

use crate::bitcursor::BitCursor;
use crate::entities::{Point3D, read_bd3};
use crate::error::{Error, Result};
use crate::string_stream;
use crate::tables::{TableEntryHeader, modern, read_table_entry_header, read_tv};
use crate::version::Version;

#[derive(Debug, Clone, PartialEq)]
pub struct BlockRecord {
    /// The record's own stored name. For auto-generated blocks this is
    /// only the stem — see the module docs and
    /// [`Self::block_sentinel_handle`].
    pub header: TableEntryHeader,
    pub is_anonymous: bool,
    pub has_attribs: bool,
    pub is_xref: bool,
    pub xref_overlay: bool,
    pub is_loaded_xref: bool,
    pub num_owned_objects: Option<u32>,
    pub base_point: Point3D,
    pub xref_path: String,
    /// Block description (`TV`, R2004+); empty when the block has none.
    pub description: String,
    /// Handle of the `BLOCK` sentinel entity that opens this
    /// definition, read from the record's own handle stream
    /// (§20.4.52).
    ///
    /// The sentinel carries the block's full name; this record's
    /// [`header`](Self::header) name may be only its stem.
    ///
    /// `None` on the inline (pre-R2007) path, which decodes from a
    /// payload alone and so cannot locate the handle stream. Callers
    /// holding the walked record should use
    /// [`block_sentinel_handle_of`], which resolves R2000-R2018.
    pub block_sentinel_handle: Option<u64>,
    /// How many insert handles the handle stream holds (§20.4.52: the
    /// number of non-zero `RC`s before the terminating zero; R2000+, else 0).
    pub insert_count: usize,
    /// The binary preview data (DXF group 310; R2000+, empty when none).
    pub preview: Vec<u8>,
    /// Insert units (DXF group 70; R2007+).
    pub insert_units: Option<i16>,
    /// Explodable (DXF group 280; R2007+).
    pub explodable: Option<bool>,
    /// Block scaling (DXF group 281; R2007+).
    pub block_scaling: Option<u8>,
}

/// Cap on the §20.4.52 binary preview blob of one BLOCK_HEADER.
const MAX_PREVIEW_BYTES: usize = 1_000_000;

/// Decodes a `BlockRecord` table entry that follows the common object header.
///
/// # Field list (§20.4.52)
///
/// ```text
/// TV   entry name        -- via read_table_entry_header
/// B    64-flag, BS xrefindex+1, B xdep
/// B    anonymous, B hasatts, B blkisxref, B xrefoverlaid
/// R2000+: B loaded bit
/// R2004+: BL owned object count
/// 3BD  base point
/// TV   xref pathname
/// R2000+: RC* insert count (non-zero bytes, terminated by a zero RC)
///         TV block description
///         BL size of preview data, then that many RC
/// R2007+: BS insert units, B explodable, RC block scaling
/// ```
///
/// # Measured
///
/// The three R2000 and three R2004 BLOCK_HEADER records of every corpus
/// file ended their field list exactly **12 bits** before their
/// data-stream boundary until the R2000+ tail above was added: the
/// terminating zero `RC` of the insert count is 8 bits, an empty `TV`
/// description is a `BS` on the `10` (value 0) code — 2 bits — and a
/// zero preview size is a `BL` on the same code, another 2. All six now
/// close on delta 0. The `B loaded bit` is likewise R2000+; reading it
/// on R14 ran those records off the end of their payload.
///
/// This is the inline layout, so
/// [`BlockRecord::block_sentinel_handle`] is `None` on this path — the
/// handle stream is only located from R2010 on.
pub fn decode(c: &mut BitCursor<'_>, version: Version) -> Result<BlockRecord> {
    let header = read_table_entry_header(c, version)?;
    let is_anonymous = c.read_b()?;
    let has_attribs = c.read_b()?;
    let is_xref = c.read_b()?;
    let xref_overlay = c.read_b()?;
    let is_loaded_xref = if version.is_r13_r14() {
        false
    } else {
        c.read_b()?
    };
    let num_owned_objects = if version.is_r2004_plus() {
        Some(c.read_bl()? as u32)
    } else {
        None
    };
    let base_point = read_bd3(c)?;
    let xref_path = read_tv(c, version)?;
    let mut description = String::new();
    let mut insert_count = 0;
    let mut preview = Vec::new();
    if !version.is_r13_r14() {
        insert_count = read_insert_count(c)?;
        description = read_tv(c, version)?;
        let preview_bytes = c.read_bl_u()? as usize;
        if preview_bytes > MAX_PREVIEW_BYTES {
            return Err(Error::SectionMap(format!(
                "BLOCK_HEADER preview data claims {preview_bytes} bytes \
                 (>{MAX_PREVIEW_BYTES} sanity cap)"
            )));
        }
        for _ in 0..preview_bytes {
            preview.push(c.read_rc()?);
        }
    }
    let (insert_units, explodable, block_scaling) = if version.is_r2007_plus() {
        (Some(c.read_bs()?), Some(c.read_b()?), Some(c.read_rc()?))
    } else {
        (None, None, None)
    };
    Ok(BlockRecord {
        header,
        is_anonymous,
        has_attribs,
        is_xref,
        xref_overlay,
        is_loaded_xref,
        num_owned_objects,
        base_point,
        xref_path,
        description,
        block_sentinel_handle: None,
        insert_count,
        preview,
        insert_units,
        explodable,
        block_scaling,
    })
}

/// Decode an R2007+ BLOCK_HEADER whose `TV` fields live in the
/// object's trailing string stream (§19.1 + §20.4.52).
///
/// The data-stream fields are held to the string-stream boundary by
/// [`modern::SplitStream::finish`], so a mis-read field surfaces as an
/// error instead of a plausible-looking name. All 27 BLOCK_HEADER
/// records of `sample_AC1032.dwg` (R2018) and all 3 of each of
/// `arc_2010.dwg`, `arc_2013.dwg` and `line_2013.dwg` close with
/// delta 0 under this field list.
pub(crate) fn decode_modern_split_stream(
    payload: &[u8],
    object_body_start: usize,
    version: Version,
) -> Result<BlockRecord> {
    if !version.is_r2007_plus() {
        let mut c = BitCursor::new(payload);
        skip_to(&mut c, object_body_start)?;
        return decode(&mut c, version);
    }

    let mut split = modern::open_table_entry(payload, object_body_start, version)?;
    let (flag64, xref_index_plus_1, is_xref_dependent) = modern::read_entry_flags(&mut split.data)?;
    let is_anonymous = split.data.read_b()?;
    let has_attribs = split.data.read_b()?;
    let is_xref = split.data.read_b()?;
    let xref_overlay = split.data.read_b()?;
    let is_loaded_xref = split.data.read_b()?;
    let num_owned_objects = if version.is_r2004_plus() {
        Some(split.data.read_bl()? as u32)
    } else {
        None
    };
    let base_point = read_bd3(&mut split.data)?;
    let insert_count = read_insert_count(&mut split.data)?;
    let preview = read_preview(&mut split.data)?;
    let insert_units = split.data.read_bs()?;
    let explodable = split.data.read_b()?;
    let block_scaling = split.data.read_rc()?;
    split.finish("BLOCK_HEADER")?;

    let name = split.strings.read_tv()?;
    let xref_path = split.strings.read_tv()?;
    let description = split.strings.read_tv()?;

    Ok(BlockRecord {
        header: TableEntryHeader {
            name,
            flag_64: flag64,
            xref_index_plus_1,
            is_xref_dependent,
        },
        is_anonymous,
        has_attribs,
        is_xref,
        xref_overlay,
        is_loaded_xref,
        num_owned_objects,
        base_point,
        xref_path,
        description,
        block_sentinel_handle: block_sentinel_handle(payload, version),
        insert_count,
        preview,
        insert_units: Some(insert_units),
        explodable: Some(explodable),
        block_scaling: Some(block_scaling),
    })
}

/// Read the insert-count run: zero or more non-zero `RC` values
/// terminated by `0x00` (§20.4.52), and how many there were. The run is as long
/// as the block has insert handles, which a drawing can make hundreds, so it is
/// bounded by the record's own bytes (the cursor errors when they end), not by a
/// count.
fn read_insert_count(c: &mut BitCursor<'_>) -> Result<usize> {
    let mut n = 0;
    while c.read_rc()? != 0 {
        n += 1;
    }
    Ok(n)
}

/// Read the binary preview block: a `BL` byte count and that many `RC`.
fn read_preview(c: &mut BitCursor<'_>) -> Result<Vec<u8>> {
    let preview_bytes = c.read_bl_u()? as usize;
    if preview_bytes > MAX_PREVIEW_BYTES {
        return Err(Error::SectionMap(format!(
            "BLOCK_HEADER preview data claims {preview_bytes} bytes \
             (>{MAX_PREVIEW_BYTES} sanity cap)"
        )));
    }
    let mut v = Vec::with_capacity(preview_bytes.min(4096));
    for _ in 0..preview_bytes {
        v.push(c.read_rc()?);
    }
    Ok(v)
}

/// Handle of the `BLOCK` sentinel entity a BLOCK_HEADER's handle
/// stream names, or `None` when the stream does not have the shape
/// §20.4.52 prescribes.
///
/// # Why this exists
///
/// The sentinel carries the block's full name where the BLOCK_HEADER
/// stores only a stem for auto-generated blocks (module docs, #70), so
/// resolving the real name needs this link.
///
/// # Measured
///
/// §20.4.52 lists the record's handle references in the order block
/// control (owner), reactors, xdictionary, a NULL handle, then the
/// BLOCK entity. The NULL is a hard pointer with a zero-byte counter
/// (`code 5`, `counter 0`), which makes it a self-identifying anchor:
/// scanning forward to it and taking the next reference needs no
/// reactor count and no xdictionary flag. On `sample_AC1032.dwg` that
/// rule names a record the walker classifies as `BLOCK` for 27 of 27
/// BLOCK_HEADERs, and 3 of 3 on each R2000-R2018 file of the sample
/// corpus.
pub fn block_sentinel_handle(payload: &[u8], version: Version) -> Option<u64> {
    block_sentinel_handle_at(payload, string_stream::data_section_end(payload, version)?)
}

/// [`block_sentinel_handle`] with the handle stream's start bit supplied.
///
/// R2000-R2007 records locate that bit through the `RL` object-data
/// size in their prologue ([`crate::object::RawObject::obj_size_bits`])
/// rather than through the R2010+ string-stream trailer, so callers
/// holding the walked record can resolve those bands too.
pub fn block_sentinel_handle_at(payload: &[u8], handle_stream_start: usize) -> Option<u64> {
    // References past the NULL anchor are a mis-read, not a longer
    // prologue; bound the scan so garbage terminates.
    const MAX_SCAN: usize = 16;

    let mut c = BitCursor::new(payload);
    string_stream::seek(&mut c, handle_stream_start).ok()?;
    let mut saw_null = false;
    for _ in 0..MAX_SCAN {
        if c.remaining_bits() < 8 {
            return None;
        }
        let h = c.read_handle().ok()?;
        if saw_null {
            // Only an absolute reference names a record directly; a
            // relative one would need the owner's handle, which this
            // function does not have.
            return h.is_absolute().then_some(h.value);
        }
        saw_null = h.code == 5 && h.counter == 0;
    }
    None
}

/// Bit at which a walked BLOCK_HEADER's handle stream begins, across
/// every band this crate walks.
///
/// R2010+ records carry the §19.1 string-stream trailer, R2000-R2007
/// carry the `RL` object-data size, and R13/R14 carry neither — so
/// [`block_sentinel_handle_of`] declines to guess there.
pub fn handle_stream_start(raw: &crate::object::RawObject, version: Version) -> Option<usize> {
    string_stream::data_section_end(&raw.raw, version)
        .or_else(|| raw.obj_size_bits.map(|bits| bits as usize))
}

/// [`block_sentinel_handle`] for a walked record, using whichever
/// handle-stream anchor the record's version provides.
pub fn block_sentinel_handle_of(raw: &crate::object::RawObject, version: Version) -> Option<u64> {
    block_sentinel_handle_at(&raw.raw, handle_stream_start(raw, version)?)
}

fn skip_to(c: &mut BitCursor<'_>, bit: usize) -> Result<()> {
    while c.position_bits() < bit {
        let _ = c.read_b()?;
    }
    Ok(())
}
