# Changelog

## Unreleased
- Repository, plan and specification list (step 0).
- `cargo xtask extract-asn`: the ten ASN.1 modules of TS 37.355 and TS 38.355 in `specs/asn1`, pinned by hash (step 1).
- `uper`: unaligned PER (X.691), checked against the examples of its Annex A (step 2).
- `asn1-codegen`: parser and model; every definition of both specifications parses and resolves (step 3).
- `lpp-types`: every LPP type generated, with its encoding; `cargo xtask gen | check` (step 4).
- `slpp-types`: every SLPP type generated (step 5).
- Sampled vectors, comparison with `asn1tools` and `tshark`; empty extension groups, default values and named bit lists are now sent as X.691 requires (step 6).
- Facade: `decode` and `encode` with field paths in errors, places of unknown extensions, decoding of contained types (step 7).
- `check`, `check_value` and `error_reply`: header rules, contents of SLPP octet strings, presence conditions decidable from one message, the Error message of 5.4.3; what is not checked is in `docs/open-items.md` (step 8).
- LPP segmentation of 4.3.5: `mark_segments`, `progress`, `segmentation_info` (step 9).
- `onwai-lpp decode | check | encode`; `serde` feature: a textual form of every type (step 10).
- Fuzz targets with a CI smoke run, property tests, documentation; an extension bit map with nothing in it is no longer kept, which made a decoded value differ after re-encoding (step 11).
- `check`: the further LPP presence conditions that one message decides (integrity parameters, E-CID triggered reporting, fine
  angles, the two EARFCN forms, NB-IoT cells, GNSS requests and assistance data, multi-RTT timing error margins).
