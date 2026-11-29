### Fixed — ACDBSECTIONVIEWSTYLE's head flags and hatch block decode as AutoCAD writes them (2026-11-29, #451, #409)

The field list after the hatch pattern name and the head flags were re-derived from the corpus's DWG and DXF pairs. The hatch scale, transparency, flags and every hatch angle now match AutoCAD's export on all 48 paired records (R2000 to R2018), and the angle list takes the count the record gives where a fixed five had been read. ARCHITECTURE.md §7bw holds the evidence.
