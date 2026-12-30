#!/usr/bin/env python3
"""Seed the fuzz corpus from testdata/vectors.txt. Run with `python3 -I tools/fuzz_seeds.py`."""
import pathlib
import re
import struct

ROOT = pathlib.Path(__file__).resolve().parent.parent


def type_names(crate):
    text = (ROOT / "crates" / crate / "src" / "lib.rs").read_text()
    body = text.split("pub const TYPE_NAMES", 1)[1].split("];", 1)[0]
    return re.findall(r'"([^"]+)"', body)


def main():
    names = {p: type_names(f"{p}-types") for p in ("lpp", "slpp")}
    offset = {"lpp": 0, "slpp": len(names["lpp"])}
    corpus = ROOT / "fuzz" / "corpus"
    for target in ("lpp_message", "slpp_message", "types", "json"):
        (corpus / target).mkdir(parents=True, exist_ok=True)
    count = 0
    for n, line in enumerate((ROOT / "testdata" / "vectors.txt").read_text().splitlines()):
        if line.startswith("#") or not line:
            continue
        protocol, name, data = line.split()
        data = bytes.fromhex(data)
        if name in ("LPP-Message", "SLPP-Message"):
            (corpus / f"{protocol}_message" / str(n)).write_bytes(data)
        if name in names[protocol]:
            index = offset[protocol] + names[protocol].index(name)
            (corpus / "types" / str(n)).write_bytes(struct.pack(">H", index) + data)
        count += 1
    print(f"{count} vectors")


if __name__ == "__main__":
    main()
