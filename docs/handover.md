# Handover notes for the implementation (2026-12-30)

State: steps 0 to 12 of the README checklist are done.
Open points are in `open-items.md`. Read `CLAUDE.md` and `README.md` first.

## Decisions
- LPP and SLPP live here, not in ONWAI_NAS. Same way of working as ONWAI_NAS: plan, README, one commit per step, push only when asked.
- The GitHub repository `Silent-Seb/ONWAI_LPP-SLPP` is public (since 2026-12-30).

## Measured in the ASN.1
- TS 37.355: 456 `ASN1START` blocks, two modules (`LPP-PDU-Definitions`, `LPP-Broadcast-Definitions`), 889 assignments (an earlier
  count of 884 missed the five whose type starts on the line after `::=`).
- Some ASN.1 lines of TS 37.355 do not have the code paragraph style, and names use Word non-breaking hyphens; the extractor handles both.
- TS 38.355: 77 blocks, eight modules, 172 assignments.
- Neither has `CLASS`, parameterised types, `CONTAINING` or `WITH COMPONENTS`. Both use extension markers and `[[ ]]` groups heavily.
- LPP root type: `LPP-Message`. Its body is a `CHOICE` of `c1` and `messageClassExtension`.

## Tools on this machine
- `tshark` has an `lpp` dissector and no SLPP one.
- `asn1tools` is not installed and there is no pip. `ONWAI_ngap/tools/gen_ngap_vectors.py` shows how it was used from a directory
  given in `ASN1TOOLS_PATH`.
- `ONWAI_ngap` has an ASN.1 parser and generator, for NGAP's dialect and aligned PER only; useful as background for layout.

## In ONWAI_NAS (step 12)
LPP travels in the 5GS payload container and in the EPS generic NAS message container. ONWAI_NAS decodes both, and SLPP in the
5GS payload container, behind its feature `lpp`, with this library pinned by commit.
