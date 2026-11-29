### Fixed — the class census settles its shortfalls against AutoCAD's DXF export (2026-10-28, #296, #230)

`examples/probe_class_census --twin <file.dxf>` counts each class's records in AutoCAD's own export. On every shortfall the export holds no more records than the walk reaches, so ACDB_TEXTOBJECTCONTEXTDATA_CLASS, GEODATA and AcGeoBackupObject join the allowlist as stale registration counts. With `--twin`, an allowlisted shortfall is excused only where the export agrees for that file.
