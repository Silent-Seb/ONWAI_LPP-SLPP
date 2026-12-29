# ONWAI_LPP-SLPP: notes for Claude Code

Rust library for LPP (TS 37.355) and SLPP (TS 38.355): unaligned PER codec and verification only.
**Read `README.md` first**: scope, layout and the step checklist (keep it ticked). `docs/specs.md` says which specs are local.

## Rules of the repo
- **Commit after every step** of the README checklist. **Do not push unless asked.**
- Every crate is `#![forbid(unsafe_code)]`.
- Write the code from the specifications, not from other LPP or PER implementations; do not copy or translate them and do not name
  other core-network projects in code, docs, test data or commit messages. Scan hex payloads and captures before committing.
- The specs live in `/home/sebastian/workspace/specs/TS_spec/` and are **not vendored**. Convert with `python3 -I tools/docx_text.py`
  into the git-ignored `/specs-text/` or the session scratchpad; never commit extracted prose. The ASN.1 modules in `specs/asn1/`
  are the one committed extract; never edit them by hand.
- Generated code (`@generated`) is never edited by hand: change the generator and run `cargo xtask gen`.
- Do not add state machines, timers or positioning computation without asking.
- Nothing is lost: what we cannot decode is kept and re-encodes identically.
- Rules from documents that are not local are marked **verify**.
- Before each commit: fmt, clippy `-D warnings`, tests, rustdoc `-D warnings`, `cargo xtask check` (once it exists).
  `export PATH=$HOME/.cargo/bin:$PATH` first.
- Python tools run as `python3 -I`; the host has no pip.
- `tshark` cannot read files under the workspace (confinement); copy captures to the scratchpad first.
