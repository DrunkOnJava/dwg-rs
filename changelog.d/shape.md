### Added — SHAPE decodes (2026-10-28, #310, #140)

SHAPE (type 0x21, §20.4.37) decodes its insertion point, scale, rotation, width factor, oblique angle, thickness, shape number and extrusion, closing on its boundary on all 7 records of the corpus (R14 to R2018) and on the spec's own R14 example. On the 6 records with an AutoCAD DXF export, the 24 values the export writes (insertion point and scale) are equal; it omits the others at their defaults, and the oracle does not score SHAPE yet.
