//! Hardening checks for `OpenLimits`, `ParseLimits`, `WalkerLimits`,
//! and silent-truncation / cursor-corruption guards across the public API.
//!
//! Exercises the committed canonical fixtures (`tests/fixtures/canonical/*.dwg`)
//! alongside hostile payloads through the public entry points so tightened
//! limits and oversized/unterminated streams always return explicit errors
//! rather than silently truncating or corrupting the bit cursor.

use dwg::bitcursor::Handle;
use dwg::bitwriter::BitWriter;
use dwg::classes::{ClassDef, ClassMap, FIRST_CUSTOM_CLASS_NUMBER, write_class_map};
use dwg::code_page::CodePage;
use dwg::crc::crc8;
use dwg::entities::{DecodedEntity, DispatchSummary, decode_from_raw};
use dwg::file_writer::{WriterScaffold, assemble_dwg_bytes};
use dwg::limits::{OpenLimits, ParseLimits, WalkerLimits, with_parse_limits};
use dwg::lz77::DecompressLimits;
use dwg::{DwgFile, Error, HeaderVars, ObjectType, RawObject, Version};
use std::path::{Path, PathBuf};

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/canonical")
        .join(name)
}

fn make_class_map(count: usize) -> ClassMap {
    let classes: Vec<ClassDef> = (0..count)
        .map(|i| ClassDef {
            class_number: FIRST_CUSTOM_CLASS_NUMBER + i as u16,
            version: 0,
            app_name: "ObjectDBX Classes".to_string(),
            cpp_class_name: format!("AcDbHardeningClass{i}"),
            dxf_class_name: format!("HARDENINGCLASS{i}"),
            was_a_proxy: false,
            item_class_id: 0x1F3,
            num_objects: 0,
            dwg_version: 33,
            maintenance_version: 0,
        })
        .collect();
    let max_class_number = if count == 0 {
        u32::from(FIRST_CUSTOM_CLASS_NUMBER - 1)
    } else {
        u32::from(FIRST_CUSTOM_CLASS_NUMBER) + count as u32 - 1
    };
    ClassMap {
        max_class_number,
        classes,
    }
}

/// Build an R2018 LAYER `RawObject` with `eed_records` non-zero XDATA entries
/// and an optional terminating `BS 0`, followed by valid LAYER body fields
/// and a split-stream name `"0"`.
fn build_r2018_layer_raw(eed_records: usize, terminate_eed: bool) -> RawObject {
    let mut body = BitWriter::new();
    // Object header: R2010+ object type `LAYER` (0x33) = BB 00 + RC 0x33,
    // followed by object handle.
    body.write_bb(0b00);
    body.write_rc(0x33);
    body.write_handle(0, 0x10);
    // EED chain in `tables::modern::skip_object_prefix`.
    for _ in 0..eed_records {
        body.write_bs_u(1);
        body.write_handle(5, 1);
        body.write_rc(0xAA);
    }
    if terminate_eed {
        body.write_bs_u(0);
    }
    // Common object prefix tail: BL num_reactors, B no_xdictionary (R2004+),
    // B has_binary_data (R2013+).
    body.write_bl(0);
    body.write_b(true);
    body.write_b(false);
    // R2007+ LAYER fields: B flag64, B is_xref_dependent, BS values, full CMC.
    body.write_b(true);
    body.write_b(false);
    body.write_bs(0x03F0);
    body.write_bs_u(0);
    body.write_bl_u(0xC300_0007);
    body.write_rc(0);

    let body_bits = body.position_bits();
    let body_bytes = body.into_bytes();

    // String stream carrying one UTF-16LE `TV`: `"0"`.
    let mut sw = BitWriter::new();
    sw.write_bs_u(1);
    sw.write_rc(b'0');
    sw.write_rc(0);
    let string_bits = sw.position_bits();
    let string_bytes = sw.into_bytes();

    let mut w = BitWriter::new();
    // Single-byte leading MC placeholder (patched below with trailing pad bits).
    w.write_rc(0x00);
    for i in 0..body_bits {
        let byte = body_bytes[i / 8];
        w.write_b((byte >> (7 - (i % 8))) & 1 != 0);
    }
    for i in 0..string_bits {
        let byte = string_bytes[i / 8];
        w.write_b((byte >> (7 - (i % 8))) & 1 != 0);
    }
    w.write_rs(string_bits as i16);
    w.write_b(true);
    let pad = (8 - w.position_bits() % 8) % 8;
    for _ in 0..pad {
        w.write_b(false);
    }
    let mut bytes = w.into_bytes();
    bytes[0] = pad as u8;

    RawObject {
        stream_offset: 0,
        size_bytes: (bytes.len() - 1) as u32,
        type_code: 0x33,
        kind: ObjectType::Layer,
        handle: Handle {
            code: 0,
            counter: 1,
            value: 0x10,
        },
        raw: bytes,
        obj_size_bits: None,
        code_page: CodePage::default(),
    }
}

