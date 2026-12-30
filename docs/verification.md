# Verification

## What runs with `cargo test`
- `uper`: the UNALIGNED examples of X.691 Annex A, hand-worked boundary cases, hostile input.
- `lpp-types`, `slpp-types`: every constructed type assigned a name decodes random valid encodings (written from the parsed
  ASN.1 by `asn1-codegen/src/sample.rs`, not by the generated code) and encodes them back to the same octets, with and without
  unknown extensions.
- `testdata/vectors.txt` (`cargo xtask vectors`): committed sampled encodings, decoded and encoded again.

The sampler and the emitter are written by the same hand, so these show consistency; the two checks below show agreement with
others.

- `onwai-lpp-slpp`: 20 000 changed and random inputs per protocol (nothing panics, one encoding per value, error replies
  decode); every message of the vectors survives its JSON form.
- `fuzz/`: coverage-guided runs of the decoders, the checks and the JSON form; see [`../fuzz/README.md`](../fuzz/README.md).
  On 2026-12-30 each target ran for four minutes or more (`lpp_message` seven) with no open finding.

## Independent implementations (run by hand, never copied)

```sh
ASN1TOOLS_PATH=<dir holding asn1tools 0.169.0> python3 -I tools/compare_asn1tools.py   # all vectors, LPP and SLPP
python3 -I tools/check_tshark.py                                                       # LPP-Message vectors only
```

Result on 2026-12-30: `asn1tools` agrees with all 2857 vectors; `tshark` 4.6.9 dissects the 236 `LPP-Message` vectors without a
finding and needs every octet of them. `tshark` has no SLPP dissector.

`asn1tools` needs one correction, made in the script: an open type whose value takes no bits is one zero octet (X.691 11.1.3.1,
11.2.1); it writes a length of zero and reads such additions wrongly.

The comparison found, and the code now follows:
- an extension addition group with no component is not sent (19.9);
- a component equal to its `DEFAULT` is not sent (19.5);
- a `BIT STRING` with named bits is sent without trailing zero bits beyond the lower size bound (16.3).

A received value that breaks one of these rules is accepted and re-encoded in the form the rule gives.

No real capture is local.
