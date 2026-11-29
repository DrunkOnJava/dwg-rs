### Added — VIEWPORT ENTITY HEADER decodes (2026-10-28, #311, #146)

VIEWPORT ENTITY HEADER (type 0x47, §20.4.70) decodes its name and flags, closing on the record boundary on all 6 records of the corpus (R14 and R2000) and on the spec's own R14 example. Its handle references are not read.
