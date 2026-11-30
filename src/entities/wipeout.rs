//! WIPEOUT entity — opaque mask, stored as a raster-image record.
//!
//! WIPEOUT is a polygonal or rectangular mask that hides underlying
//! entities using the background colour. It is a custom-class entity
//! (looked up via `AcDb:Classes` under the DXF name `WIPEOUT` /
//! `ACDBWIPEOUT`, C++ class `AcDbWipeout`).
//!
//! # Stream shape — measured, identical to IMAGE
//!
//! `AcDbWipeout` writes the [`AcDbRasterImage`](super::image) record
//! verbatim; this module is a thin alias over [`super::image::decode`].
//!
//! The evidence is `sample_AC1032.dwg` (R2018), which holds one IMAGE
//! (handle `0x662`) and one WIPEOUT (handle `0x44D`). Both records
//! carry a 140-byte graphics-preview block sized by the same `BLL`, and
//! their data streams are **bit-identical for the first 175 bits** —
//! through the preview header and into its payload. Decoding the
//! WIPEOUT with the IMAGE field list yields insertion point
//! `(271.921…, 3.988…, 0)`, u/v vectors of length `31.7077…`, image
//! size `(1, 1)`, display flags `7`, clipping `true`, brightness `50`,
//! contrast `50`, fade `0`, clip mode `0`, clip boundary type `2` and
//! four clip vertices — and lands on bit 2185, where the record's data
//! fields end: from R2010 the data stream closes with a one-bit
//! strings-present flag, so the fields end one bit before the handle
//! stream, which starts at 2186 (the boundary table in `objects::modern`).
//!
//! The previous field list here (`BL clip_state`, `BS count`, `BD2`
//! vertices, `B show_clipped`, three `RC`s) matched no part of those
//! bytes; it decoded the graphics-preview payload as geometry.
//!
//! Measured on every release since (CLEANROOM.md 2026-11-30, #478): the
//! corpus's seven WIPEOUT records, one on each release R14 to R2018, all close
//! on their data-stream boundary with this field list, and on R2000 to R2018
//! their values equal AutoCAD's DXF export (`examples/probe_wipeout.rs`).

use crate::bitcursor::BitCursor;
use crate::error::Result;
use crate::version::Version;

/// Decoded WIPEOUT payload — the raster-image record, measured
/// identical to [`super::image::Image`].
pub type Wipeout = super::image::Image;

/// Decode a WIPEOUT payload. The cursor must already be positioned
/// past the common entity preamble.
pub fn decode(c: &mut BitCursor<'_>, version: Version) -> Result<Wipeout> {
    super::image::decode(c, version)
}