/// `DwgFile::open_with_limits` and `from_bytes_with_limits` must retain and
/// enforce all caps on canonical R2018 and R2000 fixtures instead of dropping
/// `OpenLimits` after the initial file-size check.
#[test]
fn open_with_limits_enforces_downstream_caps_on_canonical_fixtures() {
    let r2018_path = fixture_path("synthetic_2018.dwg");
    let r2018_bytes = std::fs::read(&r2018_path).expect("read synthetic_2018.dwg");

    // 1. max_file_bytes refuses both disk and in-memory opens.
    let tiny_file = OpenLimits {
        max_file_bytes: 64,
        ..OpenLimits::safe()
    };
    assert!(DwgFile::open_with_limits(&r2018_path, tiny_file).is_err());
    assert!(DwgFile::from_bytes_with_limits(r2018_bytes.clone(), tiny_file).is_err());

    // 2. decompress.max_output_bytes refuses oversize system-page decompression
    // directly instead of falling back silently.
    let tiny_decomp = OpenLimits {
        decompress: DecompressLimits {
            max_output_bytes: 4,
            ..DecompressLimits::default()
        },
        ..OpenLimits::safe()
    };
    let decomp_err = DwgFile::open_with_limits(&r2018_path, tiny_decomp).unwrap_err();
    assert!(
        matches!(decomp_err, Error::Lz77OutputLimitExceeded { limit: 4 }),
        "expected Lz77OutputLimitExceeded, got {decomp_err:?}"
    );

    // 3. Stored limits accessor + max_section_bytes across R2018 and R2000.
    let tight_section = OpenLimits {
        max_section_bytes: 16,
        ..OpenLimits::safe()
    };
    let f2018 = DwgFile::open_with_limits(&r2018_path, tight_section).expect("open R2018");
    assert_eq!(f2018.limits(), tight_section);
    let sec_err = f2018
        .read_section("AcDb:Header")
        .expect("present")
        .unwrap_err();
    assert!(
        matches!(sec_err, Error::SectionMap(ref msg) if msg.contains("max_section_bytes")),
        "64-byte AcDb:Header must fail with max_section_bytes, got {sec_err:?}"
    );

    let r2000_path = fixture_path("synthetic_2000.dwg");
    let f2000 = DwgFile::open_with_limits(&r2000_path, tight_section).expect("open R2000");
    let r2000_hdr_err = f2000
        .read_section("AcDb:Header")
        .expect("present")
        .unwrap_err();
    assert!(
        matches!(r2000_hdr_err, Error::SectionMap(ref msg) if msg.contains("exceeds cap 16")),
        "R2000 AcDb:Header must honor max_section_bytes, got {r2000_hdr_err:?}"
    );
    let r2000_obj_err = f2000.object_stream().expect("present").unwrap_err();
    assert!(
        matches!(r2000_obj_err, Error::SectionMap(ref msg) if msg.contains("exceeds cap 16")),
        "R2000 AcDb:AcDbObjects must honor max_section_bytes, got {r2000_obj_err:?}"
    );
    let f2000_default = DwgFile::open(&r2000_path).expect("open R2000 default");
    let r2000_call_err = f2000_default
        .read_section_with_limit("AcDb:Header", 16)
        .expect("present")
        .unwrap_err();
    assert!(
        matches!(r2000_call_err, Error::SectionMap(ref msg) if msg.contains("exceeds cap 16")),
        "read_section_with_limit must work on R13-R15, got {r2000_call_err:?}"
    );

    // 4. parse.max_handle_entries enforced through handle_map().
    let tight_handles = OpenLimits {
        parse: ParseLimits {
            max_handle_entries: 2,
            ..ParseLimits::safe()
        },
        ..OpenLimits::safe()
    };
    let fh = DwgFile::open_with_limits(&r2018_path, tight_handles).expect("open");
    let hm_err = fh.handle_map().expect("present").unwrap_err();
    assert!(
        matches!(hm_err, Error::SectionMap(ref msg) if msg.contains("max_handle_entries")),
        "11-entry handle map must fail under max_handle_entries=2, got {hm_err:?}"
    );

    // 5. parse.max_header_bytes enforced through header_vars_strict() and header_vars().
    let tight_header = OpenLimits {
        parse: ParseLimits {
            max_header_bytes: 32,
            ..ParseLimits::safe()
        },
        ..OpenLimits::safe()
    };
    let fhdr = DwgFile::open_with_limits(&r2018_path, tight_header).expect("open");
    let hdr_err = fhdr.header_vars_strict().expect("present").unwrap_err();
    assert!(
        matches!(hdr_err, Error::SectionMap(ref msg) if msg.contains("32 byte limit")),
        "64-byte AcDb:Header must fail strict decode with max_header_bytes, got {hdr_err:?}"
    );
    let lossy = fhdr
        .header_vars()
        .expect("present")
        .expect("lossy returns diagnostics");
    assert!(
        lossy
            .diagnostics
            .iter()
            .any(|d| d.contains("32 byte limit")),
        "lossy header parse must record max_header_bytes violation in diagnostics: {:?}",
        lossy.diagnostics
    );

    // 6. walker.max_handles and walker.max_scan_bytes enforced through all_objects().
    let tight_walker_handles = OpenLimits {
        walker: WalkerLimits {
            max_handles: 2,
            ..WalkerLimits::safe()
        },
        ..OpenLimits::safe()
    };
    let fw_h = DwgFile::open_with_limits(&r2018_path, tight_walker_handles).expect("open");
    let wh_err = fw_h.all_objects().expect("present").unwrap_err();
    assert!(
        matches!(wh_err, Error::WalkerLimitExceeded { limit: 2, .. }),
        "expected WalkerLimitExceeded, got {wh_err:?}"
    );

    let tight_walker_bytes = OpenLimits {
        walker: WalkerLimits {
            max_scan_bytes: 16,
            ..WalkerLimits::safe()
        },
        ..OpenLimits::safe()
    };
    let fw_b = DwgFile::open_with_limits(&r2018_path, tight_walker_bytes).expect("open");
    let wb_err = fw_b.all_objects().expect("present").unwrap_err();
    assert!(
        matches!(wb_err, Error::SectionMap(ref msg) if msg.contains("max_scan_bytes")),
        "object walk must reject once scanned bytes exceed max_scan_bytes=16, got {wb_err:?}"
    );

    // 7. walker.max_block_nesting wired to ExpansionContext.
    let tight_nesting = OpenLimits {
        walker: WalkerLimits {
            max_block_nesting: 3,
            ..WalkerLimits::safe()
        },
        ..OpenLimits::safe()
    };
    let fnest = DwgFile::open_with_limits(&r2018_path, tight_nesting).expect("open");
    assert_eq!(fnest.expansion_context().max_depth(), 3);
}

