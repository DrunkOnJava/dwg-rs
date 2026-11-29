# Tools

Repository automation, verification, corpus measurement, and maintainer
tooling for `dwg-rs`. This directory is excluded from the published
`dwg` crate (`Cargo.toml` `exclude = ["tools/"]`).

All rules in [`../CLAUDE.md`](../CLAUDE.md) apply here: clean-room only
(`CLEANROOM.md`), no unit tests, no absolute home paths (PII guard), and
measured real-file evidence for every claim.

## Layout

| Directory | Purpose | Key entrypoints |
|---|---|---|
| `autocad/` | Authoring real DWG/DXF drawings in AutoCAD via AutoLISP for unmeasured classes and code pages (see `autocad/README.md` and `autocad/MANUAL-CHECKLIST.md`). | `generate.py`, `check.py`, `lisp/*.lsp` |
| `ci/` | CI manifest and structural consistency gates run by `.github/workflows/ci.yml`. | `run_test_targets.sh`, `test-targets.txt`, `spec_coverage.py`, `dispatch_arms.py` |
| `corpus/` | Public real-drawing pins (SHA-256 verified, never vendored) and the `Corpus (public DWG)` coverage/census/closure ratchet. | `fetch.py`, `measure.py`, `pins.tsv`, `baseline.tsv` |
| `maintainer/` | Read-only GitHub repository hygiene audit, README/STATUS table regeneration from `tools/corpus/baseline.tsv`, prose/issue review helpers, cache pruning, and the serial merge train (`train/`). | `audit.py`, `readme_status.py`, `jev_review.py`, `clean_caches.py`, `train/train.sh`, `train/arch.py` |
| `oracle/` | DXF value oracle regression ratchet (`baseline.tsv`) and `docs/data/spec-coverage.tsv` note updater (`spec_notes.py`). | `baseline.tsv`, `spec_notes.py` |
| `spec/` | Verbatim ODA v5.4.1 worked-example extraction and PDF audit for `tests/fixtures/spec-examples/`. | `extract_examples.py` |
| `streaming/` | `no_std` grammar isolation guard, native/WASM streaming end-to-end verifiers, independent R2007 reference reader/writer (`r2007_ref.py`), and pinned streaming corpus manifests (cross-checked against `corpus/pins.tsv`). | `check_invariants.py`, `no_std.rs`, `verify*.py`, `wasm_resume.rs` |

## Common checks

```sh
tools/ci/run_test_targets.sh --check-only      # every tests/*.rs is classified
python3 tools/ci/spec_coverage.py --check      # docs/spec-coverage.md matches TSV
python3 tools/ci/dispatch_arms.py --check      # fixed-code labels match decode arms
python3 tools/maintainer/train/arch.py check   # ARCHITECTURE.md section numbering
python3 tools/maintainer/readme_status.py --check
python3 tools/streaming/check_invariants.py    # src/streaming/ no_std isolation
python3 tools/maintainer/audit.py              # read-only GitHub housekeeping (needs gh)
```
