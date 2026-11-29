### Added — MINSERT is routed and its grid fields decode (2026-11-29, #410, #141)

A `decoder` row claimed MINSERT (§20.4.10), but no dispatch arm routed type 8, so the walk skipped every MINSERT record. The dispatcher now routes it, and `insert::decode_minsert` reads the INSERT fields, then the column and row counts and spacings. No pinned drawing holds a MINSERT, so the evidence is the spec's own R14 example (§20.4.10.1), which now closes on its boundary.
