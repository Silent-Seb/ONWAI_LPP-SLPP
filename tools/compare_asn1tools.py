#!/usr/bin/env python3
"""Check testdata/vectors.txt with the independent `asn1tools` package (only compared with, never copied): every vector
must decode there and encode back to the same octets.

    ASN1TOOLS_PATH=<dir holding asn1tools> python3 -I tools/compare_asn1tools.py

Exits non-zero on any disagreement."""
import collections
import glob
import os
import sys

if os.environ.get("ASN1TOOLS_PATH"):
    sys.path.insert(0, os.environ["ASN1TOOLS_PATH"])
import asn1tools
from asn1tools.codecs import per, uper

# Known deviation of asn1tools, corrected here: an open type whose value takes no bits is one zero octet (X.691 11.1.3.1
# and 11.2.1). asn1tools writes a length of zero for it, and when reading an extension addition does not skip the octet, so
# that everything after it is read from the wrong place.
_align = uper.Encoder.align_always


def _complete_encoding(encoder):
    _align(encoder)
    if encoder.number_of_bytes() == 0:
        encoder.append_non_negative_binary_integer(0, 8)


def _decode_additions(members, decoder):
    present = [decoder.read_bit() for _ in range(decoder.read_normally_small_length())]
    values = {}
    for index, sent in enumerate(present):
        if not sent:
            continue
        size = 8 * decoder.read_length_determinant()
        before = decoder.number_of_bits  # counts down as bits are read
        if index < len(members.additions):
            addition = members.additions[index]
            value = addition.decode(decoder)
            if isinstance(addition, per.AdditionGroup):
                values.update(value)
            else:
                values[addition.name] = value
        # whatever is left of the open type
        decoder.skip_bits(size - (before - decoder.number_of_bits))
    return values


uper.Encoder.align_always = _complete_encoding
per.MembersType.decode_additions = _decode_additions

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def main():
    codecs = {}
    modules = sorted(glob.glob(f"{ROOT}/specs/asn1/*.asn"))
    for key in ("lpp", "slpp"):
        files = [f for f in modules if os.path.basename(f).startswith("LPP-") == (key == "lpp")]
        codecs[key] = asn1tools.compile_files(files, "uper")
    total, bad = 0, collections.defaultdict(list)
    for line in open(f"{ROOT}/testdata/vectors.txt"):
        if line.startswith("#"):
            continue
        key, name, hexa = line.split()
        data = bytes.fromhex(hexa)
        total += 1
        try:
            value = codecs[key].decode(name, data)
            again = bytes(codecs[key].encode(name, value))
            # a complete encoding has at least one octet (X.691 11.1.3.1); asn1tools gives none for an empty value
            if (again or b"\0") != data:
                bad[(key, name)].append(f"{hexa} -> {again.hex()}")
        except Exception as error:  # any failure of the other implementation is a finding
            bad[(key, name)].append(f"{hexa}: {type(error).__name__}: {error}")
    print(f"{total} vectors, {sum(map(len, bad.values()))} disagreements in {len(bad)} types")
    for (key, name), lines in sorted(bad.items()):
        print(f"{key} {name} ({len(lines)}): {lines[0][:300]}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