/// `ClassMap::parse` and `DwgFile::class_map` must return `Err` when a section
/// exceeds `ParseLimits::max_class_entries` in either R2007+ split-stream or
/// pre-R2007 inline layouts, rather than silently truncating and returning `Ok`.
#[test]
fn class_map_rejects_excess_entries_instead_of_silently_truncating() {
    let map = make_class_map(5);

    for version in [Version::R2004, Version::R2018] {
        let bytes = write_class_map(&map, &mut BitWriter::new(), version)
            .expect("write_class_map succeeds");

        let exact = ParseLimits {
            max_class_entries: 5,
            ..ParseLimits::safe()
        };
        let parsed =
            ClassMap::parse_with_limits(&bytes, version, &exact).expect("exact cap must succeed");
        assert_eq!(parsed.classes.len(), 5, "{version}: exact cap count");

        let too_small = ParseLimits {
            max_class_entries: 3,
            ..ParseLimits::safe()
        };
        let err = ClassMap::parse_with_limits(&bytes, version, &too_small)
            .expect_err("exceeding max_class_entries must return Err, not truncate");
        assert!(
            matches!(err, Error::SectionMap(ref msg) if msg.contains("max_class_entries")),
            "{version}: unexpected error {err:?}"
        );
    }

    // End-to-end through DwgFile::from_bytes_with_limits -> class_map().
    let r2018_classes =
        write_class_map(&map, &mut BitWriter::new(), Version::R2018).expect("write_class_map");
    let mut scaffold = WriterScaffold::new(Version::R2018);
    scaffold.add_section("AcDb:Classes", r2018_classes);
    let built = scaffold.build_sections().expect("build_sections");
    let dwg_bytes = assemble_dwg_bytes(&built, Version::R2018).expect("assemble_dwg_bytes");

    let tight = OpenLimits {
        parse: ParseLimits {
            max_class_entries: 3,
            ..ParseLimits::safe()
        },
        ..OpenLimits::safe()
    };
    let file = DwgFile::from_bytes_with_limits(dwg_bytes.clone(), tight).expect("open");
    assert!(
        file.class_map().expect("present").is_err(),
        "DwgFile::class_map must enforce OpenLimits::parse.max_class_entries"
    );

    let ok_file = DwgFile::from_bytes_with_limits(dwg_bytes, OpenLimits::safe()).expect("open");
    assert_eq!(
        ok_file
            .class_map()
            .expect("present")
            .expect("parse succeeds")
            .classes
            .len(),
        5
    );

    // R2007+ default parse refuses a declared_max above 4096 instead of clamping.
    let mut header_only = BitWriter::new();
    header_only.write_bl_u(u32::from(FIRST_CUSTOM_CLASS_NUMBER) + 5000);
    header_only.write_b(true);
    let stream = header_only.into_bytes();
    let mut oversized = Vec::new();
    oversized.extend_from_slice(&ClassMap::SENTINEL_START);
    oversized.extend_from_slice(&((stream.len() + 4) as u32).to_le_bytes());
    oversized.extend_from_slice(&0u32.to_le_bytes());
    oversized.extend_from_slice(&((stream.len() * 8 + 32) as u32).to_le_bytes());
    oversized.extend_from_slice(&stream);
    let oversized_err = ClassMap::parse(&oversized, Version::R2018)
        .expect_err("R2018 declared class count above default cap 4096 must error, not clamp");
    assert!(
        matches!(oversized_err, Error::SectionMap(ref msg) if msg.contains("max_class_entries")),
        "unexpected error for oversized R2018 AcDb:Classes: {oversized_err:?}"
    );
}

