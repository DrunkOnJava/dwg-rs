### Fixed — R13 takes the R13-R14 branch of TEXT, VIEWPORT, TRACE, DIMSTYLE and LEADER (2026-11-29, #355, #119)

TEXT (and so ATTRIB and ATTDEF), VIEWPORT, TRACE, the R13/R14 DIMSTYLE block and LEADER now read R13 records as the spec prints them for R13 and R14, and LEADER skips its end point projection, which §20.4.47 files under R14+. Before this, 439 records of the 22 pinned R13 drawings errored. After it none does, and no other release changes.
