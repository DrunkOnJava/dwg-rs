### Fixed — CAMERA, SUN, LIGHT and GEODATA have no fixed type code (2026-11-30, #476)

`ObjectType` no longer maps codes 0x4F8 to 0x4FB to CAMERA, SUN, LIGHT and GEODATA, and the dispatcher no longer decodes those codes as LIGHT or GEODATA. These are custom classes whose numbers come from `AcDb:Classes`, so in a drawing that declares that many classes, a real class at one of those numbers was labelled, or for LIGHT decoded, as the wrong class. All four are still decoded by their class name. `ObjectType::{Camera, Sun, Light, GeoData}` are removed, and those codes read as `ObjectType::Custom`.