/// `tables::modern::skip_object_prefix` must return an error when an R2007+
/// table entry's EED chain does not terminate within `max_xdata_iterations`,
/// rather than falling through and misreading the remaining record fields.
#[test]
fn table_entry_xdata_loop_errors_when_unterminated() {
    // Baseline: a valid 2-entry terminated EED chain decodes cleanly.
    let valid = build_r2018_layer_raw(2, true);
    match decode_from_raw(&valid, Version::R2018) {
        DecodedEntity::Layer(layer) => assert_eq!(layer.header.name, "0"),
        other => panic!("expected DecodedEntity::Layer, got {other:?}"),
    }

    // Tightening `max_xdata_iterations` to 2 rejects the same 2-entry chain
    // because the zero terminator sits at iteration 3.
    let tight = ParseLimits {
        max_xdata_iterations: 2,
        ..ParseLimits::safe()
    };
    let tightened = with_parse_limits(tight, || decode_from_raw(&valid, Version::R2018));
    assert!(
        matches!(
            tightened,
            DecodedEntity::Error { ref message, .. } if message.contains("XDATA loop exceeded 2")
        ),
        "expected XDATA limit error, got {tightened:?}"
    );

    // Unterminated 256-entry chain followed immediately by valid LAYER fields
    // used to fall through silently; it must now fail under default safe limits.
    let unterminated = build_r2018_layer_raw(ParseLimits::safe().max_xdata_iterations, false);
    let decoded = decode_from_raw(&unterminated, Version::R2018);
    assert!(
        matches!(
            decoded,
            DecodedEntity::Error { ref message, .. } if message.contains("XDATA loop exceeded")
        ),
        "unterminated EED loop must return DecodedEntity::Error, got {decoded:?}"
    );
}

