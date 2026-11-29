# Examples and probes

Runnable library examples, CI measurement gates, streaming drivers, and
single-purpose format probes.

Per [`../CONTRIBUTING.md`](../CONTRIBUTING.md), every probe under
`examples/` carries a module-level `//!` doc comment explaining *what
format fact it proves* and *how to verify the result*, paired with a
dated evidence section in [`../ARCHITECTURE.md`](../ARCHITECTURE.md).

## Categories

- **CI measurement & ratchet gates** (invoked by `.github/workflows/ci.yml`):
  - `coverage_report.rs` — decoded / skipped / errored counts per file and `TOTAL`
  - `build_fixtures.rs` — byte-deterministic generator for `tests/fixtures/canonical/*.dwg`
  - `probe_class_census.rs` — verifies object walks reach every instance `AcDb:Classes` declares
  - `probe_reference_closure.rs` — verifies zero unclaimed gaps and zero dangling hard handles
  - `spec_examples.rs` — checks ODA v5.4.1 worked examples in `tests/fixtures/spec-examples/`
  - `dxf_oracle/` (`--features dxf-reader`) — pairs DWG records by handle against AutoCAD's DXF exports and enforces `tools/oracle/baseline.tsv`
  - `probe_r2007_rs.rs`, `probe_data_page_header.rs`, `probe_header_vars.rs`, `probe_dxf_header.rs`, `probe_dxf_tables.rs`, `probe_dxf_entities.rs`, `probe_dxf_classes.rs`, `probe_dxf_objects.rs`, `probe_entity_colour.rs`, `probe_code_page.rs`, `probe_class_roundtrip.rs`, `probe_block_header_inserts.rs` — corpus-level format and round-trip probes
- **Streaming E2E drivers** (driven by `tools/streaming/verify*.py`):
  - `stream_header.rs`, `streaming_schedules.rs`, `stream_walk.rs`, `stream_lz77.rs`, `stream_r2004.rs`, `stream_r2004_maps.rs`, `stream_r2004_sections.rs`, `stream_r2004_file.rs`, `stream_r2004_objects.rs`, `stream_r2007.rs`, `stream_r2007_objects.rs`, `stream_r2007_timing.rs`
  - `support/` — shared helper modules (such as the local HTTP range server in `support/http_range.rs`)
- **Format & decoder probes (`probe_*.rs`)**:
  - Focused inspection harnesses for individual sections, entities, tables, and objects; keep each probe self-contained and read-only.
- **Usage & profiling examples**:
  - `basic_open.rs`, `dump_decoded_entities.rs`, `dxf_census.rs` (`--features dxf-reader`), `dhat_profile.rs` (`--features dhat-heap`).

## Feature requirements

Examples that parse AutoCAD's reference DXF exports declare
`required-features = ["dxf-reader"]` in `Cargo.toml`; heap profiling
requires `--features dhat-heap`.
