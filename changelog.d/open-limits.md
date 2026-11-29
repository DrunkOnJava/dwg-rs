### Fixed — `OpenLimits` is enforced end to end, and four silent truncations return errors (2026-11-29, #450)

`DwgFile` applies `OpenLimits` across all three container families, decompression, parsing, entity decoding, the object walk and block expansion. Four places that quietly cut data short now return an error instead:
- the 4,096-class cap in `ClassMap` (now `ClassMap::parse_with_limits`, against `max_class_entries`);
- the 1,024-value clamp in the header variables;
- the unterminated extended-data loop in the modern table prefix;
- the viewer's 512-layer cap in its URL state.