/// `HeaderVars::read_first_n_bds` and `read_first_n_bls` must not silently
/// clamp `n` to 1024 when the header body holds more values, while still
/// bounding allocations safely by cursor EOF for arbitrarily large `n`.
#[test]
fn header_vars_read_first_n_does_not_clamp_at_1024() {
    // 0xAA = 0b1010_1010 -> four 2-bit `10` tags per byte = 4 zero BDs / BLs.
    // 375 bytes = 1500 values (> 1024).
    let body = vec![0xAAu8; 375];
    let mut section = Vec::with_capacity(16 + 4 + body.len() + 2 + 16);
    section.extend_from_slice(&HeaderVars::SENTINEL);
    section.extend_from_slice(&(body.len() as u32).to_le_bytes());
    section.extend_from_slice(&body);
    let crc = crc8(0xC0C1, &section[16..]);
    section.extend_from_slice(&crc.to_le_bytes());
    section.extend_from_slice(&[0u8; 16]);

    let vars = HeaderVars::parse_lossy(&section, Version::R2004).expect("parse_lossy");
    assert_eq!(vars.body_len(), 375);

    let bds = vars.read_first_n_bds(1500);
    assert_eq!(bds.len(), 1500, "must not silently clamp BDs at 1024");
    assert!(bds.iter().all(|&v| v == 0.0));

    let bls = vars.read_first_n_bls(1500);
    assert_eq!(bls.len(), 1500, "must not silently clamp BLs at 1024");
    assert!(bls.iter().all(|&v| v == 0));

    // Requesting usize::MAX must stop at stream EOF without over-allocating.
    assert_eq!(vars.read_first_n_bds(usize::MAX).len(), 1500);
    assert_eq!(vars.read_first_n_bls(usize::MAX).len(), 1500);
}

/// `DispatchSummary::record_with_limit` must honor caller-configured
/// `ParseLimits::max_retained_dispatch_errors` and count suppressed overflow.
#[test]
fn dispatch_summary_honors_custom_retained_error_limit() {
    let mut summary = DispatchSummary::default();
    let sample_err = DecodedEntity::Error {
        type_code: 0x13,
        kind: ObjectType::Line,
        message: "synthetic failure".to_string(),
    };
    for _ in 0..5 {
        summary.record_with_limit(&sample_err, 2);
    }
    assert_eq!(summary.errored, 5);
    assert_eq!(summary.errors.len(), 2);
    assert_eq!(summary.errors_suppressed, 3);
}

/// An `AcDb:Classes` section too short to hold its sentinel and size, the
/// empty one included, reads as no classes rather than an error or a panic.
/// (These cases were inline unit tests in `src/classes.rs`, deleted with the
/// other inline suites; malformed input is this target's to cover.)
#[test]
fn class_map_reads_empty_and_short_sections_as_no_classes() {
    for bytes in [&[][..], &[0u8; 10][..]] {
        let map = ClassMap::parse(bytes, Version::R2018).expect("a short section is not an error");
        assert!(map.classes.is_empty(), "{} bytes gave classes", bytes.len());
    }
}

/// A class list whose numbers do not run consecutively from 500 cannot have
/// come from the offsets the parser reads, so it is read as no classes rather
/// than as a desynchronised list.
#[test]
fn class_map_rejects_a_non_consecutive_class_list() {
    let mut map = make_class_map(4);
    map.classes[0].class_number = 400;
    let mut w = BitWriter::new();
    let bytes = write_class_map(&map, &mut w, Version::R2004).expect("write");
    let read = ClassMap::parse(&bytes, Version::R2004).expect("parse");
    assert!(
        read.classes.is_empty(),
        "a non-consecutive list was read as {} classes",
        read.classes.len()
    );
}

/// A header-variables section too short for its sentinel: the lenient parse
/// returns an empty body without a valid sentinel, and the strict parse
/// returns `Truncated` naming the length it was given.
#[test]
fn header_vars_short_section_is_empty_when_lenient_and_truncated_when_strict() {
    let empty = HeaderVars::parse(&[], Version::R2018).expect("lenient parse of no bytes");
    assert_eq!(empty.body_len(), 0);
    assert!(!empty.has_valid_sentinel());
    let short = HeaderVars::parse(&[0u8; 10], Version::R2018).expect("lenient parse of 10 bytes");
    assert_eq!(short.body_len(), 0);
    let err =
        HeaderVars::parse_strict(&[0u8; 10], Version::R2018).expect_err("strict parse of 10 bytes");
    assert!(
        matches!(err, Error::Truncated { len: 10, .. }),
        "err={err:?}"
    );
}
