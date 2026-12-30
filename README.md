# ONWAI_LPP-SLPP

A Rust library for the 3GPP positioning protocols **LPP** (LTE Positioning Protocol, TS 37.355, used with 4G and 5G) and **SLPP**
(Sidelink Positioning Protocol, TS 38.355): decode, encode and verification.

> **Status:** steps 0 to 11 are done: decoding, encoding and checking of every LPP and SLPP message, segmentation, the
> command line and fuzzing. It has not been tried against a real capture or another network element. What is not checked
> is in [`docs/open-items.md`](docs/open-items.md).

## Scope

In scope:
- Encoding and decoding in **unaligned PER** (ITU-T X.691), with the message types generated from the ASN.1 of the specifications.
- Verification of one message: decoding errors with the path to the field, presence conditions that can be decided inside one
  message, the common LPP/SLPP header fields, and the message-level error rules of clause 5.4.
- Nothing is lost: unknown extension additions are kept and written back.
- A command-line tool, `onwai-lpp`, to decode, encode and check messages.

Not in scope:
- Sessions, transactions, retransmission and the other procedures of clauses 4 and 5 (no state machines or timers).
- Computing positions, or handling GNSS or PRS measurements beyond carrying their fields.
- NAS itself ([ONWAI_NAS](https://github.com/Silent-Seb/ONWAI_NAS) carries LPP in its payload containers), NRPPa, LPPa, RRC.

## Specifications

| document | version | content | ASN.1 blocks |
|---|---|---|---|
| TS 37.355 | V19.4.0 | LPP, including the broadcast assistance data | 456 |
| TS 38.355 | V19.2.0 | SLPP | 77 |
| ITU-T X.691 | 02/2021 | the packed encoding rules | |

The documents are not vendored; see [`docs/specs.md`](docs/specs.md).

## Layout

```
ONWAI_LPP-SLPP/
  specs/asn1/          ASN.1 extracted from the specifications (committed, hash-pinned, never edited)
  codegen/             spec-source.toml: versions and hashes
  crates/
    uper/              unaligned PER reader and writer (no dependencies)
    asn1-codegen/      parser for the ASN.1 dialect used here, and the Rust emitter
    lpp-types/         GENERATED from TS 37.355
    slpp-types/        GENERATED from TS 38.355
    onwai-lpp-slpp/    facade: decode, encode, check
    lpp-tool/          `onwai-lpp` command line
    xtask/             extract-asn | gen | check
  tools/               text extraction, comparison with other decoders
  docs/  fuzz/  testdata/
```

## Use

```rust
use onwai_lpp_slpp::lpp;

let bytes = [0x90, 0x02, 0x00, 0x00];                // request capabilities
let msg = lpp::decode(&bytes)?;                       // LPPMessage
assert_eq!(lpp::encode(&msg)?, bytes);
```

`slpp::decode` and `slpp::encode` do the same for SLPP; its `*_contents` methods decode what the message carries inside octet
strings. An error names the field (`unexpected end of input at transactionID.initiator`), and `decode_noting` also tells
where something of a later version was received.

`lpp::check` and `slpp::check` list what the encoding rules cannot express, `error_reply` builds the Error message of clause
5.4.3, and `lpp::mark_segments` and `lpp::progress` handle the segmentation of 4.3.5.

## Command line

```sh
onwai-lpp decode --lpp 90020000          # the message as JSON
onwai-lpp check --slpp <hex>             # findings; exit status 1 on an error
onwai-lpp encode --lpp message.json      # hex, from JSON as `decode` prints it (`-` reads standard input)
```

In the JSON, components and alternatives have their ASN.1 names, extension addition groups are `group1`, `group2`, …, octet
strings are hex, bit strings are strings of `0` and `1`, and the content of an SLPP octet string is an object where it decodes
exactly. The library gives the same with its `serde` feature.

## Design

- **Generated types, hand-written codec core.** The ASN.1 uses a plain subset: `SEQUENCE`, `CHOICE`, `ENUMERATED`, `INTEGER`,
  `BOOLEAN`, `NULL`, bit, octet and character strings, `SEQUENCE OF`, extension markers, extension addition groups and imports.
  It has no information object classes and no parameterised types, so the generator is much smaller than an NGAP one.
- **Unaligned PER** is written from X.691: constrained whole numbers, length determinants and fragmentation, extension bit maps,
  open types.
- **The presence comments** (`Need ON/OP/OR`, `Cond ...`) are taken from the ASN.1; each condition is either checked by
  hand-written code that cites its clause, or listed in `docs/open-items.md` as not checked.
- The rules of ONWAI_NAS apply: written from the specifications only, `forbid(unsafe_code)`, pinned toolchain and CI actions.

## Verification

- Hand-worked encodings from X.691 for every primitive of `uper`.
- Every generated type: encode a sample, decode it, compare.
- Independent encoders and decoders, run only for comparison and never copied: the Python package `asn1tools` (`uper`) for LPP
  and SLPP, and `tshark`, which dissects LPP but not SLPP.
- Real captures, if available. **None is local today.**
- Fuzzing of the decoders and of the textual form ([`fuzz/README.md`](fuzz/README.md)).

How it is checked today: [`docs/verification.md`](docs/verification.md).

## Steps

One commit each; nothing is pushed unless asked.

- [x] 0 Repository, plan, specifications listed.
- [x] 1 `tools/` and `cargo xtask extract-asn`: ASN.1 into `specs/asn1`, hashes pinned, count of definitions checked.
- [x] 2 `uper`: the encoding rules, with vectors worked from X.691.
- [x] 3 `asn1-codegen`: parser and model; every definition of both specifications parses.
- [x] 4 Emitter and `lpp-types`.
- [x] 5 `slpp-types`.
- [x] 6 Comparison with `asn1tools` and `tshark`; committed vectors.
- [x] 7 Facade: decode and encode with field paths in errors; unknown extensions kept.
- [x] 8 Checks: presence conditions, header fields, clause 5.4 error rules.
- [x] 9 LPP segmentation (4.3.5): splitting marks and reassembly of a given list of segments, without timers.
- [x] 10 `onwai-lpp` command line.
- [x] 11 Fuzz targets, property tests, documentation.
- [ ] 12 ONWAI_NAS decodes the LPP containers with this library (a change in that repository, after this one is pushed).

## Building

```sh
cargo test --workspace
# only to re-extract the ASN.1; <dir> holds the two Word documents of docs/specs.md
cargo xtask extract-asn --specs <dir>
```

Rust 1.100.0 (`rust-toolchain.toml`). Licence: Apache-2.0.
