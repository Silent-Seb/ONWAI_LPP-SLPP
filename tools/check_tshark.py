#!/usr/bin/env python3
"""Check the LPP-Message vectors of testdata/vectors.txt with the LPP dissector of `tshark` (Wireshark), an independent
decoder: none may be reported as malformed or draw a warning or error. (tshark has no SLPP dissector.)

    python3 -I tools/check_tshark.py [-v]

The captures are written to a temporary directory. Exits non-zero on any finding."""
import collections
import os
import struct
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DLT_USER0 = 147


def dissect(packets):
    """`(number of packets dissected as LPP, {packet number: finding})`."""
    with tempfile.TemporaryDirectory() as tmp:
        capture = os.path.join(tmp, "lpp.pcap")
        with open(capture, "wb") as out:
            out.write(struct.pack("<IHHiIII", 0xA1B2C3D4, 2, 4, 0, 0, 65535, DLT_USER0))
            for i, data in enumerate(packets):
                out.write(struct.pack("<IIII", i, 0, len(data), len(data)) + data)
        tshark = ["tshark", "-r", capture, "-o", 'uat:user_dlts:"User 0 (DLT=147)","lpp","0","","0",""']
        run = lambda extra: subprocess.run(tshark + extra, capture_output=True, text=True, check=True).stdout
        dissected = len(run(["-Y", "lpp", "-T", "fields", "-e", "frame.number"]).split())
        # expert severities: 0x600000 is a warning, 0x800000 an error
        bad = run(["-Y", "_ws.malformed || _ws.expert.severity >= 0x600000", "-T", "fields",
                   "-e", "frame.number", "-e", "_ws.expert.message"]).splitlines()
    return dissected, {int(n): message for n, message in (line.split("\t", 1) for line in bad)}


def main():
    packets = [
        bytes.fromhex(line.split()[2])
        for line in open(f"{ROOT}/testdata/vectors.txt")
        if line.startswith("lpp LPP-Message ")
    ]
    full, findings = dissect(packets)
    # tshark does not report octets left over: that it needs every one of ours is shown by taking the last one away
    cut = [p[:-1] for p in packets if len(p) > 1]
    _, cut_findings = dissect(cut)
    needless = [i for i in range(len(cut)) if i + 1 not in cut_findings]
    print(f"{len(packets)} LPP messages, {full} dissected, {len(findings)} with findings; "
          f"{len(cut) - len(needless)} of {len(cut)} need their last octet")
    kinds = collections.Counter(findings.values())
    for kind, count in kinds.most_common():
        first = next(n for n, k in findings.items() if k == kind)
        print(f"{count:4} {kind}: e.g. {packets[first - 1].hex()[:200]}")
    for i in needless[:5]:
        print(f"     not needed: {cut[i].hex()[:200]}")
    return 1 if findings or needless or full != len(packets) else 0


if __name__ == "__main__":
    sys.exit(main())
